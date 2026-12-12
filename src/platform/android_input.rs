//! Android 原生数字输入桥接（JNI -> MainActivity.showNumberInputDialog）。
//!
//! 在 Android 上通过 `MainActivity.showNumberInputDialog` 弹出系统原生
//! `EditText` 对话框并自动拉起系统数字软键盘；桌面端则由 `ui_settings`
//! 使用行内 `egui::TextEdit` 直接输入。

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

impl NumberField {
    pub fn from_id(id: i32) -> Option<Self> {
        match id {
            0 => Some(Self::CustomRows),
            1 => Some(Self::CustomCols),
            2 => Some(Self::CustomMines),
            3 => Some(Self::NoGuessTime),
            _ => None,
        }
    }
}

static PENDING_INPUT: Mutex<Option<(i32, String)>> = Mutex::new(None);
static REPAINT_CTX: Mutex<Option<egui::Context>> = Mutex::new(None);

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
    reduce_motion: jni::sys::jboolean,
    left: jni::sys::jint,
    top: jni::sys::jint,
    right: jni::sys::jint,
    bottom: jni::sys::jint,
) {
    let changed = if let Ok(mut state) = PLATFORM_STATE.lock() {
        let mut next = *state;
        next.transition_activity(active != 0, Instant::now());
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

/// 弹出系统数字输入对话框（Android 调用原生软键盘；非 Android 为空操作）。
pub fn open_number_input(
    ctx: &egui::Context,
    field: NumberField,
    title: &str,
    initial: &str,
    allow_decimal: bool,
) {
    register_repaint_context(&REPAINT_CTX, ctx);
    #[cfg(target_os = "android")]
    {
        let field_id = field as i32;
        let title_owned = title.to_string();
        let initial_owned = initial.to_string();
        std::thread::spawn(move || {
            let ctx = ndk_context::android_context();
            let Ok(vm) = (unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }) else {
                return;
            };
            let Ok(mut env) = vm.attach_current_thread() else {
                return;
            };
            let activity = unsafe { jni::objects::JObject::from_raw(ctx.context().cast()) };
            let Ok(j_title) = env.new_string(&title_owned) else {
                return;
            };
            let Ok(j_initial) = env.new_string(&initial_owned) else {
                return;
            };
            let _ = env.call_method(
                &activity,
                "showNumberInputDialog",
                "(ILjava/lang/String;Ljava/lang/String;Z)V",
                &[
                    jni::objects::JValue::Int(field_id),
                    (&j_title).into(),
                    (&j_initial).into(),
                    jni::objects::JValue::Bool(u8::from(allow_decimal)),
                ],
            );
        });
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (field, title, initial, allow_decimal);
    }
}

/// 取出一次已提交的原生输入结果。
pub fn take_pending_input() -> Option<(NumberField, String)> {
    let item = PENDING_INPUT.lock().ok()?.take()?;
    NumberField::from_id(item.0).map(|f| (f, item.1))
}

#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_com_minesweeper_game_MainActivity_onNumberInputResult(
    mut env: jni::JNIEnv,
    _class: jni::objects::JClass,
    field_id: jni::sys::jint,
    value: jni::objects::JString,
) {
    if let Ok(s) = env.get_string(&value) {
        let text: String = s.into();
        if let Ok(mut guard) = PENDING_INPUT.lock() {
            *guard = Some((field_id, text));
        }
        request_registered_repaint(&REPAINT_CTX);
    }
}
