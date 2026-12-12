//! Android 原生数字输入桥接（JNI -> MainActivity.showNumberInputDialog）。
//!
//! 在 Android 上通过 `MainActivity.showNumberInputDialog` 弹出系统原生
//! `EditText` 对话框并自动拉起系统数字软键盘；桌面端则由 `ui_settings`
//! 使用行内 `egui::TextEdit` 直接输入。

use std::sync::{Mutex, OnceLock};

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
static REPAINT_CTX: OnceLock<egui::Context> = OnceLock::new();

/// 弹出系统数字输入对话框（Android 调用原生软键盘；非 Android 为空操作）。
pub fn open_number_input(
    ctx: &egui::Context,
    field: NumberField,
    title: &str,
    initial: &str,
    allow_decimal: bool,
) {
    let _ = REPAINT_CTX.set(ctx.clone());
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
        if let Some(ctx) = REPAINT_CTX.get() {
            ctx.request_repaint();
        }
    }
}
