//! 图层回归：页面/弹窗隐藏后再次打开，仍必须在上层且可点击。
use egui::epaint::{ClippedShape, Shape};
use minesweeper_apk::core::models::*;
use minesweeper_apk::ui::{theme, ui_pages, ui_settings as us};

struct H { ctx: egui::Context, t: f64, w: f32, h: f32, s: Settings, ts: ThemeState, home: bool, open: bool }

impl H {
    fn new(w: f32, h: f32) -> Self {
        Self { ctx: Default::default(), t: 0.0, w, h, s: Default::default(), ts: Default::default(), home: false, open: true }
    }
    fn frame(&mut self, events: Vec<egui::Event>) -> Vec<ClippedShape> {
        self.t += 0.05;
        let pal = theme::build_palette(&Default::default(), true);
        let raw = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(self.w, self.h))),
            time: Some(self.t), events, ..Default::default()
        };
        let (s, ts, home, open) = (&mut self.s, &mut self.ts, self.home, self.open);
        let mut scroll = 0.0;
        self.ctx.run(raw, |c| {
            if home { ui_pages::draw_home(c, &pal, false, Difficulty::Medium, "x", &mut scroll); }
            if open { us::draw_settings(c, &pal, s, ts, !home); }
        }).shapes
    }
    fn settle(&mut self) -> Vec<ClippedShape> {
        for _ in 0..8 { self.frame(vec![]); }
        self.frame(vec![])
    }
    fn tap(&mut self, pos: egui::Pos2) {
        for pressed in [true, false] {
            self.frame(vec![egui::Event::PointerMoved(pos), egui::Event::PointerButton {
                pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default(),
            }]);
        }
    }
}

fn find(shapes: &[ClippedShape], text: &str) -> egui::Pos2 {
    shapes.iter().find_map(|c| match &c.shape {
        Shape::Text(t) if t.galley.text() == text => Some(t.galley.rect.translate(t.pos.to_vec2()).center()),
        _ => None,
    }).unwrap_or_else(|| panic!("missing {text}"))
}

#[test]
fn number_keypad_reopens_and_stays_clickable() {
    for (w, h) in [(320.0, 640.0), (412.0, 915.0), (900.0, 600.0)] {
        let mut hn = H::new(w, h);
        hn.s.difficulty = Difficulty::Custom;
        for i in 0..9 {
            let sh = hn.settle();
            let row_pos = find(&sh, &hn.s.custom_rows.to_string());
            if w == 412.0 && i >= 1 {
                let scroll = hn.ctx.data(|d| d.get_temp::<(f32, f32)>(egui::Id::new("settings_scroll_state")));
                let vel = hn.ctx.data(|d| d.get_temp::<f32>(egui::Id::new("settings_scroll_vel")));
                eprintln!("before open {i}: pos={row_pos:?} open={} scroll={scroll:?} vel={vel:?}", us::is_number_keypad_open(&hn.ctx));
            }
            hn.tap(row_pos);
            if w == 412.0 && i >= 1 {
                let scroll = hn.ctx.data(|d| d.get_temp::<(f32, f32)>(egui::Id::new("settings_scroll_state")));
                let vel = hn.ctx.data(|d| d.get_temp::<f32>(egui::Id::new("settings_scroll_vel")));
                eprintln!("after tap {i}: open={} scroll={scroll:?} vel={vel:?}", us::is_number_keypad_open(&hn.ctx));
            }
            let sh = hn.settle();
            if w == 412.0 && i >= 1 {
                let scroll = hn.ctx.data(|d| d.get_temp::<(f32, f32)>(egui::Id::new("settings_scroll_state")));
                let vel = hn.ctx.data(|d| d.get_temp::<f32>(egui::Id::new("settings_scroll_vel")));
                eprintln!("after settle {i}: open={} scroll={scroll:?} vel={vel:?}", us::is_number_keypad_open(&hn.ctx));
            }
            assert!(us::is_number_keypad_open(&hn.ctx), "open #{i} {w}x{h}");
            match i % 3 {
                0 => hn.tap(find(&sh, "取消")),
                1 => hn.tap(find(&sh, "确定")),
                _ => hn.tap(egui::pos2(3.0, 3.0)),
            }
            if w == 412.0 && i >= 1 {
                eprintln!("after close tap {i}: open={}", us::is_number_keypad_open(&hn.ctx));
            }
            hn.settle();
            assert!(!us::is_number_keypad_open(&hn.ctx), "close #{i} {w}x{h}");
        }
    }
}

#[test]
fn settings_stays_above_home_when_reopened() {
    let mut hn = H::new(360.0, 780.0);
    hn.home = true;
    for i in 0..6 {
        hn.open = i % 2 == 1;
        hn.settle();
        let top = hn.ctx.layer_id_at(egui::pos2(180.0, 500.0)).unwrap().id;
        let expected = if hn.open { "settings_content" } else { "home_body" };
        assert_eq!(top, egui::Id::new(expected), "step {i}");
    }
}
