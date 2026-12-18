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
    super::jni_bridge::with_env(|env, activity| {
        let app_ctx = super::jni_bridge::get_app_context(env, activity)?;
        let files_dir = match env
            .call_method(&app_ctx, "getFilesDir", "()Ljava/io/File;", &[])
            .and_then(|v| v.l())
        {
            Ok(obj) => obj,
            Err(_) => {
                super::jni_bridge::clear_jni_exception(env);
                return None;
            }
        };
        if files_dir.is_null() {
            return None;
        }
        let path_obj = match env
            .call_method(&files_dir, "getAbsolutePath", "()Ljava/lang/String;", &[])
            .and_then(|v| v.l())
        {
            Ok(obj) => obj,
            Err(_) => {
                super::jni_bridge::clear_jni_exception(env);
                return None;
            }
        };
        if path_obj.is_null() {
            return None;
        }
        let path_jstr: jni::objects::JString = path_obj.into();
        let dir = match env.get_string(&path_jstr) {
            Ok(s) => Some(PathBuf::from(String::from(s))),
            Err(_) => {
                super::jni_bridge::clear_jni_exception(env);
                None
            }
        };
        dir
    })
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
    let mut s: Settings = load_json("settings.json");
    s.sanitize();
    s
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

pub fn sanitize_meta(m: &mut MetaData) {
    let max_camp = crate::core::content::campaign_pack()
        .levels
        .len()
        .max(crate::core::models::CAMPAIGN_LEVELS.len());
    m.camp = m.camp.min(max_camp);
    m.migrate_legacy_campaign();
    m.camp_stars.retain(|k, v| {
        if k.trim().is_empty() || *v == 0 {
            return false;
        }
        *v = (*v).min(3);
        true
    });
    if !m.best_3bvs.is_finite() || m.best_3bvs < 0.0 {
        m.best_3bvs = 0.0;
    }
    if !m.best_ioe.is_finite() || m.best_ioe < 0.0 {
        m.best_ioe = 0.0;
    } else if m.best_ioe > 1.0 {
        m.best_ioe = 1.0;
    }
    m.endgames_done = m.endgames_done.max(m.endgames_cleared.len() as u32);
    m.tutorials_done = m.tutorials_done.max(m.tutorials_cleared.len() as u32);
    m.themes_seen.retain(|k| !k.trim().is_empty());
    m.themes_used = m.themes_used.max(m.themes_seen.len() as u32);
    m.sfx_seen.retain(|k| !k.trim().is_empty());
    m.sfx_used = m.sfx_used.max(m.sfx_seen.len() as u32);
    m.best.retain(|k, _| !k.is_empty());
    m.best_ng.retain(|k, _| !k.is_empty());
    m.daily.retain(|k, _| !k.is_empty());
    m.hist.retain(|e| e.r >= 5 && e.c >= 5);
    if m.hist.len() > 200 {
        m.hist.truncate(200);
    }
    let mut kept_rp = 0usize;
    for entry in &mut m.hist {
        if entry.rp.is_some() {
            kept_rp += 1;
            if kept_rp > 20 {
                entry.rp = None;
            }
        }
    }
}

pub fn load_meta() -> MetaData {
    let mut m: MetaData = load_json("meta.json");
    sanitize_meta(&mut m);
    m
}

pub fn save_meta(m: &MetaData) -> bool {
    save_json("meta.json", m)
}

pub fn save_active_game(g: &crate::core::game::SavedGame) -> bool {
    save_json("active_game.json", g)
}

pub fn load_active_game() -> Option<crate::core::game::GameState> {
    let path = base_dir().join("active_game.json");
    for p in [path.clone(), path.with_extension("bak")] {
        if let Ok(s) = fs::read_to_string(&p) {
            if let Ok(v) = serde_json::from_str::<crate::core::game::SavedGame>(&s) {
                if let Some(g) = crate::core::game::GameState::from_saved_game(v) {
                    return Some(g);
                }
            }
        }
    }
    None
}

pub fn clear_active_game() {
    let dir = base_dir();
    let p = dir.join("active_game.json");
    let _ = fs::remove_file(&p);
    let _ = fs::remove_file(p.with_extension("bak"));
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

// ============================================================================
// 网页版 <-> 原生版数据互通（minesweeper_settings / minesweeper_meta / minesweeper_theme）
// ============================================================================

/// 从网页版 `minesweeper_settings` 或原生 `Settings` JSON 导入设置并清洗。
pub fn import_settings_compat(json: &str) -> Result<Settings, String> {
    let val: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("设置 JSON 解析失败：{e}"))?;
    let obj = val.as_object().ok_or_else(|| "设置 JSON 必须是对象".to_string())?;
    let mut s = Settings::default();
    if let Some(d) = obj.get("difficulty").and_then(|v| v.as_str()) {
        s.difficulty = match d {
            "easy" => crate::core::models::Difficulty::Easy,
            "medium" => crate::core::models::Difficulty::Medium,
            "hard" => crate::core::models::Difficulty::Hard,
            "custom" => crate::core::models::Difficulty::Custom,
            "screen" => crate::core::models::Difficulty::Screen,
            _ => s.difficulty,
        };
    }
    if let Some(m) = obj.get("mode").and_then(|v| v.as_str()) {
        s.mode = match m {
            "noguess" => crate::core::models::GameMode::NoGuess,
            "traditional" => crate::core::models::GameMode::Traditional,
            _ => s.mode,
        };
    }
    if let Some(a) = obj.get("actionMode").or_else(|| obj.get("action_mode")).and_then(|v| v.as_str()) {
        s.action_mode = match a {
            "swap" => crate::core::models::ActionMode::Swap,
            "normal" => crate::core::models::ActionMode::Normal,
            _ => s.action_mode,
        };
    }
    if let Some(v) = obj.get("soundEnabled").or_else(|| obj.get("sound_enabled")).and_then(|v| v.as_bool()) {
        s.sound_enabled = v;
    }
    if let Some(v) = obj.get("hapticsEnabled").or_else(|| obj.get("haptics_enabled")).and_then(|v| v.as_bool()) {
        s.haptics_enabled = v;
    } else if !obj.contains_key("haptics_enabled") && !obj.contains_key("hapticsEnabled") {
        s.haptics_enabled = s.sound_enabled;
    }
    if let Some(v) = obj.get("reduceMotion").or_else(|| obj.get("reduce_motion")).and_then(|v| v.as_bool()) {
        s.reduce_motion = v;
    }
    if let Some(v) = obj.get("questionMarkEnabled").or_else(|| obj.get("question_mark_enabled")).and_then(|v| v.as_bool()) {
        s.question_mark_enabled = v;
    }
    if let Some(v) = obj.get("customRows").or_else(|| obj.get("custom_rows")).and_then(|v| v.as_u64()) {
        s.custom_rows = v as usize;
    }
    if let Some(v) = obj.get("customCols").or_else(|| obj.get("custom_cols")).and_then(|v| v.as_u64()) {
        s.custom_cols = v as usize;
    }
    if let Some(v) = obj.get("customMines").or_else(|| obj.get("custom_mines")).and_then(|v| v.as_u64()) {
        s.custom_mines = v as usize;
    }
    if let Some(v) = obj.get("noguessTimeSeconds").or_else(|| obj.get("noguess_time_seconds")).and_then(|v| v.as_f64()) {
        s.noguess_time_seconds = v as f32;
    }
    if let Some(v) = obj.get("longPressDelay").or_else(|| obj.get("long_press_delay_ms")).and_then(|v| v.as_u64()) {
        s.long_press_delay_ms = v;
    }
    s.sanitize();
    Ok(s)
}

/// 从网页版 `minesweeper_meta` 或原生 `MetaData` JSON 导入战绩并清洗。
pub fn import_meta_compat(json: &str) -> Result<MetaData, String> {
    let val: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("战绩 JSON 解析失败：{e}"))?;
    let obj = val.as_object().ok_or_else(|| "战绩 JSON 必须是对象".to_string())?;
    let mut m = MetaData::default();
    if let Some(v) = obj.get("played").and_then(|v| v.as_u64()) { m.played = v as u32; }
    if let Some(v) = obj.get("wins").and_then(|v| v.as_u64()) { m.wins = v as u32; }
    if let Some(v) = obj.get("ng").and_then(|v| v.as_u64()) { m.ng = v as u32; }
    if let Some(v) = obj.get("clean").and_then(|v| v.as_u64()) { m.clean = v as u32; }
    if let Some(v) = obj.get("camp").and_then(|v| v.as_u64()) { m.camp = v as usize; }

    let parse_u64_map = |key_a: &str, key_b: Option<&str>| -> std::collections::HashMap<String, u64> {
        let mut out = std::collections::HashMap::new();
        let map_val = obj.get(key_a).or_else(|| key_b.and_then(|b| obj.get(b)));
        if let Some(serde_json::Value::Object(map)) = map_val {
            for (k, v) in map {
                if let Some(n) = v.as_u64() {
                    out.insert(k.clone(), n);
                } else if let Some(f) = v.as_f64() {
                    if f.is_finite() && f >= 0.0 {
                        out.insert(k.clone(), f as u64);
                    }
                }
            }
        }
        out
    };
    m.best = parse_u64_map("best", None);
    m.best_ng = parse_u64_map("best_ng", Some("bestNg"));
    m.daily = parse_u64_map("daily", None);

    if let Some(serde_json::Value::Object(ach_map)) = obj.get("ach") {
        for (k, v) in ach_map {
            if let Some(n) = v.as_i64() {
                m.ach.insert(k.clone(), n);
            }
        }
    }

    // 网页版 `mp: { t: [played, wins], n: [played, wins] }` vs 原生 `mp_t` / `mp_n`
    if let Some(serde_json::Value::Object(mp)) = obj.get("mp") {
        if let Some(arr) = mp.get("t").and_then(|v| v.as_array()) {
            if arr.len() == 2 {
                if let (Some(p), Some(w)) = (arr[0].as_u64(), arr[1].as_u64()) {
                    m.mp_t = crate::core::models::ModePair { played: p as u32, wins: w as u32 };
                }
            }
        }
        if let Some(arr) = mp.get("n").and_then(|v| v.as_array()) {
            if arr.len() == 2 {
                if let (Some(p), Some(w)) = (arr[0].as_u64(), arr[1].as_u64()) {
                    m.mp_n = crate::core::models::ModePair { played: p as u32, wins: w as u32 };
                }
            }
        }
    } else {
        if let Some(v) = obj.get("mp_t") {
            if let Ok(pair) = serde_json::from_value::<crate::core::models::ModePair>(v.clone()) {
                m.mp_t = pair;
            }
        }
        if let Some(v) = obj.get("mp_n") {
            if let Ok(pair) = serde_json::from_value::<crate::core::models::ModePair>(v.clone()) {
                m.mp_n = pair;
            }
        }
    }

    if let Some(arr) = obj.get("hist").and_then(|v| v.as_array()) {
        for item in arr {
            if let Ok(entry) = serde_json::from_value::<crate::core::models::HistoryEntry>(item.clone()) {
                m.hist.push(entry);
            }
        }
    }

    sanitize_meta(&mut m);
    Ok(m)
}

/// 从网页版 `minesweeper_theme` 或原生 `ThemeState` JSON 导入主题并适配字段差异。
pub fn import_theme_compat(
    val: &serde_json::Value,
    settings_dark_hint: Option<bool>,
) -> Result<ThemeState, String> {
    let obj = val
        .as_object()
        .ok_or_else(|| "主题 JSON 必须是对象".to_string())?;
    let mut ts = ThemeState::default();
    if let Some(p) = obj.get("preset").and_then(|v| v.as_str()) {
        if !p.trim().is_empty() {
            ts.preset = p.trim().to_string();
        }
    }
    let custom_val = obj.get("custom_hex").or_else(|| obj.get("custom"));
    if let Some(serde_json::Value::String(hex)) = custom_val {
        let trimmed = hex.trim();
        if !trimmed.is_empty() {
            ts.custom_hex = Some(trimmed.to_string());
        }
    }
    if let Some(amoled) = obj.get("amoled").and_then(|v| v.as_bool()) {
        ts.amoled = amoled;
    }
    if let Some(nums) = obj.get("nums").and_then(|v| v.as_str()) {
        ts.nums = match nums.to_ascii_lowercase().as_str() {
            "cb" | "colorblind" => crate::core::models::NumberPaletteKind::Colorblind,
            "hc" | "highcontrast" => crate::core::models::NumberPaletteKind::HighContrast,
            _ => crate::core::models::NumberPaletteKind::Classic,
        };
    }
    if let Some(app) = obj.get("appearance").and_then(|v| v.as_str()) {
        ts.appearance = match app.to_ascii_lowercase().as_str() {
            "light" => crate::core::models::AppearanceMode::Light,
            "dark" => crate::core::models::AppearanceMode::Dark,
            _ => crate::core::models::AppearanceMode::Auto,
        };
    } else if let Some(dark) = settings_dark_hint {
        ts.appearance = if dark {
            crate::core::models::AppearanceMode::Dark
        } else {
            crate::core::models::AppearanceMode::Light
        };
    }
    Ok(ts)
}

/// 导出设置、战绩与主题为统一 JSON 字符串（可选择是否包含对局回放）。
pub fn export_all_compat(
    settings: &Settings,
    meta: &MetaData,
    theme: &ThemeState,
    include_replays: bool,
) -> String {
    let mut meta_out = meta.clone();
    if !include_replays {
        for e in &mut meta_out.hist {
            e.rp = None;
        }
    }
    serde_json::json!({
        "version": 1,
        "settings": settings,
        "meta": meta_out,
        "theme": theme,
    })
    .to_string()
}

/// 导入统一导出 JSON，或单独的网页版/原生版设置、战绩、主题 JSON。
pub fn import_all_compat(
    json: &str,
) -> Result<(Option<Settings>, Option<MetaData>, Option<ThemeState>), String> {
    let trimmed = json.trim();
    if trimmed.is_empty() {
        return Err("导入内容为空".to_string());
    }
    let val: serde_json::Value =
        serde_json::from_str(trimmed).map_err(|e| format!("JSON 解析失败：{e}"))?;
    let obj = val
        .as_object()
        .ok_or_else(|| "导入内容必须是 JSON 对象".to_string())?;

    let mut out_settings = None;
    let mut out_meta = None;
    let mut out_theme = None;

    if obj.contains_key("settings") || obj.contains_key("meta") || obj.contains_key("theme") {
        let dark_hint = obj
            .get("settings")
            .and_then(|sv| sv.get("dark"))
            .and_then(|v| v.as_bool());
        if let Some(sv) = obj.get("settings") {
            out_settings = Some(import_settings_compat(&sv.to_string())?);
        }
        if let Some(mv) = obj.get("meta") {
            out_meta = Some(import_meta_compat(&mv.to_string())?);
        }
        if let Some(tv) = obj.get("theme") {
            out_theme = Some(import_theme_compat(tv, dark_hint)?);
        }
    } else if obj.contains_key("played")
        || obj.contains_key("hist")
        || obj.contains_key("best")
        || obj.contains_key("mp")
    {
        out_meta = Some(import_meta_compat(trimmed)?);
    } else if obj.contains_key("difficulty")
        || obj.contains_key("customRows")
        || obj.contains_key("custom_rows")
        || obj.contains_key("longPressDelay")
        || obj.contains_key("long_press_delay_ms")
    {
        out_settings = Some(import_settings_compat(trimmed)?);
    } else if obj.contains_key("preset")
        || obj.contains_key("custom_hex")
        || obj.contains_key("custom")
        || obj.contains_key("nums")
        || obj.contains_key("appearance")
    {
        out_theme = Some(import_theme_compat(&val, None)?);
    } else {
        return Err("未识别的数据格式（需包含 settings、meta 或 theme 字段）".to_string());
    }

    if out_settings.is_none() && out_meta.is_none() && out_theme.is_none() {
        return Err("未找到可导入的设置或战绩数据".to_string());
    }
    Ok((out_settings, out_meta, out_theme))
}

/// 合并两份战绩数据：取最佳用时、合并成就并按对局签名去重历史记录。
pub fn merge_meta(current: &MetaData, incoming: &MetaData) -> MetaData {
    let mut out = current.clone();
    out.played = out.played.max(incoming.played);
    out.wins = out.wins.max(incoming.wins);
    out.ng = out.ng.max(incoming.ng);
    out.clean = out.clean.max(incoming.clean);
    out.camp = out.camp.max(incoming.camp);
    out.endgames_done = out.endgames_done.max(incoming.endgames_done);
    out.tutorials_done = out.tutorials_done.max(incoming.tutorials_done);
    out.themes_used = out.themes_used.max(incoming.themes_used);
    out.sfx_used = out.sfx_used.max(incoming.sfx_used);
    out.replays_watched = out.replays_watched.max(incoming.replays_watched);
    if incoming.best_3bvs.is_finite() && incoming.best_3bvs > out.best_3bvs {
        out.best_3bvs = incoming.best_3bvs;
    }
    if incoming.best_ioe.is_finite() && incoming.best_ioe > out.best_ioe {
        out.best_ioe = incoming.best_ioe.min(1.0);
    }
    for (k, &v) in &incoming.camp_stars {
        if !k.trim().is_empty() && v > 0 {
            let clamped = v.min(3);
            out.camp_stars
                .entry(k.clone())
                .and_modify(|cur| *cur = (*cur).max(clamped))
                .or_insert(clamped);
        }
    }
    out.endgames_cleared.extend(incoming.endgames_cleared.iter().copied());
    out.tutorials_cleared.extend(incoming.tutorials_cleared.iter().copied());
    out.themes_seen.extend(incoming.themes_seen.iter().cloned());
    out.sfx_seen.extend(incoming.sfx_seen.iter().cloned());
    out.mp_t.played = out.mp_t.played.max(incoming.mp_t.played);
    out.mp_t.wins = out.mp_t.wins.max(incoming.mp_t.wins);
    out.mp_n.played = out.mp_n.played.max(incoming.mp_n.played);
    out.mp_n.wins = out.mp_n.wins.max(incoming.mp_n.wins);

    for (dst, src) in [
        (&mut out.best, &incoming.best),
        (&mut out.best_ng, &incoming.best_ng),
        (&mut out.daily, &incoming.daily),
    ] {
        for (k, &v) in src {
            if !k.trim().is_empty() && v > 0 {
                dst.entry(k.clone())
                    .and_modify(|cur| {
                        if *cur == 0 || v < *cur {
                            *cur = v;
                        }
                    })
                    .or_insert(v);
            }
        }
    }
    for (k, &v) in &incoming.ach {
        if !k.trim().is_empty() {
            out.ach
                .entry(k.clone())
                .and_modify(|cur| *cur = (*cur).min(v))
                .or_insert(v);
        }
    }

    let mut seen = std::collections::HashSet::new();
    let sig = |e: &crate::core::models::HistoryEntry| {
        (e.t, e.r, e.c, e.n, e.ms, e.w, e.m.clone())
    };
    for e in &out.hist {
        seen.insert(sig(e));
    }
    for e in &incoming.hist {
        if seen.insert(sig(e)) {
            out.hist.push(e.clone());
        }
    }
    out.hist.sort_by(|a, b| b.t.cmp(&a.t));
    sanitize_meta(&mut out);
    out
}

/// 在导入覆盖或合并前，将当前配置文件另存为 `.pre_import.bak` 备份。
pub fn backup_before_import() {
    let dir = base_dir();
    for name in ["settings.json", "meta.json", "theme.json"] {
        let src = dir.join(name);
        if src.exists() {
            let dst = dir.join(format!("{name}.pre_import.bak"));
            let _ = std::fs::copy(&src, &dst);
        }
    }
}

/// 将导出 JSON 写入应用数据目录下的备份文件并返回路径（桌面端导出用）。
pub fn export_backup_file(json: &str) -> Result<std::path::PathBuf, String> {
    let dir = base_dir();
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("minesweeper-backup.json");
    std::fs::write(&path, json).map_err(|e| format!("写入备份文件失败：{e}"))?;
    Ok(path)
}

/// 注册全局 panic 钩子，将崩溃堆栈摘要写入 `crash.log`。
pub fn install_crash_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let dir = base_dir();
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("crash.log");
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".to_string());
        let msg = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "non-string panic payload".to_string()
        };
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let line = format!("[{ts}] v{} panic at {loc}: {msg}\n", env!("CARGO_PKG_VERSION"));
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
            use std::io::Write;
            let _ = f.write_all(line.as_bytes());
        }
        prev(info);
    }));
}

pub fn has_crash_log() -> bool {
    let p = base_dir().join("crash.log");
    std::fs::metadata(p).map(|m| m.len() > 0).unwrap_or(false)
}

pub fn read_crash_log() -> Option<String> {
    std::fs::read_to_string(base_dir().join("crash.log")).ok()
}

#[cfg(test)]
mod storage_sanitization_tests {
    use super::*;
    use crate::core::models::{Difficulty, HistoryEntry, ReplayData, ReplayStep};

    #[test]
    fn sanitize_meta_caps_campaign_history_and_twenty_replays() {
        let mut m = MetaData::default();
        m.camp = 99;
        for i in 0..210 {
            m.hist.push(HistoryEntry {
                t: i,
                d: Difficulty::Easy,
                m: "t".to_string(),
                w: true,
                ms: 1000,
                r: 9,
                c: 9,
                n: 10,
                x: false,
                f: false,
                rp: Some(ReplayData {
                    v: 1,
                    b: "0".repeat(81),
                    track: vec![],
                    steps: vec![ReplayStep { t: 0, a: "开始".into(), c: String::new(), p: -1 }],
                }),
            });
        }
        sanitize_meta(&mut m);
        assert_eq!(m.camp, 50);
        assert_eq!(m.hist.len(), 200);
        let rp_count = m.hist.iter().filter(|e| e.rp.is_some()).count();
        assert_eq!(rp_count, 20);
    }

    #[test]
    fn web_compat_import_reads_html_field_names() {
        let s_json = r#"{"difficulty":"custom","mode":"noguess","actionMode":"swap","soundEnabled":false,"questionMarkEnabled":true,"customRows":200,"customCols":3,"customMines":999,"noguessTimeSeconds":50.0,"longPressDelay":50}"#;
        let s = import_settings_compat(s_json).unwrap();
        assert_eq!(s.custom_rows, 100);
        assert_eq!(s.custom_cols, 5);
        assert_eq!(s.custom_mines, 100 * 5 - 9);
        assert_eq!(s.long_press_delay_ms, 100);
        assert!((s.noguess_time_seconds - 30.0).abs() < 1e-4);

        let m_json = r#"{"played":12,"wins":8,"bestNg":{"easy":12345},"mp":{"t":[7,5],"n":[5,3]},"camp":12}"#;
        let m = import_meta_compat(m_json).unwrap();
        assert_eq!(m.played, 12);
        assert_eq!(m.wins, 8);
        assert_eq!(m.best_ng.get("easy"), Some(&12345));
        assert_eq!((m.mp_t.played, m.mp_t.wins), (7, 5));
        assert_eq!((m.mp_n.played, m.mp_n.wins), (5, 3));
        assert_eq!(m.camp, 12);
    }

    #[test]
    fn web_compat_import_preserves_html_numeric_history_flags() {
        let m_json = r#"{
            "played": 2,
            "wins": 1,
            "hist": [
                {"t": 1700000000000, "d": "easy", "m": "t", "w": 1, "ms": 4321, "r": 9, "c": 9, "n": 10, "x": 0, "f": 1, "rp": null},
                {"t": 1700000001000, "d": "medium", "m": "n", "w": 0, "ms": 9999, "r": 16, "c": 16, "n": 40, "x": 1, "f": 0}
            ]
        }"#;
        let m = import_meta_compat(m_json).unwrap();
        assert_eq!(m.hist.len(), 2);
        assert!(m.hist[0].w);
        assert!(!m.hist[0].x);
        assert!(m.hist[0].f);
        assert!(!m.hist[1].w);
        assert!(m.hist[1].x);
        assert!(!m.hist[1].f);
    }

    #[test]
    fn export_and_import_all_compat_roundtrip() {
        let mut s = Settings::default();
        s.custom_rows = 24;
        let mut m = MetaData::default();
        m.played = 5;
        let t = ThemeState::default();
        let exported = export_all_compat(&s, &m, &t, false);
        let (rs, rm, rt) = import_all_compat(&exported).unwrap();
        assert_eq!(rs.unwrap().custom_rows, 24);
        assert_eq!(rm.unwrap().played, 5);
        assert!(rt.is_some());
    }

    #[test]
    fn web_theme_import_maps_custom_cb_hc_and_dark_hint() {
        let bundle = r##"{
            "settings": {"dark": true, "difficulty": "easy"},
            "theme": {"preset": "ocean", "custom": "#123456", "amoled": true, "nums": "cb"}
        }"##;
        let (_s, _m, t) = import_all_compat(bundle).unwrap();
        let t = t.unwrap();
        assert_eq!(t.preset, "ocean");
        assert_eq!(t.custom_hex.as_deref(), Some("#123456"));
        assert!(t.amoled);
        assert_eq!(t.nums, crate::core::models::NumberPaletteKind::Colorblind);
        assert_eq!(t.appearance, crate::core::models::AppearanceMode::Dark);

        let hc_val: serde_json::Value = serde_json::from_str(r#"{"nums":"hc"}"#).unwrap();
        let hc = import_theme_compat(&hc_val, Some(false)).unwrap();
        assert_eq!(hc.nums, crate::core::models::NumberPaletteKind::HighContrast);
        assert_eq!(hc.appearance, crate::core::models::AppearanceMode::Light);
    }

    #[test]
    fn merge_meta_deduplicates_history_and_keeps_best_times() {
        let mut cur = MetaData::default();
        cur.played = 3;
        cur.best.insert("easy".into(), 12000);
        cur.hist.push(HistoryEntry {
            t: 100, d: Difficulty::Easy, m: "t".into(), w: true, ms: 12000, r: 9, c: 9, n: 10, x: false, f: false, rp: None,
        });
        let mut inc = MetaData::default();
        inc.played = 5;
        inc.best.insert("easy".into(), 9500);
        inc.hist.push(HistoryEntry {
            t: 100, d: Difficulty::Easy, m: "t".into(), w: true, ms: 12000, r: 9, c: 9, n: 10, x: false, f: false, rp: None,
        });
        inc.hist.push(HistoryEntry {
            t: 200, d: Difficulty::Easy, m: "t".into(), w: true, ms: 9500, r: 9, c: 9, n: 10, x: false, f: false, rp: None,
        });
        let merged = merge_meta(&cur, &inc);
        assert_eq!(merged.played, 5);
        assert_eq!(merged.best.get("easy"), Some(&9500));
        assert_eq!(merged.hist.len(), 2);
        assert_eq!(merged.hist[0].t, 200);
    }
}
