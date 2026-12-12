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
    backdrop, draw_sheet, layer_ui, sheet_rect, SETTINGS_SPEC,
};
use egui::{Align2, Color32, FontFamily, FontId, Pos2, Rect, Rounding, Sense, Stroke, Vec2};

// ============================================================================
// #settings-overlay 设置面板
// ============================================================================

/// 设置面板交互结果。
#[derive(Default)]
pub struct SettingsAction {
    pub close: bool,
    pub go_home: bool,
    pub open_theme: bool,
    pub apply_custom: bool,
    pub reset_all: bool,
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
    id: impl std::hash::Hash,
    on: bool,
    pal: &Palette,
) -> bool {
    let sw_id = ui.id().with(id);
    let resp = ui.interact(sw, sw_id, Sense::click());
    let anim = ui.ctx().animate_bool_with_time(sw_id.with("md3_sw"), on, 0.18);
    if anim > 0.0 && anim < 1.0 {
        ui.ctx().request_repaint();
    }
    let track_bg = theme::mix_opaque(pal.surface4, pal.primary, anim);
    let border = theme::mix_opaque(pal.outline, pal.primary, anim);
    let knob_col = theme::mix_opaque(pal.outline, pal.on_primary, anim);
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
    let screen = ctx.screen_rect();
    let enter_t = crate::ui::md3::ease_out_cubic(crate::ui::md3::enter_anim_t(ctx, "settings_enter", 0.22));
    let bd_alpha = (140.0 * (0.45 + 0.55 * enter_t)) as u8;
    // `#settings-overlay{background:#0000008c}`
    backdrop(ctx, "settings_backdrop", Color32::from_rgba_unmultiplied(0, 0, 0, bd_alpha));
    let rect = sheet_rect(screen, &SETTINGS_SPEC).translate(Vec2::new(0.0, 16.0 * (1.0 - enter_t)));
    let painter = crate::ui::ui_pages::ordered_painter(ctx, "settings_panel");
    draw_sheet(&painter, rect, pal, &SETTINGS_SPEC, pal.surface1);

    let mut act = SettingsAction::default();
    if apply_pending_android_input(settings) {
        act.changed = true;
    }
    let ui = layer_ui(ctx, "settings_ui", rect);

    // --- .settings-header{padding:16px 20px 10px} ---
    let head_h = 59.0;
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
            Pos2::new(rect.right() - 20.0 - 32.0, rect.top() + 16.0),
            Vec2::splat(32.0),
        );
        let close_resp = ui.interact(close_r, ui.id().with("settings_close"), Sense::click());
        if close_resp.hovered() {
            painter.rect_filled(
                close_r,
                Rounding::same(999.0),
                theme::mix_opaque(pal.on_bg, Color32::TRANSPARENT, 0.08),
            );
        }
        crate::ui::md3::draw_x(&painter, close_r.center(), 5.5, 1.8, pal.on_variant);
        if close_resp.clicked() {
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

    // ---- 滚动：设置面板内容比面板高，网页版 `.settings-content{overflow:auto}` ----
    let scroll_id = egui::Id::new("settings_scroll_state");
    let (mut scroll, last_total): (f32, f32) =
        ctx.data(|d| d.get_temp(scroll_id)).unwrap_or((0.0, 0.0));
    let drag = body.interact(content_rect, body.id().with("scroll_drag"), Sense::drag());
    scroll -= drag.drag_delta().y;
    if body.rect_contains_pointer(content_rect) {
        scroll -= ctx.input(|i| i.smooth_scroll_delta.y);
    }
    let max_scroll = (last_total - content_rect.height()).max(0.0);
    scroll = scroll.clamp(0.0, max_scroll);
    let base_y = content_top - scroll;
    let mut y = base_y;
    // 画笔裁剪到内容区（左右多留一点给分组圆角）
    let clipped = painter.with_clip_rect(content_rect.expand2(Vec2::new(8.0, 0.0)));
    let p = &clipped;

    // === 返回主页按钮 ===
    // `display:flex; justify-content:center; gap:8px; width:100%; margin-bottom:12px`；首页打开设置时隐藏
    if show_home_btn {
        let br = Rect::from_min_size(
            Pos2::new(content_rect.left(), y),
            Vec2::new(inner_w, 35.0),
        );
        let resp = body.interact(br, body.id().with("go_home"), Sense::click());
        if resp.hovered() {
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
        y += 35.0 + 12.0;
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

    let mut custom_open = settings.difficulty == Difficulty::Custom;
    let custom_cells = settings.custom_rows * settings.custom_cols;
    let custom_density = if custom_cells > 0 {
        settings.custom_mines as f32 / custom_cells as f32
    } else {
        0.0
    };
    let has_density_hint = custom_cells > 0
        && (custom_density > 0.5
            || (custom_cells <= 30 && settings.custom_mines as f32 > 0.3 * custom_cells as f32));
    let cf_h = if has_density_hint { 132.0 + 38.0 } else { 132.0 };
    let mut section_h = label_h + 44.0 * 5.0 + list_gap;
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
        Vec2::new(inner_w - 24.0, 44.0 * 5.0),
    );
    p.rect_filled(list_rect, Rounding::same(18.0), pal.surface3);
    p.rect_stroke(
        list_rect,
        Rounding::same(18.0),
        Stroke::new(1.0_f32, theme::mix_opaque(pal.border, pal.surface3, 0.55)),
    );
    for (i, (title, sub, d)) in diff_items.iter().enumerate() {
        let ir = Rect::from_min_size(
            Pos2::new(list_rect.left(), list_rect.top() + i as f32 * 44.0),
            Vec2::new(list_rect.width(), 44.0),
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
        } else if resp.hovered() {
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
            FontId::new(10.0, crate::ui::md3::wf(500)),
            sub_fg,
        );
        if resp.clicked() {
            settings.difficulty = *d;
            custom_open = *d == Difficulty::Custom;
            act.changed = true;
        }
    }

    // 自定义字段
    if custom_open {
        let cf_rect = Rect::from_min_size(
            Pos2::new(content_rect.left() + 12.0, y + label_h + 44.0 * 5.0 + 12.0),
            Vec2::new(inner_w - 24.0, cf_h),
        );
        p.rect_filled(
            cf_rect,
            Rounding::same(20.0),
            theme::mix_opaque(pal.surface3, pal.surface2, 0.82),
        );
        // `.custom-form{grid-template-columns:repeat(3,1fr); gap:8px}`
        let field_gap = 8.0;
        let field_w = (cf_rect.width() - 20.0 - field_gap * 2.0) / 3.0;
        let max_mines = (settings.custom_rows * settings.custom_cols).saturating_sub(9).max(1);
        let mine_lbl = format!("雷(最多 {})", max_mines);
        let labels = ["行", "列", mine_lbl.as_str()];
        let mut vals = [
            settings.custom_rows,
            settings.custom_cols,
            settings.custom_mines,
        ];
        let bounds = [(5usize, 100usize), (5, 100), (1, max_mines)];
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
                Vec2::new(field_w, 37.0),
            );
            let field = match i {
                0 => crate::platform::android_input::NumberField::CustomRows,
                1 => crate::platform::android_input::NumberField::CustomCols,
                _ => crate::platform::android_input::NumberField::CustomMines,
            };
            let dialog_title = match i {
                0 => "自定义行数（5 ~ 100）".to_string(),
                1 => "自定义列数（5 ~ 100）".to_string(),
                _ => format!("自定义雷数（1 ~ {}）", max_mines),
            };
            if draw_number_input_box(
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
                |raw| {
                    if let Ok(v) = raw.trim().parse::<usize>() {
                        let nv = v.clamp(bounds[i].0, bounds[i].1);
                        if nv != vals[i] {
                            vals[i] = nv;
                            return true;
                        }
                    }
                    false
                },
            ) {
                act.changed = true;
            }
        }
        settings.custom_rows = vals[0];
        settings.custom_cols = vals[1];
        settings.custom_mines = vals[2];

        // `.density-hint` —— 对应网页版 `updateDensityHint()`：
        //   ratio > 0.5                       → `.error`（mine-bg / mine-fg）「雷密度 N%，过高」
        //   cells <= 30 且 mines > 0.3*cells  → `.warn`（warn-soft）「格子较少（N格），建议降低雷数」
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
                format!("雷密度 {}%，过高", (ratio * 100.0).round() as i32),
                pal.mine_bg,
                pal.mine_fg,
            ))
        } else if cells <= 30 && settings.custom_mines as f32 > 0.3 * cells as f32 {
            Some((
                format!("格子较少（{}格），建议降低雷数", cells),
                pal.warn_soft,
                theme::mix_opaque(pal.warn, pal.on_bg, 0.5),
            ))
        } else {
            None
        };
        if let Some((msg, bg, fg)) = hint {
            let hr = Rect::from_min_size(
                Pos2::new(cf_rect.left() + 10.0, cf_rect.top() + 10.0 + 68.0),
                Vec2::new(cf_rect.width() - 20.0, 28.0),
            );
            p.rect_filled(hr, Rounding::same(14.0), bg);
            p.text_w(
                Pos2::new(hr.left() + 10.0, hr.center().y),
                Align2::LEFT_CENTER,
                msg,
                FontId::new(12.0, crate::ui::md3::wf(400)),
                fg,
            );
        }

        // `#btn-apply-custom{width:100%; padding:11px 16px; border-radius:999px;
        //   background:var(--accent); color:var(--onp); font-size:14px/700}`
        let ar = Rect::from_min_size(
            Pos2::new(cf_rect.left() + 10.0, cf_rect.bottom() - 10.0 - 42.0),
            Vec2::new(cf_rect.width() - 20.0, 42.0),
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
    let rule_h = label_h + 45.0 + 12.0 + 63.0 + 10.0
        + if settings.mode == GameMode::NoGuess {
            54.0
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
            Vec2::new(inner_w - 24.0, 45.0), // 35 + padding 4×2 + border 1×2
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
            Pos2::new(content_rect.left() + 12.0, y + label_h + 57.0),
            Vec2::new(inner_w - 24.0, 63.0),
        );
        p.rect_filled(rr, Rounding::same(20.0), pal.surface3);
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
            Pos2::new(rr.left() + 10.0, rr.top() + 43.0),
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
                Pos2::new(rr.left(), track.top() - 12.0),
                Pos2::new(rr.right(), track.bottom() + 12.0),
            ),
            body.id().with("longpress_slider"),
            Sense::click_and_drag(),
        );
        if let Some(pos) = resp.interact_pointer_pos() {
            if resp.dragged() || resp.clicked() {
                let t = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
                let v = 100.0 + t * 900.0;
                settings.long_press_delay_ms = ((v / 50.0).round() * 50.0) as u64;
                act.changed = true;
            }
        }
    }

    // 无猜生成时限（点击调起系统数字键盘 / 桌面行内编辑）
    if settings.mode == GameMode::NoGuess {
        let nr = Rect::from_min_size(
            Pos2::new(content_rect.left() + 12.0, y + label_h + 48.0 + 84.0),
            Vec2::new(inner_w - 24.0, 44.0),
        );
        p.rect_filled(nr, Rounding::same(20.0), pal.surface3);
        p.text_w(
            Pos2::new(nr.left() + 10.0, nr.center().y),
            Align2::LEFT_CENTER,
            "生成时限",
            FontId::new(13.0, crate::ui::md3::wf(700)),
            pal.on_bg,
        );
        let box_r = Rect::from_min_size(
            Pos2::new(nr.right() - 10.0 - 84.0, nr.center().y - 16.0),
            Vec2::new(84.0, 32.0),
        );
        let init_str = format!("{:.1}", settings.noguess_time_seconds);
        let disp_str = format!("{:.1} 秒", settings.noguess_time_seconds);
        if draw_number_input_box(
            ctx,
            &mut body,
            p,
            pal,
            box_r,
            crate::platform::android_input::NumberField::NoGuessTime,
            "无猜生成时限（0.1 ~ 30.0 秒）",
            &disp_str,
            &init_str,
            pal.primary,
            true,
            |raw| {
                if let Ok(v) = raw.trim().parse::<f32>() {
                    if v.is_finite() {
                        let nv = ((v.clamp(0.1, 30.0)) * 10.0).round() / 10.0;
                        if (nv - settings.noguess_time_seconds).abs() > 1e-4 {
                            settings.noguess_time_seconds = nv;
                            return true;
                        }
                    }
                }
                false
            },
        ) {
            act.changed = true;
        }
    }
    y += rule_h + section_gap;

    // === 区块 3：偏好 ===
    let pref_h = label_h + 54.0 + 51.0 * 4.0;
    let sec3 = Rect::from_min_size(Pos2::new(content_rect.left(), y), Vec2::new(inner_w, pref_h));
    p.rect_filled(sec3, Rounding::same(24.0), pal.surface2);
    draw_section_header(p, content_rect.left(), y, "偏好", pal);

    // `.toggle-row`：整宽，首行 54px（含“打开”按钮），其余 51px（32px 开关 + 上下 9.5 + 1px 分隔线）
    let toggle_list = Rect::from_min_size(
        Pos2::new(content_rect.left(), y + label_h),
        Vec2::new(inner_w, 54.0 + 51.0 * 4.0),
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
            Pos2::new(tr.right() - 16.0 - 52.0, tr.center().y - 17.5),
            Vec2::new(52.0, 35.0),
        );
        let resp = body.interact(br, body.id().with("open_theme"), Sense::click());
        if resp.hovered() {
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

    // 行 1..4：开关
    let is_fullscreen = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
    let mut toggle_states = [
        pal.dark,
        settings.sound_enabled,
        settings.question_mark_enabled,
        is_fullscreen,
    ];
    let toggle_labels = ["深色模式", "音效与震动反馈", "问号标记", "全屏显示"];
    for i in 0..4 {
        let label = toggle_labels[i];
        let on = toggle_states[i];
        let tr = Rect::from_min_size(
            Pos2::new(toggle_list.left(), toggle_list.top() + 54.0 + i as f32 * 51.0),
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
        if draw_md3_switch(&body, p, sw, ("toggle", i), on, pal) {
            toggle_states[i] = !on;
            match i {
                0 => {
                    theme_state.appearance = if toggle_states[0] {
                        AppearanceMode::Dark
                    } else {
                        AppearanceMode::Light
                    };
                }
                1 => settings.sound_enabled = toggle_states[1],
                2 => settings.question_mark_enabled = toggle_states[2],
                3 => ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(toggle_states[3])),
                _ => {}
            }
            act.changed = true;
        }
        if i < 3 {
            p.hline(
                tr.x_range(),
                tr.bottom() - 0.5,
                Stroke::new(1.0_f32, theme::mix_opaque(pal.border, pal.surface2, 0.45)),
            );
        }
    }
    y += pref_h + section_gap;

    // === 区块 4：操作 ===
    let op_h = label_h + 40.0 + 12.0;
    let sec4 = Rect::from_min_size(Pos2::new(content_rect.left(), y), Vec2::new(inner_w, op_h));
    p.rect_filled(sec4, Rounding::same(24.0), pal.surface2);
    draw_section_header(p, content_rect.left(), y, "操作", pal);
    {
        let sr = Rect::from_min_size(
            Pos2::new(content_rect.left() + 12.0, y + label_h),
            Vec2::new(inner_w - 24.0, 40.0),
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

    // === 区块 5：其他（重置）===
    let other_h = label_h + 35.0 + 14.0;
    let sec5 = Rect::from_min_size(Pos2::new(content_rect.left(), y), Vec2::new(inner_w, other_h));
    p.rect_filled(sec5, Rounding::same(24.0), pal.surface2);
    draw_section_header(p, content_rect.left(), y, "其他", pal);
    {
        // `color:var(--err); border-color:var(--err)` 全宽按钮
        let br = Rect::from_min_size(
            Pos2::new(content_rect.left() + 16.0, y + label_h),
            Vec2::new(inner_w - 32.0, 35.0),
        );
        let resp = body.interact(br, body.id().with("reset_settings"), Sense::click());
        if resp.hovered() {
            p.rect_filled(
                br,
                Rounding::same(999.0),
                theme::mix_opaque(pal.error, Color32::TRANSPARENT, 0.08),
            );
        }
        p.rect_stroke(br, Rounding::same(999.0), Stroke::new(1.0_f32, pal.error));
        p.text_w(
            br.center(),
            Align2::CENTER_CENTER,
            "重置所有设置",
            FontId::new(13.0, crate::ui::md3::wf(600)),
            pal.error,
        );
        if resp.clicked() {
            act.reset_all = true;
        }
    }
    let total = (y + other_h) - base_y + 16.0;
    ctx.data_mut(|d| d.insert_temp(scroll_id, (scroll, total)));
    act
}

// ============================================================================
// 系统数字输入（Android 调起原生软键盘对话框 / 桌面端行内 TextEdit）
// ============================================================================

#[cfg(not(target_os = "android"))]
#[derive(Clone, Debug)]
struct DesktopNumberEdit {
    field: crate::platform::android_input::NumberField,
    buf: String,
    just_opened: bool,
}

#[cfg(not(target_os = "android"))]
const DESKTOP_EDIT_KEY: &str = "settings_desktop_number_edit";

fn apply_pending_android_input(settings: &mut Settings) -> bool {
    let Some((field, raw)) = crate::platform::android_input::take_pending_input() else {
        return false;
    };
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
fn draw_number_input_box<F>(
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
    mut on_commit: F,
) -> bool
where
    F: FnMut(&str) -> bool,
{
    #[cfg(not(target_os = "android"))]
    {
        let edit_id = egui::Id::new(DESKTOP_EDIT_KEY);
        let editing = ctx.data(|d| {
            d.get_temp::<DesktopNumberEdit>(edit_id)
                .filter(|st| st.field == field)
        });
        if let Some(mut st) = editing {
            p.rect_filled(rect, Rounding::same(14.0), pal.surface0);
            p.rect_stroke(rect, Rounding::same(14.0), Stroke::new(1.5_f32, pal.primary));
            let mut edit_ui = body.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect.shrink2(Vec2::new(6.0, 4.0)))
                    .layout(egui::Layout::centered_and_justified(egui::Direction::LeftToRight)),
            );
            let te_id = edit_ui.id().with(("desktop_te", field as i32));
            let resp = edit_ui.add(
                egui::TextEdit::singleline(&mut st.buf)
                    .id(te_id)
                    .horizontal_align(egui::Align::Center)
                    .font(FontId::new(14.0, crate::ui::md3::wf(700)))
                    .text_color(text_color)
                    .frame(false),
            );
            if st.just_opened {
                resp.request_focus();
                st.just_opened = false;
            }
            let enter = ctx.input(|i| i.key_pressed(egui::Key::Enter));
            let esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
            if esc {
                ctx.data_mut(|d| d.remove::<DesktopNumberEdit>(edit_id));
                return false;
            }
            if enter || resp.lost_focus() {
                let changed = on_commit(&st.buf);
                ctx.data_mut(|d| d.remove::<DesktopNumberEdit>(edit_id));
                return changed;
            }
            ctx.data_mut(|d| d.insert_temp(edit_id, st));
            return false;
        }
    }

    p.rect_filled(rect, Rounding::same(14.0), pal.surface0);
    p.rect_stroke(rect, Rounding::same(14.0), Stroke::new(1.0_f32, pal.border));
    p.text_w(
        rect.center(),
        Align2::CENTER_CENTER,
        display_text,
        FontId::new(14.0, crate::ui::md3::wf(700)),
        text_color,
    );
    let resp = body.interact(rect, body.id().with(("num_input", field as i32)), Sense::click());
    if resp.clicked() {
        #[cfg(target_os = "android")]
        {
            let _ = &mut on_commit;
            crate::platform::android_input::open_number_input(
                ctx,
                field,
                dialog_title,
                initial_text,
                allow_decimal,
            );
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = (dialog_title, allow_decimal);
            ctx.data_mut(|d| {
                d.insert_temp(
                    egui::Id::new(DESKTOP_EDIT_KEY),
                    DesktopNumberEdit {
                        field,
                        buf: initial_text.to_string(),
                        just_opened: true,
                    },
                );
            });
        }
    }
    false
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
    let back = false;
    crate::ui::ui_pages::draw_sub_shell(ctx, pal, "成就", |ui, p, left, top| {
        let content_w = ui.max_rect().width();
        let mut y = top;

        let unlocked = ACHIEVEMENTS
            .iter()
            .filter(|a| meta.ach.contains_key(a.name))
            .count();
        // `<p class="sub-sum">已解锁 X / Y，共 Z 局，赢 W 局</p>`
        p.text_w(
            Pos2::new(left + 4.0, y + 9.5),
            Align2::LEFT_CENTER,
            format!(
                "已解锁 {} / {}，共 {} 局，赢 {} 局",
                unlocked,
                ACHIEVEMENTS.len(),
                meta.played,
                meta.wins
            ),
            FontId::new(13.0, crate::ui::md3::wf(400)),
            pal.on_variant,
        );
        y += 19.0 + 14.0;

        // `.ach{display:flex; gap:14px; padding:14px 16px; border-radius:20px;
        //   background:var(--s3)}`，未解锁 `opacity:.6`
        for (i, def) in ACHIEVEMENTS.iter().enumerate() {
            let ok = meta.ach.contains_key(def.name);
            let (_, cur) = achievement_progress(i, meta);
            let has_bar = !ok && def.target.is_some();
            let h = if has_bar { 96.0 } else { 72.0 };
            let r = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, h));
            // 未解锁整体 `opacity:.6`
            let dim = |c: Color32| if ok { c } else { theme::mix_color(c, pal.bg, 0.6) };
            p.rect_filled(r, Rounding::same(20.0), dim(pal.surface3));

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
            p.rect_filled(ic, Rounding::same(14.0), dim(ic_bg));
            let icon = if ok { &icons::CUP } else { &icons::TROPHY_LOCKED };
            icon.draw(p, ic.center(), 22.0, dim(ic_fg));

            let tx = ic.right() + 14.0;
            let (ty, dy) = if has_bar { (24.5, 47.5) } else { (25.0, 48.0) };
            p.text_w(
                Pos2::new(tx, r.top() + ty),
                Align2::LEFT_CENTER,
                def.name,
                FontId::new(15.0, crate::ui::md3::wf(600)),
                dim(pal.on_bg),
            );
            p.text_w(
                Pos2::new(tx, r.top() + dy),
                Align2::LEFT_CENTER,
                def.desc,
                FontId::new(12.5, crate::ui::md3::wf(400)),
                dim(pal.on_variant),
            );
            if let (true, Some(target)) = (has_bar, def.target) {
                // `.bar{height:4px; border-radius:2px; background:var(--s4)}`
                let br = Rect::from_min_size(
                    Pos2::new(tx, r.top() + 60.0),
                    Vec2::new(r.right() - tx - 16.0, 4.0),
                );
                p.rect_filled(br, Rounding::same(2.0), dim(pal.surface4));
                let ratio = (cur as f32 / target as f32).clamp(0.0, 1.0);
                p.rect_filled(
                    Rect::from_min_size(br.min, Vec2::new(br.width() * ratio, 4.0)),
                    Rounding::same(2.0),
                    dim(pal.primary),
                );
                p.text_w(
                    Pos2::new(tx, r.top() + 74.5),
                    Align2::LEFT_CENTER,
                    format!("{}/{}", cur.min(target), target),
                    FontId::new(11.0, crate::ui::md3::wf(400)),
                    dim(pal.on_variant),
                );
            }
            y += h + 10.0;
        }
    });
    back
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
            p.text_w(
                Pos2::new(left + 4.0, y + 9.5),
                Align2::LEFT_CENTER,
                format!(
                    "已通过 {} / {} 关，用了提示的对局不计入",
                    camp_done,
                    CAMPAIGN_LEVELS.len()
                ),
                FontId::new(13.0, crate::ui::md3::wf(400)),
                pal.on_variant,
            );
            y += 19.0 + 14.0;

            // `.lv-grid{grid-template-columns:repeat(4,1fr); gap:10px}`
            let cols = 4;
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
                    FontId::new(11.0, crate::ui::md3::wf(500)),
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
                let sr = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 42.0));
                let act = if matches!(*tab, StatsTab::Summary) { 0 } else { 1 };
                if let Some(i) = crate::ui::ui_pages::outline_seg(ui, p, pal, sr, &["统计", "历史"], act, false, "stats_tab") {
                    *tab = if i == 0 { StatsTab::Summary } else { StatsTab::History };
                }
            }
            y += 42.0 + 10.0;

            match *tab {
                StatsTab::Summary => {
                    for (title, pair, best) in [
                        ("传统模式", &meta.mp_t, &meta.best),
                        ("无猜模式", &meta.mp_n, &meta.best_ng),
                    ] {
                        // `.st-card{padding:14px 16px; border-radius:20px; background:var(--s3)}`
                        let cr =
                            Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 139.0));
                        p.rect_filled(cr, Rounding::same(20.0), pal.surface3);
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
                            p.rect_filled(br, Rounding::same(12.0), pal.surface4);
                            p.text_w(
                                Pos2::new(br.center().x, br.top() + 16.0),
                                Align2::CENTER_CENTER,
                                *label,
                                FontId::new(11.5, crate::ui::md3::wf(400)),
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
                        let sr = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 42.0));
                        let opts = [HistFilter::All, HistFilter::Traditional, HistFilter::NoGuess];
                        let act = opts.iter().position(|f| *f == *filter).unwrap_or(0);
                        if let Some(i) = crate::ui::ui_pages::outline_seg(ui, p, pal, sr, &["全部", "传统", "无猜"], act, false, "hist_filter") {
                            *filter = opts[i];
                        }
                    }
                    y += 42.0 + 10.0;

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
                        // `.hs-row{padding:12px 14px; border-radius:18px; background:var(--s3)}`
                        let r = Rect::from_min_size(
                            Pos2::new(left, y),
                            Vec2::new(content_w, 64.0),
                        );
                        p.rect_filled(r, Rounding::same(18.0), pal.surface3);
                        // `.hs-badge{width:34px; height:34px; border-radius:11px;
                        //   background:var(--p); color:var(--onp)}`
                        let badge = Rect::from_min_size(
                            Pos2::new(r.left() + 14.0, r.center().y - 17.0),
                            Vec2::splat(34.0),
                        );
                        let (bb, bf) = if e.w {
                            (pal.primary, pal.on_primary)
                        } else {
                            (pal.error_container, pal.on_error_container)
                        };
                        p.rect_filled(badge, Rounding::same(11.0), bb);
                        p.text_w(
                            badge.center(),
                            Align2::CENTER_CENTER,
                            if e.w { "胜" } else { "负" },
                            FontId::new(13.0, crate::ui::md3::wf(700)),
                            bf,
                        );
                        let tx = badge.right() + 12.0;
                        let size_tag = if e.d == Difficulty::Custom {
                            format!(" {}×{}", e.r, e.c)
                        } else {
                            String::new()
                        };
                        let mode_tag = if e.m == "n" { "无猜" } else { "传统" };
                        p.text_w(
                            Pos2::new(tx, r.top() + 21.0),
                            Align2::LEFT_CENTER,
                            format!("{}{} · {}", e.d.display_name(), size_tag, mode_tag),
                            FontId::new(14.0, crate::ui::md3::wf(600)),
                            pal.on_bg,
                        );
                        let mut sub = date_label(e.t);
                        if e.x {
                            sub.push_str(" · 辅助");
                        }
                        if e.f {
                            sub.push_str(" · 回退");
                        }
                        p.text_w(
                            Pos2::new(tx, r.top() + 43.0),
                            Align2::LEFT_CENTER,
                            sub,
                            FontId::new(12.0, crate::ui::md3::wf(400)),
                            pal.on_variant,
                        );
                        // 回放按钮在最右 36×36，时间在其左侧（gap 12px）
                        let tw = p
                            .layout_no_wrap(
                                fmt_ms(e.ms),
                                FontId::new(14.0, FontFamily::Proportional),
                                Color32::WHITE,
                            )
                            .size()
                            .x;
                        let time_right = if e.rp.is_some() {
                            let pr = Rect::from_min_size(
                                Pos2::new(r.right() - 14.0 - 36.0, r.center().y - 18.0),
                                Vec2::splat(36.0),
                            );
                            let resp =
                                ui.interact(pr, ui.id().with(("hist_rp", idx)), Sense::click());
                            p.rect_stroke(
                                pr,
                                Rounding::same(999.0),
                                Stroke::new(1.0_f32, pal.outline),
                            );
                            icons::PLAY.draw(p, pr.center(), 18.0, pal.primary);
                            if resp.clicked() {
                                out.open_replay = Some(idx);
                            }
                            pr.left() - 12.0
                        } else {
                            r.right() - 14.0
                        };
                        p.text_w(
                            Pos2::new(time_right - tw, r.center().y),
                            Align2::LEFT_CENTER,
                            fmt_ms(e.ms),
                            FontId::new(14.0, crate::ui::md3::wf(700)),
                            pal.on_bg,
                        );
                        y += 64.0 + 10.0;
                    }
                    if shown == 0 {
                        p.text_w(
                            Pos2::new(left + 4.0, y + 8.0),
                            Align2::LEFT_CENTER,
                            "还没有记录",
                            FontId::new(13.0, crate::ui::md3::wf(400)),
                            pal.on_variant,
                        );
                        y += 24.0;
                    }
                    if !meta.hist.is_empty() {
                        y += 4.0;
                        let br = Rect::from_min_size(
                            Pos2::new(left, y),
                            Vec2::new(content_w, 35.0),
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
                p.rect_filled(cr, Rounding::same(20.0), pal.surface1);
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
                            p.rect_filled(cell, Rounding::same(6.0), pal.hidden);
                        }
                        "F" => {
                            // `.dg .c{background:var(--s0)}` + 旗帜图标 `color:var(--flag)`
                            p.rect_filled(cell, Rounding::same(6.0), pal.surface0);
                            icons::FLAG.draw(p, cell.center(), 18.0, pal.flag);
                        }
                        n => {
                            p.rect_filled(cell, Rounding::same(6.0), pal.surface0);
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
                let sr = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 42.0));
                let opts = [AppearanceMode::Auto, AppearanceMode::Light, AppearanceMode::Dark];
                let act = opts.iter().position(|m| *m == state.appearance).unwrap_or(0);
                if let Some(i) = crate::ui::ui_pages::outline_seg(ui, p, pal, sr, &["跟随系统", "浅色", "深色"], act, false, "appear") {
                    state.appearance = opts[i];
                    out.changed = true;
                }
            }
            y += 42.0;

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
                    } else if resp.hovered() {
                        pal.surface4
                    } else {
                        pal.surface1
                    };
                    p.rect_filled(cr, Rounding::same(18.0), bg);
                    if active {
                        p.rect_stroke(
                            cr,
                            Rounding::same(18.0),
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
                    Vec2::new(56.0, 44.0),
                );
                let cur_hex = state
                    .custom_hex
                    .clone()
                    .unwrap_or_else(|| crate::ui::theme::active_hex(state).to_string());
                let rgb = crate::ui::theme::parse_hex(&cur_hex).unwrap_or([103, 80, 164]);
                p.rect_filled(
                    sw_rect,
                    Rounding::same(12.0),
                    Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                );
                p.rect_stroke(sw_rect, Rounding::same(12.0), Stroke::new(2.0_f32, pal.border));
                let sw_resp = ui.interact(sw_rect, ui.id().with("th_color_swatch"), Sense::click());
                if sw_resp.clicked() {
                    open_color_picker(ctx, rgb);
                }

                let rand_r = Rect::from_min_size(
                    Pos2::new(sw_rect.right() + 12.0, y + 4.5),
                    Vec2::new(78.0, 35.0),
                );
                let resp = ui.interact(rand_r, ui.id().with("rand_color"), Sense::click());
                if resp.hovered() {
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
                    "选个颜色，整套界面会跟着变".to_string()
                };
                p.text_w(
                    Pos2::new(rand_r.right() + 12.0, y + 22.0),
                    Align2::LEFT_CENTER,
                    hint,
                    FontId::new(12.0, crate::ui::md3::wf(400)),
                    pal.on_variant,
                );
            }
            y += 44.0;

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
                    "纯黑背景（OLED 更省电）",
                    FontId::new(14.0, crate::ui::md3::wf(600)),
                    pal.on_bg,
                );
                let sw = Rect::from_min_size(
                    Pos2::new(tr.right() - 16.0 - 52.0, tr.center().y - 16.0),
                    Vec2::new(52.0, 32.0),
                );
                if draw_md3_switch(ui, p, sw, "amoled", state.amoled, pal) {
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
                let sr = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 42.0));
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
            y += 42.0;

            // `.btn#th-reset{margin-top:20px; width:100%}`
            y += 20.0;
            {
                let br = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 35.0));
                let resp = ui.interact(br, ui.id().with("th_reset"), Sense::click());
                if resp.hovered() {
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

/// 绘制回放页。
pub fn draw_replay(
    ctx: &egui::Context,
    pal: &Palette,
    replay: &mut ReplayPlayer,
) -> ReplayResult {
    let screen = ctx.screen_rect();
    let mut out = ReplayResult::default();
    let painter = crate::ui::ui_pages::ordered_painter(ctx, "rp_layer");
    painter.rect_filled(screen, Rounding::ZERO, pal.bg);

    let mut ui = layer_ui(ctx, "rp_ui", screen);

    // --- `#rp-bar{min-height:56px; padding:8px 14px; background:var(--s1);
    //   border-bottom:1px solid var(--border); box-shadow:0 1px 2px #0000000f}` ---
    let bar_h = 56.0;
    let bar = Rect::from_min_size(screen.min, Vec2::new(screen.width(), bar_h));
    painter.rect_filled(bar, Rounding::ZERO, pal.surface1);
    painter.hline(
        bar.x_range(),
        bar.bottom() - 0.5,
        Stroke::new(1.0_f32, pal.border),
    );

    // 返回按钮 36×34
    let back_r = Rect::from_min_size(
        Pos2::new(bar.left() + 14.0, bar.center().y - 17.0),
        Vec2::new(36.0, 34.0),
    );
    let resp = ui.interact(back_r, ui.id().with("rp_back"), Sense::click());
    painter.rect_stroke(back_r, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
    icons::BACK.draw(&painter, back_r.center(), 18.0, pal.primary);
    if resp.clicked() {
        out.back = true;
    }

    // 三个统计项
    {
        let stats_left = back_r.right() + 8.0;
        let reset_w = 36.0;
        let stats_right = bar.right() - 14.0 - reset_w - 8.0;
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
                Pos2::new(x, bar.top() + 8.0),
                Vec2::new(w, 40.0),
            );
            painter.rect_filled(r, Rounding::same(12.0), pal.surface2);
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
                FontId::new(10.0, crate::ui::md3::wf(400)),
                pal.on_variant,
            );
            x += w + gap;
        }

        // 重置视角按钮
        let rr = Rect::from_min_size(
            Pos2::new(stats_right + 8.0, bar.center().y - 17.0),
            Vec2::new(36.0, 34.0),
        );
        let resp = ui.interact(rr, ui.id().with("rp_reset"), Sense::click());
        painter.rect_stroke(rr, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
        stroke_icons::RESET_VIEW.draw(&painter, rr.center(), 16.0, pal.primary);
        if resp.clicked() {
            out.reset_view = true;
        }
    }

    // --- 棋盘区（.rp-board-scroll）---
    let dock_h = 110.0;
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
    if board_resp.dragged() {
        replay.offset += board_resp.drag_delta();
    }
    let scroll = ctx.input(|i| i.raw_scroll_delta.y);
    if scroll.abs() > 0.1 && board_resp.hovered() {
        let f = if scroll > 0.0 { 1.14 } else { 0.88 };
        replay.scale = (replay.scale * f).clamp(0.5, 5.0);
    }
    if board_resp.double_clicked() {
        out.reset_view = true;
    }
    let (_, repaint) = crate::ui::renderer::render_replay_board(
        &mut ui,
        board_area,
        replay,
        pal,
        std::time::Instant::now(),
    );
    if repaint {
        ctx.request_repaint();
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
        Pos2::new(dock.left() + 14.0, dock.top() + 40.0),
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
            Pos2::new(dock.left() + 14.0, range.top() - 12.0),
            Pos2::new(dock.right() - 14.0, range.bottom() + 12.0),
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
        let btn_h = 42.0;
        let btn_y = dock.top() + 58.0;

        // 上一步 42×42
        let prev = Rect::from_min_size(Pos2::new(cx0, btn_y), Vec2::splat(42.0));
        let r1 = ui.interact(prev, ui.id().with("rp_prev"), Sense::click());
        painter.rect_stroke(prev, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
        icons::SKIP.draw(&painter, prev.center(), 18.0, pal.primary);
        if r1.clicked() && cur_step > 0 {
            out.seek = Some(cur_step - 1);
        }

        // 播放/暂停（flex:1，速度按钮宽 48）
        let play_w = ctrl_w - 42.0 * 2.0 - 48.0 - 8.0 * 3.0;
        let play = Rect::from_min_size(
            Pos2::new(prev.right() + 8.0, btn_y),
            Vec2::new(play_w.max(72.0), btn_h),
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
            Vec2::splat(42.0),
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

    let screen = ctx.screen_rect();
    let pw = (screen.width() - 32.0).min(320.0);
    let ph = 312.0;
    let pr = Rect::from_center_size(screen.center(), Vec2::new(pw, ph));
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
    p.rect_filled(pv_r, Rounding::same(14.0), preview_col);
    p.rect_stroke(pv_r, Rounding::same(14.0), Stroke::new(1.0_f32, pal.border));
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

        let hit = Rect::from_min_max(Pos2::new(track.left(), track.top() - 10.0), Pos2::new(track.right(), track.bottom() + 10.0));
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
        y += 44.0;
    }

    y += 10.0;
    let bw = (inner_w - 10.0) * 0.5;
    let cancel_r = Rect::from_min_size(Pos2::new(left, y), Vec2::new(bw, 40.0));
    let ok_r = Rect::from_min_size(Pos2::new(left + bw + 10.0, y), Vec2::new(bw, 40.0));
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
