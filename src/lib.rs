//! 扫雷 · Rust 原生版（Android / 桌面）库入口。

pub mod core;
pub mod platform;
pub mod ui;

pub use ui::ui::MinesweeperApp;

#[cfg(test)]
mod svg_tests;
#[cfg(test)]
mod core_logic_tests;

#[cfg(target_os = "android")]
#[no_mangle]
pub fn android_main(app: android_activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;

    if let Some(dir) = app.internal_data_path() {
        platform::storage::init_storage_dir(dir);
    }
    platform::storage::install_crash_hook();

    let mut options = eframe::NativeOptions::default();
    options.event_loop_builder = Some(Box::new(move |builder| {
        builder.with_android_app(app);
    }));

    let _ = eframe::run_native(
        "扫雷",
        options,
        Box::new(|cc| Ok(Box::new(MinesweeperApp::new(cc)))),
    );
}
