//! 设置面板 / 子页面（成就、战役、主题、战绩）/ 回放页 —— 与网页版一一对应。

use crate::core::models::{
    achievement_progress, AppearanceMode, Difficulty, GameMode, NumberPaletteKind, Settings,
    ThemeState, ACHIEVEMENTS, CAMPAIGN_LEVELS, fmt_ms,
};
use crate::core::replay::ReplayPlayer;
use crate::ui::svg::{icons, stroke_icons};
use crate::ui::md3::PainterW;
use crate::ui::theme::Palette;
use crate::ui::ui_pages::{
    backdrop, draw_sheet, layer_ui, sheet_rect, wrapped_text, TOUCH_TARGET, SETTINGS_SPEC,
};
use egui::{Align2, Color32, FontFamily, FontId, Pos2, Rect, Rounding, Sense, Stroke, Vec2};

// ============================================================================
// #settings-overlay 设置面板
// ============================================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportApplyMode {
    Merge,
    Overwrite,
}

#[derive(Clone)]
pub struct PendingImportPayload {
    pub settings: Option<Settings>,
    pub meta: Option<crate::core::models::MetaData>,
    pub theme: Option<ThemeState>,
    pub mode: ImportApplyMode,
}

/// 设置面板交互结果。
#[derive(Default)]
pub struct SettingsAction {
    pub close: bool,
    pub go_home: bool,
    pub open_theme: bool,
    pub apply_custom: bool,
    pub reset_all: bool,
    pub export_data: bool,
    pub export_file: bool,
    pub export_include_replays: bool,
    pub import_file: bool,
    pub export_crash_log: bool,
    pub import_json: Option<String>,
    pub apply_import: Option<PendingImportPayload>,
    pub changed: bool,
}

/// 绘制设置面板（对应 `#settings-overlay .settings-panel`）。
///
/// 结构：
/// ```text
/// .settings-header  padding:16px 20px 10px; h3 22px/700; 关闭按钮 32×32
/// .settings-content padding:12px 16px 16px; 可滚动
///   .settings-grid  gap:10px
///     .settings-section  border-radius:24px; background:var(--s2)
///       .settings-label  13px/800 主色 + 8px 圆点
///       .settings-list   内嵌列表（圆角 18px，背景 var(--s3)）
///       .custom-fields   自定义行列（3 列网格）
///       .range-row       滑杆
///       .settings-buttons.segmented  分段
/// ```

pub(super) fn draw_section_header(p: &egui::Painter, left: f32, y: f32, title: &str, pal: &Palette) {
    p.circle_filled(Pos2::new(left + 20.0, y + 21.5), 4.0, pal.primary);
    p.text_w(
        Pos2::new(left + 38.0, y + 21.5),
        Align2::LEFT_CENTER,
        title,
        FontId::new(13.0, crate::ui::md3::wf(800)),
        pal.primary,
    );
}

pub(super) fn draw_md3_switch(
    ui: &egui::Ui,
    p: &egui::Painter,
    sw: Rect,
    hit: Rect,
    id: impl std::hash::Hash,
    on: bool,
    pal: &Palette,
) -> bool {
    let sw_id = ui.id().with(id);
    let resp = ui.interact(hit, sw_id, Sense::click());
    let anim = crate::ui::md3::animate_bool(ui.ctx(), sw_id.with("md3_sw"), on, 0.18);
    if anim > 0.0 && anim < 1.0 {
        ui.ctx().request_repaint();
    }
    let track_bg = crate::ui::theme::mix_opaque(pal.primary, pal.surface4, anim);
    let border = crate::ui::theme::mix_opaque(pal.primary, pal.outline, anim);
    let knob_col = crate::ui::theme::mix_opaque(pal.on_primary, pal.outline, anim);
    p.rect_filled(sw, Rounding::same(999.0), track_bg);
    p.rect_stroke(sw, Rounding::same(999.0), Stroke::new(2.0_f32, border));
    let knob_x = sw.left() + 16.0 + 20.0 * anim;
    let knob_r = 8.5 + 2.5 * anim;
    p.circle_filled(Pos2::new(knob_x, sw.center().y), knob_r, knob_col);
    resp.clicked()
}

pub(super) fn backdrop_click_outside(ctx: &egui::Context, prefix: &str, modal_rect: Rect) -> bool {
    let screen = ctx.screen_rect();
    backdrop(
        ctx,
        &format!("{prefix}_backdrop"),
        Color32::from_rgba_unmultiplied(0, 0, 0, 128),
    );
    let absorb_ui = crate::ui::ui_pages::layer_ui_over(ctx, &format!("{prefix}_absorb"), screen);
    let resp = absorb_ui.interact(
        screen,
        absorb_ui.id().with("__absorb"),
        Sense::click_and_drag(),
    );
    resp.clicked()
        && resp
            .interact_pointer_pos()
            .map_or(false, |pos| !modal_rect.contains(pos))
}


pub(super) fn inertial_scroll_step(
    ctx: &egui::Context,
    drag: &egui::Response,
    wheel_dy: f32,
    pressed_inside: bool,
    scroll: &mut f32,
    vel: &mut f32,
    max_scroll: f32,
) {
    const MAX_VEL: f32 = 6000.0;
    let dt = ctx.input(|i| i.stable_dt).clamp(1.0 / 240.0, 0.05);
    if drag.dragged() {
        let dy = drag.drag_delta().y;
        *scroll -= dy;
        let inst = (-dy / dt).clamp(-MAX_VEL, MAX_VEL);
        let ptr = ctx.input(|i| -i.pointer.velocity().y).clamp(-MAX_VEL, MAX_VEL);
        let est = if ptr.abs() > 1.0 { ptr } else { inst };
        *vel = *vel * 0.3 + est * 0.7;
    } else if wheel_dy.abs() > 0.01 {
        *scroll -= wheel_dy;
        *vel = 0.0;
    } else if pressed_inside {
        // 手指刚按下但尚未形成拖动：立即停住正在滑行的内容
        *vel = 0.0;
    } else if crate::ui::md3::reduce_motion(ctx) {
        *vel = 0.0;
    } else if vel.abs() > 8.0 {
        *scroll += *vel * dt;
        *vel *= (-3.6 * dt).exp();
        ctx.request_repaint();
    } else {
        *vel = 0.0;
    }
    if *scroll <= 0.0 {
        *scroll = 0.0;
        if *vel < 0.0 {
            *vel = 0.0;
        }
    } else if *scroll >= max_scroll {
        *scroll = max_scroll;
        if *vel > 0.0 {
            *vel = 0.0;
        }
    }
}

#[cfg(test)]
mod keypad_tests {
    use super::*;
    use crate::platform::android_input::NumberField;

    #[test]
    fn apply_number_field_reclamps_mines_and_rounds_noguess_time() {
        let mut s = Settings::default();
        s.custom_rows = 20;
        s.custom_cols = 20;
        s.custom_mines = 300;
        assert!(apply_number_field_str(&mut s, NumberField::CustomRows, "5"));
        assert_eq!(s.custom_rows, 5);
        // 5 * 20 - 9 = 91
        assert_eq!(s.custom_mines, 91);

        assert!(apply_number_field_str(&mut s, NumberField::CustomCols, "3"));
        assert_eq!(s.custom_cols, 5);
        assert_eq!(s.custom_mines, 5 * 5 - 9);

        assert!(apply_number_field_str(&mut s, NumberField::NoGuessTime, "12.34"));
        assert!((s.noguess_time_seconds - 12.3).abs() < 1e-4);
        assert!(apply_number_field_str(&mut s, NumberField::NoGuessTime, "99"));
        assert!((s.noguess_time_seconds - 30.0).abs() < 1e-4);
    }

    #[test]
    fn push_keypad_char_handles_replace_leading_zero_and_decimals() {
        let mut st = NumberKeypadState {
            field: NumberField::NoGuessTime,
            title: "t".into(),
            buf: "6.0".into(),
            allow_decimal: true,
            replace_on_next_digit: true,
        };
        push_keypad_char(&mut st, '.');
        assert_eq!(st.buf, "0.");
        assert!(!st.replace_on_next_digit);
        push_keypad_char(&mut st, '5');
        push_keypad_char(&mut st, '.'); // second dot ignored
        assert_eq!(st.buf, "0.5");

        let mut int_st = NumberKeypadState {
            field: NumberField::CustomRows,
            title: "r".into(),
            buf: "0".into(),
            allow_decimal: false,
            replace_on_next_digit: false,
        };
        push_keypad_char(&mut int_st, '.'); // ignored for integer
        push_keypad_char(&mut int_st, '1');
        push_keypad_char(&mut int_st, '6');
        assert_eq!(int_st.buf, "16");
    }
}

pub mod achievements;
pub mod campaign;
pub mod data;
pub mod general;
pub mod theme;

pub use achievements::draw_achievements;
pub use campaign::{draw_campaign, draw_campaign_v3, CampaignResult};
pub use data::{
    close_data_import_modal, draw_replay, draw_stats, is_data_import_modal_open,
    open_data_import_confirm, set_data_import_error, cancel_replay_gestures,
    HistFilter, ReplayResult, StatsResult, StatsTab,
};
pub use general::{
    apply_number_field_str, close_number_keypad, draw_settings, is_number_keypad_open,
    open_number_keypad,
};
pub use theme::{
    close_color_picker, draw_theme, is_color_picker_open, ThemeResult,
};
