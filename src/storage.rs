use crate::models::{MetaData, Settings, ThemeState};
use serde::{de::DeserializeOwned, Serialize};
use std::fs;
use std::path::PathBuf;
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

fn load_json<T: DeserializeOwned + Default>(filename: &str) -> T {
    let path = base_dir().join(filename);
    match fs::read_to_string(&path) {
        Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
        Err(_) => T::default(),
    }
}

fn save_json<T: Serialize>(filename: &str, val: &T) -> bool {
    let path = base_dir().join(filename);
    if let Ok(s) = serde_json::to_string(val) {
        return fs::write(path, s).is_ok();
    }
    false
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
    let _ = fs::remove_file(dir.join("settings.json"));
    let _ = fs::remove_file(dir.join("theme.json"));
}
