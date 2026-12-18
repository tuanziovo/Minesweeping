//! 统一的 JNI 桥接与资源读取通道。
//!
//! 封装 `with_env`、`clear_jni_exception`、`get_app_context` 与 `AssetManager` 读取，
//! 避免在 `android_input.rs`、`storage.rs`、`audio.rs` 中重复编写 JavaVM attach/异常清理代码。

#[cfg(target_os = "android")]
pub(crate) fn clear_jni_exception(env: &mut jni::JNIEnv<'_>) {
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
}

#[cfg(target_os = "android")]
pub(crate) fn with_env<R, F>(f: F) -> Option<R>
where
    F: FnOnce(&mut jni::JNIEnv<'_>, &jni::objects::JObject<'_>) -> Option<R>,
{
    let ctx = ndk_context::android_context();
    let vm = unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    let activity = unsafe { jni::objects::JObject::from_raw(ctx.context().cast()) };
    f(&mut env, &activity)
}

#[cfg(target_os = "android")]
pub(crate) fn get_app_context<'a>(
    env: &mut jni::JNIEnv<'a>,
    activity: &jni::objects::JObject<'_>,
) -> Option<jni::objects::JObject<'a>> {
    match env
        .call_method(
            activity,
            "getApplicationContext",
            "()Landroid/content/Context;",
            &[],
        )
        .and_then(|v| v.l())
    {
        Ok(obj) if !obj.is_null() => Some(obj),
        Ok(_) => None,
        Err(_) => {
            clear_jni_exception(env);
            None
        }
    }
}

/// 从 APK `assets/` 读取字节数组；桌面端按相对路径回退读取本地 `assets/` 目录。
pub fn read_asset_bytes(asset_path: &str) -> Option<Vec<u8>> {
    #[cfg(target_os = "android")]
    {
        return with_env(|env, activity| {
            let jpath = match env.new_string(asset_path) {
                Ok(s) => s,
                Err(_) => {
                    clear_jni_exception(env);
                    return None;
                }
            };
            let arr_obj = match env
                .call_method(
                    activity,
                    "readAssetBytes",
                    "(Ljava/lang/String;)[B",
                    &[(&jpath).into()],
                )
                .and_then(|v| v.l())
            {
                Ok(o) => o,
                Err(_) => {
                    clear_jni_exception(env);
                    return None;
                }
            };
            if arr_obj.is_null() {
                return None;
            }
            let jbytes: jni::objects::JByteArray<'_> = arr_obj.into();
            match env.convert_byte_array(jbytes) {
                Ok(bytes) => Some(bytes),
                Err(_) => {
                    clear_jni_exception(env);
                    None
                }
            }
        });
    }
    #[cfg(not(target_os = "android"))]
    {
        let mut candidates = vec![
            std::path::PathBuf::from(format!("android/app/src/main/assets/{asset_path}")),
            std::path::PathBuf::from(format!("assets/{asset_path}")),
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("android/app/src/main/assets")
                .join(asset_path),
        ];
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("assets").join(asset_path));
                candidates.push(dir.join("android/app/src/main/assets").join(asset_path));
            }
        }
        for p in candidates {
            if let Ok(bytes) = std::fs::read(&p) {
                return Some(bytes);
            }
        }
        None
    }
}

/// 读取 UTF-8 文本资源（i18n JSON / 战役 / 残局 / 定式学堂）。
pub fn read_asset_string(asset_path: &str) -> Option<String> {
    let bytes = read_asset_bytes(asset_path)?;
    String::from_utf8(bytes).ok()
}

/// 调用 Android `SoundPool` 播放短音效；缺失资源或桌面端返回 `false` 以便回退 DSP 合成。
pub fn play_sfx_asset(pack_id: &str, name: &str, volume: f32, rate: f32) -> bool {
    #[cfg(target_os = "android")]
    {
        with_env(|env, activity| {
            let (Ok(jpack), Ok(jname)) = (env.new_string(pack_id), env.new_string(name)) else {
                clear_jni_exception(env);
                return Some(false);
            };
            let ok = match env
                .call_method(
                    activity,
                    "playSfx",
                    "(Ljava/lang/String;Ljava/lang/String;FF)Z",
                    &[
                        (&jpack).into(),
                        (&jname).into(),
                        volume.into(),
                        rate.into(),
                    ],
                )
                .and_then(|v| v.z())
            {
                Ok(b) => b,
                Err(_) => {
                    clear_jni_exception(env);
                    false
                }
            };
            Some(ok)
        })
        .unwrap_or(false)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (pack_id, name, volume, rate);
        false
    }
}

/// 控制 Android `MediaPlayer` 流式循环环境音。
pub fn set_ambient_bgm(track: &str, volume: f32, enabled: bool) {
    #[cfg(target_os = "android")]
    {
        let _ = with_env(|env, activity| {
            let Ok(jtrack) = env.new_string(track) else {
                clear_jni_exception(env);
                return None;
            };
            if env
                .call_method(
                    activity,
                    "setAmbientBgm",
                    "(Ljava/lang/String;FZ)V",
                    &[(&jtrack).into(), volume.into(), enabled.into()],
                )
                .is_err()
            {
                clear_jni_exception(env);
            }
            Some(())
        });
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (track, volume, enabled);
    }
}

/// 打开外部浏览器链接（例如 About 页的隐私政策 URL）。
pub fn open_external_url(url: &str) -> bool {
    #[cfg(target_os = "android")]
    {
        with_env(|env, activity| {
            let Ok(jurl) = env.new_string(url) else {
                clear_jni_exception(env);
                return Some(false);
            };
            if env
                .call_method(
                    activity,
                    "openExternalUrl",
                    "(Ljava/lang/String;)V",
                    &[(&jurl).into()],
                )
                .is_err()
            {
                clear_jni_exception(env);
                return Some(false);
            }
            Some(true)
        })
        .unwrap_or(false)
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = url;
        false
    }
}
