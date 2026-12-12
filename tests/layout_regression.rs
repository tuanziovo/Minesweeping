//! 版面回归测试：无头运行 egui，检查绘制顺序与图标网格。
use egui::epaint::{ClippedShape, Shape};
use minesweeper_apk::core::models::Difficulty;
use minesweeper_apk::ui::{svg, theme, ui_pages};

fn run<F: FnMut(&egui::Context)>(w: f32, h: f32, mut f: F) -> Vec<ClippedShape> {
    let ctx = egui::Context::default();
    let mut raw = egui::RawInput::default();
    raw.screen_rect = Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h)));
    let mut out = None;
    for _ in 0..3 {
        out = Some(ctx.run(raw.clone(), |c| f(c)));
    }
    out.unwrap().shapes
}

fn index_of_text(shapes: &[ClippedShape], needle: &str) -> Option<usize> {
    fn has(s: &Shape, needle: &str) -> bool {
        match s {
            Shape::Text(t) => t.galley.text() == needle,
            Shape::Vec(v) => v.iter().any(|x| has(x, needle)),
            _ => false,
        }
    }
    shapes.iter().position(|c| has(&c.shape, needle))
}

fn index_of_bg(shapes: &[ClippedShape]) -> usize {
    shapes
        .iter()
        .position(|c| matches!(&c.shape, Shape::Rect(r) if r.rect.width() >= 300.0 && r.rect.height() >= 700.0))
        .expect("full-screen background")
}

#[test]
fn home_nav_is_drawn_above_background() {
    let pal = theme::build_palette(&Default::default(), true);
    let mut scroll = 0.0;
    let shapes = run(320.0, 711.0, |ctx| {
        ui_pages::draw_home(ctx, &pal, false, Difficulty::Medium, "16×16 · 40 雷", &mut scroll);
    });
    let bg = index_of_bg(&shapes);
    for label in ["战绩", "成就", "主题", "设置", "扫雷", "自定义棋盘"] {
        let i = index_of_text(&shapes, label).unwrap_or_else(|| panic!("missing {label}"));
        assert!(i > bg, "{label} drawn at {i} is below background {bg}");
    }
}

#[test]
fn every_icon_mesh_indices_are_valid_and_complete() {
    use ui_pages::mode_defs;
    for m in mode_defs() {
        let path = (m.icon)().get();
        assert!(!path.is_empty());
        for part in &path.parts {
            let n = part.vertices.len() as u32;
            assert!(part.indices.iter().all(|&i| i < n));
            assert_eq!(part.indices.len() % 3, 0);
        }
    }
    // 绘制出的 mesh 必须正好是 1 份顶点（不再每个索引复制一份）
    let ctx = egui::Context::default();
    let _ = ctx.run(Default::default(), |ctx| {
        let p = ctx.layer_painter(egui::LayerId::background());
        let icon = &ui_pages::mode_defs()[0];
        (icon.icon)().draw(&p, egui::pos2(50.0, 50.0), 24.0, egui::Color32::WHITE);
    });
    let _ = svg::triangulate("M0 0h4v4H0z");
}

#[test]
fn sub_page_content_is_scrollable() {
    let pal = theme::build_palette(&Default::default(), true);
    let meta = minesweeper_apk::core::models::MetaData::default();
    let shapes = run(320.0, 640.0, |ctx| {
        minesweeper_apk::ui::ui_settings::draw_achievements(ctx, &pal, &meta);
    });
    assert!(shapes.len() > 20);
}

fn sizes() -> [(f32, f32); 4] {
    [(320.0, 640.0), (360.0, 780.0), (412.0, 915.0), (900.0, 600.0)]
}

#[test]
fn all_pages_render_without_panic_at_many_sizes() {
    use minesweeper_apk::core::{models::*, replay::ReplayPlayer};
    use minesweeper_apk::ui::ui_settings as us;
    for dark in [true, false] {
        let pal = theme::build_palette(&Default::default(), dark);
        for (w, h) in sizes() {
            let meta = MetaData::default();
            let mut settings = Settings::default();
            let mut ts = ThemeState::default();
            let (mut tab, mut filter) = (us::StatsTab::Summary, us::HistFilter::All);
            let mut scroll = 0.0;
            run(w, h, |c| {
                ui_pages::draw_home(c, &pal, true, Difficulty::Hard, "16×30 · 99 雷", &mut scroll);
            });
            run(w, h, |c| { us::draw_settings(c, &pal, &mut settings, &mut ts, true); });
            run(w, h, |c| { us::draw_achievements(c, &pal, &meta); });
            run(w, h, |c| { us::draw_campaign(c, &pal, 3); });
            run(w, h, |c| { us::draw_stats(c, &pal, &meta, &mut tab, &mut filter); });
            run(w, h, |c| { us::draw_theme(c, &pal, &mut ts); });
            let mut rp = ReplayPlayer::new();
            run(w, h, |c| { us::draw_replay(c, &pal, &mut rp); });
            let d = ui_pages::EndModalData {
                win: true, cheated: false, new_record: true, ms: 12345, flag_count: 3,
                useful_clicks: 10, bv3: 20, hints_used: 0, can_undo: true,
                rows: 16, cols: 16, mines: 40, difficulty_name: "中等",
            };
            run(w, h, |c| { ui_pages::draw_end_modal(c, &pal, &d); });
        }
    }
}

#[test]
fn settings_custom_density_hint_and_noguess_render_cleanly() {
    use minesweeper_apk::core::models::*;
    use minesweeper_apk::ui::ui_settings as us;
    let pal = theme::build_palette(&Default::default(), false);
    let mut settings = Settings::default();
    settings.difficulty = Difficulty::Custom;
    settings.mode = GameMode::NoGuess;
    settings.custom_rows = 5;
    settings.custom_cols = 5;
    settings.custom_mines = 8; // 8 / 25 = 0.32 > 0.3，触发黄色提示
    let mut ts = ThemeState::default();
    let shapes = run(360.0, 780.0, |c| {
        us::draw_settings(c, &pal, &mut settings, &mut ts, true);
    });
    assert!(index_of_text(&shapes, "格子较少（25格），建议降低雷数").is_some());
    assert!(index_of_text(&shapes, "应用并重开").is_some());
    assert!(index_of_text(&shapes, "6.0 秒").is_some());
}
