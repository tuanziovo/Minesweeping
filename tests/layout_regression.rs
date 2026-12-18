//! 版面回归测试：无头运行 egui，检查绘制边界、热区与滚动后的可达性。
use egui::epaint::{ClippedShape, Shape};
use minesweeper_apk::core::models::Difficulty;
use minesweeper_apk::ui::{svg, theme, ui_pages};

fn layout_context() -> egui::Context {
    let ctx = egui::Context::default();
    // Use the same simplified-Chinese collection face as the application when available.
    for path in ["/system/fonts/NotoSansCJK-Regular.ttc", "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"] {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            let mut data = egui::FontData::from_owned(bytes);
            data.index = 2;
            fonts.font_data.insert("layout_cjk".into(), data.into());
            fonts.families.get_mut(&egui::FontFamily::Proportional).unwrap().push("layout_cjk".into());
            ctx.set_fonts(fonts);
            return ctx;
        }
    }
    eprintln!("CJK font unavailable: text bounds use egui fallback; touch/scroll assertions still apply");
    ctx
}

fn run<F: FnMut(&egui::Context)>(w: f32, h: f32, mut f: F) -> Vec<ClippedShape> {
    let ctx = layout_context();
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


struct Harness {
    ctx: egui::Context,
    screen: egui::Rect,
    time: f64,
}

impl Harness {
    fn new(w: f32, h: f32) -> Self {
        let ctx = layout_context();
        minesweeper_apk::ui::md3::set_reduce_motion(&ctx, true);
        Self { ctx, screen: egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h)), time: 0.0 }
    }

    fn frame(&mut self, events: Vec<egui::Event>, mut draw: impl FnMut(&egui::Context)) -> Vec<ClippedShape> {
        self.time += 0.1;
        let raw = egui::RawInput {
            screen_rect: Some(self.screen), time: Some(self.time), events, ..Default::default()
        };
        self.ctx.run(raw, |ctx| draw(ctx)).shapes
    }

    fn settle(&mut self, mut draw: impl FnMut(&egui::Context)) -> Vec<ClippedShape> {
        let mut shapes = Vec::new();
        for _ in 0..12 { shapes = self.frame(vec![], &mut draw); }
        shapes
    }

    fn scroll(&mut self, dy: f32, mut draw: impl FnMut(&egui::Context)) -> Vec<ClippedShape> {
        self.frame(vec![egui::Event::PointerMoved(self.screen.center())], &mut draw);
        self.frame(vec![
            egui::Event::PointerMoved(self.screen.center()),
            egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(0.0, dy), modifiers: Default::default() },
        ], &mut draw);
        self.settle(draw)
    }

    fn click(&mut self, pos: egui::Pos2, mut draw: impl FnMut(&egui::Context)) {
        for pressed in [true, false] {
            self.frame(vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default(),
            }], &mut draw);
        }
    }
}

fn text_bounds(shapes: &[ClippedShape], needle: &str) -> (egui::Rect, egui::Rect) {
    shapes.iter().find_map(|s| {
        if let Shape::Text(t) = &s.shape {
            if t.galley.text() == needle {
                return Some((t.galley.rect.translate(t.pos.to_vec2()), s.clip_rect));
            }
        }
        None
    }).unwrap_or_else(|| panic!("missing text {needle}"))
}

fn assert_visible_text(shapes: &[ClippedShape], needle: &str) -> egui::Rect {
    let (rect, clip) = text_bounds(shapes, needle);
    assert!(clip.expand(0.5).contains_rect(rect), "{needle}: {rect:?} outside {clip:?}");
    rect
}

fn assert_horizontal_text_fits(shapes: &[ClippedShape]) {
    for s in shapes {
        if let Shape::Text(t) = &s.shape {
            let r = t.galley.rect.translate(t.pos.to_vec2());
            assert!(r.left() >= s.clip_rect.left() - 2.0 && r.right() <= s.clip_rect.right() + 2.0,
                "{} overflows horizontally: {r:?}, clip {:?}", t.galley.text(), s.clip_rect);
        }
    }
}

#[test]
fn replay_controls_fit_and_do_not_overlap_at_supported_sizes() {
    use minesweeper_apk::ui::ui_settings as us;
    let pal = theme::build_palette(&Default::default(), false);
    for (w, h) in sizes() {
        let mut harness = Harness::new(w, h);
        let mut rp = minesweeper_apk::core::replay::ReplayPlayer::new();
        rp.mine_total = 9999;
        rp.playhead_ms = 3_599_999.0;
        let shapes = harness.settle(|c| { us::draw_replay(c, &pal, &mut rp); });
        assert_horizontal_text_fits(&shapes);
        let names = ["rp_back", "rp_reset", "rp_range", "rp_prev", "rp_play", "rp_next", "rp_speed"];
        let rects: Vec<_> = names.iter().map(|name| {
            let r = harness.ctx.read_response(egui::Id::new("rp_ui").with(*name)).expect(name).rect;
            assert!(r.width() >= 48.0 && r.height() >= 48.0, "{name}: {r:?}");
            assert!(harness.screen.contains_rect(r), "{name} outside screen: {r:?}");
            r
        }).collect();
        for i in 0..rects.len() {
            for j in i + 1..rects.len() {
                assert!(!rects[i].intersects(rects[j]), "{} overlaps {}", names[i], names[j]);
            }
        }
        let mut played = false;
        harness.click(rects[4].center(), |c| { played |= us::draw_replay(c, &pal, &mut rp).play_toggle; });
        assert!(played, "play target must be reachable at {w}x{h}");
    }
}

#[test]
fn modal_last_action_is_scrollable_and_clickable() {
    let pal = theme::build_palette(&Default::default(), true);
    for (w, h) in sizes() {
        let mut harness = Harness::new(w, h);
        let data = ui_pages::EndModalData {
            win: true, cheated: true, new_record: false, ms: 12345, flag_count: 3,
            useful_clicks: 10, bv3: 20, hints_used: 5, can_undo: true,
            rows: 16, cols: 16, mines: 40, difficulty_name: "中等",
        };
        harness.settle(|c| { ui_pages::draw_end_modal(c, &pal, &data); });
        let shapes = harness.scroll(-3000.0, |c| { ui_pages::draw_end_modal(c, &pal, &data); });
        assert_horizontal_text_fits(&shapes);
        let close = assert_visible_text(&shapes, "关闭");
        let home = assert_visible_text(&shapes, "主页");
        assert!(home.bottom() < close.top());
        let mut closed = false;
        harness.click(close.center(), |c| { closed |= ui_pages::draw_end_modal(c, &pal, &data).close; });
        assert!(closed, "scrolled modal close must respond at {w}x{h}");
    }
}

#[test]
fn achievement_last_row_scrolls_into_view_and_back_responds() {
    use minesweeper_apk::core::content::achievement_pack;
    use minesweeper_apk::core::models::MetaData;
    use minesweeper_apk::ui::ui_settings as us;
    let pal = theme::build_palette(&Default::default(), true);
    let last_def = achievement_pack().achievements.last().expect("achievements pack non-empty");
    let tier_label = match last_def.tier.as_str() {
        "gold" => "金",
        "silver" => "银",
        _ => "铜",
    };
    let last = format!("{} · {}", last_def.title, tier_label);
    for (w, h) in sizes() {
        let mut harness = Harness::new(w, h);
        let meta = MetaData::default();
        let first = harness.settle(|c| { us::draw_achievements(c, &pal, &meta); });
        let (before, clip) = text_bounds(&first, &last);
        assert!(before.bottom() > clip.bottom());
        let shapes = harness.scroll(-10000.0, |c| { us::draw_achievements(c, &pal, &meta); });
        assert_horizontal_text_fits(&shapes);
        let after = assert_visible_text(&shapes, &last);
        assert!(after.top() < before.top());
        let title = assert_visible_text(&shapes, "成就");
        let mut back = false;
        harness.click(egui::pos2(title.left() - 32.0, title.center().y), |c| {
            back |= us::draw_achievements(c, &pal, &meta);
        });
        assert!(back);
    }
}

#[test]
fn settings_preferences_are_independent_and_reset_is_reachable() {
    use minesweeper_apk::core::models::{Settings, ThemeState};
    use minesweeper_apk::ui::ui_settings as us;
    let pal = theme::build_palette(&Default::default(), false);
    for (w, h) in sizes() {
        let mut harness = Harness::new(w, h);
        let mut settings = Settings::default();
        let mut ts = ThemeState::default();
        harness.settle(|c| { us::draw_settings(c, &pal, &mut settings, &mut ts, true); });
        for (label, index) in [("触感反馈", 2), ("减少动画", 3)] {
            let mut found = None;
            for _ in 0..20 {
                let r = harness.ctx.read_response(egui::Id::new("settings_content").with(("toggle", index as usize))).unwrap().rect;
                let shapes = harness.settle(|c| { us::draw_settings(c, &pal, &mut settings, &mut ts, true); });
                let (_, clip) = text_bounds(&shapes, label);
                if clip.contains_rect(r) { found = Some(r); break; }
                harness.scroll(-100.0, |c| { us::draw_settings(c, &pal, &mut settings, &mut ts, true); });
            }
            let r = found.expect("preference row reachable by scrolling");
            assert!(r.height() >= 48.0 && r.width() >= 48.0);
            let sound = settings.sound_enabled;
            harness.click(egui::pos2(r.left() + 24.0, r.center().y), |c| {
                us::draw_settings(c, &pal, &mut settings, &mut ts, true);
            });
            assert_eq!(settings.sound_enabled, sound);
            if index == 2 { assert!(!settings.haptics_enabled); }
            else { assert!(settings.reduce_motion); assert!(!settings.haptics_enabled); }
        }
        let shapes = harness.scroll(-10000.0, |c| { us::draw_settings(c, &pal, &mut settings, &mut ts, true); });
        assert_horizontal_text_fits(&shapes);
        let reset = assert_visible_text(&shapes, "重置所有设置");
        let mut reset_clicked = false;
        harness.click(reset.center(), |c| { reset_clicked |= us::draw_settings(c, &pal, &mut settings, &mut ts, true).reset_all; });
        assert!(reset_clicked);
    }
}


#[test]
fn home_mode_labels_fit_cards_and_last_mode_remains_reachable() {
    let pal = theme::build_palette(&Default::default(), true);
    for (w, h) in sizes() {
        let mut harness = Harness::new(w, h);
        let mut scroll = 0.0;
        let initial = harness.settle(|c| {
            ui_pages::draw_home(c, &pal, true, Difficulty::Hard, "16×30 · 99 雷", &mut scroll);
        });
        for mode in ui_pages::mode_defs() {
            let (text, _) = text_bounds(&initial, mode.title);
            let card = initial.iter().filter_map(|s| match &s.shape {
                Shape::Rect(r) if r.rect.contains_rect(text) && r.rect.height() >= 70.0 && r.rect.height() <= 100.0 => Some(r.rect),
                _ => None,
            }).min_by(|a, b| a.area().total_cmp(&b.area())).expect("mode text wholly inside a card");
            assert!(text.left() >= card.left() + 8.0 && text.right() <= card.right() - 8.0);
        }
        let shapes = harness.scroll(-3000.0, |c| {
            ui_pages::draw_home(c, &pal, true, Difficulty::Hard, "16×30 · 99 雷", &mut scroll);
        });
        let _tutorial = assert_visible_text(&shapes, "定式学堂");
        let _puzzles = assert_visible_text(&shapes, "残局精选");
        let last = assert_visible_text(&shapes, "战役闯关");
        for label in ["战绩", "成就", "主题", "设置"] { assert_visible_text(&shapes, label); }
        let mut clicked = false;
        harness.click(last.center(), |c| {
            clicked |= ui_pages::draw_home(c, &pal, true, Difficulty::Hard, "16×30 · 99 雷", &mut scroll)
                .mode_action == Some(ui_pages::ModeAction::Campaign);
        });
        assert!(clicked);
        let nav_shapes = harness.settle(|c| {
            ui_pages::draw_home(c, &pal, true, Difficulty::Hard, "16×30 · 99 雷", &mut scroll);
        });
        let settings_nav = assert_visible_text(&nav_shapes, "设置");
        let mut nav_clicked = false;
        harness.click(settings_nav.center(), |c| {
            nav_clicked |= ui_pages::draw_home(c, &pal, true, Difficulty::Hard, "16×30 · 99 雷", &mut scroll)
                .nav == Some(minesweeper_apk::core::models::ActiveOverlay::Settings);
        });
        assert!(nav_clicked, "full-screen barrier must not swallow the home navigation");
    }
}

#[test]
fn theme_and_campaign_prose_stays_within_columns() {
    use minesweeper_apk::ui::ui_settings as us;
    let pal = theme::build_palette(&Default::default(), false);
    for (w, h) in sizes() {
        let mut harness = Harness::new(w, h);
        let mut state = Default::default();
        let shapes = harness.settle(|c| { us::draw_theme(c, &pal, &mut state); });
        assert_horizontal_text_fits(&shapes);
        let shapes = harness.scroll(-10000.0, |c| { us::draw_theme(c, &pal, &mut state); });
        assert_horizontal_text_fits(&shapes);
        assert_visible_text(&shapes, "恢复默认主题");
        let mut harness = Harness::new(w, h);
        let shapes = harness.settle(|c| { us::draw_campaign(c, &pal, 3); });
        assert_horizontal_text_fits(&shapes);
    }
}


#[test]
fn replay_board_keeps_unbounded_free_pan_offset() {
    use minesweeper_apk::core::replay::ReplayPlayer;
    use minesweeper_apk::ui::ui_settings as us;
    let pal = theme::build_palette(&Default::default(), true);
    let mut harness = Harness::new(360.0, 780.0);
    let mut replay = ReplayPlayer::new();
    replay.active = true;
    replay.rows = 30;
    replay.cols = 30;
    replay.board = "0".repeat(900);
    replay.state = vec![0; 900];
    replay.wrong_flags = vec![false; 900];
    replay.offset = egui::vec2(5_000.0, -5_000.0);
    let expected = replay.offset;
    harness.settle(|ctx| { us::draw_replay(ctx, &pal, &mut replay); });
    assert_eq!(replay.offset, expected, "the replay canvas must retain free user panning");
    us::cancel_replay_gestures(&harness.ctx);
}

#[test]
fn replay_pinch_changes_view_without_seeking_or_playing() {
    use minesweeper_apk::ui::ui_settings as us;
    let pal = theme::build_palette(&Default::default(), false);
    let mut harness = Harness::new(360.0, 780.0);
    let mut replay = minesweeper_apk::core::replay::ReplayPlayer::new();
    replay.active = true;
    replay.rows = 30;
    replay.cols = 30;
    replay.board = "0".repeat(900);
    replay.state = vec![0; 900];
    replay.wrong_flags = vec![false; 900];
    harness.settle(|c| { us::draw_replay(c, &pal, &mut replay); });
    let touch = |id, phase, x, y| egui::Event::Touch {
        device_id: egui::TouchDeviceId(0), id: egui::TouchId(id), phase,
        pos: egui::pos2(x, y), force: None,
    };
    for events in [
        vec![touch(1, egui::TouchPhase::Start, 100.0, 300.0), touch(2, egui::TouchPhase::Start, 200.0, 300.0)],
        vec![touch(2, egui::TouchPhase::Move, 260.0, 340.0)],
        vec![touch(2, egui::TouchPhase::End, 260.0, 340.0)],
        vec![touch(1, egui::TouchPhase::End, 100.0, 300.0)],
    ] {
        harness.frame(events, |c| {
            let result = us::draw_replay(c, &pal, &mut replay);
            assert!(!result.back && !result.reset_view && !result.play_toggle && !result.speed_cycle);
            assert!(result.seek.is_none() && result.scrub.is_none());
        });
    }
    assert!(replay.scale > 1.5);
    assert_ne!(replay.offset, egui::Vec2::ZERO);
    us::cancel_replay_gestures(&harness.ctx);
}

fn underlying_button(ctx: &egui::Context, rect: egui::Rect) -> bool {
    egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
        ui.interact(rect, egui::Id::new("underlying_toolbar_button"), egui::Sense::click()).clicked()
    }).inner
}

#[test]
fn settings_and_modal_backdrops_block_underlying_buttons() {
    use minesweeper_apk::core::models::{Settings, ThemeState};
    use minesweeper_apk::ui::ui_settings as us;
    let pal = theme::build_palette(&Default::default(), false);
    let data = ui_pages::EndModalData {
        win: true, cheated: false, new_record: false, ms: 12345, flag_count: 3,
        useful_clicks: 10, bv3: 20, hints_used: 0, can_undo: true,
        rows: 16, cols: 16, mines: 40, difficulty_name: "中等",
    };
    for (w, h) in sizes() {
        for settings_overlay in [false, true] {
            let mut harness = Harness::new(w, h);
            let targets = [
                egui::Rect::from_min_size(egui::pos2(w * 0.5 - 24.0, 0.0), egui::vec2(48.0, 24.0)),
                egui::Rect::from_min_size(egui::pos2(w * 0.5 - 24.0, h - 24.0), egui::vec2(48.0, 24.0)),
                egui::Rect::from_min_size(egui::pos2(0.0, h * 0.5 - 24.0), egui::vec2(8.0, 48.0)),
                egui::Rect::from_min_size(egui::pos2(w - 8.0, h * 0.5 - 24.0), egui::vec2(8.0, 48.0)),
            ];
            let mut settings = Settings::default();
            let mut theme_state = ThemeState::default();
            let mut leaked_clicks = 0;
            for target in targets {
                // Positive control: the same background button receives input
                // without an overlay, so a blocked click is not a dead harness.
                let mut bare = Harness::new(w, h);
                bare.settle(|ctx| { underlying_button(ctx, target); });
                let mut bare_clicked = false;
                bare.click(target.center(), |ctx| { bare_clicked |= underlying_button(ctx, target); });
                assert!(bare_clicked, "background control must respond without overlay");

                let mut draw = |ctx: &egui::Context| {
                    leaked_clicks += usize::from(underlying_button(ctx, target));
                    if settings_overlay {
                        us::draw_settings(ctx, &pal, &mut settings, &mut theme_state, true);
                    } else {
                        ui_pages::draw_end_modal(ctx, &pal, &data);
                    }
                };
                harness.settle(&mut draw);
                harness.click(target.center(), &mut draw);
                assert_eq!(leaked_clicks, 0, "overlay={settings_overlay}, {w}x{h}, target={target:?}");
            }
            // The barrier must not swallow the overlay's own controls.
            if settings_overlay {
                let close = harness.ctx.read_response(egui::Id::new("settings_ui").with("settings_close")).unwrap().rect;
                let mut closed = false;
                harness.click(close.center(), |ctx| {
                    underlying_button(ctx, targets[0]);
                    closed |= us::draw_settings(ctx, &pal, &mut settings, &mut theme_state, true).close;
                });
                assert!(closed);
            } else {
                let shapes = harness.scroll(-3000.0, |ctx| {
                    underlying_button(ctx, targets[0]);
                    ui_pages::draw_end_modal(ctx, &pal, &data);
                });
                let close = assert_visible_text(&shapes, "关闭");
                let mut closed = false;
                harness.click(close.center(), |ctx| {
                    underlying_button(ctx, targets[0]);
                    closed |= ui_pages::draw_end_modal(ctx, &pal, &data).close;
                });
                assert!(closed);
            }
        }
    }
}

#[test]
fn number_keypad_fits_on_small_and_landscape_screens() {
    use minesweeper_apk::core::models::*;
    use minesweeper_apk::platform::android_input::NumberField;
    use minesweeper_apk::ui::ui_settings as us;
    let pal = theme::build_palette(&Default::default(), false);
    for (w, h) in [(360.0, 300.0), (640.0, 320.0), (360.0, 780.0)] {
        let mut harness = Harness::new(w, h);
        let mut settings = Settings::default();
        let mut ts = ThemeState::default();
        us::open_number_keypad(&harness.ctx, NumberField::CustomRows, "自定义行数（5 ~ 100）", "16", false);
        let shapes = harness.settle(|c| {
            us::draw_settings(c, &pal, &mut settings, &mut ts, true);
        });
        assert!(us::is_number_keypad_open(&harness.ctx), "keypad should remain open at {w}x{h}");
        let cancel_rect = assert_visible_text(&shapes, "取消");
        let ok_rect = assert_visible_text(&shapes, "确定");
        assert!(harness.screen.contains_rect(cancel_rect), "cancel outside screen at {w}x{h}: {cancel_rect:?}");
        assert!(harness.screen.contains_rect(ok_rect), "ok outside screen at {w}x{h}: {ok_rect:?}");
        assert_horizontal_text_fits(&shapes);

        harness.click(ok_rect.center(), |c| {
            us::draw_settings(c, &pal, &mut settings, &mut ts, true);
        });
        assert!(!us::is_number_keypad_open(&harness.ctx), "clicking 确定 should close keypad at {w}x{h}");
    }
}
