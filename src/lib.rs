pub mod android_input;
pub mod audio;
pub mod game;
pub mod mcu;
pub mod md3;
pub mod models;
pub mod renderer;
pub mod replay;
pub mod solver;
pub mod storage;
pub mod svg;
pub mod theme;
pub mod ui;
pub mod ui_pages;
pub mod ui_settings;

#[cfg(test)]
mod svg_tests;
#[cfg(test)]
mod core_logic_tests;

pub use ui::MinesweeperApp;

#[cfg(target_os = "android")]
#[no_mangle]
pub fn android_main(app: android_activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;

    if let Some(dir) = app.internal_data_path() {
        storage::init_storage_dir(dir);
    }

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