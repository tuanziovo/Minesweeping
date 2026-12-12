//! Reproducible desktop rendering of the real application for visual review.
//! cargo run --example capture -- home 360 780 /tmp/home.ppm
use eframe::App;
use minesweeper_apk::{MinesweeperApp, core::models::{ActiveOverlay, AppearanceMode}};
use std::{io::Write, time::{Duration, Instant}};

struct Capture {
    app: MinesweeperApp,
    output: String,
    started: Instant,
    requested: bool,
}
impl App for Capture {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // Xvfb runs without a window manager; give this fixture deterministic focus.
        ctx.input_mut(|input| input.raw.focused = true);
        self.app.update(ctx, frame);
        let image = ctx.input(|i| i.events.iter().find_map(|e| match e {
            egui::Event::Screenshot { image, .. } => Some(image.clone()),
            _ => None,
        }));
        if let Some(image) = image {
            let mut file = std::fs::File::create(&self.output).expect("create screenshot");
            write!(file, "P6\n{} {}\n255\n", image.size[0], image.size[1]).unwrap();
            let pixels: Vec<u8> = image.pixels.iter().flat_map(|p| [p.r(), p.g(), p.b()]).collect();
            file.write_all(&pixels).unwrap();
            println!("Captured {} ({}x{})", self.output, image.size[0], image.size[1]);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else if !self.requested && self.started.elapsed() > Duration::from_millis(500) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            self.requested = true;
        }
        if self.started.elapsed() > Duration::from_secs(15) {
            panic!("Screenshot renderer timed out");
        }
        ctx.request_repaint_after(Duration::from_millis(50));
    }
}
fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    assert!(args.len() >= 5, "capture PAGE WIDTH HEIGHT OUTPUT.ppm [light|dark|oled]");
    let w: f32 = args[2].parse().unwrap();
    let h: f32 = args[3].parse().unwrap();
    // Keep visual fixtures isolated from the player's saved settings and history.
    let data = std::env::temp_dir().join(format!("minesweeping-capture-{}", std::process::id()));
    minesweeper_apk::platform::storage::init_storage_dir(data);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([w, h]).with_decorations(false),
        ..Default::default()
    };
    eframe::run_native("Minesweeping visual fixture", options, Box::new(move |cc| {
        let mut app = MinesweeperApp::new(cc);
        app.theme_state.appearance = if args.get(5).map(String::as_str) == Some("light") { AppearanceMode::Light } else { AppearanceMode::Dark };
        app.theme_state.amoled = args.get(5).map(String::as_str) == Some("oled");
        app.settings.sound_enabled = false;
        app.settings_from_home = true;
        app.overlay = match args[1].as_str() {
            "home" => ActiveOverlay::Home,
            "settings" => ActiveOverlay::Settings,
            "theme" => ActiveOverlay::Theme,
            "stats" => ActiveOverlay::Stats,
            "achievements" => ActiveOverlay::Achievements,
            "campaign" => ActiveOverlay::Campaign,
            "replay" => ActiveOverlay::Replay,
            "game" => ActiveOverlay::None,
            _ => panic!("Unknown page"),
        };
        Ok(Box::new(Capture { app, output: args[4].clone(), started: Instant::now(), requested: false }))
    }))
}
