//! Android 平台状态与系统返回键桥接（JNI <-> MainActivity）。
//!
//! 全平台数字输入已统一使用 egui 内置 MD3 数字键盘；本模块负责缓存
//! Android 生命周期、安全区、减少动画偏好与系统返回键事件。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum NumberField {
    CustomRows = 0,
    CustomCols = 1,
    CustomMines = 2,
    NoGuessTime = 3,
}

static REPAINT_CTX: Mutex<Option<egui::Context>> = Mutex::new(None);
static BACK_PRESSED: AtomicBool = AtomicBool::new(false);
static CAN_HANDLE_BACK: AtomicBool = AtomicBool::new(false);
static PENDING_FILE_IMPORT: Mutex<Option<String>> = Mutex::new(None);

/// 取出一次 Android SAF 文件选择器导入的 JSON 字符串。
pub fn take_pending_file_import() -> Option<String> {
    PENDING_FILE_IMPORT
        .lock()
        .ok()
        .and_then(|mut g| g.take())
}

/// 将文本写入 Android 系统剪贴板（桌面端返回 false，由 egui 处理）。
pub fn copy_clipboard_android(text: &str) -> bool {
    #[cfg(target_os = "android")]
    {
        let ctx = ndk_context::android_context();
        let Ok(vm) = (unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }) else {
            return false;
        };
        let Ok(mut env) = vm.attach_current_thread() else {
            return false;
        };
        let activity = unsafe { jni::objects::JObject::from_raw(ctx.context().cast()) };
        let Ok(jtext) = env.new_string(text) else {
            clear_jni_exception(&mut env);
            return false;
        };
        let res = env.call_method(
            &activity,
            "copyToClipboard",
            "(Ljava/lang/String;)V",
            &[(&jtext).into()],
        );
        if res.is_err() {
            clear_jni_exception(&mut env);
            return false;
        }
        return true;
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = text;
        false
    }
}

/// 从 Android 系统剪贴板读取文本（桌面端返回 None）。
pub fn read_clipboard_android() -> Option<String> {
    #[cfg(target_os = "android")]
    {
        let ctx = ndk_context::android_context();
        let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
        let mut env = vm.attach_current_thread().ok()?;
        let activity = unsafe { jni::objects::JObject::from_raw(ctx.context().cast()) };
        let obj = match env
            .call_method(&activity, "readFromClipboard", "()Ljava/lang/String;", &[])
            .and_then(|v| v.l())
        {
            Ok(o) => o,
            Err(_) => {
                clear_jni_exception(&mut env);
                return None;
            }
        };
        if obj.is_null() {
            return None;
        }
        let jstr = jni::objects::JString::from(obj);
        return match env.get_string(&jstr) {
            Ok(s) => Some(s.into()),
            Err(_) => {
                clear_jni_exception(&mut env);
                None
            }
        };
    }
    #[cfg(not(target_os = "android"))]
    {
        None
    }
}

/// 唤起 Android 系统文件保存器导出 JSON（桌面端返回 false）。
pub fn export_json_file_android(suggested_name: &str, json: &str) -> bool {
    #[cfg(target_os = "android")]
    {
        let ctx = ndk_context::android_context();
        let Ok(vm) = (unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }) else {
            return false;
        };
        let Ok(mut env) = vm.attach_current_thread() else {
            return false;
        };
        let activity = unsafe { jni::objects::JObject::from_raw(ctx.context().cast()) };
        let (Ok(jname), Ok(jjson)) = (env.new_string(suggested_name), env.new_string(json)) else {
            clear_jni_exception(&mut env);
            return false;
        };
        let res = env.call_method(
            &activity,
            "exportJsonToFile",
            "(Ljava/lang/String;Ljava/lang/String;)V",
            &[(&jname).into(), (&jjson).into()],
        );
        if res.is_err() {
            clear_jni_exception(&mut env);
            return false;
        }
        return true;
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (suggested_name, json);
        false
    }
}

/// 唤起 Android 系统文件选择器导入 JSON（桌面端返回 false）。
pub fn import_json_file_android() -> bool {
    #[cfg(target_os = "android")]
    {
        let ctx = ndk_context::android_context();
        let Ok(vm) = (unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }) else {
            return false;
        };
        let Ok(mut env) = vm.attach_current_thread() else {
            return false;
        };
        let activity = unsafe { jni::objects::JObject::from_raw(ctx.context().cast()) };
        if env.call_method(&activity, "importJsonFromFile", "()V", &[]).is_err() {
            clear_jni_exception(&mut env);
            return false;
        }
        return true;
    }
    #[cfg(not(target_os = "android"))]
    {
        false
    }
}

/// 更新当前是否由应用内返回键拦截（首页时交还系统默认返回/退出）。
pub fn set_can_handle_back(can_handle: bool) {
    CAN_HANDLE_BACK.store(can_handle, Ordering::Relaxed);
}

/// 取出一次 Android 系统返回键事件。
pub fn take_back_pressed() -> bool {
    BACK_PRESSED.swap(false, Ordering::AcqRel)
}

fn register_repaint_context(target: &Mutex<Option<egui::Context>>, ctx: &egui::Context) {
    *target.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(ctx.clone());
}

#[cfg(any(target_os = "android", test))]
fn request_registered_repaint(target: &Mutex<Option<egui::Context>>) {
    // A callback may re-enter platform code. Release the registry lock first.
    let ctx = target.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone();
    if let Some(ctx) = ctx {
        ctx.request_repaint();
    }
}

/// Insets still overlapping the native content surface, in physical pixels.
/// Java subtracts any system-bar space already excluded by the Android window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SafeInsets {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlatformState {
    pub active: bool,
    pub visible: bool,
    /// Increments on focus / foreground transitions, including a round trip
    /// between rendered frames. Consumers must cancel stale pointer gestures.
    pub lifecycle_generation: u64,
    /// Total inactive time through the instant `platform_state` is read.
    pub accumulated_inactive: Duration,
    inactive_since: Option<Instant>,
    pub reduce_motion: bool,
    pub safe_insets_px: SafeInsets,
}

static PLATFORM_STATE: Mutex<PlatformState> = Mutex::new(PlatformState {
    active: true,
    visible: true,
    lifecycle_generation: 0,
    accumulated_inactive: Duration::ZERO,
    inactive_since: None,
    reduce_motion: false,
    safe_insets_px: SafeInsets { left: 0.0, top: 0.0, right: 0.0, bottom: 0.0 },
});

/// Register repaint delivery and read cached platform state; no per-frame JNI.
/// Desktop defaults to active, normal motion and zero insets; egui focus still applies.
pub fn platform_state(ctx: &egui::Context) -> PlatformState {
    register_repaint_context(&REPAINT_CTX, ctx);
    let mut state = *PLATFORM_STATE.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(since) = state.inactive_since {
        state.accumulated_inactive += Instant::now().saturating_duration_since(since);
    }
    state
}

impl PlatformState {
    #[cfg(any(target_os = "android", test))]
    fn transition_activity(&mut self, active: bool, now: Instant) {
        if self.active == active {
            return;
        }
        self.lifecycle_generation = self.lifecycle_generation.wrapping_add(1);
        self.active = active;
        if active {
            if let Some(since) = self.inactive_since.take() {
                self.accumulated_inactive += now.saturating_duration_since(since);
            }
        } else {
            self.inactive_since = Some(now);
        }
    }
}

pub fn is_active() -> bool {
    PLATFORM_STATE.lock().map(|state| state.active).unwrap_or(false)
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_com_minesweeper_game_MainActivity_onPlatformStateChanged(
    _env: jni::JNIEnv,
    _class: jni::objects::JClass,
    active: jni::sys::jboolean,
    visible: jni::sys::jboolean,
    reduce_motion: jni::sys::jboolean,
    left: jni::sys::jint,
    top: jni::sys::jint,
    right: jni::sys::jint,
    bottom: jni::sys::jint,
) {
    let changed = if let Ok(mut state) = PLATFORM_STATE.lock() {
        let mut next = *state;
        next.transition_activity(active != 0, Instant::now());
        next.visible = visible != 0;
        next.reduce_motion = reduce_motion != 0;
        next.safe_insets_px = SafeInsets {
            left: left.max(0) as f32,
            top: top.max(0) as f32,
            right: right.max(0) as f32,
            bottom: bottom.max(0) as f32,
        };
        let changed = *state != next;
        *state = next;
        changed
    } else {
        false
    };
    if changed {
        request_registered_repaint(&REPAINT_CTX);
    }
}


#[cfg(test)]
mod lifecycle_tests {
    use super::*;

    #[test]
    fn repaint_registration_replaces_context_and_releases_lock_before_callback() {
        use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};

        // A local registry isolates this test from parallel UI tests.
        let target = Arc::new(Mutex::new(None));
        let first = egui::Context::default();
        let second = egui::Context::default();
        let first_calls = Arc::new(AtomicUsize::new(0));
        let second_calls = Arc::new(AtomicUsize::new(0));
        for (ctx, calls) in [(&first, &first_calls), (&second, &second_calls)] {
            let calls = calls.clone();
            let weak_target = Arc::downgrade(&target);
            ctx.set_request_repaint_callback(move |_| {
                let target = weak_target.upgrade().unwrap();
                assert!(target.try_lock().is_ok(), "registry lock held during repaint callback");
                calls.fetch_add(1, Ordering::SeqCst);
            });
        }
        register_repaint_context(&target, &first);
        request_registered_repaint(&target);
        assert_eq!(first_calls.load(Ordering::SeqCst), 1);
        assert_eq!(second_calls.load(Ordering::SeqCst), 0);

        register_repaint_context(&target, &second);
        request_registered_repaint(&target);
        assert_eq!(first_calls.load(Ordering::SeqCst), 1);
        assert_eq!(second_calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn inactive_round_trip_is_retained_between_frames() {
        let mut state = PlatformState {
            active: true,
            visible: true,
            lifecycle_generation: 0,
            accumulated_inactive: Duration::ZERO,
            inactive_since: None,
            reduce_motion: false,
            safe_insets_px: SafeInsets::default(),
        };
        let start = Instant::now();
        state.transition_activity(false, start);
        state.transition_activity(false, start + Duration::from_secs(1));
        state.transition_activity(true, start + Duration::from_secs(5));
        assert!(state.active);
        assert_eq!(state.lifecycle_generation, 2);
        assert_eq!(state.accumulated_inactive, Duration::from_secs(5));
        assert!(state.inactive_since.is_none());
        state.transition_activity(false, start + Duration::from_secs(8));
        state.transition_activity(true, start + Duration::from_secs(10));
        assert_eq!(state.accumulated_inactive, Duration::from_secs(7));
        assert_eq!(state.lifecycle_generation, 4);
    }
}

#[cfg(target_os = "android")]
pub(crate) fn clear_jni_exception(env: &mut jni::JNIEnv) {
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_com_minesweeper_game_MainActivity_canHandleSystemBack(
    _env: jni::JNIEnv,
    _class: jni::objects::JClass,
) -> jni::sys::jboolean {
    u8::from(CAN_HANDLE_BACK.load(Ordering::Relaxed))
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_com_minesweeper_game_MainActivity_onSystemBackPressed(
    _env: jni::JNIEnv,
    _class: jni::objects::JClass,
) -> jni::sys::jboolean {
    if CAN_HANDLE_BACK.load(Ordering::Relaxed) {
        BACK_PRESSED.store(true, Ordering::Release);
        request_registered_repaint(&REPAINT_CTX);
        1
    } else {
        0
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_com_minesweeper_game_MainActivity_onFileImportResult(
    mut env: jni::JNIEnv,
    _class: jni::objects::JClass,
    content: jni::objects::JString,
) {
    match env.get_string(&content) {
        Ok(s) => {
            if let Ok(mut guard) = PENDING_FILE_IMPORT.lock() {
                *guard = Some(s.into());
            }
            request_registered_repaint(&REPAINT_CTX);
        }
        Err(_) => {
            clear_jni_exception(&mut env);
        }
    }
}

#[cfg(test)]
mod back_key_tests {
    use super::*;

    #[test]
    fn back_key_flag_respects_handle_state_and_drains_once() {
        BACK_PRESSED.store(false, Ordering::SeqCst);
        set_can_handle_back(false);
        assert!(!take_back_pressed());
        set_can_handle_back(true);
        BACK_PRESSED.store(true, Ordering::SeqCst);
        assert!(take_back_pressed());
        assert!(!take_back_pressed());
        set_can_handle_back(false);
    }
}
