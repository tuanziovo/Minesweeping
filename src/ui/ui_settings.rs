//! 设置面板 / 子页面（成就、战役、主题、战绩）/ 回放页 —— 与网页版一一对应。

use crate::core::models::{
    achievement_progress, AppearanceMode, Difficulty, GameMode, NumberPaletteKind, Settings,
    ThemeState, ACHIEVEMENTS, CAMPAIGN_LEVELS, fmt_ms,
};
use crate::core::replay::ReplayPlayer;
use crate::ui::svg::{icons, stroke_icons};
use crate::ui::md3::PainterW;
use crate::ui::theme::{self, Palette};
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
fn draw_section_header(p: &egui::Painter, left: f32, y: f32, title: &str, pal: &Palette) {
    p.circle_filled(Pos2::new(left + 20.0, y + 21.5), 4.0, pal.primary);
    p.text_w(
        Pos2::new(left + 38.0, y + 21.5),
        Align2::LEFT_CENTER,
        title,
        FontId::new(13.0, crate::ui::md3::wf(800)),
        pal.primary,
    );
}

fn draw_md3_switch(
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
    let track_bg = theme::mix_opaque(pal.primary, pal.surface4, anim);
    let border = theme::mix_opaque(pal.primary, pal.outline, anim);
    let knob_col = theme::mix_opaque(pal.on_primary, pal.outline, anim);
    p.rect_filled(sw, Rounding::same(999.0), track_bg);
    p.rect_stroke(sw, Rounding::same(999.0), Stroke::new(2.0_f32, border));
    let knob_x = sw.left() + 16.0 + 20.0 * anim;
    let knob_r = 8.5 + 2.5 * anim;
    p.circle_filled(Pos2::new(knob_x, sw.center().y), knob_r, knob_col);
    resp.clicked()
}

fn backdrop_click_outside(ctx: &egui::Context, prefix: &str, modal_rect: Rect) -> bool {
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

pub fn draw_settings(
    ctx: &egui::Context,
    pal: &Palette,
    settings: &mut Settings,
    theme_state: &mut ThemeState,
    show_home_btn: bool,
) -> SettingsAction {
    let screen = crate::ui::md3::safe_content_rect(ctx);
    let enter_t = crate::ui::md3::ease_out_cubic(crate::ui::md3::enter_anim_t(ctx, "settings_enter", 0.22));
    let bd_alpha = (140.0 * (0.45 + 0.55 * enter_t)) as u8;
    // `#settings-overlay{background:#0000008c}`
    backdrop(ctx, "settings_backdrop", Color32::from_rgba_unmultiplied(0, 0, 0, bd_alpha));
    let rect = sheet_rect(screen, &SETTINGS_SPEC).translate(Vec2::new(0.0, 16.0 * (1.0 - enter_t)));
    let painter = crate::ui::ui_pages::ordered_painter(ctx, "settings_panel");
    draw_sheet(&painter, rect, pal, &SETTINGS_SPEC, pal.surface1);

    let mut act = SettingsAction::default();
    let ui = layer_ui(ctx, "settings_ui", rect);

    // --- .settings-header{padding:16px 20px 10px} ---
    let head_h = 64.0;
    {
        let head_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), head_h));
        // `border-bottom:1px solid color-mix(var(--border) 58%,transparent)`
        painter.hline(
            head_rect.x_range(),
            head_rect.bottom() - 0.5,
            Stroke::new(
                1.0_f32,
                theme::mix_opaque(pal.border, pal.surface1, 0.58),
            ),
        );
        painter.text_w(
            Pos2::new(rect.left() + 20.0, rect.top() + 16.0 + 13.0),
            Align2::LEFT_CENTER,
            "设置",
            FontId::new(22.0, crate::ui::md3::wf(700)),
            pal.on_bg,
        );
        // `.btn-close{width:32px;height:32px;border-radius:999px;font-size:16px}`
        let close_r = Rect::from_min_size(
            Pos2::new(rect.right() - 8.0 - TOUCH_TARGET, rect.top() + 8.0),
            Vec2::splat(TOUCH_TARGET),
        );
        let close_resp = ui.interact(close_r, ui.id().with("settings_close"), Sense::click());
        if close_resp.hovered() || close_resp.is_pointer_button_down_on() {
            painter.rect_filled(
                close_r,
                Rounding::same(999.0),
                theme::mix_opaque(pal.on_bg, Color32::TRANSPARENT, 0.08),
            );
        }
        crate::ui::md3::draw_x(&painter, close_r.center(), 5.5, 1.8, pal.on_variant);
        if close_resp.clicked() {
            ctx.data_mut(|d| d.insert_temp(egui::Id::new("settings_scroll_vel"), 0.0_f32));
            act.close = true;
        }
    }

    // --- .settings-content{padding:12px 16px 16px} ---
    let content_top = rect.top() + head_h + 12.0;
    let content_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 16.0, content_top),
        Pos2::new(rect.right() - 16.0, rect.bottom() - 16.0),
    );
    let inner_w = content_rect.width();
    let mut body = crate::ui::ui_pages::layer_ui_over(ctx, "settings_content", content_rect);
    body.set_clip_rect(content_rect);

    // ---- 滚动：拖动 / 滚轮及松手后的平滑惯性 ----
    let scroll_id = egui::Id::new("settings_scroll_state");
    let vel_id = egui::Id::new("settings_scroll_vel");
    let (mut scroll, last_total): (f32, f32) =
        ctx.data(|d| d.get_temp(scroll_id)).unwrap_or((0.0, 0.0));
    let mut vel: f32 = ctx.data(|d| d.get_temp(vel_id)).unwrap_or(0.0);
    let drag = body.interact(content_rect, body.id().with("scroll_drag"), Sense::drag());
    let wheel_dy = if body.rect_contains_pointer(content_rect) {
        ctx.input(|i| i.smooth_scroll_delta.y)
    } else {
        0.0
    };
    let pressed_inside =
        body.rect_contains_pointer(content_rect) && ctx.input(|i| i.pointer.any_down());
    let max_scroll = (last_total - content_rect.height()).max(0.0);
    if is_number_keypad_open(ctx) {
        // The settings panel is behind the keypad; keep its controls stationary
        // until the modal closes so the next tap cannot hit a moving row.
        vel = 0.0;
        scroll = scroll.clamp(0.0, max_scroll);
    } else {
        inertial_scroll_step(
            ctx,
            &drag,
            wheel_dy,
            pressed_inside,
            &mut scroll,
            &mut vel,
            max_scroll,
        );
    }
    ctx.data_mut(|d| d.insert_temp(vel_id, vel));
    let base_y = content_top - scroll;
    let mut y = base_y;
    // 画笔裁剪到内容区（左右多留一点给分组圆角）
    let clipped = painter.with_clip_rect(content_rect.expand2(Vec2::new(8.0, 2.0)));
    let p = &clipped;

    // === 返回主页按钮 ===
    // `display:flex; justify-content:center; gap:8px; width:100%; margin-bottom:12px`；首页打开设置时隐藏
    if show_home_btn {
        let br = Rect::from_min_size(
            Pos2::new(content_rect.left(), y),
            Vec2::new(inner_w, TOUCH_TARGET),
        );
        let resp = body.interact(br, body.id().with("go_home"), Sense::click());
        if resp.hovered() || resp.is_pointer_button_down_on() {
            p.rect_filled(
                br,
                Rounding::same(999.0),
                theme::mix_opaque(pal.primary, Color32::TRANSPARENT, 0.08),
            );
        }
        p.rect_stroke(br, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
        let tw = p
            .layout_no_wrap(
                "返回主页".to_string(),
                FontId::new(13.0, FontFamily::Proportional),
                Color32::WHITE,
            )
            .size()
            .x;
        let total = 18.0 + 8.0 + tw;
        let sx = br.center().x - total * 0.5;
        icons::HOME.draw(p, Pos2::new(sx + 9.0, br.center().y), 18.0, pal.primary);
        p.text_w(
            Pos2::new(sx + 18.0 + 8.0, br.center().y),
            Align2::LEFT_CENTER,
            "返回主页",
            FontId::new(13.0, crate::ui::md3::wf(600)),
            pal.primary,
        );
        if resp.clicked() {
            act.go_home = true;
        }
        y += TOUCH_TARGET + 12.0;
    }

    // === 区块 1：难度 ===
    // `.settings-section{border-radius:24px; background:var(--s2)}`
    // `.settings-label{padding:12px 16px 8px; font-size:13px/800; color:var(--accent)}`
    let section_gap = 10.0;
    let label_h = 12.0 + 19.0 + 8.0;
    let list_gap = 12.0;

    let diff_items: [(&str, &str, Difficulty); 5] = [
        ("简单", "9×9 · 10 雷", Difficulty::Easy),
        ("中等", "16×16 · 40 雷", Difficulty::Medium),
        ("困难", "16×30 · 99 雷", Difficulty::Hard),
        ("自定义", "手动设置", Difficulty::Custom),
        ("屏幕", "按屏幕自适应", Difficulty::Screen),
    ];

    let custom_open = settings.difficulty == Difficulty::Custom;
    let custom_cells = settings.custom_rows * settings.custom_cols;
    let custom_density = if custom_cells > 0 {
        settings.custom_mines as f32 / custom_cells as f32
    } else {
        0.0
    };
    let has_density_hint = custom_cells > 0
        && (custom_density > 0.5
            || (custom_cells <= 30 && settings.custom_mines as f32 > 0.3 * custom_cells as f32));
    let cf_h = if has_density_hint { 158.0 + 48.0 } else { 158.0 };
    let mut section_h = label_h + 48.0 * 5.0 + list_gap;
    if custom_open {
        // `.custom-fields{margin:0 12px 12px; padding:10px; border-radius:20px}`
        section_h += cf_h + 12.0;
    }
    let sec_rect = Rect::from_min_size(Pos2::new(content_rect.left(), y), Vec2::new(inner_w, section_h));
    p.rect_filled(sec_rect, Rounding::same(24.0), pal.surface2);

    draw_section_header(p, content_rect.left(), y, "难度", pal);

    // 列表
    let list_rect = Rect::from_min_size(
        Pos2::new(content_rect.left() + 12.0, y + label_h),
        Vec2::new(inner_w - 24.0, 48.0 * 5.0),
    );
    p.rect_filled(list_rect, Rounding::same(16.0), pal.surface3);
    p.rect_stroke(
        list_rect,
        Rounding::same(16.0),
        Stroke::new(1.0_f32, theme::mix_opaque(pal.border, pal.surface3, 0.55)),
    );
    for (i, (title, sub, d)) in diff_items.iter().enumerate() {
        let ir = Rect::from_min_size(
            Pos2::new(list_rect.left(), list_rect.top() + i as f32 * 48.0),
            Vec2::new(list_rect.width(), 48.0),
        );
        let resp = body.interact(ir, body.id().with(("diff_opt", i)), Sense::click());
        let selected = settings.difficulty == *d;
        if selected {
            // `.setting-option.active{background:var(--sc); color:var(--onsc)}`
            p.rect_filled(
                ir,
                if i == 0 {
                    Rounding {
                        nw: 18.0,
                        ne: 18.0,
                        sw: 0.0,
                        se: 0.0,
                    }
                } else if i == 4 {
                    Rounding {
                        nw: 0.0,
                        ne: 0.0,
                        sw: 18.0,
                        se: 18.0,
                    }
                } else {
                    Rounding::ZERO
                },
                pal.secondary_container,
            );
        } else if resp.hovered() || resp.is_pointer_button_down_on() {
            p.rect_filled(
                ir,
                Rounding::ZERO,
                theme::mix_opaque(pal.primary, Color32::TRANSPARENT, 0.07),
            );
        }
        if i < 4 {
            // `.setting-option{border-bottom:1px solid color-mix(var(--border) 45%)}`
            p.hline(
                ir.x_range(),
                ir.bottom() - 0.5,
                Stroke::new(1.0_f32, theme::mix_opaque(pal.border, pal.surface3, 0.45)),
            );
        }
        let fg = if selected {
            pal.on_secondary_container
        } else {
            pal.on_bg
        };
        let sub_fg = if selected {
            theme::mix_opaque(pal.on_secondary_container, Color32::TRANSPARENT, 0.72)
        } else {
            pal.on_variant
        };
        p.text_w(
            Pos2::new(ir.left() + 12.0, ir.center().y),
            Align2::LEFT_CENTER,
            *title,
            FontId::new(13.0, crate::ui::md3::wf(700)),
            fg,
        );
        p.text_w(
            Pos2::new(ir.right() - 12.0, ir.center().y),
            Align2::RIGHT_CENTER,
            *sub,
            FontId::new(12.0, crate::ui::md3::wf(500)),
            sub_fg,
        );
        if resp.clicked() {
            settings.difficulty = *d;
            act.changed = true;
        }
    }

    // 自定义字段
    if custom_open {
        let cf_rect = Rect::from_min_size(
            Pos2::new(content_rect.left() + 12.0, y + label_h + 48.0 * 5.0 + 12.0),
            Vec2::new(inner_w - 24.0, cf_h),
        );
        p.rect_filled(
            cf_rect,
            Rounding::same(24.0),
            theme::mix_opaque(pal.surface3, pal.surface2, 0.82),
        );
        // `.custom-form{grid-template-columns:repeat(3,1fr); gap:8px}`
        let field_gap = 8.0;
        let field_w = (cf_rect.width() - 20.0 - field_gap * 2.0) / 3.0;
        let max_mines = (settings.custom_rows * settings.custom_cols).saturating_sub(9).max(1);
        let mine_lbl = format!("雷 ≤{}", max_mines);
        let labels = ["行", "列", mine_lbl.as_str()];
        let vals = [
            settings.custom_rows,
            settings.custom_cols,
            settings.custom_mines,
        ];
        for i in 0..3 {
            let fx = cf_rect.left() + 10.0 + i as f32 * (field_w + field_gap);
            p.text_w(
                Pos2::new(fx, cf_rect.top() + 10.0 + 8.0),
                Align2::LEFT_CENTER,
                labels[i],
                FontId::new(12.0, crate::ui::md3::wf(600)),
                pal.on_variant,
            );
            let input_r = Rect::from_min_size(
                Pos2::new(fx, cf_rect.top() + 10.0 + 23.0),
                Vec2::new(field_w, TOUCH_TARGET),
            );
            let field = match i {
                0 => crate::platform::android_input::NumberField::CustomRows,
                1 => crate::platform::android_input::NumberField::CustomCols,
                _ => crate::platform::android_input::NumberField::CustomMines,
            };
            let dialog_title = match i {
                0 => "行数（5–100）".to_string(),
                1 => "列数（5–100）".to_string(),
                _ => format!("雷数（1–{}）", max_mines),
            };
            draw_number_input_box(
                ctx,
                &mut body,
                p,
                pal,
                input_r,
                field,
                &dialog_title,
                &vals[i].to_string(),
                &vals[i].to_string(),
                pal.on_bg,
                false,
            );
        }
        settings.custom_rows = vals[0].clamp(5, 100);
        settings.custom_cols = vals[1].clamp(5, 100);
        let clamped_max = (settings.custom_rows * settings.custom_cols).saturating_sub(9).max(1);
        settings.custom_mines = vals[2].clamp(1, clamped_max);

        // `.density-hint` —— 对应网页版 `updateDensityHint()`：
        //   ratio > 0.5                       → `.error`（mine-bg / mine-fg）「雷密度 N%，过高」
        //   cells <= 30 且 mines > 0.3*cells  → `.warn`（warn-soft）「棋盘较小（N 格），雷数偏多」
        let cells = settings.custom_rows * settings.custom_cols;
        let ratio = if cells > 0 {
            settings.custom_mines as f32 / cells as f32
        } else {
            0.0
        };
        let hint: Option<(String, Color32, Color32)> = if cells == 0 {
            None
        } else if ratio > 0.5 {
            Some((
                format!("雷占比 {}%，偏高", (ratio * 100.0).round() as i32),
                pal.mine_bg,
                pal.mine_fg,
            ))
        } else if cells <= 30 && settings.custom_mines as f32 > 0.3 * cells as f32 {
            Some((
                format!("棋盘较小（{} 格），雷数偏多", cells),
                pal.warn_soft,
                theme::mix_opaque(pal.warn, pal.on_bg, 0.5),
            ))
        } else {
            None
        };
        if let Some((msg, bg, fg)) = hint {
            let hr = Rect::from_min_size(
                Pos2::new(cf_rect.left() + 10.0, cf_rect.top() + 88.0),
                Vec2::new(cf_rect.width() - 20.0, 44.0),
            );
            p.rect_filled(hr, Rounding::same(16.0), bg);
            wrapped_text(p, hr.min + Vec2::new(10.0, 6.0), msg, 12.0, fg, hr.width() - 20.0);
        }

        // `#btn-apply-custom{width:100%; padding:11px 16px; border-radius:999px;
        //   background:var(--accent); color:var(--onp); font-size:14px/700}`
        let ar = Rect::from_min_size(
            Pos2::new(cf_rect.left() + 10.0, cf_rect.bottom() - 10.0 - TOUCH_TARGET),
            Vec2::new(cf_rect.width() - 20.0, TOUCH_TARGET),
        );
        let resp = body.interact(ar, body.id().with("apply_custom"), Sense::click());
        p.rect_filled(ar, Rounding::same(999.0), pal.primary);
        p.text_w(
            ar.center(),
            Align2::CENTER_CENTER,
            "应用并重开",
            FontId::new(14.0, crate::ui::md3::wf(700)),
            pal.on_primary,
        );
        if resp.clicked() {
            act.apply_custom = true;
        }
    }

    y += section_h + section_gap;

    // === 区块 2：规则 ===
    let rule_h = label_h + 58.0 + 12.0 + 88.0 + 10.0
        + if settings.mode == GameMode::NoGuess {
            66.0
        } else {
            0.0
        };
    let sec2 = Rect::from_min_size(Pos2::new(content_rect.left(), y), Vec2::new(inner_w, rule_h));
    p.rect_filled(sec2, Rounding::same(24.0), pal.surface2);
    draw_section_header(p, content_rect.left(), y, "规则", pal);

    // `.settings-buttons.segmented{padding:4px; border-radius:999px; margin:0 12px 12px;
    //   background:var(--s3)}`
    {
        let sr = Rect::from_min_size(
            Pos2::new(content_rect.left() + 12.0, y + label_h),
            Vec2::new(inner_w - 24.0, 58.0), // 35 + padding 4×2 + border 1×2
        );
        p.rect_filled(sr, Rounding::same(999.0), pal.surface3);
        p.rect_stroke(
            sr,
            Rounding::same(999.0),
            Stroke::new(1.0_f32, theme::mix_opaque(pal.border, pal.surface2, 0.70)),
        );
        let inner = sr.shrink(5.0);
        let each = inner.width() / 2.0;
        for (i, label) in ["传统", "无猜"].iter().enumerate() {
            let br = Rect::from_min_size(
                Pos2::new(inner.left() + i as f32 * each, inner.top()),
                Vec2::new(each, inner.height()),
            );
            let resp = body.interact(br, body.id().with(("mode_seg", i)), Sense::click());
            let active = (i == 0 && settings.mode == GameMode::Traditional)
                || (i == 1 && settings.mode == GameMode::NoGuess);
            if active {
                p.rect_filled(br, Rounding::same(999.0), pal.secondary_container);
            }
            let fg = if active {
                pal.on_secondary_container
            } else {
                pal.on_variant
            };
            p.text_w(
                br.center(),
                Align2::CENTER_CENTER,
                *label,
                FontId::new(13.0, crate::ui::md3::wf(600)),
                fg,
            );
            if resp.clicked() {
                settings.mode = if i == 0 {
                    GameMode::Traditional
                } else {
                    GameMode::NoGuess
                };
                act.changed = true;
            }
        }
    }

    // `.range-row{padding:10px; border-radius:20px; background:var(--s3);
    //   margin-bottom:10px}` + `.range-head` 13px/700 + 数值胶囊
    {
        let rr = Rect::from_min_size(
            Pos2::new(content_rect.left() + 12.0, y + label_h + 70.0),
            Vec2::new(inner_w - 24.0, 88.0),
        );
        p.rect_filled(rr, Rounding::same(24.0), pal.surface3);
        p.text_w(
            Pos2::new(rr.left() + 10.0, rr.top() + 20.5),
            Align2::LEFT_CENTER,
            "长按触发时间",
            FontId::new(13.0, crate::ui::md3::wf(700)),
            pal.on_bg,
        );
        let txt = format!("{} ms", settings.long_press_delay_ms);
        let pw = p
            .layout_no_wrap(
                txt.clone(),
                FontId::new(12.0, FontFamily::Proportional),
                Color32::WHITE,
            )
            .size()
            .x
            + 16.0;
        let pill = Rect::from_min_size(
            Pos2::new(rr.right() - 10.0 - pw, rr.top() + 10.0),
            Vec2::new(pw, 21.0),
        );
        p.rect_filled(
            pill,
            Rounding::same(999.0),
            theme::mix_color(pal.primary, pal.surface3, 0.18),
        );
        p.text_w(
            pill.center(),
            Align2::CENTER_CENTER,
            txt,
            FontId::new(12.0, crate::ui::md3::wf(800)),
            pal.primary,
        );

        // 轨道 8px + 滑块 22px
        let track = Rect::from_min_size(
            Pos2::new(rr.left() + 10.0, rr.top() + 58.0),
            Vec2::new(rr.width() - 20.0, 8.0),
        );
        p.rect_filled(track, Rounding::same(999.0), pal.surface4);
        let ratio =
            ((settings.long_press_delay_ms as f32 - 100.0) / 900.0).clamp(0.0, 1.0);
        let fill = Rect::from_min_size(track.min, Vec2::new(track.width() * ratio, 8.0));
        p.rect_filled(fill, Rounding::same(999.0), pal.primary);
        let knob = Pos2::new(track.left() + track.width() * ratio, track.center().y);
        p.circle_filled(knob, 11.0, pal.surface0);
        p.circle_filled(knob, 8.0, pal.primary);

        let resp = body.interact(
            Rect::from_min_max(
                Pos2::new(rr.left(), track.center().y - 24.0),
                Pos2::new(rr.right(), track.center().y + 24.0),
            ),
            body.id().with("longpress_slider"),
            Sense::click_and_drag(),
        );
        if let Some(pos) = resp.interact_pointer_pos() {
            if resp.dragged() || resp.clicked() {
                let t = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
                let v = 100.0 + t * 900.0;
                let ms = ((v / 50.0).round() * 50.0) as u64;
                if ms != settings.long_press_delay_ms {
                    settings.long_press_delay_ms = ms;
                    act.changed = true;
                }
            }
        }
    }

    // 无猜生成时限（点击调起系统数字键盘 / 桌面行内编辑）
    if settings.mode == GameMode::NoGuess {
        let nr = Rect::from_min_size(
            Pos2::new(content_rect.left() + 12.0, y + label_h + 168.0),
            Vec2::new(inner_w - 24.0, 56.0),
        );
        p.rect_filled(nr, Rounding::same(24.0), pal.surface3);
        p.text_w(
            Pos2::new(nr.left() + 10.0, nr.center().y),
            Align2::LEFT_CENTER,
            "生成时限",
            FontId::new(13.0, crate::ui::md3::wf(700)),
            pal.on_bg,
        );
        let box_r = Rect::from_min_size(
            Pos2::new(nr.right() - 10.0 - 84.0, nr.center().y - 24.0),
            Vec2::new(84.0, TOUCH_TARGET),
        );
        let init_str = format!("{:.1}", settings.noguess_time_seconds);
        let disp_str = format!("{:.1} 秒", settings.noguess_time_seconds);
        draw_number_input_box(
            ctx,
            &mut body,
            p,
            pal,
            box_r,
            crate::platform::android_input::NumberField::NoGuessTime,
            "无猜时限（0.1–30.0 秒）",
            &disp_str,
            &init_str,
            pal.primary,
            true,
        );
    }
    y += rule_h + section_gap;

    // === 区块 3：偏好 ===
    #[cfg(not(target_os = "android"))]
    let bool_row_count = 5usize;
    #[cfg(target_os = "android")]
    let bool_row_count = 4usize;

    let pref_h = label_h + 54.0 + 51.0 * (1 + bool_row_count) as f32;
    let sec3 = Rect::from_min_size(Pos2::new(content_rect.left(), y), Vec2::new(inner_w, pref_h));
    p.rect_filled(sec3, Rounding::same(24.0), pal.surface2);
    draw_section_header(p, content_rect.left(), y, "偏好", pal);

    // `.toggle-row`：整宽，首行 54px（含“打开”按钮），其余 51px（外观三态 + 开关）
    let toggle_list = Rect::from_min_size(
        Pos2::new(content_rect.left(), y + label_h),
        Vec2::new(inner_w, 54.0 + 51.0 * (1 + bool_row_count) as f32),
    );

    // 行 0：主题与配色（右侧"打开"按钮）
    {
        let tr = Rect::from_min_size(
            Pos2::new(toggle_list.left(), toggle_list.top()),
            Vec2::new(toggle_list.width(), 54.0),
        );
        p.text_w(
            Pos2::new(tr.left() + 16.0, tr.center().y),
            Align2::LEFT_CENTER,
            "主题与配色",
            FontId::new(14.0, crate::ui::md3::wf(600)),
            pal.on_bg,
        );
        let br = Rect::from_min_size(
            Pos2::new(tr.right() - 16.0 - 52.0, tr.center().y - 24.0),
            Vec2::new(52.0, TOUCH_TARGET),
        );
        let resp = body.interact(br, body.id().with("open_theme"), Sense::click());
        if resp.hovered() || resp.is_pointer_button_down_on() {
            p.rect_filled(
                br,
                Rounding::same(999.0),
                theme::mix_opaque(pal.primary, Color32::TRANSPARENT, 0.08),
            );
        }
        p.rect_stroke(br, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
        p.text_w(
            br.center(),
            Align2::CENTER_CENTER,
            "打开",
            FontId::new(13.0, crate::ui::md3::wf(600)),
            pal.primary,
        );
        if resp.clicked() {
            act.open_theme = true;
        }
        p.hline(
            tr.x_range(),
            tr.bottom() - 0.5,
            Stroke::new(1.0_f32, theme::mix_opaque(pal.border, pal.surface2, 0.45)),
        );
    }

    // 行 1：外观模式（自动 / 浅色 / 深色三态，避免单向退出“跟随系统”）
    {
        let tr = Rect::from_min_size(
            Pos2::new(toggle_list.left(), toggle_list.top() + 54.0),
            Vec2::new(toggle_list.width(), 51.0),
        );
        p.text_w(
            Pos2::new(tr.left() + 16.0, tr.center().y),
            Align2::LEFT_CENTER,
            "外观模式",
            FontId::new(14.0, crate::ui::md3::wf(600)),
            pal.on_bg,
        );
        let seg_w = (tr.width() - 120.0).min(156.0).max(120.0);
        let sr = Rect::from_min_size(
            Pos2::new(tr.right() - 16.0 - seg_w, tr.center().y - 17.0),
            Vec2::new(seg_w, 34.0),
        );
        p.rect_filled(sr, Rounding::same(999.0), pal.surface3);
        p.rect_stroke(
            sr,
            Rounding::same(999.0),
            Stroke::new(1.0_f32, theme::mix_opaque(pal.border, pal.surface2, 0.70)),
        );
        let inner = sr.shrink(3.0);
        let each = inner.width() / 3.0;
        let opts = [
            ("自动", AppearanceMode::Auto),
            ("浅色", AppearanceMode::Light),
            ("深色", AppearanceMode::Dark),
        ];
        for (idx, (lbl, mode)) in opts.iter().enumerate() {
            let br = Rect::from_min_size(
                Pos2::new(inner.left() + idx as f32 * each, inner.top()),
                Vec2::new(each, inner.height()),
            );
            let resp = body.interact(br, body.id().with(("app_mode_seg", idx)), Sense::click());
            let active = theme_state.appearance == *mode;
            if active {
                p.rect_filled(br, Rounding::same(999.0), pal.secondary_container);
            }
            p.text_w(
                br.center(),
                Align2::CENTER_CENTER,
                *lbl,
                FontId::new(12.0, crate::ui::md3::wf(600)),
                if active { pal.on_secondary_container } else { pal.on_variant },
            );
            if resp.clicked() && !active {
                theme_state.appearance = *mode;
                act.changed = true;
            }
        }
        p.hline(
            tr.x_range(),
            tr.bottom() - 0.5,
            Stroke::new(1.0_f32, theme::mix_opaque(pal.border, pal.surface2, 0.45)),
        );
    }

    // 行 2..：开关（Android 端已由 Manifest 固定全屏，不展示无效的桌面全屏开关）
    #[cfg(not(target_os = "android"))]
    let is_fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
    #[cfg(not(target_os = "android"))]
    let mut toggle_states = [
        settings.sound_enabled,
        settings.haptics_enabled,
        settings.reduce_motion,
        settings.question_mark_enabled,
        is_fullscreen,
    ];
    #[cfg(not(target_os = "android"))]
    let toggle_labels = ["音效", "触感反馈", "减少动画", "问号标记", "全屏显示"];

    #[cfg(target_os = "android")]
    let mut toggle_states = [
        settings.sound_enabled,
        settings.haptics_enabled,
        settings.reduce_motion,
        settings.question_mark_enabled,
    ];
    #[cfg(target_os = "android")]
    let toggle_labels = ["音效", "触感反馈", "减少动画", "问号标记"];

    for i in 0..toggle_labels.len() {
        let label = toggle_labels[i];
        let on = toggle_states[i];
        let tr = Rect::from_min_size(
            Pos2::new(toggle_list.left(), toggle_list.top() + 54.0 + (i + 1) as f32 * 51.0),
            Vec2::new(toggle_list.width(), 51.0),
        );
        p.text_w(
            Pos2::new(tr.left() + 16.0, tr.top() + 26.0),
            Align2::LEFT_CENTER,
            label,
            FontId::new(14.0, crate::ui::md3::wf(600)),
            pal.on_bg,
        );
        // `.toggle-switch{width:52px; height:32px}` 轨道 + 20px 滑块
        let sw = Rect::from_min_size(
            Pos2::new(tr.right() - 16.0 - 52.0, tr.top() + 10.0),
            Vec2::new(52.0, 32.0),
        );
        if draw_md3_switch(&body, p, sw, tr, ("toggle", i + 1), on, pal) {
            toggle_states[i] = !on;
            match i {
                0 => settings.sound_enabled = toggle_states[0],
                1 => settings.haptics_enabled = toggle_states[1],
                2 => settings.reduce_motion = toggle_states[2],
                3 => settings.question_mark_enabled = toggle_states[3],
                #[cfg(not(target_os = "android"))]
                4 => ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(toggle_states[4])),
                _ => {}
            }
            act.changed = true;
        }
        if i + 1 < toggle_labels.len() {
            p.hline(
                tr.x_range(),
                tr.bottom() - 0.5,
                Stroke::new(1.0_f32, theme::mix_opaque(pal.border, pal.surface2, 0.45)),
            );
        }
    }
    y += pref_h + section_gap;

    // === 区块 4：操作 ===
    let op_h = label_h + 56.0 + 12.0;
    let sec4 = Rect::from_min_size(Pos2::new(content_rect.left(), y), Vec2::new(inner_w, op_h));
    p.rect_filled(sec4, Rounding::same(24.0), pal.surface2);
    draw_section_header(p, content_rect.left(), y, "操作", pal);
    {
        let sr = Rect::from_min_size(
            Pos2::new(content_rect.left() + 12.0, y + label_h),
            Vec2::new(inner_w - 24.0, 56.0),
        );
        p.rect_filled(sr, Rounding::same(999.0), pal.surface3);
        p.rect_stroke(
            sr,
            Rounding::same(999.0),
            Stroke::new(1.0_f32, theme::mix_opaque(pal.border, pal.surface2, 0.70)),
        );
        let inner = sr.shrink(4.0);
        let each = inner.width() / 2.0;
        for (i, label) in ["左开右标", "右开左标"].iter().enumerate() {
            let br = Rect::from_min_size(
                Pos2::new(inner.left() + i as f32 * each, inner.top()),
                Vec2::new(each, inner.height()),
            );
            let resp = body.interact(br, body.id().with(("action_seg", i)), Sense::click());
            let active = (i == 0 && settings.action_mode == crate::core::models::ActionMode::Normal)
                || (i == 1 && settings.action_mode == crate::core::models::ActionMode::Swap);
            if active {
                p.rect_filled(br, Rounding::same(999.0), pal.secondary_container);
            }
            p.text_w(
                br.center(),
                Align2::CENTER_CENTER,
                *label,
                FontId::new(13.0, crate::ui::md3::wf(600)),
                if active {
                    pal.on_secondary_container
                } else {
                    pal.on_variant
                },
            );
            if resp.clicked() {
                settings.action_mode = if i == 0 {
                    crate::core::models::ActionMode::Normal
                } else {
                    crate::core::models::ActionMode::Swap
                };
                act.changed = true;
            }
        }
    }
    y += op_h + section_gap;

    // === 区块 5：其他（数据互通、崩溃日志与重置）===
    let has_crash = crate::platform::storage::has_crash_log();
    let replay_inc_key = egui::Id::new("export_include_replays");
    let mut include_replays: bool = ctx.data(|d| d.get_temp(replay_inc_key)).unwrap_or(false);
    act.export_include_replays = include_replays;

    let mut other_h = label_h + 44.0 + TOUCH_TARGET + 10.0 + TOUCH_TARGET + 24.0 + TOUCH_TARGET + 34.0;
    if has_crash {
        other_h += TOUCH_TARGET + 10.0;
    }
    let sec5 = Rect::from_min_size(Pos2::new(content_rect.left(), y), Vec2::new(inner_w, other_h));
    p.rect_filled(sec5, Rounding::same(24.0), pal.surface2);
    draw_section_header(p, content_rect.left(), y, "其他", pal);
    {
        let mut oy = y + label_h;
        let row_w = inner_w - 32.0;

        // 导出是否包含回放开关
        let inc_r = Rect::from_min_size(Pos2::new(content_rect.left() + 16.0, oy), Vec2::new(row_w, 40.0));
        p.text_w(
            Pos2::new(inc_r.left() + 4.0, inc_r.center().y),
            Align2::LEFT_CENTER,
            "含回放（文件更大）",
            FontId::new(13.0, crate::ui::md3::wf(600)),
            pal.on_bg,
        );
        let sw = Rect::from_min_size(Pos2::new(inc_r.right() - 52.0, inc_r.center().y - 16.0), Vec2::new(52.0, 32.0));
        if draw_md3_switch(&body, p, sw, inc_r, "inc_replays_sw", include_replays, pal) {
            include_replays = !include_replays;
            ctx.data_mut(|d| d.insert_temp(replay_inc_key, include_replays));
            act.export_include_replays = include_replays;
        }
        oy += 44.0;

        let half_w = (row_w - 10.0) * 0.5;
        let exp_file_r = Rect::from_min_size(Pos2::new(content_rect.left() + 16.0, oy), Vec2::new(half_w, TOUCH_TARGET));
        let exp_clip_r = Rect::from_min_size(Pos2::new(exp_file_r.right() + 10.0, oy), Vec2::new(half_w, TOUCH_TARGET));
        let exp_file_resp = body.interact(exp_file_r, body.id().with("export_file"), Sense::click());
        let exp_clip_resp = body.interact(exp_clip_r, body.id().with("export_data"), Sense::click());
        for (r, resp, lbl) in [(exp_file_r, &exp_file_resp, "导出文件"), (exp_clip_r, &exp_clip_resp, "复制 JSON")] {
            if resp.hovered() || resp.is_pointer_button_down_on() {
                p.rect_filled(r, Rounding::same(999.0), theme::mix_opaque(pal.primary, Color32::TRANSPARENT, 0.08));
            }
            p.rect_stroke(r, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
            p.text_w(r.center(), Align2::CENTER_CENTER, lbl, FontId::new(13.0, crate::ui::md3::wf(600)), pal.primary);
        }
        if exp_file_resp.clicked() {
            act.export_file = true;
        }
        if exp_clip_resp.clicked() {
            act.export_data = true;
        }
        oy += TOUCH_TARGET + 10.0;

        let imp_r = Rect::from_min_size(Pos2::new(content_rect.left() + 16.0, oy), Vec2::new(row_w, TOUCH_TARGET));
        let imp_resp = body.interact(imp_r, body.id().with("import_data"), Sense::click());
        if imp_resp.hovered() || imp_resp.is_pointer_button_down_on() {
            p.rect_filled(imp_r, Rounding::same(999.0), theme::mix_opaque(pal.primary, Color32::TRANSPARENT, 0.08));
        }
        p.rect_stroke(imp_r, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
        p.text_w(imp_r.center(), Align2::CENTER_CENTER, "导入数据", FontId::new(13.0, crate::ui::md3::wf(600)), pal.primary);
        if imp_resp.clicked() {
            open_data_import_modal(ctx);
        }
        oy += TOUCH_TARGET + 10.0;

        if has_crash {
            let cr_r = Rect::from_min_size(Pos2::new(content_rect.left() + 16.0, oy), Vec2::new(row_w, TOUCH_TARGET));
            let cr_resp = body.interact(cr_r, body.id().with("export_crash_log"), Sense::click());
            if cr_resp.hovered() || cr_resp.is_pointer_button_down_on() {
                p.rect_filled(cr_r, Rounding::same(999.0), theme::mix_opaque(pal.primary, Color32::TRANSPARENT, 0.08));
            }
            p.rect_stroke(cr_r, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
            p.text_w(cr_r.center(), Align2::CENTER_CENTER, "导出崩溃日志", FontId::new(13.0, crate::ui::md3::wf(600)), pal.primary);
            if cr_resp.clicked() {
                act.export_crash_log = true;
            }
            oy += TOUCH_TARGET + 10.0;
        }

        // 危险操作与导出/导入/日志按钮之间保持至少 24dp 间距
        oy += 14.0;
        // `color:var(--err); border-color:var(--err)` 全宽按钮
        let br = Rect::from_min_size(Pos2::new(content_rect.left() + 16.0, oy), Vec2::new(row_w, TOUCH_TARGET));
        let resp = body.interact(br, body.id().with("reset_settings"), Sense::click());
        if resp.hovered() || resp.is_pointer_button_down_on() {
            p.rect_filled(br, Rounding::same(999.0), theme::mix_opaque(pal.error, Color32::TRANSPARENT, 0.08));
        }
        p.rect_stroke(br, Rounding::same(999.0), Stroke::new(1.0_f32, pal.error));
        p.text_w(br.center(), Align2::CENTER_CENTER, "重置所有设置", FontId::new(13.0, crate::ui::md3::wf(600)), pal.error);
        if resp.clicked() {
            act.reset_all = true;
        }
        oy += TOUCH_TARGET + 10.0;

        p.text_w(
            Pos2::new(content_rect.left() + inner_w * 0.5, oy + 8.0),
            Align2::CENTER_CENTER,
            &format!("v{} · 点按翻开 · 长按插旗 · 双指缩放", env!("CARGO_PKG_VERSION")),
            FontId::new(12.0, crate::ui::md3::wf(500)),
            pal.on_variant,
        );
    }
    let total = (y + other_h) - base_y + 16.0;
    ctx.data_mut(|d| d.insert_temp(scroll_id, (scroll, total)));
    if draw_number_keypad_modal(ctx, pal, settings) {
        act.changed = true;
    }
    let (imp_json, imp_file) = draw_data_import_modal(ctx, pal);
    if let Some(json) = imp_json {
        act.import_json = Some(json);
    }
    if imp_file {
        act.import_file = true;
    }
    if let Some(payload) = draw_data_import_confirm_modal(ctx, pal) {
        act.apply_import = Some(payload);
    }
    act
}

// ============================================================================
// 内置 MD3 数字键盘弹窗（全平台统一，不触发窗口失焦与 JNI 弹窗）
// ============================================================================

const NUMBER_KEYPAD_KEY: &str = "settings_number_keypad_state";

#[derive(Clone, Debug)]
struct NumberKeypadState {
    field: crate::platform::android_input::NumberField,
    title: String,
    buf: String,
    allow_decimal: bool,
    replace_on_next_digit: bool,
}

/// 当前是否有内置数字键盘弹窗处于打开状态。
pub fn is_number_keypad_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<NumberKeypadState>(egui::Id::new(NUMBER_KEYPAD_KEY)).is_some())
}

/// 关闭并清理内置数字键盘弹窗状态（离开设置页时调用）。
pub fn close_number_keypad(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove::<NumberKeypadState>(egui::Id::new(NUMBER_KEYPAD_KEY));
        d.insert_temp(egui::Id::new("settings_scroll_vel"), 0.0_f32);
        d.insert_temp(egui::Id::new("nk_modal_scroll_vel"), 0.0_f32);
    });
    crate::ui::md3::reset_enter_anim(ctx, "nk_enter");
}

pub fn open_number_keypad(
    ctx: &egui::Context,
    field: crate::platform::android_input::NumberField,
    title: &str,
    initial: &str,
    allow_decimal: bool,
) {
    ctx.data_mut(|d| {
        // Opening a modal must not inherit a glide from the underlying settings page
        // or a previous keypad session.
        d.insert_temp(egui::Id::new("settings_scroll_vel"), 0.0_f32);
        d.insert_temp(egui::Id::new("nk_modal_scroll_vel"), 0.0_f32);
        d.insert_temp(
            egui::Id::new(NUMBER_KEYPAD_KEY),
            NumberKeypadState {
                field,
                title: title.to_string(),
                buf: initial.to_string(),
                allow_decimal,
                replace_on_next_digit: true,
            },
        );
    });
}

/// 将字符串结果应用到对应设置项，并在行/列改变后立即重夹雷数。
pub fn apply_number_field_str(
    settings: &mut Settings,
    field: crate::platform::android_input::NumberField,
    raw: &str,
) -> bool {
    let trimmed = raw.trim();
    match field {
        crate::platform::android_input::NumberField::CustomRows => {
            if let Ok(v) = trimmed.parse::<usize>() {
                let nv = v.clamp(5, 100);
                let max_m = (nv * settings.custom_cols).saturating_sub(9).max(1);
                let nm = settings.custom_mines.clamp(1, max_m);
                let changed = nv != settings.custom_rows || nm != settings.custom_mines;
                settings.custom_rows = nv;
                settings.custom_mines = nm;
                return changed;
            }
        }
        crate::platform::android_input::NumberField::CustomCols => {
            if let Ok(v) = trimmed.parse::<usize>() {
                let nv = v.clamp(5, 100);
                let max_m = (settings.custom_rows * nv).saturating_sub(9).max(1);
                let nm = settings.custom_mines.clamp(1, max_m);
                let changed = nv != settings.custom_cols || nm != settings.custom_mines;
                settings.custom_cols = nv;
                settings.custom_mines = nm;
                return changed;
            }
        }
        crate::platform::android_input::NumberField::CustomMines => {
            if let Ok(v) = trimmed.parse::<usize>() {
                let max_m = (settings.custom_rows * settings.custom_cols)
                    .saturating_sub(9)
                    .max(1);
                let nv = v.clamp(1, max_m);
                if nv != settings.custom_mines {
                    settings.custom_mines = nv;
                    return true;
                }
            }
        }
        crate::platform::android_input::NumberField::NoGuessTime => {
            if let Ok(v) = trimmed.parse::<f32>() {
                if v.is_finite() {
                    let nv = ((v.clamp(0.1, 30.0)) * 10.0).round() / 10.0;
                    if (nv - settings.noguess_time_seconds).abs() > 1e-4 {
                        settings.noguess_time_seconds = nv;
                        return true;
                    }
                }
            }
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn draw_number_input_box(
    ctx: &egui::Context,
    body: &mut egui::Ui,
    p: &egui::Painter,
    pal: &Palette,
    rect: Rect,
    field: crate::platform::android_input::NumberField,
    dialog_title: &str,
    display_text: &str,
    initial_text: &str,
    text_color: Color32,
    allow_decimal: bool,
) {
    p.rect_filled(rect, Rounding::same(16.0), pal.surface0);
    p.rect_stroke(rect, Rounding::same(16.0), Stroke::new(1.0_f32, pal.border));
    p.text_w(
        rect.center(),
        Align2::CENTER_CENTER,
        display_text,
        FontId::new(14.0, crate::ui::md3::wf(700)),
        text_color,
    );
    let resp = body.interact(rect, body.id().with(("num_input", field as i32)), Sense::click());
    if resp.clicked() {
        open_number_keypad(ctx, field, dialog_title, initial_text, allow_decimal);
    }
}

fn push_keypad_char(st: &mut NumberKeypadState, ch: char) {
    if ch == '.' {
        if !st.allow_decimal {
            return;
        }
        if st.replace_on_next_digit {
            st.buf = "0.".to_string();
            st.replace_on_next_digit = false;
        } else if !st.buf.contains('.') && st.buf.len() < 8 {
            if st.buf.is_empty() {
                st.buf.push('0');
            }
            st.buf.push('.');
        }
        return;
    }
    if ch.is_ascii_digit() {
        if st.replace_on_next_digit {
            st.buf.clear();
            st.replace_on_next_digit = false;
        }
        if st.buf.len() < 8 {
            if st.buf == "0" {
                st.buf.clear();
            }
            st.buf.push(ch);
        }
    }
}

fn draw_number_keypad_modal(
    ctx: &egui::Context,
    pal: &Palette,
    settings: &mut Settings,
) -> bool {
    let id = egui::Id::new(NUMBER_KEYPAD_KEY);
    let Some(mut st) = ctx.data(|d| d.get_temp::<NumberKeypadState>(id)) else {
        return false;
    };

    let mut confirm = false;
    let mut cancel = false;
    let mut typed_chars: Vec<char> = Vec::new();
    let mut backspace = false;
    ctx.input(|i| {
        if i.key_pressed(egui::Key::Escape) {
            cancel = true;
        } else if i.key_pressed(egui::Key::Enter) {
            confirm = true;
        } else if i.key_pressed(egui::Key::Backspace) {
            backspace = true;
        }
        for ev in &i.events {
            if let egui::Event::Text(text) = ev {
                for ch in text.chars() {
                    if ch.is_ascii_digit() || ch == '.' {
                        typed_chars.push(ch);
                    }
                }
            }
        }
    });
    for ch in typed_chars {
        push_keypad_char(&mut st, ch);
    }
    if backspace {
        if st.replace_on_next_digit {
            st.buf.clear();
            st.replace_on_next_digit = false;
        } else {
            st.buf.pop();
        }
    }

    let screen = crate::ui::md3::safe_content_rect(ctx);
    let pw = (screen.width() - 32.0).min(312.0).max(200.0);
    let max_ph = (screen.height() - 16.0).max(160.0);
    let compact = max_ph < 410.0;
    let pad = if max_ph < 350.0 { 12.0 } else { 18.0 };
    let title_h = if max_ph < 330.0 { 24.0 } else { 32.0 };
    let disp_h = if max_ph < 330.0 { 36.0 } else if compact { 42.0 } else { 50.0 };
    let gap_v = if max_ph < 350.0 { 8.0 } else { 14.0 };
    let gap = if max_ph < 330.0 { 5.0 } else { 8.0 };
    let btn_h = if max_ph < 270.0 { 36.0 } else { TOUCH_TARGET };
    let fixed_h = pad * 2.0 + title_h + disp_h + gap_v * 2.0 + 3.0 * gap + btn_h;
    let key_h = ((max_ph - fixed_h) / 4.0).clamp(30.0, 48.0);
    let needed_h = fixed_h + 4.0 * key_h;
    let ph = needed_h.min(max_ph);
    let enter_t = crate::ui::md3::ease_out_cubic(crate::ui::md3::enter_anim_t(ctx, "nk_enter", 0.20));
    let pr = Rect::from_center_size(screen.center() + Vec2::new(0.0, 16.0 * (1.0 - enter_t)), Vec2::new(pw, ph));
    if backdrop_click_outside(ctx, "nk", pr) {
        cancel = true;
    }

    let p_full = crate::ui::ui_pages::ordered_painter(ctx, "nk_panel");
    p_full.rect_filled(pr, Rounding::same(24.0), pal.surface1);
    p_full.rect_stroke(pr, Rounding::same(24.0), Stroke::new(1.0_f32, pal.border));

    let clip_r = pr.shrink(4.0);
    let mut ui = crate::ui::ui_pages::layer_ui_over(ctx, "nk_ui", clip_r);
    ui.set_clip_rect(clip_r);
    let nk_scroll_id = egui::Id::new("nk_modal_scroll");
    let nk_vel_id = egui::Id::new("nk_modal_scroll_vel");
    let max_scroll = (needed_h - ph).max(0.0);
    let mut nk_scroll: f32 = if max_scroll > 0.0 {
        ctx.data(|d| d.get_temp(nk_scroll_id)).unwrap_or(0.0)
    } else {
        0.0
    };
    if max_scroll > 0.0 {
        let mut nk_vel: f32 = ctx.data(|d| d.get_temp(nk_vel_id)).unwrap_or(0.0);
        let drag = ui.interact(clip_r, ui.id().with("nk_drag"), Sense::drag());
        let wheel_dy = if ui.rect_contains_pointer(clip_r) {
            ctx.input(|i| i.smooth_scroll_delta.y)
        } else {
            0.0
        };
        let pressed_inside = ui.rect_contains_pointer(clip_r) && ctx.input(|i| i.pointer.any_down());
        inertial_scroll_step(
            ctx,
            &drag,
            wheel_dy,
            pressed_inside,
            &mut nk_scroll,
            &mut nk_vel,
            max_scroll,
        );
        ctx.data_mut(|d| {
            d.insert_temp(nk_scroll_id, nk_scroll);
            d.insert_temp(nk_vel_id, nk_vel);
        });
    }

    let p = p_full.with_clip_rect(clip_r);
    let left = pr.left() + pad;
    let inner_w = pr.width() - pad * 2.0;
    let mut y = pr.top() + pad - nk_scroll;

    p.text_w(
        Pos2::new(left, y + title_h * 0.4),
        Align2::LEFT_CENTER,
        st.title.as_str(),
        FontId::new(15.0, crate::ui::md3::wf(700)),
        pal.on_bg,
    );
    y += title_h;

    // 数值显示框
    let disp_r = Rect::from_min_size(Pos2::new(left, y), Vec2::new(inner_w, disp_h));
    p.rect_filled(disp_r, Rounding::same(16.0), pal.surface0);
    p.rect_stroke(disp_r, Rounding::same(16.0), Stroke::new(1.5_f32, pal.primary));
    let shown_buf = if st.buf.is_empty() { "0" } else { st.buf.as_str() };
    p.text_w(
        disp_r.center(),
        Align2::CENTER_CENTER,
        shown_buf,
        FontId::new(if disp_h < 42.0 { 18.0 } else { 22.0 }, crate::ui::md3::wf(700)),
        if st.buf.is_empty() { pal.on_variant } else { pal.on_bg },
    );
    y += disp_h + gap_v;

    // 3x4 数字键盘
    let rows_keys: [[&str; 3]; 4] = [
        ["1", "2", "3"],
        ["4", "5", "6"],
        ["7", "8", "9"],
        [if st.allow_decimal { "." } else { "清空" }, "0", "退格"],
    ];
    let key_w = (inner_w - gap * 2.0) / 3.0;
    for (r_idx, row) in rows_keys.iter().enumerate() {
        for (c_idx, &key) in row.iter().enumerate() {
            let kr = Rect::from_min_size(
                Pos2::new(left + c_idx as f32 * (key_w + gap), y + r_idx as f32 * (key_h + gap)),
                Vec2::new(key_w, key_h),
            );
            let resp = ui.interact(kr, ui.id().with(("nk_key", r_idx, c_idx)), Sense::click());
            let is_fn = matches!(key, "清空" | "退格" | ".");
            let bg = if resp.is_pointer_button_down_on() {
                pal.secondary_container
            } else if resp.hovered() {
                pal.surface4
            } else if is_fn {
                pal.surface2
            } else {
                pal.surface3
            };
            p.rect_filled(kr, Rounding::same(16.0), bg);
            p.text_w(
                kr.center(),
                Align2::CENTER_CENTER,
                key,
                FontId::new(if is_fn { 14.0 } else { 18.0 }, crate::ui::md3::wf(700)),
                if is_fn { pal.primary } else { pal.on_bg },
            );
            if resp.clicked() {
                match key {
                    "清空" => {
                        st.buf.clear();
                        st.replace_on_next_digit = false;
                    }
                    "退格" => {
                        if st.replace_on_next_digit {
                            st.buf.clear();
                            st.replace_on_next_digit = false;
                        } else {
                            st.buf.pop();
                        }
                    }
                    "." => push_keypad_char(&mut st, '.'),
                    d => {
                        if let Some(ch) = d.chars().next() {
                            push_keypad_char(&mut st, ch);
                        }
                    }
                }
            }
        }
    }
    y += 4.0 * key_h + 3.0 * gap + gap_v;

    let bw = (inner_w - 10.0) * 0.5;
    let cancel_r = Rect::from_min_size(Pos2::new(left, y), Vec2::new(bw, btn_h));
    let ok_r = Rect::from_min_size(Pos2::new(left + bw + 10.0, y), Vec2::new(bw, btn_h));
    let cr = ui.interact(cancel_r, ui.id().with("nk_cancel"), Sense::click());
    let okr = ui.interact(ok_r, ui.id().with("nk_ok"), Sense::click());
    p.rect_stroke(cancel_r, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
    p.text_w(cancel_r.center(), Align2::CENTER_CENTER, "取消", FontId::new(14.0, crate::ui::md3::wf(600)), pal.primary);
    p.rect_filled(ok_r, Rounding::same(999.0), pal.primary);
    p.text_w(ok_r.center(), Align2::CENTER_CENTER, "确定", FontId::new(14.0, crate::ui::md3::wf(700)), pal.on_primary);
    if cr.clicked() { cancel = true; }
    if okr.clicked() { confirm = true; }

    if cancel {
        ctx.data_mut(|d| {
            d.remove::<NumberKeypadState>(id);
            d.insert_temp(egui::Id::new("nk_modal_scroll_vel"), 0.0_f32);
        });
        return false;
    }
    if confirm {
        let changed = apply_number_field_str(settings, st.field, &st.buf);
        ctx.data_mut(|d| {
            d.remove::<NumberKeypadState>(id);
            d.insert_temp(egui::Id::new("nk_modal_scroll_vel"), 0.0_f32);
        });
        return changed;
    }
    ctx.data_mut(|d| d.insert_temp(id, st));
    false
}

const DATA_IMPORT_KEY: &str = "settings_data_import_state";
const DATA_IMPORT_CONFIRM_KEY: &str = "settings_data_import_confirm_state";

#[derive(Clone, Debug, Default)]
struct DataImportModalState {
    buf: String,
    err: Option<String>,
}

#[derive(Clone)]
struct DataImportConfirmState {
    settings: Option<Settings>,
    meta: Option<crate::core::models::MetaData>,
    theme: Option<ThemeState>,
}

/// 当前是否有数据导入弹窗（或确认弹窗）处于打开状态。
pub fn is_data_import_modal_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| {
        d.get_temp::<DataImportModalState>(egui::Id::new(DATA_IMPORT_KEY)).is_some()
            || d.get_temp::<DataImportConfirmState>(egui::Id::new(DATA_IMPORT_CONFIRM_KEY)).is_some()
    })
}

fn open_data_import_modal(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(DATA_IMPORT_KEY), DataImportModalState::default()));
}

/// 关闭并清理数据导入弹窗及确认弹窗状态。
pub fn close_data_import_modal(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove::<DataImportModalState>(egui::Id::new(DATA_IMPORT_KEY));
        d.remove::<DataImportConfirmState>(egui::Id::new(DATA_IMPORT_CONFIRM_KEY));
    });
    crate::ui::md3::reset_enter_anim(ctx, "imp_enter");
    crate::ui::md3::reset_enter_anim(ctx, "imp_cfm_enter");
}

/// 解析成功后打开导入确认弹窗（提供合并/覆盖/取消）。
pub fn open_data_import_confirm(
    ctx: &egui::Context,
    settings: Option<Settings>,
    meta: Option<crate::core::models::MetaData>,
    theme: Option<ThemeState>,
) {
    ctx.data_mut(|d| {
        d.remove::<DataImportModalState>(egui::Id::new(DATA_IMPORT_KEY));
        d.insert_temp(
            egui::Id::new(DATA_IMPORT_CONFIRM_KEY),
            DataImportConfirmState { settings, meta, theme },
        );
    });
}

/// 在数据导入弹窗中显示校验错误。
pub fn set_data_import_error(ctx: &egui::Context, msg: String) {
    ctx.data_mut(|d| {
        if let Some(mut st) = d.get_temp::<DataImportModalState>(egui::Id::new(DATA_IMPORT_KEY)) {
            st.err = Some(msg);
            d.insert_temp(egui::Id::new(DATA_IMPORT_KEY), st);
        }
    });
}

fn draw_data_import_modal(ctx: &egui::Context, pal: &Palette) -> (Option<String>, bool) {
    let id = egui::Id::new(DATA_IMPORT_KEY);
    let Some(mut st) = ctx.data(|d| d.get_temp::<DataImportModalState>(id)) else {
        return (None, false);
    };

    let mut cancel = false;
    let mut submit = false;
    let mut pick_file = false;
    ctx.input(|i| {
        if i.key_pressed(egui::Key::Escape) {
            cancel = true;
        }
    });

    let screen = crate::ui::md3::safe_content_rect(ctx);
    let pw = (screen.width() - 32.0).min(380.0).max(220.0);
    let ph = (screen.height() - 24.0).min(368.0).max(240.0);
    let enter_t = crate::ui::md3::ease_out_cubic(crate::ui::md3::enter_anim_t(ctx, "imp_enter", 0.20));
    let pr = Rect::from_center_size(screen.center() + Vec2::new(0.0, 16.0 * (1.0 - enter_t)), Vec2::new(pw, ph));
    if backdrop_click_outside(ctx, "imp", pr) {
        cancel = true;
    }

    let p = crate::ui::ui_pages::ordered_painter(ctx, "imp_panel");
    p.rect_filled(pr, Rounding::same(24.0), pal.surface1);
    p.rect_stroke(pr, Rounding::same(24.0), Stroke::new(1.0_f32, pal.border));

    let mut ui = crate::ui::ui_pages::layer_ui_over(ctx, "imp_ui", pr);
    let left = pr.left() + 18.0;
    let inner_w = pr.width() - 36.0;
    let mut y = pr.top() + 18.0;

    p.text_w(
        Pos2::new(left, y + 12.0),
        Align2::LEFT_CENTER,
        "导入数据（JSON）",
        FontId::new(15.0, crate::ui::md3::wf(700)),
        pal.on_bg,
    );
    y += 32.0;

    // 快捷来源：从文件选择 / 从剪贴板读取
    let src_w = (inner_w - 10.0) * 0.5;
    let file_r = Rect::from_min_size(Pos2::new(left, y), Vec2::new(src_w, 40.0));
    let clip_r = Rect::from_min_size(Pos2::new(file_r.right() + 10.0, y), Vec2::new(src_w, 40.0));
    let file_resp = ui.interact(file_r, ui.id().with("imp_pick_file"), Sense::click());
    let clip_resp = ui.interact(clip_r, ui.id().with("imp_read_clip"), Sense::click());
    for (r, resp, lbl) in [(file_r, &file_resp, "从文件选择"), (clip_r, &clip_resp, "粘贴剪贴板")] {
        if resp.hovered() || resp.is_pointer_button_down_on() {
            p.rect_filled(r, Rounding::same(999.0), theme::mix_opaque(pal.primary, Color32::TRANSPARENT, 0.08));
        }
        p.rect_stroke(r, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
        p.text_w(r.center(), Align2::CENTER_CENTER, lbl, FontId::new(12.0, crate::ui::md3::wf(600)), pal.primary);
    }
    if file_resp.clicked() {
        pick_file = true;
    }
    if clip_resp.clicked() {
        if let Some(txt) = crate::platform::android_input::read_clipboard_android() {
            if txt.trim().is_empty() {
                st.err = Some("剪贴板为空".to_string());
            } else {
                st.buf = txt;
                st.err = None;
            }
        } else {
            st.err = Some("粘贴 JSON 到下方，或从文件选择".to_string());
        }
    }
    y += 48.0;

    let err_h = if st.err.is_some() { 24.0 } else { 0.0 };
    let box_h = (pr.bottom() - 18.0 - TOUCH_TARGET - 12.0 - err_h - y).max(68.0);
    let box_r = Rect::from_min_size(Pos2::new(left, y), Vec2::new(inner_w, box_h));
    p.rect_filled(box_r, Rounding::same(16.0), pal.surface0);
    p.rect_stroke(box_r, Rounding::same(16.0), Stroke::new(1.0_f32, pal.border));
    let mut edit_ui = ui.new_child(egui::UiBuilder::new().max_rect(box_r.shrink(8.0)));
    egui::ScrollArea::vertical()
        .id_salt("imp_scroll")
        .max_height(box_h - 16.0)
        .show(&mut edit_ui, |eui| {
            let te = egui::TextEdit::multiline(&mut st.buf)
                .desired_width(f32::INFINITY)
                .frame(false)
                .hint_text("粘贴导出的 JSON（兼容网页版）");
            if eui.add(te).changed() {
                st.err = None;
            }
        });
    y += box_h + 6.0;

    if let Some(err) = &st.err {
        p.text_w(
            Pos2::new(left, y + 9.0),
            Align2::LEFT_CENTER,
            err.as_str(),
            FontId::new(12.0, crate::ui::md3::wf(600)),
            pal.error,
        );
        y += err_h;
    } else {
        y += 6.0;
    }

    let bw = (inner_w - 10.0) * 0.5;
    let btn_y = (pr.bottom() - 18.0 - TOUCH_TARGET).max(y);
    let cancel_r = Rect::from_min_size(Pos2::new(left, btn_y), Vec2::new(bw, TOUCH_TARGET));
    let ok_r = Rect::from_min_size(Pos2::new(left + bw + 10.0, btn_y), Vec2::new(bw, TOUCH_TARGET));
    let cr = ui.interact(cancel_r, ui.id().with("imp_cancel"), Sense::click());
    let okr = ui.interact(ok_r, ui.id().with("imp_ok"), Sense::click());
    p.rect_stroke(cancel_r, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
    p.text_w(cancel_r.center(), Align2::CENTER_CENTER, "取消", FontId::new(14.0, crate::ui::md3::wf(600)), pal.primary);
    p.rect_filled(ok_r, Rounding::same(999.0), pal.primary);
    p.text_w(ok_r.center(), Align2::CENTER_CENTER, "下一步", FontId::new(14.0, crate::ui::md3::wf(700)), pal.on_primary);
    if cr.clicked() { cancel = true; }
    if okr.clicked() { submit = true; }

    if cancel {
        ctx.data_mut(|d| d.remove::<DataImportModalState>(id));
        return (None, false);
    }
    if pick_file {
        ctx.data_mut(|d| d.insert_temp(id, st));
        return (None, true);
    }
    if submit {
        if st.buf.trim().is_empty() {
            st.err = Some("请先导入文件或粘贴 JSON".to_string());
            ctx.data_mut(|d| d.insert_temp(id, st));
            return (None, false);
        }
        let payload = st.buf.clone();
        ctx.data_mut(|d| d.insert_temp(id, st));
        return (Some(payload), false);
    }
    ctx.data_mut(|d| d.insert_temp(id, st));
    (None, false)
}

fn draw_data_import_confirm_modal(ctx: &egui::Context, pal: &Palette) -> Option<PendingImportPayload> {
    let id = egui::Id::new(DATA_IMPORT_CONFIRM_KEY);
    let st = ctx.data(|d| d.get_temp::<DataImportConfirmState>(id))?;

    let mut cancel = false;
    ctx.input(|i| {
        if i.key_pressed(egui::Key::Escape) {
            cancel = true;
        }
    });

    let screen = crate::ui::md3::safe_content_rect(ctx);
    let pw = (screen.width() - 32.0).min(360.0).max(220.0);
    let ph = (screen.height() - 24.0).min(278.0).max(210.0);
    let enter_t = crate::ui::md3::ease_out_cubic(crate::ui::md3::enter_anim_t(ctx, "imp_cfm_enter", 0.20));
    let pr = Rect::from_center_size(screen.center() + Vec2::new(0.0, 16.0 * (1.0 - enter_t)), Vec2::new(pw, ph));
    if backdrop_click_outside(ctx, "imp_cfm", pr) {
        cancel = true;
    }

    let p = crate::ui::ui_pages::ordered_painter(ctx, "imp_cfm_panel");
    p.rect_filled(pr, Rounding::same(24.0), pal.surface1);
    p.rect_stroke(pr, Rounding::same(24.0), Stroke::new(1.0_f32, pal.border));

    let ui = crate::ui::ui_pages::layer_ui_over(ctx, "imp_cfm_ui", pr);
    let left = pr.left() + 18.0;
    let inner_w = pr.width() - 36.0;
    let mut y = pr.top() + 18.0;

    p.text_w(
        Pos2::new(left, y + 12.0),
        Align2::LEFT_CENTER,
        "确认导入数据",
        FontId::new(16.0, crate::ui::md3::wf(700)),
        pal.on_bg,
    );
    y += 34.0;

    let mut parts: Vec<String> = Vec::new();
    if st.settings.is_some() {
        parts.push("游戏设置".to_string());
    }
    if let Some(m) = &st.meta {
        parts.push(format!("战绩（{} 局 / {} 条记录）", m.played, m.hist.len()));
    }
    if st.theme.is_some() {
        parts.push("主题配色".to_string());
    }
    parts.push("导入前自动备份当前数据".to_string());
    let summary = parts.join("\n");
    y = wrapped_text(&p, Pos2::new(left, y), summary, 13.0, pal.on_variant, inner_w).bottom() + 14.0;

    let mut chosen: Option<ImportApplyMode> = None;
    let btn_y = (pr.bottom() - 18.0 - TOUCH_TARGET * 2.0 - 8.0).max(y);
    let half_w = (inner_w - 10.0) * 0.5;
    let merge_r = Rect::from_min_size(Pos2::new(left, btn_y), Vec2::new(half_w, TOUCH_TARGET));
    let over_r = Rect::from_min_size(Pos2::new(merge_r.right() + 10.0, btn_y), Vec2::new(half_w, TOUCH_TARGET));
    let cancel_r = Rect::from_min_size(Pos2::new(left, btn_y + TOUCH_TARGET + 8.0), Vec2::new(inner_w, TOUCH_TARGET));

    let mr = ui.interact(merge_r, ui.id().with("imp_merge"), Sense::click());
    let or = ui.interact(over_r, ui.id().with("imp_over"), Sense::click());
    let cr = ui.interact(cancel_r, ui.id().with("imp_cfm_cancel"), Sense::click());

    p.rect_filled(merge_r, Rounding::same(999.0), pal.primary);
    p.text_w(merge_r.center(), Align2::CENTER_CENTER, "合并导入", FontId::new(13.0, crate::ui::md3::wf(700)), pal.on_primary);
    p.rect_stroke(over_r, Rounding::same(999.0), Stroke::new(1.0_f32, pal.error));
    p.text_w(over_r.center(), Align2::CENTER_CENTER, "覆盖导入", FontId::new(13.0, crate::ui::md3::wf(600)), pal.error);
    p.rect_stroke(cancel_r, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
    p.text_w(cancel_r.center(), Align2::CENTER_CENTER, "取消", FontId::new(13.0, crate::ui::md3::wf(600)), pal.primary);

    if mr.clicked() { chosen = Some(ImportApplyMode::Merge); }
    if or.clicked() { chosen = Some(ImportApplyMode::Overwrite); }
    if cr.clicked() { cancel = true; }

    if cancel {
        ctx.data_mut(|d| d.remove::<DataImportConfirmState>(id));
        return None;
    }
    if let Some(mode) = chosen {
        ctx.data_mut(|d| d.remove::<DataImportConfirmState>(id));
        return Some(PendingImportPayload {
            settings: st.settings,
            meta: st.meta,
            theme: st.theme,
            mode,
        });
    }
    None
}

// ============================================================================
// #sub 子页面：成就
// ============================================================================

/// 绘制成就页（对应 `MineHome.paint()` 的 `ach` 分支）。
pub fn draw_achievements(
    ctx: &egui::Context,
    pal: &Palette,
    meta: &crate::core::models::MetaData,
) -> bool {
    let result = crate::ui::ui_pages::draw_sub_shell(ctx, pal, "成就", |ui, p, left, top| {
        let content_w = ui.max_rect().width();
        let mut y = top;

        let unlocked = ACHIEVEMENTS
            .iter()
            .filter(|a| meta.ach.contains_key(a.name))
            .count();
        y = wrapped_text(p, Pos2::new(left + 4.0, y), format!(
            "已解锁 {}/{} · 共 {} 局 · 胜 {} 局", unlocked, ACHIEVEMENTS.len(), meta.played, meta.wins,
        ), 13.0, pal.on_variant, content_w - 8.0).bottom() + 14.0;

        // `.ach{display:flex; gap:14px; padding:14px 16px; border-radius:20px;
        //   background:var(--s3)}`，未解锁 `opacity:.6`
        for (i, def) in ACHIEVEMENTS.iter().enumerate() {
            let ok = meta.ach.contains_key(def.name);
            let (_, cur) = achievement_progress(i, meta);
            let has_bar = !ok && def.target.is_some();
            let desc = p.layout(def.desc.to_string(), FontId::proportional(12.5), pal.on_variant, content_w - 90.0);
            let h = (52.0 + desc.size().y + if has_bar { 32.0 } else { 0.0 }).max(72.0);
            let r = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, h));
            // 未解锁整体 `opacity:.6`
            let dim = |c: Color32| if ok { c } else { theme::mix_color(c, pal.bg, 0.6) };
            p.rect_filled(r, Rounding::same(24.0), dim(pal.surface3));

            // `.ach-ic{width:44px; height:44px; border-radius:14px}`，垂直居中
            let ic = Rect::from_min_size(
                Pos2::new(r.left() + 16.0, r.center().y - 22.0),
                Vec2::splat(44.0),
            );
            let (ic_bg, ic_fg) = if ok {
                (pal.primary, pal.on_primary)
            } else {
                (pal.surface4, pal.on_variant)
            };
            p.rect_filled(ic, Rounding::same(16.0), dim(ic_bg));
            let icon = if ok { &icons::CUP } else { &icons::TROPHY_LOCKED };
            icon.draw(p, ic.center(), 22.0, dim(ic_fg));

            let tx = ic.right() + 14.0;
            p.text_w(Pos2::new(tx, r.top() + 24.0), Align2::LEFT_CENTER,
                def.name, FontId::new(15.0, crate::ui::md3::wf(600)), dim(pal.on_bg));
            p.galley(Pos2::new(tx, r.top() + 40.0), desc.clone(), dim(pal.on_variant));
            let progress_y = r.top() + 46.0 + desc.size().y;
            if let (true, Some(target)) = (has_bar, def.target) {
                // `.bar{height:4px; border-radius:2px; background:var(--s4)}`
                let br = Rect::from_min_size(
                    Pos2::new(tx, progress_y),
                    Vec2::new(r.right() - tx - 16.0, 4.0),
                );
                p.rect_filled(br, Rounding::same(8.0), dim(pal.surface4));
                let ratio = (cur as f32 / target as f32).clamp(0.0, 1.0);
                p.rect_filled(
                    Rect::from_min_size(br.min, Vec2::new(br.width() * ratio, 4.0)),
                    Rounding::same(8.0),
                    dim(pal.primary),
                );
                p.text_w(
                    Pos2::new(tx, progress_y + 16.0),
                    Align2::LEFT_CENTER,
                    format!("{}/{}", cur.min(target), target),
                    FontId::new(12.0, crate::ui::md3::wf(400)),
                    dim(pal.on_variant),
                );
            }
            y += h + 10.0;
        }
    });
    result.back
}

// ============================================================================
// #sub 子页面：战役
// ============================================================================

/// 战役页交互结果。
#[derive(Default)]
pub struct CampaignResult {
    pub back: bool,
    pub start_level: Option<usize>,
}

/// 绘制战役页（对应 `paint()` 的 `camp` 分支）。
pub fn draw_campaign(
    ctx: &egui::Context,
    pal: &Palette,
    camp_done: usize,
) -> CampaignResult {
    let mut out = CampaignResult::default();
    let res = crate::ui::ui_pages::draw_sub_shell(
        ctx,
        pal,
        "战役闯关",
        |ui, p, left, top| {
            let content_w = ui.max_rect().width();
            let mut y = top;
            y = wrapped_text(p, Pos2::new(left + 4.0, y), format!(
                "已过 {}/{} 关 · 提示局不计入", camp_done, CAMPAIGN_LEVELS.len(),
            ), 13.0, pal.on_variant, content_w - 8.0).bottom() + 14.0;

            // `.lv-grid{grid-template-columns:repeat(4,1fr); gap:10px}`
            let cols = if content_w < 340.0 { 3 } else { 4 };
            let gap = 10.0;
            let cell_w = (content_w - gap * (cols as f32 - 1.0)) / cols as f32;
            let cell_h = 71.0;
            for (i, &(r, c, _, ng)) in CAMPAIGN_LEVELS.iter().enumerate() {
                let col = i % cols;
                let row = i / cols;
                let cr = Rect::from_min_size(
                    Pos2::new(
                        left + col as f32 * (cell_w + gap),
                        y + row as f32 * (cell_h + gap),
                    ),
                    Vec2::new(cell_w, cell_h),
                );
                let done = i < camp_done;
                let current = i == camp_done;
                let enabled = i <= camp_done;
                let resp = ui.interact(cr, ui.id().with(("lv", i)), Sense::click());

                // `.lv{padding:12px 4px; border-radius:16px; background:var(--s3);
                //   font-size:20px/700}`，`.lv.done{background:var(--pc)}`，
                //   `.lv.cur{border-color:var(--p)}`，`:disabled{opacity:.4}`
                let bg = if done { pal.primary_container } else { pal.surface3 };
                let bg = if enabled {
                    bg
                } else {
                    theme::mix_opaque(bg, pal.bg, 0.4)
                };
                p.rect_filled(cr, Rounding::same(16.0), bg);
                if current {
                    p.rect_stroke(cr, Rounding::same(16.0), Stroke::new(1.0_f32, pal.primary));
                }
                let fg = if enabled {
                    pal.on_bg
                } else {
                    theme::mix_opaque(pal.on_bg, pal.bg, 0.4)
                };
                p.text_w(
                    Pos2::new(cr.center().x, cr.top() + 25.0),
                    Align2::CENTER_CENTER,
                    (i + 1).to_string(),
                    FontId::new(20.0, crate::ui::md3::wf(700)),
                    fg,
                );
                p.text_w(
                    Pos2::new(cr.center().x, cr.bottom() - 20.0),
                    Align2::CENTER_CENTER,
                    format!("{}×{}{}", r, c, if ng { " 无猜" } else { "" }),
                    FontId::new(12.0, crate::ui::md3::wf(500)),
                    if enabled { pal.on_variant } else { fg },
                );
                if resp.clicked() && enabled {
                    out.start_level = Some(i);
                }
            }
        },
    );
    out.back = res.back;
    out
}

// ============================================================================
// #sub 子页面：战绩
// ============================================================================

/// 战绩页 tab。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StatsTab {
    Summary,
    History,
}

/// 历史筛选。
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HistFilter {
    All,
    Traditional,
    NoGuess,
}

/// 战绩页交互结果。
#[derive(Default)]
pub struct StatsResult {
    pub back: bool,
    pub open_replay: Option<usize>,
    pub clear_history: bool,
}

/// 绘制战绩页（对应 `paintStats()`）。
pub fn draw_stats(
    ctx: &egui::Context,
    pal: &Palette,
    meta: &crate::core::models::MetaData,
    tab: &mut StatsTab,
    filter: &mut HistFilter,
) -> StatsResult {
    let mut out = StatsResult::default();
    let res = crate::ui::ui_pages::draw_sub_shell(
        ctx,
        pal,
        "战绩",
        |ui, p, left, top| {
            let content_w = ui.max_rect().width();
            let mut y = top;

            // `.seg`（统计 / 历史）：42px 高，其后 gap 10
            {
                let sr = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 50.0));
                let act = if matches!(*tab, StatsTab::Summary) { 0 } else { 1 };
                if let Some(i) = crate::ui::ui_pages::outline_seg(ui, p, pal, sr, &["统计", "历史"], act, false, "stats_tab") {
                    *tab = if i == 0 { StatsTab::Summary } else { StatsTab::History };
                }
            }
            y += 50.0 + 10.0;

            match *tab {
                StatsTab::Summary => {
                    for (title, pair, best) in [
                        ("传统模式", &meta.mp_t, &meta.best),
                        ("无猜模式", &meta.mp_n, &meta.best_ng),
                    ] {
                        // `.st-card{padding:14px 16px; border-radius:20px; background:var(--s3)}`
                        let cr =
                            Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 139.0));
                        p.rect_filled(cr, Rounding::same(24.0), pal.surface3);
                        p.text_w(
                            Pos2::new(cr.left() + 16.0, cr.top() + 24.5),
                            Align2::LEFT_CENTER,
                            title,
                            FontId::new(15.0, crate::ui::md3::wf(700)),
                            pal.on_bg,
                        );
                        let rate = if pair.played > 0 {
                            (100 * pair.wins) / pair.played
                        } else {
                            0
                        };
                        p.text_w(
                            Pos2::new(cr.left() + 16.0, cr.top() + 54.5),
                            Align2::LEFT_CENTER,
                            format!("{} 局 · 赢 {} 局 · 胜率 {}%", pair.played, pair.wins, rate),
                            FontId::new(12.5, crate::ui::md3::wf(400)),
                            pal.on_variant,
                        );
                        // `.st-best{grid-template-columns:repeat(3,1fr); gap:8px}`
                        let bg = 8.0;
                        let bw = (cr.width() - 32.0 - bg * 2.0) / 3.0;
                        for (k, (key, label)) in
                            [("easy", "简单最佳"), ("medium", "中等最佳"), ("hard", "困难最佳")]
                                .iter()
                                .enumerate()
                        {
                            let br = Rect::from_min_size(
                                Pos2::new(cr.left() + 16.0 + k as f32 * (bw + bg), cr.top() + 74.0),
                                Vec2::new(bw, 51.0),
                            );
                            p.rect_filled(br, Rounding::same(16.0), pal.surface4);
                            p.text_w(
                                Pos2::new(br.center().x, br.top() + 16.0),
                                Align2::CENTER_CENTER,
                                *label,
                                FontId::new(12.0, crate::ui::md3::wf(400)),
                                pal.on_variant,
                            );
                            let val = best.get(*key).map_or("—".to_string(), |&v| fmt_ms(v));
                            p.text_w(
                                Pos2::new(br.center().x, br.top() + 34.5),
                                Align2::CENTER_CENTER,
                                val,
                                FontId::new(14.0, crate::ui::md3::wf(700)),
                                pal.on_bg,
                            );
                        }
                        y += 139.0 + 10.0;
                    }
                }
                StatsTab::History => {
                    // 筛选分段
                    {
                        let sr = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 50.0));
                        let opts = [HistFilter::All, HistFilter::Traditional, HistFilter::NoGuess];
                        let act = opts.iter().position(|f| *f == *filter).unwrap_or(0);
                        if let Some(i) = crate::ui::ui_pages::outline_seg(ui, p, pal, sr, &["全部", "传统", "无猜"], act, false, "hist_filter") {
                            *filter = opts[i];
                        }
                    }
                    y += 50.0 + 10.0;

                    // 列表（最多 100 条）
                    let mut shown = 0;
                    for (idx, e) in meta.hist.iter().enumerate() {
                        let pass = match *filter {
                            HistFilter::All => true,
                            HistFilter::Traditional => e.m == "t",
                            HistFilter::NoGuess => e.m == "n",
                        };
                        if !pass {
                            continue;
                        }
                        if shown >= 100 {
                            break;
                        }
                        shown += 1;
                        // Give metadata its own lines; reserve a separate 48dp replay target.
                        let text_w = content_w - 92.0;
                        let size_tag = if e.d == Difficulty::Custom {
                            format!(" {}×{}", e.r, e.c)
                        } else { String::new() };
                        let mode_tag = if e.m == "n" { "无猜" } else { "传统" };
                        let title = format!("{}{} · {}", e.d.display_name(), size_tag, mode_tag);
                        let mut sub = date_label(e.t);
                        if e.x { sub.push_str(" · 辅助"); }
                        if e.f { sub.push_str(" · 回退"); }
                        let title_g = p.layout(title, FontId::proportional(14.0), pal.on_bg, text_w);
                        let sub_g = p.layout(sub, FontId::proportional(12.0), pal.on_variant, text_w);
                        let row_h = (title_g.size().y + sub_g.size().y + 56.0).max(92.0);
                        let r = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, row_h));
                        p.rect_filled(r, Rounding::same(16.0), pal.surface3);
                        let tx = r.left() + 14.0;
                        p.galley(Pos2::new(tx, r.top() + 12.0), title_g.clone(), pal.on_bg);
                        let sub_y = r.top() + 18.0 + title_g.size().y;
                        p.galley(Pos2::new(tx, sub_y), sub_g, pal.on_variant);
                        p.text_w(Pos2::new(tx, r.bottom() - 18.0), Align2::LEFT_CENTER,
                            format!("{} · {}", if e.w { "胜" } else { "负" }, fmt_ms(e.ms)),
                            FontId::new(14.0, crate::ui::md3::wf(700)), pal.on_bg);
                        if e.rp.is_some() {
                            let pr = Rect::from_center_size(
                                Pos2::new(r.right() - 36.0, r.center().y), Vec2::splat(TOUCH_TARGET));
                            let resp = ui.interact(pr, ui.id().with(("hist_rp", idx)), Sense::click());
                            p.rect_stroke(pr, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
                            icons::PLAY.draw(p, pr.center(), 18.0, pal.primary);
                            if resp.clicked() { out.open_replay = Some(idx); }
                        }
                        y += row_h + 10.0;
                    }
                    if shown == 0 {
                        p.text_w(
                            Pos2::new(left + 4.0, y + 8.0),
                            Align2::LEFT_CENTER,
                            "暂无对局记录",
                            FontId::new(13.0, crate::ui::md3::wf(400)),
                            pal.on_variant,
                        );
                        y += 24.0;
                    }
                    if !meta.hist.is_empty() {
                        y += 4.0;
                        let br = Rect::from_min_size(
                            Pos2::new(left, y),
                            Vec2::new(content_w, TOUCH_TARGET),
                        );
                        let resp = ui.interact(br, ui.id().with("clear_hist"), Sense::click());
                        p.rect_stroke(br, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
                        p.text_w(
                            br.center(),
                            Align2::CENTER_CENTER,
                            "清空历史",
                            FontId::new(13.0, crate::ui::md3::wf(600)),
                            pal.primary,
                        );
                        if resp.clicked() {
                            out.clear_history = true;
                        }
                    }
                }
            }
        },
    );
    out.back = res.back;
    out
}

/// 时间戳 → `M/D HH:MM`（本地时区近似）。
fn date_label(t: i64) -> String {
    use chrono::{Local, TimeZone};
    match Local.timestamp_millis_opt(t).single() {
        Some(dt) => format!("{}/{} {:02}:{:02}", dt.format("%-m"), dt.format("%-d"), {
            use chrono::Timelike;
            dt.hour()
        }, {
            use chrono::Timelike;
            dt.minute()
        }),
        None => String::new(),
    }
}

// ============================================================================
// #sub 子页面：主题
// ============================================================================

/// 主题页交互结果。
#[derive(Default)]
pub struct ThemeResult {
    pub back: bool,
    pub changed: bool,
    pub reset: bool,
}

/// 绘制主题页（对应 `renderThemePage(body)`）。
pub fn draw_theme(
    ctx: &egui::Context,
    pal: &Palette,
    state: &mut ThemeState,
) -> ThemeResult {
    let mut out = ThemeResult::default();
    let res = crate::ui::ui_pages::draw_sub_shell(
        ctx,
        pal,
        "主题",
        |ui, p, left, top| {
            let content_w = ui.max_rect().width();
            let mut y = top;

            // --- `.th-preview{padding:12px; border-radius:20px; background:var(--wrap-bg)}` ---
            // 3×3 棋盘预览，格 34px，间距 3px
            {
                let grid_w = 34.0 * 3.0 + 3.0 * 2.0;
                let grid_h = grid_w;
                let cr = Rect::from_min_size(
                    Pos2::new(left, y),
                    Vec2::new(content_w, grid_h + 32.0), // padding 12 + `.dg{margin:4px 0}` ×2
                );
                p.rect_filled(cr, Rounding::same(24.0), pal.surface1);
                let gx = cr.center().x - grid_w * 0.5;
                let gy = cr.top() + 16.0;
                // demo = [["1","2","F"],["?","3","?"],["?","?","?"]]
                let demo = ["1", "2", "F", "?", "3", "?", "?", "?", "?"];
                for (i, v) in demo.iter().enumerate() {
                    let r = i / 3;
                    let c = i % 3;
                    let cell = Rect::from_min_size(
                        Pos2::new(gx + c as f32 * 37.0, gy + r as f32 * 37.0),
                        Vec2::splat(34.0),
                    );
                    match *v {
                        "?" => {
                            // `.dg .c.u{background:var(--hidden)}`
                            p.rect_filled(cell, Rounding::same(8.0), pal.hidden);
                        }
                        "F" => {
                            // `.dg .c{background:var(--s0)}` + 旗帜图标 `color:var(--flag)`
                            p.rect_filled(cell, Rounding::same(8.0), pal.surface0);
                            icons::FLAG.draw(p, cell.center(), 18.0, pal.flag);
                        }
                        n => {
                            p.rect_filled(cell, Rounding::same(8.0), pal.surface0);
                            let num: usize = n.parse().unwrap_or(1);
                            p.text_w(
                                cell.center(),
                                Align2::CENTER_CENTER,
                                n,
                                FontId::new(16.0, crate::ui::md3::wf(700)),
                                pal.numbers[num.min(8)],
                            );
                        }
                    }
                }
                y += grid_h + 32.0;
            }

            // --- `.th-label{margin:18px 4px 8px; font-size:13px/600; color:var(--muted)}` ---
            let th_label = |y: &mut f32, text: &str| {
                // 页面 `gap:10px` + `margin:18px 4px 8px`，文字高 19px，其后再 gap 10
                *y += 10.0 + 18.0;
                p.text_w(
                    Pos2::new(left + 4.0, *y + 9.5),
                    Align2::LEFT_CENTER,
                    text,
                    FontId::new(13.0, crate::ui::md3::wf(600)),
                    pal.on_variant,
                );
                *y += 19.0 + 8.0 + 10.0;
            };

            // 外观
            th_label(&mut y, "外观");
            {
                let sr = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 50.0));
                let opts = [AppearanceMode::Auto, AppearanceMode::Light, AppearanceMode::Dark];
                let act = opts.iter().position(|m| *m == state.appearance).unwrap_or(0);
                if let Some(i) = crate::ui::ui_pages::outline_seg(ui, p, pal, sr, &["跟随系统", "浅色", "深色"], act, false, "appear") {
                    state.appearance = opts[i];
                    out.changed = true;
                }
            }
            y += 50.0;

            // 配色预设
            th_label(&mut y, "配色预设");
            {
                // `.th-grid{grid-template-columns:repeat(auto-fill,minmax(92px,1fr)); gap:10px}`
                let cols = ((content_w + 10.0) / 102.0).floor().max(2.0) as usize;
                let gap = 10.0;
                let cw = (content_w - gap * (cols as f32 - 1.0)) / cols as f32;
                let ch = 97.0; // 12+44+8+19+10 + 2×2 边框
                for (i, &(id, name, hex)) in crate::ui::theme::THEME_PRESETS.iter().enumerate() {
                    let col = i % cols;
                    let row = i / cols;
                    let cr = Rect::from_min_size(
                        Pos2::new(
                            left + col as f32 * (cw + gap),
                            y + row as f32 * (ch + gap),
                        ),
                        Vec2::new(cw, ch),
                    );
                    let resp = ui.interact(cr, ui.id().with(("preset", i)), Sense::click());
                    let active =
                        state.custom_hex.is_none() && state.preset == id.to_string();
                    let bg = if active {
                        pal.secondary_container
                    } else if resp.hovered() || resp.is_pointer_button_down_on() {
                        pal.surface4
                    } else {
                        pal.surface1
                    };
                    p.rect_filled(cr, Rounding::same(16.0), bg);
                    if active {
                        p.rect_stroke(
                            cr,
                            Rounding::same(16.0),
                            Stroke::new(2.0_f32, pal.primary),
                        );
                    }
                    // `.th-sw{44×44 圆; linear-gradient(135deg, sw1 50%, sw2 50%)}`：
                    // 以左上—右下为渐变方向、50% 处硬切 → 一条反对角线把圆分成两个半圆
                    let sw_c = Pos2::new(cr.center().x, cr.top() + 2.0 + 12.0 + 22.0);
                    let (sw1, sw2) = crate::ui::theme::swatch_colors(hex, pal.dark);
                    let rr = 22.0;
                    let half = |from_deg: f32, col: Color32| {
                        let pts: Vec<Pos2> = (0..=24)
                            .map(|k| {
                                let a = (from_deg + 180.0 * k as f32 / 24.0).to_radians();
                                Pos2::new(sw_c.x + rr * a.cos(), sw_c.y + rr * a.sin())
                            })
                            .collect();
                        egui::Shape::convex_polygon(pts, col, Stroke::NONE)
                    };
                    p.add(half(135.0, sw1));
                    p.add(half(-45.0, sw2));
                    p.circle_stroke(sw_c, rr, Stroke::new(1.0_f32, Color32::from_black_alpha(51)));

                    p.text_w(
                        Pos2::new(cr.center().x, cr.bottom() - 2.0 - 10.0 - 9.5),
                        Align2::CENTER_CENTER,
                        name,
                        FontId::new(13.0, crate::ui::md3::wf(400)),
                        pal.on_bg,
                    );
                    if resp.clicked() {
                        state.preset = id.to_string();
                        state.custom_hex = None;
                        out.changed = true;
                    }
                }
                let rows = (crate::ui::theme::THEME_PRESETS.len() + cols - 1) / cols;
                y += rows as f32 * ch + (rows as f32 - 1.0).max(0.0) * gap;
            }

            // 自定义主色
            th_label(&mut y, "自定义主色");
            {
                // `.th-row{display:flex; align-items:center; gap:12px}`
                let sw_rect = Rect::from_min_size(
                    Pos2::new(left, y),
                    Vec2::new(56.0, TOUCH_TARGET),
                );
                let cur_hex = state
                    .custom_hex
                    .clone()
                    .unwrap_or_else(|| crate::ui::theme::active_hex(state).to_string());
                let rgb = crate::ui::theme::parse_hex(&cur_hex).unwrap_or([103, 80, 164]);
                p.rect_filled(
                    sw_rect,
                    Rounding::same(16.0),
                    Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                );
                p.rect_stroke(sw_rect, Rounding::same(16.0), Stroke::new(2.0_f32, pal.border));
                let sw_resp = ui.interact(sw_rect, ui.id().with("th_color_swatch"), Sense::click());
                if sw_resp.clicked() {
                    open_color_picker(ctx, rgb);
                }

                let rand_r = Rect::from_min_size(
                    Pos2::new(sw_rect.right() + 12.0, y),
                    Vec2::new(90.0, TOUCH_TARGET),
                );
                let resp = ui.interact(rand_r, ui.id().with("rand_color"), Sense::click());
                if resp.hovered() || resp.is_pointer_button_down_on() {
                    p.rect_filled(
                        rand_r,
                        Rounding::same(999.0),
                        theme::mix_opaque(pal.primary, Color32::TRANSPARENT, 0.08),
                    );
                }
                p.rect_stroke(rand_r, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
                p.text_w(
                    rand_r.center(),
                    Align2::CENTER_CENTER,
                    "随机一个",
                    FontId::new(13.0, crate::ui::md3::wf(600)),
                    pal.primary,
                );
                if resp.clicked() {
                    let h = rand::random::<f32>() * 360.0;
                    let s = 55.0 + rand::random::<f32>() * 30.0;
                    let c = theme::hsl_to_color32(h, s, 45.0);
                    state.custom_hex = Some(theme::rgb_to_hex([c.r(), c.g(), c.b()]));
                    out.changed = true;
                }
                // 提示文字
                let hint = if state.custom_hex.is_some() {
                    format!(
                        "自定义 {}",
                        state.custom_hex.clone().unwrap_or_default().to_uppercase()
                    )
                } else {
                    "自定义主色".to_string()
                };
                p.text_w(
                    Pos2::new(left, y + 64.0),
                    Align2::LEFT_CENTER,
                    hint,
                    FontId::new(12.0, crate::ui::md3::wf(400)),
                    pal.on_variant,
                );
            }
            y += 80.0;

            // 深色模式（AMOLED）
            th_label(&mut y, "深色模式");
            {
                let tr = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 51.0));
                p.hline(
                    tr.x_range(),
                    tr.top() + 0.5,
                    Stroke::new(1.0_f32, theme::mix_opaque(pal.border, pal.bg, 0.45)),
                );
                p.text_w(
                    Pos2::new(tr.left() + 16.0, tr.center().y),
                    Align2::LEFT_CENTER,
                    "纯黑背景（OLED）",
                    FontId::new(14.0, crate::ui::md3::wf(600)),
                    pal.on_bg,
                );
                let sw = Rect::from_min_size(
                    Pos2::new(tr.right() - 16.0 - 52.0, tr.center().y - 16.0),
                    Vec2::new(52.0, 32.0),
                );
                if draw_md3_switch(ui, p, sw, tr, "amoled", state.amoled, pal) {
                    state.amoled = !state.amoled;
                    out.changed = true;
                }
                y += 51.0;
            }

            // 数字配色
            th_label(&mut y, "数字配色");
            {
                let opts = [
                    (NumberPaletteKind::Classic, "经典"),
                    (NumberPaletteKind::Colorblind, "色盲友好"),
                    (NumberPaletteKind::HighContrast, "高对比"),
                ];
                let active_idx = opts.iter().position(|(k, _)| *k == state.nums).unwrap_or(0);
                let sr = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 50.0));
                if let Some(hit) = crate::ui::ui_pages::outline_seg(
                    ui,
                    p,
                    pal,
                    sr,
                    &["经典", "色盲友好", "高对比"],
                    active_idx,
                    false,
                    "nums",
                ) {
                    state.nums = opts[hit].0;
                    out.changed = true;
                }
            }
            y += 50.0;

            // `.btn#th-reset{margin-top:20px; width:100%}`
            y += 20.0;
            {
                let br = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, TOUCH_TARGET));
                let resp = ui.interact(br, ui.id().with("th_reset"), Sense::click());
                if resp.hovered() || resp.is_pointer_button_down_on() {
                    p.rect_filled(
                        br,
                        Rounding::same(999.0),
                        theme::mix_opaque(pal.primary, Color32::TRANSPARENT, 0.08),
                    );
                }
                p.rect_stroke(br, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
                p.text_w(
                    br.center(),
                    Align2::CENTER_CENTER,
                    "恢复默认主题",
                    FontId::new(13.0, crate::ui::md3::wf(600)),
                    pal.primary,
                );
                if resp.clicked() {
                    out.reset = true;
                }
            }
        },
    );
    if draw_color_picker_modal(ctx, pal, state) {
        out.changed = true;
    }
    out.back = res.back;
    out
}

// ============================================================================
// 回放页（对应 `#sub.rp-mode .rp-panel`）
// ============================================================================

/// 回放页交互结果。
#[derive(Default)]
pub struct ReplayResult {
    pub back: bool,
    pub reset_view: bool,
    pub seek: Option<usize>,
    /// 进度条拖动中的 seek（不打断播放状态）。
    pub scrub: Option<usize>,
    pub play_toggle: bool,
    pub speed_cycle: bool,
}

/// Clear capture when leaving replay or suspending the application.
pub fn cancel_replay_gestures(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<crate::ui::gestures::GestureState>(egui::Id::new("replay_gestures")));
}

/// 绘制回放页。
pub fn draw_replay(
    ctx: &egui::Context,
    pal: &Palette,
    replay: &mut ReplayPlayer,
) -> ReplayResult {
    let screen = crate::ui::md3::safe_content_rect(ctx);
    let mut out = ReplayResult::default();
    let painter = crate::ui::ui_pages::ordered_painter(ctx, "rp_layer");
    painter.rect_filled(ctx.screen_rect(), Rounding::ZERO, pal.bg);

    let mut ui = layer_ui(ctx, "rp_ui", screen);

    // --- `#rp-bar{min-height:56px; padding:8px 14px; background:var(--s1);
    //   border-bottom:1px solid var(--border); box-shadow:0 1px 2px #0000000f}` ---
    let compact_bar = screen.width() < 480.0;
    let bar_h = if compact_bar { 112.0 } else { 64.0 };
    let bar = Rect::from_min_size(screen.min, Vec2::new(screen.width(), bar_h));
    painter.rect_filled(bar, Rounding::ZERO, pal.surface1);
    painter.hline(
        bar.x_range(),
        bar.bottom() - 0.5,
        Stroke::new(1.0_f32, pal.border),
    );

    // 返回按钮 36×34
    let back_r = Rect::from_min_size(
        Pos2::new(bar.left() + 8.0, bar.top() + 8.0),
        Vec2::splat(TOUCH_TARGET),
    );
    let resp = ui.interact(back_r, ui.id().with("rp_back"), Sense::click());
    painter.rect_stroke(back_r, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
    icons::BACK.draw(&painter, back_r.center(), 18.0, pal.primary);
    if resp.clicked() {
        out.back = true;
    }

    if compact_bar {
        painter.text_w(Pos2::new(bar.center().x, bar.top() + 32.0), Align2::CENTER_CENTER,
            "对局回放", FontId::new(18.0, crate::ui::md3::wf(700)), pal.on_bg);
    }
    // 三个统计项
    {
        let stats_left = if compact_bar { bar.left() + 8.0 } else { back_r.right() + 8.0 };
        let reset_w = TOUCH_TARGET;
        let stats_right = if compact_bar { bar.right() - 8.0 } else { bar.right() - 8.0 - reset_w - 8.0 };
        let total = (stats_right - stats_left).max(60.0);
        let gap = 6.0;
        let timer_flex = 1.45_f32;
        let base = (total - gap * 2.0) / (1.0 + timer_flex + 1.0);
        let widths = [base, base * timer_flex, base];
        let flag_count = replay.flag_count();
        let rem = replay.mine_total.saturating_sub(flag_count);
        let items: [(Option<&crate::ui::svg::LazyIcon>, Color32, String, &str); 3] = [
            (
                Some(&icons::MINE_SMALL),
                pal.boom,
                rem.to_string(),
                "雷",
            ),
            (None, pal.on_variant, fmt_ms(replay.playhead_ms.max(0.0) as u64), "用时"),
            (
                Some(&icons::FLAG),
                pal.flag,
                flag_count.to_string(),
                "旗",
            ),
        ];
        let mut x = stats_left;
        for (idx, (icon, icon_color, value, label)) in items.into_iter().enumerate() {
            let w = widths[idx];
            let r = Rect::from_min_size(
                Pos2::new(x, bar.top() + if compact_bar { 64.0 } else { 12.0 }),
                Vec2::new(w, 40.0),
            );
            painter.rect_filled(r, Rounding::same(16.0), pal.surface2);
            // 数值行
            let vs = 16.0;
            let tw = painter
                .layout_no_wrap(
                    value.clone(),
                    FontId::new(vs, FontFamily::Proportional),
                    Color32::WHITE,
                )
                .size()
                .x;
            let iw = if icon.is_some() { 16.0 } else { 0.0 };
            let row_w = iw + tw;
            let rx = r.center().x - row_w * 0.5;
            let ry = r.top() + 4.0 + vs * 0.5;
            if let Some(ic) = icon {
                let icon_center = Pos2::new(rx + 6.5, ry);
                if std::ptr::eq(ic, &icons::MINE_SMALL) {
                    crate::ui::renderer::draw_mine_icon(&painter, icon_center, 13.0, icon_color);
                } else {
                    ic.draw(&painter, icon_center, 13.0, icon_color);
                }
            }
            painter.text_w(
                Pos2::new(rx + iw + tw * 0.5, ry),
                Align2::CENTER_CENTER,
                value,
                FontId::new(vs, crate::ui::md3::wf(800)),
                pal.on_bg,
            );
            painter.text_w(
                Pos2::new(r.center().x, r.bottom() - 9.0),
                Align2::CENTER_CENTER,
                label,
                FontId::new(12.0, crate::ui::md3::wf(400)),
                pal.on_variant,
            );
            x += w + gap;
        }

        // 重置视角按钮
        let rr = Rect::from_min_size(
            Pos2::new(bar.right() - 8.0 - reset_w, bar.top() + 8.0),
            Vec2::splat(TOUCH_TARGET),
        );
        let resp = ui.interact(rr, ui.id().with("rp_reset"), Sense::click());
        painter.rect_stroke(rr, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
        stroke_icons::RESET_VIEW.draw(&painter, rr.center(), 16.0, pal.primary);
        if resp.clicked() {
            out.reset_view = true;
        }
    }

    // --- 棋盘区（.rp-board-scroll）---
    let dock_h = 140.0;
    let board_area = Rect::from_min_max(
        Pos2::new(screen.left(), bar.bottom()),
        Pos2::new(screen.right(), screen.bottom() - dock_h),
    );
    painter.rect_filled(board_area, Rounding::ZERO, pal.bg);
    let board_resp = ui.interact(
        board_area,
        ui.id().with("rp_board"),
        Sense::click_and_drag(),
    );
    use crate::ui::gestures::{GestureState, ViewTransform};
    let gesture_id = egui::Id::new("replay_gestures");
    let mut gestures = ctx.data_mut(|d| d.get_temp::<GestureState>(gesture_id)).unwrap_or_default();
    let mut transform = ViewTransform { scale: replay.scale, offset: replay.offset };
    let frame = ctx.input(|i| gestures.update(&i.events, i.time, board_area, &mut transform, f64::MAX));
    if !frame.touch_frame && board_resp.hovered() {
        ctx.input(|i| {
            let wheel = i.raw_scroll_delta.y;
            let factor = if wheel.abs() > 0.1 { (wheel * 0.003).exp() } else { i.zoom_delta() };
            if (factor - 1.0).abs() > 0.001 {
                let anchor = i.pointer.hover_pos().unwrap_or(board_area.center());
                transform.anchor(board_area.center(), anchor, anchor, factor);
            }
        });
        if board_resp.double_clicked() { out.reset_view = true; }
    }
    replay.scale = transform.scale;
    replay.offset = transform.offset;
    if out.back || !replay.active { gestures.cancel(); }
    ctx.data_mut(|d| d.insert_temp(gesture_id, gestures));
    let (_, repaint) = crate::ui::renderer::render_replay_board(
        &mut ui,
        board_area,
        replay,
        pal,
        std::time::Instant::now(),
    );
    if repaint {
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
    }

    // --- `.rp-dock{padding:10px 14px; gap:8px; background:var(--s1);
    //   border-top:1px solid var(--border)}` ---
    let dock = Rect::from_min_max(
        Pos2::new(screen.left(), screen.bottom() - dock_h),
        Pos2::new(screen.right(), screen.bottom()),
    );
    painter.rect_filled(dock, Rounding::ZERO, pal.surface1);
    painter.hline(dock.x_range(), dock.top() + 0.5, Stroke::new(1.0_f32, pal.border));

    let max_step = replay.steps_actions.len().saturating_sub(1);
    let cur_step = (replay.shown.max(0) as usize).min(max_step);

    // `.rp-step{font-size:13px/600; color:var(--muted)}`
    painter.text_w(
        Pos2::new(dock.left() + 14.0, dock.top() + 11.0 + 9.5),
        Align2::LEFT_CENTER,
        format!(
            "{} / {} 步 · {}",
            cur_step,
            max_step,
            replay
                .steps_actions
                .get(cur_step)
                .map_or("操作", |s| s.as_str())
        ),
        FontId::new(13.0, crate::ui::md3::wf(600)),
        pal.on_variant,
    );

    // 进度条（`.rp-range`）
    let range = Rect::from_min_size(
        Pos2::new(dock.left() + 14.0, dock.top() + 52.0),
        Vec2::new(dock.width() - 28.0, 8.0),
    );
    painter.rect_filled(range, Rounding::same(999.0), pal.surface4);
    let ratio = if max_step > 0 {
        cur_step as f32 / max_step as f32
    } else {
        0.0
    };
    painter.rect_filled(
        Rect::from_min_size(range.min, Vec2::new(range.width() * ratio, 8.0)),
        Rounding::same(999.0),
        pal.primary,
    );
    let knob = Pos2::new(range.left() + range.width() * ratio, range.center().y);
    painter.circle_filled(knob, 11.0, pal.surface0);
    painter.circle_filled(knob, 8.0, pal.primary);
    let range_resp = ui.interact(
        Rect::from_min_max(
            Pos2::new(dock.left() + 14.0, range.center().y - 24.0),
            Pos2::new(dock.right() - 14.0, range.center().y + 24.0),
        ),
        ui.id().with("rp_range"),
        Sense::click_and_drag(),
    );
    if let Some(pos) = range_resp.interact_pointer_pos() {
        // 网页版：拖动进度条时仅更新画面（rpSeek(idx, true)），不暂停；
        // 点击（非拖动）与按钮一致，走显式暂停。
        if range_resp.dragged() {
            let t = ((pos.x - range.left()) / range.width()).clamp(0.0, 1.0);
            out.scrub = Some((t * max_step as f32).round() as usize);
        } else if range_resp.clicked() {
            let t = ((pos.x - range.left()) / range.width()).clamp(0.0, 1.0);
            out.seek = Some((t * max_step as f32).round() as usize);
        }
    }

    // 控制按钮（`.rp-controls`，42px 高）
    {
        let ctrl_w = dock.width().min(560.0) - 28.0;
        let cx0 = dock.center().x - ctrl_w * 0.5;
        let btn_h = TOUCH_TARGET;
        let btn_y = dock.top() + 84.0;

        // 上一步 42×42
        let prev = Rect::from_min_size(Pos2::new(cx0, btn_y), Vec2::splat(TOUCH_TARGET));
        let r1 = ui.interact(prev, ui.id().with("rp_prev"), Sense::click());
        painter.rect_stroke(prev, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
        icons::SKIP.draw(&painter, prev.center(), 18.0, pal.primary);
        if r1.clicked() && cur_step > 0 {
            out.seek = Some(cur_step - 1);
        }

        // 播放/暂停（flex:1，速度按钮宽 48）
        let play_w = ctrl_w - TOUCH_TARGET * 2.0 - 48.0 - 8.0 * 3.0;
        let play = Rect::from_min_size(
            Pos2::new(prev.right() + 8.0, btn_y),
            Vec2::new(play_w, btn_h),
        );
        let r2 = ui.interact(play, ui.id().with("rp_play"), Sense::click());
        painter.rect_filled(play, Rounding::same(999.0), pal.primary);
        let label = if replay.playing { "暂停" } else { "播放" };
        let tw = painter
            .layout_no_wrap(
                label.to_string(),
                FontId::new(13.0, FontFamily::Proportional),
                Color32::WHITE,
            )
            .size()
            .x;
        let total = 18.0 + 6.0 + tw;
        let sx = play.center().x - total * 0.5;
        icons::PLAY.draw(&painter, Pos2::new(sx + 9.0, play.center().y), 18.0, pal.on_primary);
        painter.text_w(
            Pos2::new(sx + 18.0 + 6.0, play.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::new(13.0, crate::ui::md3::wf(600)),
            pal.on_primary,
        );
        if r2.clicked() {
            out.play_toggle = true;
        }

        // 下一步
        let next = Rect::from_min_size(
            Pos2::new(play.right() + 8.0, btn_y),
            Vec2::splat(TOUCH_TARGET),
        );
        let r3 = ui.interact(next, ui.id().with("rp_next"), Sense::click());
        painter.rect_stroke(next, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
        icons::NEXT.draw(&painter, next.center(), 18.0, pal.primary);
        if r3.clicked() && cur_step < max_step {
            out.seek = Some(cur_step + 1);
        }

        // 速度
        let sp = Rect::from_min_size(
            Pos2::new(next.right() + 8.0, btn_y),
            Vec2::new(48.0, btn_h),
        );
        let r4 = ui.interact(sp, ui.id().with("rp_speed"), Sense::click());
        painter.rect_stroke(sp, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
        painter.text_w(
            sp.center(),
            Align2::CENTER_CENTER,
            format!("{}×", replay.speed),
            FontId::new(13.0, crate::ui::md3::wf(700)),
            pal.primary,
        );
        if r4.clicked() {
            out.speed_cycle = true;
        }
    }

    out
}

// ============================================================================
// 内置 MD3 自定义主色选择器（对应网页版 <input type="color" id="th-color">）
// ============================================================================

const COLOR_PICKER_KEY: &str = "theme_color_picker_state";

#[derive(Clone, Copy, Debug)]
struct ColorPickerState {
    h: f32, // 0..360
    s: f32, // 0..100
    l: f32, // 15..80
}

/// 当前是否有主题自定义主色选择器处于打开状态。
pub fn is_color_picker_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<ColorPickerState>(egui::Id::new(COLOR_PICKER_KEY)).is_some())
}

/// 关闭并清理自定义主色选择器弹窗状态。
pub fn close_color_picker(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<ColorPickerState>(egui::Id::new(COLOR_PICKER_KEY)));
    crate::ui::md3::reset_enter_anim(ctx, "cp_enter");
}

fn open_color_picker(ctx: &egui::Context, rgb: [u8; 3]) {
    let (h, s, l) = theme::rgb_to_hsl(rgb);
    let l = l.clamp(15.0, 80.0);
    ctx.data_mut(|d| {
        d.insert_temp(
            egui::Id::new(COLOR_PICKER_KEY),
            ColorPickerState { h, s, l },
        );
    });
}

fn draw_color_picker_modal(
    ctx: &egui::Context,
    pal: &Palette,
    state: &mut ThemeState,
) -> bool {
    let id = egui::Id::new(COLOR_PICKER_KEY);
    let Some(mut st) = ctx.data(|d| d.get_temp::<ColorPickerState>(id)) else {
        return false;
    };

    let mut confirm = false;
    let mut cancel = false;
    ctx.input(|i| {
        if i.key_pressed(egui::Key::Escape) {
            cancel = true;
        } else if i.key_pressed(egui::Key::Enter) {
            confirm = true;
        }
    });

    let screen = crate::ui::md3::safe_content_rect(ctx);
    let pw = (screen.width() - 32.0).min(320.0);
    let ph = 344.0;
    let enter_t = crate::ui::md3::ease_out_cubic(crate::ui::md3::enter_anim_t(ctx, "cp_enter", 0.20));
    let pr = Rect::from_center_size(screen.center() + Vec2::new(0.0, 16.0 * (1.0 - enter_t)), Vec2::new(pw, ph));
    if backdrop_click_outside(ctx, "cp", pr) {
        cancel = true;
    }

    let p = crate::ui::ui_pages::ordered_painter(ctx, "cp_panel");
    p.rect_filled(pr, Rounding::same(24.0), pal.surface1);
    p.rect_stroke(pr, Rounding::same(24.0), Stroke::new(1.0_f32, pal.border));

    let ui = crate::ui::ui_pages::layer_ui_over(ctx, "cp_ui", pr);
    let left = pr.left() + 18.0;
    let inner_w = pr.width() - 36.0;
    let mut y = pr.top() + 18.0;

    let preview_col = theme::hsl_to_color32(st.h, st.s, st.l);
    let hex_str = theme::rgb_to_hex([preview_col.r(), preview_col.g(), preview_col.b()]).to_uppercase();

    p.text_w(
        Pos2::new(left, y + 12.0),
        Align2::LEFT_CENTER,
        "选择主色",
        FontId::new(16.0, crate::ui::md3::wf(700)),
        pal.on_bg,
    );
    p.text_w(
        Pos2::new(pr.right() - 18.0, y + 12.0),
        Align2::RIGHT_CENTER,
        hex_str.as_str(),
        FontId::new(13.0, crate::ui::md3::wf(700)),
        pal.primary,
    );
    y += 32.0;

    // 预览色块
    let pv_r = Rect::from_min_size(Pos2::new(left, y), Vec2::new(inner_w, 38.0));
    p.rect_filled(pv_r, Rounding::same(16.0), preview_col);
    p.rect_stroke(pv_r, Rounding::same(16.0), Stroke::new(1.0_f32, pal.border));
    y += 38.0 + 14.0;

    // 3 条滑杆：色相 H / 饱和度 S / 亮度 L
    let sliders = [
        ("色相", st.h, 0.0_f32, 360.0_f32, 0),
        ("饱和度", st.s, 0.0_f32, 100.0_f32, 1),
        ("亮度", st.l, 15.0_f32, 80.0_f32, 2),
    ];
    for (label, val, min_v, max_v, kind) in sliders {
        p.text_w(
            Pos2::new(left, y + 9.0),
            Align2::LEFT_CENTER,
            label,
            FontId::new(12.0, crate::ui::md3::wf(600)),
            pal.on_variant,
        );
        p.text_w(
            Pos2::new(pr.right() - 18.0, y + 9.0),
            Align2::RIGHT_CENTER,
            format!("{:.0}", val),
            FontId::new(12.0, crate::ui::md3::wf(600)),
            pal.on_bg,
        );
        let track = Rect::from_min_size(Pos2::new(left, y + 22.0), Vec2::new(inner_w, 10.0));
        if kind == 0 {
            let segs = 24;
            let sw = track.width() / segs as f32;
            for k in 0..segs {
                let c = theme::hsl_to_color32(k as f32 * (360.0 / segs as f32), 85.0, 52.0);
                let sr = Rect::from_min_size(Pos2::new(track.left() + k as f32 * sw, track.top()), Vec2::new(sw + 0.5, track.height()));
                let rnd = if k == 0 {
                    Rounding { nw: 5.0, sw: 5.0, ne: 0.0, se: 0.0 }
                } else if k + 1 == segs {
                    Rounding { nw: 0.0, sw: 0.0, ne: 5.0, se: 5.0 }
                } else {
                    Rounding::ZERO
                };
                p.rect_filled(sr, rnd, c);
            }
        } else {
            p.rect_filled(track, Rounding::same(999.0), pal.surface4);
            let ratio = ((val - min_v) / (max_v - min_v)).clamp(0.0, 1.0);
            p.rect_filled(
                Rect::from_min_size(track.min, Vec2::new(track.width() * ratio, track.height())),
                Rounding::same(999.0),
                preview_col,
            );
        }
        let ratio = ((val - min_v) / (max_v - min_v)).clamp(0.0, 1.0);
        let knob = Pos2::new(track.left() + track.width() * ratio, track.center().y);
        p.circle_filled(knob, 10.0, pal.surface0);
        p.circle_stroke(knob, 10.0, Stroke::new(2.0_f32, pal.primary));

        let hit = Rect::from_min_max(Pos2::new(track.left(), track.center().y - 24.0), Pos2::new(track.right(), track.center().y + 24.0));
        let resp = ui.interact(hit, ui.id().with(("cp_sl", kind)), Sense::click_and_drag());
        if resp.clicked() || resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let t = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
                let nv = min_v + t * (max_v - min_v);
                match kind {
                    0 => st.h = nv,
                    1 => st.s = nv,
                    _ => st.l = nv,
                }
            }
        }
        y += 50.0;
    }

    y += 10.0;
    let bw = (inner_w - 10.0) * 0.5;
    let cancel_r = Rect::from_min_size(Pos2::new(left, y), Vec2::new(bw, TOUCH_TARGET));
    let ok_r = Rect::from_min_size(Pos2::new(left + bw + 10.0, y), Vec2::new(bw, TOUCH_TARGET));
    let cr = ui.interact(cancel_r, ui.id().with("cp_cancel"), Sense::click());
    let okr = ui.interact(ok_r, ui.id().with("cp_ok"), Sense::click());
    p.rect_stroke(cancel_r, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
    p.text_w(cancel_r.center(), Align2::CENTER_CENTER, "取消", FontId::new(14.0, crate::ui::md3::wf(600)), pal.primary);
    p.rect_filled(ok_r, Rounding::same(999.0), pal.primary);
    p.text_w(ok_r.center(), Align2::CENTER_CENTER, "确定", FontId::new(14.0, crate::ui::md3::wf(700)), pal.on_primary);
    if cr.clicked() { cancel = true; }
    if okr.clicked() { confirm = true; }

    if cancel {
        ctx.data_mut(|d| d.remove::<ColorPickerState>(id));
        return false;
    }
    if confirm {
        let c = theme::hsl_to_color32(st.h, st.s, st.l);
        state.custom_hex = Some(theme::rgb_to_hex([c.r(), c.g(), c.b()]));
        ctx.data_mut(|d| d.remove::<ColorPickerState>(id));
        return true;
    }
    ctx.data_mut(|d| d.insert_temp(id, st));
    false
}


/// Advance touch/mouse-wheel scrolling and the post-release inertial glide.
/// Keep the last drag velocity on release: egui may clear pointer history then.
fn inertial_scroll_step(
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
        if dy.abs() > 0.1 {
            // Ignore smoothed pointer velocity unless this frame actually moved
            // vertically while dragging; otherwise a tap's hover movement can
            // be misread as a fling.
            let inst = (-dy / dt).clamp(-MAX_VEL, MAX_VEL);
            let pointer_vel = ctx.input(|i| -i.pointer.velocity().y).clamp(-MAX_VEL, MAX_VEL);
            let estimate = if pointer_vel.abs() > 1.0 {
                pointer_vel
            } else {
                inst
            };
            *vel = *vel * 0.3 + estimate * 0.7;
        } else {
            *vel = 0.0;
        }
    } else if wheel_dy.abs() > 0.01 {
        *scroll -= wheel_dy;
        *vel = 0.0;
    } else if pressed_inside {
        // Stop a glide as soon as a touch begins, before a drag is recognized.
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
mod inertial_scroll_tests {
    use super::*;

    fn drag_response(ctx: &egui::Context) -> egui::Response {
        let mut response = None;
        let raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(100.0))),
            ..Default::default()
        };
        ctx.run(raw, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                response = Some(ui.interact(
                    ui.max_rect(),
                    egui::Id::new("inertial_scroll_test"),
                    Sense::drag(),
                ));
            });
        });
        response.expect("drag response should be created")
    }

    #[test]
    fn pressing_inside_stops_the_glide_before_it_moves_content() {
        let ctx = egui::Context::default();
        let drag = drag_response(&ctx);
        let (mut scroll, mut velocity) = (50.0, 900.0);
        inertial_scroll_step(
            &ctx,
            &drag,
            0.0,
            true,
            &mut scroll,
            &mut velocity,
            200.0,
        );
        assert_eq!(scroll, 50.0);
        assert_eq!(velocity, 0.0);
    }

    #[test]
    fn reduced_motion_disables_the_glide() {
        let ctx = egui::Context::default();
        crate::ui::md3::set_reduce_motion(&ctx, true);
        let drag = drag_response(&ctx);
        let (mut scroll, mut velocity) = (50.0, 900.0);
        inertial_scroll_step(
            &ctx,
            &drag,
            0.0,
            false,
            &mut scroll,
            &mut velocity,
            200.0,
        );
        assert_eq!(scroll, 50.0);
        assert_eq!(velocity, 0.0);
    }

    #[test]
    fn glide_stops_at_the_scroll_boundary() {
        let ctx = egui::Context::default();
        let drag = drag_response(&ctx);
        let (mut scroll, mut velocity) = (199.0, 6000.0);
        inertial_scroll_step(
            &ctx,
            &drag,
            0.0,
            false,
            &mut scroll,
            &mut velocity,
            200.0,
        );
        assert_eq!(scroll, 200.0);
        assert_eq!(velocity, 0.0);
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
