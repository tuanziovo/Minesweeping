use minesweeper_apk::MinesweeperApp;

fn main() -> eframe::Result<()> {
    minesweeper_apk::platform::storage::install_crash_hook();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([440.0, 760.0])
            .with_min_inner_size([320.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native(
        "扫雷 (Rust 原生版)",
        options,
        Box::new(|cc| Ok(Box::new(MinesweeperApp::new(cc)))),
    )
}
