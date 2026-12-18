//! 设置面板主界面与内置 MD3 数字小键盘弹窗。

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
use super::{
    backdrop_click_outside, draw_md3_switch, draw_section_header, inertial_scroll_step,
    ImportApplyMode, PendingImportPayload, SettingsAction,
};
use super::data::{draw_data_import_confirm_modal, draw_data_import_modal, open_data_import_modal};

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

    // ---- 滚动：带惯性阻尼衰减，松手后平滑减速 ----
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
    let modal_blocking = is_number_keypad_open(ctx) || super::data::is_data_import_modal_open(ctx);
    if !modal_blocking {
        inertial_scroll_step(ctx, &drag, wheel_dy, pressed_inside, &mut scroll, &mut vel, max_scroll);
    } else {
        vel = 0.0;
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

    let audio_row_count = 3usize;
    let pref_h = label_h + 54.0 + 51.0 * (1 + bool_row_count + audio_row_count) as f32;
    let sec3 = Rect::from_min_size(Pos2::new(content_rect.left(), y), Vec2::new(inner_w, pref_h));
    p.rect_filled(sec3, Rounding::same(24.0), pal.surface2);
    draw_section_header(p, content_rect.left(), y, "偏好", pal);

    // `.toggle-row`：整宽，首行 54px（含“打开”按钮），其余 51px（外观三态 + 开关 + 音效包/环境音）
    let toggle_list = Rect::from_min_size(
        Pos2::new(content_rect.left(), y + label_h),
        Vec2::new(inner_w, 54.0 + 51.0 * (1 + bool_row_count + audio_row_count) as f32),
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
        p.hline(
            tr.x_range(),
            tr.bottom() - 0.5,
            Stroke::new(1.0_f32, theme::mix_opaque(pal.border, pal.surface2, 0.45)),
        );
    }

    // 音效包切换（引用 assets/audio/{mechanical,electronic,soft,wooden}/*.ogg）
    {
        let tr = Rect::from_min_size(
            Pos2::new(
                toggle_list.left(),
                toggle_list.top() + 54.0 + (1 + bool_row_count) as f32 * 51.0,
            ),
            Vec2::new(toggle_list.width(), 51.0),
        );
        p.text_w(
            Pos2::new(tr.left() + 16.0, tr.center().y),
            Align2::LEFT_CENTER,
            "音效包",
            FontId::new(14.0, crate::ui::md3::wf(600)),
            pal.on_bg,
        );
        let opts: [(&str, &str); 4] = [
            ("mechanical", "机械"),
            ("electronic", "电子"),
            ("soft", "柔和"),
            ("wooden", "木质"),
        ];
        let seg_w = (tr.width() - 104.0).clamp(156.0, 224.0);
        let sr = Rect::from_min_size(
            Pos2::new(tr.right() - 12.0 - seg_w, tr.center().y - 16.0),
            Vec2::new(seg_w, 32.0),
        );
        p.rect_filled(sr, Rounding::same(999.0), pal.surface3);
        let each = (sr.width() - 4.0) / opts.len() as f32;
        for (i, (id, lbl)) in opts.iter().enumerate() {
            let br = Rect::from_min_size(
                Pos2::new(sr.left() + 2.0 + i as f32 * each, sr.top() + 2.0),
                Vec2::new(each, sr.height() - 4.0),
            );
            let sel = settings.sfx_pack == *id;
            if sel {
                p.rect_filled(br, Rounding::same(999.0), pal.primary_container);
            }
            p.text_w(
                br.center(),
                Align2::CENTER_CENTER,
                *lbl,
                FontId::new(11.5, crate::ui::md3::wf(if sel { 700 } else { 500 })),
                if sel { pal.primary } else { pal.on_variant },
            );
            if body.interact(br, body.id().with(("sfx_pack", *id)), Sense::click()).clicked() {
                settings.sfx_pack = (*id).to_string();
                act.changed = true;
            }
        }
        p.hline(
            tr.x_range(),
            tr.bottom() - 0.5,
            Stroke::new(1.0_f32, theme::mix_opaque(pal.border, pal.surface2, 0.45)),
        );
    }

    // 环境音切换（引用 assets/audio/bgm/{minimal_piano,rain_loop}.opus）
    {
        let tr = Rect::from_min_size(
            Pos2::new(
                toggle_list.left(),
                toggle_list.top() + 54.0 + (2 + bool_row_count) as f32 * 51.0,
            ),
            Vec2::new(toggle_list.width(), 51.0),
        );
        p.text_w(
            Pos2::new(tr.left() + 16.0, tr.center().y),
            Align2::LEFT_CENTER,
            "环境音",
            FontId::new(14.0, crate::ui::md3::wf(600)),
            pal.on_bg,
        );
        let opts: [(&str, &str); 3] = [
            ("off", "关闭"),
            ("minimal_piano", "钢琴"),
            ("rain_loop", "雨声"),
        ];
        let seg_w = (tr.width() - 104.0).clamp(140.0, 198.0);
        let sr = Rect::from_min_size(
            Pos2::new(tr.right() - 12.0 - seg_w, tr.center().y - 16.0),
            Vec2::new(seg_w, 32.0),
        );
        p.rect_filled(sr, Rounding::same(999.0), pal.surface3);
        let each = (sr.width() - 4.0) / opts.len() as f32;
        for (i, (id, lbl)) in opts.iter().enumerate() {
            let br = Rect::from_min_size(
                Pos2::new(sr.left() + 2.0 + i as f32 * each, sr.top() + 2.0),
                Vec2::new(each, sr.height() - 4.0),
            );
            let sel = settings.bgm_track == *id;
            if sel {
                p.rect_filled(br, Rounding::same(999.0), pal.primary_container);
            }
            p.text_w(
                br.center(),
                Align2::CENTER_CENTER,
                *lbl,
                FontId::new(11.5, crate::ui::md3::wf(if sel { 700 } else { 500 })),
                if sel { pal.primary } else { pal.on_variant },
            );
            if body.interact(br, body.id().with(("bgm_track", *id)), Sense::click()).clicked() {
                settings.bgm_track = (*id).to_string();
                act.changed = true;
            }
        }
        p.hline(
            tr.x_range(),
            tr.bottom() - 0.5,
            Stroke::new(1.0_f32, theme::mix_opaque(pal.border, pal.surface2, 0.45)),
        );
    }

    // 环境音量步进（- / XX% / +）
    {
        let tr = Rect::from_min_size(
            Pos2::new(
                toggle_list.left(),
                toggle_list.top() + 54.0 + (3 + bool_row_count) as f32 * 51.0,
            ),
            Vec2::new(toggle_list.width(), 51.0),
        );
        p.text_w(
            Pos2::new(tr.left() + 16.0, tr.center().y),
            Align2::LEFT_CENTER,
            "环境音量",
            FontId::new(14.0, crate::ui::md3::wf(600)),
            pal.on_bg,
        );
        let sr = Rect::from_min_size(
            Pos2::new(tr.right() - 12.0 - 128.0, tr.center().y - 16.0),
            Vec2::new(128.0, 32.0),
        );
        p.rect_filled(sr, Rounding::same(999.0), pal.surface3);
        let minus = Rect::from_min_size(sr.min, Vec2::new(36.0, sr.height()));
        let plus = Rect::from_min_size(Pos2::new(sr.right() - 36.0, sr.top()), Vec2::new(36.0, sr.height()));
        let pct = (settings.bgm_volume * 100.0).round() as i32;
        p.text_w(minus.center(), Align2::CENTER_CENTER, "-", FontId::new(15.0, crate::ui::md3::wf(700)), pal.on_bg);
        p.text_w(sr.center(), Align2::CENTER_CENTER, &format!("{}%", pct), FontId::new(12.0, crate::ui::md3::wf(600)), pal.primary);
        p.text_w(plus.center(), Align2::CENTER_CENTER, "+", FontId::new(15.0, crate::ui::md3::wf(700)), pal.on_bg);
        if body.interact(minus, body.id().with("bgm_vol_dec"), Sense::click()).clicked() {
            settings.bgm_volume = ((settings.bgm_volume - 0.1).clamp(0.0, 1.0) * 100.0).round() / 100.0;
            act.changed = true;
        }
        if body.interact(plus, body.id().with("bgm_vol_inc"), Sense::click()).clicked() {
            settings.bgm_volume = ((settings.bgm_volume + 0.1).clamp(0.0, 1.0) * 100.0).round() / 100.0;
            act.changed = true;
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
            &format!("v{}", env!("CARGO_PKG_VERSION")),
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
    ctx.data_mut(|d| d.remove::<NumberKeypadState>(egui::Id::new(NUMBER_KEYPAD_KEY)));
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
        let pressed_inside =
            ui.rect_contains_pointer(clip_r) && ctx.input(|i| i.pointer.any_down());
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
        ctx.data_mut(|d| d.remove::<NumberKeypadState>(id));
        return false;
    }
    if confirm {
        let changed = apply_number_field_str(settings, st.field, &st.buf);
        ctx.data_mut(|d| d.remove::<NumberKeypadState>(id));
        return changed;
    }
    ctx.data_mut(|d| d.insert_temp(id, st));
    false
}


#[cfg(test)]
mod keypad_tests {
    use super::*;
    use crate::platform::android_input::NumberField;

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
