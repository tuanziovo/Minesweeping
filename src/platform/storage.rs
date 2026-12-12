//! 持久化存储 —— 数据字段与语义与网页版 `index.html` 的 localStorage 完全一致
//! （`minesweeper_settings` / `minesweeper_meta` / `minesweeper_theme` →
//! `settings.json` / `meta.json` / `theme.json`），并在此基础上增强：
//!
//! - **原子写入**：先写临时文件再 `rename`，进程中途被杀不会留下半截 JSON；
//! - **损坏恢复**：主文件解析失败时自动回退到上一次已知良好的备份（`*.bak`），
//!   避免一次写坏就丢掉全部统计/成就；
//! - **保存前轮换备份**：每次成功写入前，把旧主文件挪到 `.bak`。

use crate::core::models::{MetaData, Settings, ThemeState};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn init_storage_dir(dir: PathBuf) {
    let _ = fs::create_dir_all(&dir);
    let _ = DATA_DIR.set(dir);
}

fn base_dir() -> PathBuf {
    if let Some(d) = DATA_DIR.get() {
        return d.clone();
    }
    #[cfg(target_os = "android")]
    {
        if let Some(d) = android_files_dir() {
            let _ = fs::create_dir_all(&d);
            return d;
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let p = PathBuf::from(home).join(".config").join("minesweeper-rust");
        let _ = fs::create_dir_all(&p);
        return p;
    }
    PathBuf::from(".")
}

#[cfg(target_os = "android")]
fn android_files_dir() -> Option<PathBuf> {
    let ctx = ndk_context::android_context();
    let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let activity = unsafe { jni::objects::JObject::from_raw(ctx.context().cast()) };
    let files_dir = env
        .call_method(&activity, "getFilesDir", "()Ljava/io/File;", &[])
        .ok()?
        .l()
        .ok()?;
    let path_jstr: jni::objects::JString = env
        .call_method(&files_dir, "getAbsolutePath", "()Ljava/lang/String;", &[])
        .ok()?
        .l()
        .ok()?
        .into();
    let path_str: String = env.get_string(&path_jstr).ok()?.into();
    Some(PathBuf::from(path_str))
}

/// 原子写入：写 `path.tmp` 后 rename 到 `path`，并把写入前的旧文件轮换为 `.bak`。
/// rename 在同一文件系统内是原子的，任何时刻读到的都是完整文件。
fn atomic_write(path: &Path, data: &str) -> bool {
    let tmp = path.with_extension("tmp");
    if fs::write(&tmp, data).is_err() {
        return false;
    }
    // 轮换备份：旧主文件 → .bak（失败不阻塞，例如首次写入时没有旧文件）
    let bak = path.with_extension("bak");
    if path.exists() {
        let _ = fs::copy(path, &bak);
    }
    fs::rename(&tmp, path).is_ok()
}

fn load_json<T: DeserializeOwned + Default>(filename: &str) -> T {
    let path = base_dir().join(filename);
    // 主文件 → 备份 → 默认值。字符串解析失败（截断/损坏）时同样回退。
    for p in [path.clone(), path.with_extension("bak")] {
        if let Ok(s) = fs::read_to_string(&p) {
            if let Ok(v) = serde_json::from_str::<T>(&s) {
                return v;
            }
        }
    }
    T::default()
}

fn save_json<T: Serialize>(filename: &str, val: &T) -> bool {
    let path = base_dir().join(filename);
    match serde_json::to_string(val) {
        Ok(s) => atomic_write(&path, &s),
        Err(_) => false,
    }
}

pub fn load_settings() -> Settings {
    load_json("settings.json")
}

pub fn save_settings(s: &Settings) -> bool {
    save_json("settings.json", s)
}

pub fn load_theme() -> ThemeState {
    load_json("theme.json")
}

pub fn save_theme(t: &ThemeState) -> bool {
    save_json("theme.json", t)
}

pub fn load_meta() -> MetaData {
    let mut m: MetaData = load_json("meta.json");
    m.camp = m.camp.min(8);
    if m.hist.len() > 200 {
        m.hist.truncate(200);
    }
    m
}

pub fn save_meta(m: &MetaData) -> bool {
    save_json("meta.json", m)
}

pub fn remove_settings_and_theme() {
    let dir = base_dir();
    for name in ["settings.json", "theme.json"] {
        let p = dir.join(name);
        let _ = fs::remove_file(&p);
        let _ = fs::remove_file(p.with_extension("bak"));
    }
}

// ============================================================================
// 主题配置导入 / 导出（超越原版的增强，数据格式与网页版主题键保持兼容）
// ============================================================================

/// 导出当前主题为 JSON 字符串。
///
/// 字段名沿用网页版 `themeState`（`preset`/`custom`/`amoled`/`nums`），
/// 另加 `v` 版本号与 `app` 标识便于未来扩展；网页版的
/// `minesweeper_theme` 值可直接作为导入内容（字段名对齐，缺省自动补全）。
pub fn export_theme(state: &ThemeState) -> String {
    #[derive(Serialize)]
    #[serde(rename_all = "lowercase")]
    struct NumsWire<'a> {
        #[serde(rename = "nums")]
        kind: &'a str,
    }
    let _ = NumsWire { kind: "" };
    let nums = match state.nums {
        crate::core::models::NumberPaletteKind::Classic => "classic",
        crate::core::models::NumberPaletteKind::Colorblind => "cb",
        crate::core::models::NumberPaletteKind::HighContrast => "hc",
    };
    let appearance = match state.appearance {
        crate::core::models::AppearanceMode::Auto => "auto",
        crate::core::models::AppearanceMode::Light => "light",
        crate::core::models::AppearanceMode::Dark => "dark",
    };
    format!(
        r#"{{"v":1,"app":"minesweeper","preset":{},"custom":{},"amoled":{},"nums":"{}","appearance":"{}"}}"#,
        json_str(&state.preset),
        match &state.custom_hex {
            Some(h) => json_str(h),
            None => "null".to_string(),
        },
        state.amoled,
        nums,
        appearance,
    )
}

/// 从 JSON 字符串导入主题。宽松解析：字段缺失/非法时回落到当前值，
/// 与网页版 `Object.assign(themeState, parseJson(...))` + 逐字段校验的语义一致。
pub fn import_theme(json: &str) -> Result<ThemeState, String> {
    #[derive(Deserialize)]
    struct Wire {
        #[serde(default)]
        preset: Option<String>,
        #[serde(default)]
        custom: Option<Option<String>>,
        #[serde(default)]
        amoled: Option<bool>,
        #[serde(default)]
        nums: Option<String>,
        #[serde(default)]
        appearance: Option<String>,
    }
    let w: Wire =
        serde_json::from_str(json).map_err(|e| format!("JSON 解析失败：{e}"))?;
    let mut s = ThemeState::default();
    // 网页版：typeof preset !== "string" → "default"
    if let Some(p) = w.preset {
        if crate::ui::theme::THEME_PRESETS.iter().any(|(id, _, _)| *id == p) {
            s.preset = p;
        }
    }
    // 网页版：/^#[0-9a-fA-F]{6}$/ 之外一律置 null
    if let Some(c) = w.custom {
        match c {
            Some(h) if crate::ui::theme::parse_hex(&h).is_some() => s.custom_hex = Some(h),
            _ => s.custom_hex = None,
        }
    }
    if let Some(a) = w.amoled {
        s.amoled = a;
    }
    if let Some(n) = w.nums {
        s.nums = match n.as_str() {
            "cb" => crate::core::models::NumberPaletteKind::Colorblind,
            "hc" => crate::core::models::NumberPaletteKind::HighContrast,
            "classic" => crate::core::models::NumberPaletteKind::Classic,
            _ => s.nums,
        };
    }
    if let Some(a) = w.appearance {
        s.appearance = match a.as_str() {
            "light" => crate::core::models::AppearanceMode::Light,
            "dark" => crate::core::models::AppearanceMode::Dark,
            "auto" => crate::core::models::AppearanceMode::Auto,
            _ => s.appearance,
        };
    }
    Ok(s)
}

fn json_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
