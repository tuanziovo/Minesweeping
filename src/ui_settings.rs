//! 设置面板 / 子页面（成就、战役、主题、战绩）/ 回放页 —— 与网页版一一对应。

use crate::models::{
    achievement_progress, AppearanceMode, Difficulty, GameMode, NumberPaletteKind, Settings,
    ThemeState, ACHIEVEMENTS, CAMPAIGN_LEVELS, fmt_ms,
};
use crate::replay::ReplayPlayer;
use crate::svg::{icons, stroke_icons};
use crate::theme::{self, Palette};
use crate::ui_pages::{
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
pub fn draw_settings(
    ctx: &egui::Context,
    pal: &Palette,
    settings: &mut Settings,
    theme_state: &mut ThemeState,
) -> SettingsAction {
    let screen = ctx.screen_rect();
    // `#settings-overlay{background:#0000008c}`
    backdrop(ctx, "settings_backdrop", Color32::from_rgba_unmultiplied(0, 0, 0, 140));
    let rect = sheet_rect(screen, &SETTINGS_SPEC);
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("settings_panel"),
    ));
    draw_sheet(&painter, rect, pal, &SETTINGS_SPEC, pal.surface1);

    let mut act = SettingsAction::default();
    let ui = layer_ui(ctx, "settings_ui", rect);

    // --- .settings-header{padding:16px 20px 10px} ---
    let head_h = 16.0 + 26.0 + 10.0;
    {
        let head_rect = Rect::from_min_size(rect.min, Vec2::new(rect.width(), head_h));
        // `border-bottom:1px solid color-mix(var(--border) 58%,transparent)`
        painter.hline(
            head_rect.x_range(),
            head_rect.bottom() - 0.5,
            Stroke::new(
                1.0_f32,
                theme::mix_color(pal.border, Color32::TRANSPARENT, 0.58),
            ),
        );
        painter.text(
            Pos2::new(rect.left() + 20.0, rect.top() + 16.0 + 13.0),
            Align2::LEFT_CENTER,
            "设置",
            FontId::new(22.0, FontFamily::Proportional),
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
        painter.text(
            close_r.center(),
            Align2::CENTER_CENTER,
            "✕",
            FontId::new(16.0, FontFamily::Proportional),
            pal.on_variant,
        );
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
    let mut body = layer_ui(ctx, "settings_content", content_rect);
    body.set_clip_rect(content_rect);

    let mut y = content_top;
    let p = &painter;

    // === 返回主页按钮 ===
    // `display:flex; justify-content:center; gap:8px; width:100%; margin-bottom:12px`
    {
        let br = Rect::from_min_size(
            Pos2::new(content_rect.left(), y),
            Vec2::new(inner_w, 34.0),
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
        p.text(
            Pos2::new(sx + 18.0 + 8.0, br.center().y),
            Align2::LEFT_CENTER,
            "返回主页",
            FontId::new(13.0, FontFamily::Proportional),
            pal.primary,
        );
        if resp.clicked() {
            act.go_home = true;
        }
        y += 34.0 + 12.0;
    }

    // === 区块 1：难度 ===
    // `.settings-section{border-radius:24px; background:var(--s2)}`
    // `.settings-label{padding:12px 16px 8px; font-size:13px/800; color:var(--accent)}`
    let section_gap = 10.0;
    let label_h = 12.0 + 16.0 + 8.0;
    let list_gap = 12.0;

    let diff_items: [(&str, &str, Difficulty); 5] = [
        ("简单", "9×9 · 10 雷", Difficulty::Easy),
        ("中等", "16×16 · 40 雷", Difficulty::Medium),
        ("困难", "16×30 · 99 雷", Difficulty::Hard),
        ("自定义", "手动设置", Difficulty::Custom),
        ("屏幕", "按屏幕自适应", Difficulty::Screen),
    ];

    let mut custom_open = settings.difficulty == Difficulty::Custom;
    let mut section_h = label_h + 44.0 * 5.0 + list_gap;
    if custom_open {
        // `.custom-fields{margin:0 12px 12px; padding:10px; border-radius:20px}`
        section_h += 10.0 + 62.0 + 10.0 + 44.0 + 10.0;
    }
    let sec_rect = Rect::from_min_size(Pos2::new(content_rect.left(), y), Vec2::new(inner_w, section_h));
    p.rect_filled(sec_rect, Rounding::same(24.0), pal.surface2);

    // 标签
    p.circle_filled(
        Pos2::new(content_rect.left() + 16.0 + 4.0, y + 12.0 + 8.0),
        4.0,
        pal.primary,
    );
    p.text(
        Pos2::new(content_rect.left() + 16.0 + 8.0 + 10.0, y + 12.0 + 8.0),
        Align2::LEFT_CENTER,
        "难度",
        FontId::new(13.0, FontFamily::Proportional),
        pal.primary,
    );

    // 列表
    let list_rect = Rect::from_min_size(
        Pos2::new(content_rect.left() + 12.0, y + label_h),
        Vec2::new(inner_w - 24.0, 44.0 * 5.0),
    );
    p.rect_filled(list_rect, Rounding::same(18.0), pal.surface3);
    p.rect_stroke(
        list_rect,
        Rounding::same(18.0),
        Stroke::new(1.0_f32, theme::mix_color(pal.border, Color32::TRANSPARENT, 0.55)),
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
                Stroke::new(1.0_f32, theme::mix_color(pal.border, Color32::TRANSPARENT, 0.45)),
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
        p.text(
            Pos2::new(ir.left() + 12.0, ir.center().y),
            Align2::LEFT_CENTER,
            *title,
            FontId::new(13.0, FontFamily::Proportional),
            fg,
        );
        p.text(
            Pos2::new(ir.right() - 12.0, ir.center().y),
            Align2::RIGHT_CENTER,
            *sub,
            FontId::new(10.0, FontFamily::Proportional),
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
            Pos2::new(content_rect.left() + 12.0, y + label_h + 44.0 * 5.0),
            Vec2::new(inner_w - 24.0, 136.0),
        );
        p.rect_filled(
            cf_rect,
            Rounding::same(20.0),
            theme::mix_color(pal.surface3, pal.surface2, 0.82),
        );
        // `.custom-form{grid-template-columns:repeat(3,1fr); gap:8px}`
        let field_gap = 8.0;
        let field_w = (cf_rect.width() - 20.0 - field_gap * 2.0) / 3.0;
        let labels = ["行", "列", "雷"];
        let max_mines = (settings.custom_rows * settings.custom_cols).saturating_sub(9).max(1);
        let mut vals = [
            settings.custom_rows,
            settings.custom_cols,
            settings.custom_mines,
        ];
        let bounds = [(5usize, 100usize), (5, 100), (1, max_mines)];
        for i in 0..3 {
            let fx = cf_rect.left() + 10.0 + i as f32 * (field_w + field_gap);
            p.text(
                Pos2::new(fx, cf_rect.top() + 10.0 + 6.0),
                Align2::LEFT_CENTER,
                labels[i],
                FontId::new(12.0, FontFamily::Proportional),
                pal.on_variant,
            );
            let input_r = Rect::from_min_size(
                Pos2::new(fx, cf_rect.top() + 10.0 + 18.0),
                Vec2::new(field_w, 34.0),
            );
            // 直接自绘数字框 + 点击时弹出行内编辑（用 DragValue 覆盖绘制）
            p.rect_filled(input_r, Rounding::same(14.0), pal.surface0);
            p.rect_stroke(input_r, Rounding::same(14.0), Stroke::new(1.0_f32, pal.border));
            p.text(
                input_r.center(),
                Align2::CENTER_CENTER,
                vals[i].to_string(),
                FontId::new(14.0, FontFamily::Proportional),
                pal.on_bg,
            );
            let resp = body.interact(input_r, body.id().with(("custom_field", i)), Sense::click_and_drag());
            if resp.dragged() {
                let d = resp.drag_delta().x + resp.drag_delta().y;
                let step = if d > 1.0 {
                    1isize
                } else if d < -1.0 {
                    -1
                } else {
                    0
                };
                if step != 0 {
                    let nv = (vals[i] as isize + step)
                        .clamp(bounds[i].0 as isize, bounds[i].1 as isize)
                        as usize;
                    if nv != vals[i] {
                        vals[i] = nv;
                        act.changed = true;
                    }
                }
            }
            if resp.clicked() {
                let nv = vals[i] + 1;
                vals[i] = nv.min(bounds[i].1);
                act.changed = true;
            }
        }
        settings.custom_rows = vals[0];
        settings.custom_cols = vals[1];
        settings.custom_mines = vals[2];

        // `.density-hint` —— 密度预警
        let density = settings.custom_mines as f32
            / (settings.custom_rows * settings.custom_cols).max(1) as f32;
        if density > 0.35 {
            let hr = Rect::from_min_size(
                Pos2::new(cf_rect.left() + 10.0, cf_rect.top() + 10.0 + 62.0),
                Vec2::new(cf_rect.width() - 20.0, 28.0),
            );
            p.rect_filled(hr, Rounding::same(14.0), pal.warn_soft);
            p.text(
                Pos2::new(hr.left() + 10.0, hr.center().y),
                Align2::LEFT_CENTER,
                format!("雷密度 {:.0}%，可能难以通关", density * 100.0),
                FontId::new(12.0, FontFamily::Proportional),
                theme::mix_color(pal.warn, pal.on_bg, 0.5),
            );
        }

        // `#btn-apply-custom{width:100%; padding:11px 16px; border-radius:999px;
        //   background:var(--accent); color:var(--onp); font-size:14px/700}`
        let ar = Rect::from_min_size(
            Pos2::new(cf_rect.left() + 10.0, cf_rect.bottom() - 10.0 - 44.0),
            Vec2::new(cf_rect.width() - 20.0, 44.0),
        );
        let resp = body.interact(ar, body.id().with("apply_custom"), Sense::click());
        p.rect_filled(ar, Rounding::same(999.0), pal.primary);
        p.text(
            ar.center(),
            Align2::CENTER_CENTER,
            "应用并重开",
            FontId::new(14.0, FontFamily::Proportional),
            pal.on_primary,
        );
        if resp.clicked() {
            act.apply_custom = true;
        }
    }

    y += section_h + section_gap;

    // === 区块 2：规则 ===
    let rule_h = label_h + 48.0 + 84.0
        + if settings.mode == GameMode::NoGuess {
            54.0
        } else {
            0.0
        };
    let sec2 = Rect::from_min_size(Pos2::new(content_rect.left(), y), Vec2::new(inner_w, rule_h));
    p.rect_filled(sec2, Rounding::same(24.0), pal.surface2);
    p.circle_filled(
        Pos2::new(content_rect.left() + 20.0, y + 20.0),
        4.0,
        pal.primary,
    );
    p.text(
        Pos2::new(content_rect.left() + 38.0, y + 20.0),
        Align2::LEFT_CENTER,
        "规则",
        FontId::new(13.0, FontFamily::Proportional),
        pal.primary,
    );

    // `.settings-buttons.segmented{padding:4px; border-radius:999px; margin:0 12px 12px;
    //   background:var(--s3)}`
    {
        let sr = Rect::from_min_size(
            Pos2::new(content_rect.left() + 12.0, y + label_h),
            Vec2::new(inner_w - 24.0, 40.0),
        );
        p.rect_filled(sr, Rounding::same(999.0), pal.surface3);
        p.rect_stroke(
            sr,
            Rounding::same(999.0),
            Stroke::new(1.0_f32, theme::mix_color(pal.border, Color32::TRANSPARENT, 0.70)),
        );
        let inner = sr.shrink(4.0);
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
            p.text(
                br.center(),
                Align2::CENTER_CENTER,
                *label,
                FontId::new(13.0, FontFamily::Proportional),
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
            Pos2::new(content_rect.left() + 12.0, y + label_h + 48.0),
            Vec2::new(inner_w - 24.0, 74.0),
        );
        p.rect_filled(rr, Rounding::same(20.0), pal.surface3);
        p.text(
            Pos2::new(rr.left() + 10.0, rr.top() + 18.0),
            Align2::LEFT_CENTER,
            "长按触发时间",
            FontId::new(13.0, FontFamily::Proportional),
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
            Vec2::new(pw, 20.0),
        );
        p.rect_filled(
            pill,
            Rounding::same(999.0),
            theme::mix_opaque(pal.primary, Color32::TRANSPARENT, 0.12),
        );
        p.text(
            pill.center(),
            Align2::CENTER_CENTER,
            txt,
            FontId::new(12.0, FontFamily::Proportional),
            pal.primary,
        );

        // 轨道 8px + 滑块 22px
        let track = Rect::from_min_size(
            Pos2::new(rr.left() + 10.0, rr.top() + 44.0),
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

    // 无猜生成时限
    if settings.mode == GameMode::NoGuess {
        let nr = Rect::from_min_size(
            Pos2::new(content_rect.left() + 12.0, y + label_h + 48.0 + 84.0),
            Vec2::new(inner_w - 24.0, 44.0),
        );
        p.rect_filled(nr, Rounding::same(20.0), pal.surface3);
        p.text(
            Pos2::new(nr.left() + 10.0, nr.center().y),
            Align2::LEFT_CENTER,
            "生成时限",
            FontId::new(13.0, FontFamily::Proportional),
            pal.on_bg,
        );
        let txt = format!("{:.1} 秒", settings.noguess_time_seconds);
        p.text(
            Pos2::new(nr.right() - 10.0, nr.center().y),
            Align2::RIGHT_CENTER,
            txt,
            FontId::new(13.0, FontFamily::Proportional),
            pal.primary,
        );
    }
    y += rule_h + section_gap;

    // === 区块 3：偏好 ===
    let pref_h = label_h + 42.0 * 5.0 + 12.0;
    let sec3 = Rect::from_min_size(Pos2::new(content_rect.left(), y), Vec2::new(inner_w, pref_h));
    p.rect_filled(sec3, Rounding::same(24.0), pal.surface2);
    p.circle_filled(
        Pos2::new(content_rect.left() + 20.0, y + 20.0),
        4.0,
        pal.primary,
    );
    p.text(
        Pos2::new(content_rect.left() + 38.0, y + 20.0),
        Align2::LEFT_CENTER,
        "偏好",
        FontId::new(13.0, FontFamily::Proportional),
        pal.primary,
    );

    let toggle_list = Rect::from_min_size(
        Pos2::new(content_rect.left() + 12.0, y + label_h),
        Vec2::new(inner_w - 24.0, 42.0 * 5.0),
    );
    p.rect_filled(toggle_list, Rounding::same(18.0), pal.surface3);
    p.rect_stroke(
        toggle_list,
        Rounding::same(18.0),
        Stroke::new(1.0_f32, theme::mix_color(pal.border, Color32::TRANSPARENT, 0.55)),
    );

    // 行 0：主题与配色（右侧"打开"按钮）
    {
        let tr = Rect::from_min_size(
            Pos2::new(toggle_list.left(), toggle_list.top()),
            Vec2::new(toggle_list.width(), 42.0),
        );
        p.text(
            Pos2::new(tr.left() + 16.0, tr.center().y),
            Align2::LEFT_CENTER,
            "主题与配色",
            FontId::new(14.0, FontFamily::Proportional),
            pal.on_bg,
        );
        let br = Rect::from_min_size(
            Pos2::new(tr.right() - 16.0 - 64.0, tr.center().y - 17.0),
            Vec2::new(64.0, 34.0),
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
        p.text(
            br.center(),
            Align2::CENTER_CENTER,
            "打开",
            FontId::new(13.0, FontFamily::Proportional),
            pal.primary,
        );
        if resp.clicked() {
            act.open_theme = true;
        }
        p.hline(
            tr.x_range(),
            tr.bottom() - 0.5,
            Stroke::new(1.0_f32, theme::mix_color(pal.border, Color32::TRANSPARENT, 0.45)),
        );
    }

    // 行 1..4：开关
    let mut toggle_states = [
        theme_state.appearance == AppearanceMode::Dark,
        settings.sound_enabled,
        settings.question_mark_enabled,
        false,
    ];
    let toggle_labels = ["深色模式", "音效与震动反馈", "问号标记", "全屏显示"];
    for i in 0..4 {
        let label = toggle_labels[i];
        let on = toggle_states[i];
        let tr = Rect::from_min_size(
            Pos2::new(toggle_list.left(), toggle_list.top() + (i as f32 + 1.0) * 42.0),
            Vec2::new(toggle_list.width(), 42.0),
        );
        p.text(
            Pos2::new(tr.left() + 16.0, tr.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::new(14.0, FontFamily::Proportional),
            pal.on_bg,
        );
        // `.toggle-switch{width:52px; height:32px}` 轨道 + 20px 滑块
        let sw = Rect::from_min_size(
            Pos2::new(tr.right() - 16.0 - 52.0, tr.center().y - 16.0),
            Vec2::new(52.0, 32.0),
        );
        let resp = body.interact(sw, body.id().with(("toggle", i)), Sense::click());
        let (track_bg, border) = if on {
            (pal.primary, pal.primary)
        } else {
            (pal.surface4, pal.outline)
        };
        p.rect_filled(sw, Rounding::same(999.0), track_bg);
        p.rect_stroke(sw, Rounding::same(999.0), Stroke::new(2.0_f32, border));
        let knob_x = if on { sw.left() + 32.0 } else { sw.left() + 16.0 };
        p.circle_filled(
            Pos2::new(knob_x, sw.center().y),
            10.0,
            if on { pal.on_primary } else { pal.outline },
        );
        if resp.clicked() {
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
                _ => {}
            }
            act.changed = true;
        }
        if i < 3 {
            p.hline(
                tr.x_range(),
                tr.bottom() - 0.5,
                Stroke::new(1.0_f32, theme::mix_color(pal.border, Color32::TRANSPARENT, 0.45)),
            );
        }
    }
    y += pref_h + section_gap;

    // === 区块 4：操作 ===
    let op_h = label_h + 40.0 + 12.0;
    let sec4 = Rect::from_min_size(Pos2::new(content_rect.left(), y), Vec2::new(inner_w, op_h));
    p.rect_filled(sec4, Rounding::same(24.0), pal.surface2);
    p.circle_filled(
        Pos2::new(content_rect.left() + 20.0, y + 20.0),
        4.0,
        pal.primary,
    );
    p.text(
        Pos2::new(content_rect.left() + 38.0, y + 20.0),
        Align2::LEFT_CENTER,
        "操作",
        FontId::new(13.0, FontFamily::Proportional),
        pal.primary,
    );
    {
        let sr = Rect::from_min_size(
            Pos2::new(content_rect.left() + 12.0, y + label_h),
            Vec2::new(inner_w - 24.0, 40.0),
        );
        p.rect_filled(sr, Rounding::same(999.0), pal.surface3);
        p.rect_stroke(
            sr,
            Rounding::same(999.0),
            Stroke::new(1.0_f32, theme::mix_color(pal.border, Color32::TRANSPARENT, 0.70)),
        );
        let inner = sr.shrink(4.0);
        let each = inner.width() / 2.0;
        for (i, label) in ["左开右标", "右开左标"].iter().enumerate() {
            let br = Rect::from_min_size(
                Pos2::new(inner.left() + i as f32 * each, inner.top()),
                Vec2::new(each, inner.height()),
            );
            let resp = body.interact(br, body.id().with(("action_seg", i)), Sense::click());
            let active = (i == 0 && settings.action_mode == crate::models::ActionMode::Normal)
                || (i == 1 && settings.action_mode == crate::models::ActionMode::Swap);
            if active {
                p.rect_filled(br, Rounding::same(999.0), pal.secondary_container);
            }
            p.text(
                br.center(),
                Align2::CENTER_CENTER,
                *label,
                FontId::new(13.0, FontFamily::Proportional),
                if active {
                    pal.on_secondary_container
                } else {
                    pal.on_variant
                },
            );
            if resp.clicked() {
                settings.action_mode = if i == 0 {
                    crate::models::ActionMode::Normal
                } else {
                    crate::models::ActionMode::Swap
                };
                act.changed = true;
            }
        }
    }
    y += op_h + section_gap;

    // === 区块 5：其他（重置）===
    let other_h = label_h + 34.0 + 14.0;
    let sec5 = Rect::from_min_size(Pos2::new(content_rect.left(), y), Vec2::new(inner_w, other_h));
    p.rect_filled(sec5, Rounding::same(24.0), pal.surface2);
    p.circle_filled(
        Pos2::new(content_rect.left() + 20.0, y + 20.0),
        4.0,
        pal.primary,
    );
    p.text(
        Pos2::new(content_rect.left() + 38.0, y + 20.0),
        Align2::LEFT_CENTER,
        "其他",
        FontId::new(13.0, FontFamily::Proportional),
        pal.primary,
    );
    {
        // `color:var(--err); border-color:var(--err)` 全宽按钮
        let br = Rect::from_min_size(
            Pos2::new(content_rect.left() + 16.0, y + label_h),
            Vec2::new(inner_w - 32.0, 34.0),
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
        p.text(
            br.center(),
            Align2::CENTER_CENTER,
            "重置所有设置",
            FontId::new(13.0, FontFamily::Proportional),
            pal.error,
        );
        if resp.clicked() {
            act.reset_all = true;
        }
    }
    act
}

// ============================================================================
// #sub 子页面：成就
// ============================================================================

/// 绘制成就页（对应 `MineHome.paint()` 的 `ach` 分支）。
pub fn draw_achievements(
    ctx: &egui::Context,
    pal: &Palette,
    meta: &crate::models::MetaData,
) -> bool {
    let back = false;
    crate::ui_pages::draw_sub_shell(ctx, pal, "成就", |ui, p, left, top| {
        let content_w = ui.max_rect().width();
        let mut y = top;

        let unlocked = ACHIEVEMENTS
            .iter()
            .filter(|a| meta.ach.contains_key(a.name))
            .count();
        // `<p class="sub-sum">已解锁 X / Y，共 Z 局，赢 W 局</p>`
        p.text(
            Pos2::new(left + 4.0, y + 8.0),
            Align2::LEFT_CENTER,
            format!(
                "已解锁 {} / {}，共 {} 局，赢 {} 局",
                unlocked,
                ACHIEVEMENTS.len(),
                meta.played,
                meta.wins
            ),
            FontId::new(13.0, FontFamily::Proportional),
            pal.on_variant,
        );
        y += 16.0 + 14.0;

        // `.ach{display:flex; gap:14px; padding:14px 16px; border-radius:20px;
        //   background:var(--s3)}`，未解锁 `opacity:.6`
        for (i, def) in ACHIEVEMENTS.iter().enumerate() {
            let ok = meta.ach.contains_key(def.name);
            let (_, cur) = achievement_progress(i, meta);
            let has_bar = !ok && def.target.is_some();
            let h = if has_bar { 88.0 } else { 72.0 };
            let r = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, h));
            let bg = if ok {
                pal.surface3
            } else {
                theme::mix_opaque(pal.surface3, pal.bg, 0.6)
            };
            p.rect_filled(r, Rounding::same(20.0), bg);

            // `.ach-ic{width:44px; height:44px; border-radius:14px}`
            let ic = Rect::from_min_size(
                Pos2::new(r.left() + 16.0, r.top() + 14.0),
                Vec2::splat(44.0),
            );
            let (ic_bg, ic_fg) = if ok {
                (pal.primary, pal.on_primary)
            } else {
                (pal.surface4, pal.on_variant)
            };
            p.rect_filled(ic, Rounding::same(14.0), ic_bg);
            let icon = if ok { &icons::CUP } else { &icons::TROPHY_LOCKED };
            icon.draw(p, ic.center(), 22.0, ic_fg);

            let tx = ic.right() + 14.0;
            p.text(
                Pos2::new(tx, r.top() + 14.0 + 9.0),
                Align2::LEFT_CENTER,
                def.name,
                FontId::new(15.0, FontFamily::Proportional),
                pal.on_bg,
            );
            p.text(
                Pos2::new(tx, r.top() + 14.0 + 28.0),
                Align2::LEFT_CENTER,
                def.desc,
                FontId::new(12.5, FontFamily::Proportional),
                pal.on_variant,
            );
            if let (true, Some(target)) = (has_bar, def.target) {
                // `.bar{height:4px; border-radius:2px; background:var(--s4)}`
                let br = Rect::from_min_size(
                    Pos2::new(tx, r.top() + 14.0 + 48.0),
                    Vec2::new(r.right() - tx - 16.0, 4.0),
                );
                p.rect_filled(br, Rounding::same(2.0), pal.surface4);
                let ratio = (cur as f32 / target as f32).clamp(0.0, 1.0);
                p.rect_filled(
                    Rect::from_min_size(br.min, Vec2::new(br.width() * ratio, 4.0)),
                    Rounding::same(2.0),
                    pal.primary,
                );
                p.text(
                    Pos2::new(tx, br.bottom() + 9.0),
                    Align2::LEFT_CENTER,
                    format!("{}/{}", cur.min(target), target),
                    FontId::new(11.0, FontFamily::Proportional),
                    pal.on_variant,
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
    let res = crate::ui_pages::draw_sub_shell(
        ctx,
        pal,
        "战役闯关",
        |ui, p, left, top| {
            let content_w = ui.max_rect().width();
            let mut y = top;
            p.text(
                Pos2::new(left + 4.0, y + 8.0),
                Align2::LEFT_CENTER,
                format!(
                    "已通过 {} / {} 关，用了提示的对局不计入",
                    camp_done,
                    CAMPAIGN_LEVELS.len()
                ),
                FontId::new(13.0, FontFamily::Proportional),
                pal.on_variant,
            );
            y += 16.0 + 14.0;

            // `.lv-grid{grid-template-columns:repeat(4,1fr); gap:10px}`
            let cols = 4;
            let gap = 10.0;
            let cell_w = (content_w - gap * (cols as f32 - 1.0)) / cols as f32;
            let cell_h = 64.0;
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
                p.text(
                    Pos2::new(cr.center().x, cr.top() + 22.0),
                    Align2::CENTER_CENTER,
                    (i + 1).to_string(),
                    FontId::new(20.0, FontFamily::Proportional),
                    fg,
                );
                p.text(
                    Pos2::new(cr.center().x, cr.bottom() - 14.0),
                    Align2::CENTER_CENTER,
                    format!("{}×{}{}", r, c, if ng { " 无猜" } else { "" }),
                    FontId::new(11.0, FontFamily::Proportional),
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
    meta: &crate::models::MetaData,
    tab: &mut StatsTab,
    filter: &mut HistFilter,
) -> StatsResult {
    let mut out = StatsResult::default();
    let res = crate::ui_pages::draw_sub_shell(
        ctx,
        pal,
        "战绩",
        |ui, p, left, top| {
            let content_w = ui.max_rect().width();
            let mut y = top;

            // `.settings-buttons.segmented` → 统计 / 历史
            {
                let sr = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 40.0));
                p.rect_filled(sr, Rounding::same(999.0), pal.surface3);
                p.rect_stroke(
                    sr,
                    Rounding::same(999.0),
                    Stroke::new(1.0_f32, theme::mix_color(pal.border, Color32::TRANSPARENT, 0.7)),
                );
                let inner = sr.shrink(4.0);
                let each = inner.width() / 2.0;
                for (i, label) in ["统计", "历史"].iter().enumerate() {
                    let br = Rect::from_min_size(
                        Pos2::new(inner.left() + i as f32 * each, inner.top()),
                        Vec2::new(each, inner.height()),
                    );
                    let resp = ui.interact(br, ui.id().with(("stats_tab", i)), Sense::click());
                    let active = (i == 0 && *tab == StatsTab::Summary)
                        || (i == 1 && *tab == StatsTab::History);
                    if active {
                        p.rect_filled(br, Rounding::same(999.0), pal.secondary_container);
                    }
                    p.text(
                        br.center(),
                        Align2::CENTER_CENTER,
                        *label,
                        FontId::new(13.0, FontFamily::Proportional),
                        if active {
                            pal.on_secondary_container
                        } else {
                            pal.on_variant
                        },
                    );
                    if resp.clicked() {
                        *tab = if i == 0 {
                            StatsTab::Summary
                        } else {
                            StatsTab::History
                        };
                    }
                }
            }
            y += 40.0 + 10.0;

            match *tab {
                StatsTab::Summary => {
                    for (title, pair, best) in [
                        ("传统模式", &meta.mp_t, &meta.best),
                        ("无猜模式", &meta.mp_n, &meta.best_ng),
                    ] {
                        // `.st-card{padding:14px 16px; border-radius:20px; background:var(--s3)}`
                        let cr =
                            Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 116.0));
                        p.rect_filled(cr, Rounding::same(20.0), pal.surface3);
                        p.text(
                            Pos2::new(cr.left() + 16.0, cr.top() + 16.0),
                            Align2::LEFT_CENTER,
                            title,
                            FontId::new(15.0, FontFamily::Proportional),
                            pal.on_bg,
                        );
                        let rate = if pair.played > 0 {
                            (100 * pair.wins) / pair.played
                        } else {
                            0
                        };
                        p.text(
                            Pos2::new(cr.left() + 16.0, cr.top() + 36.0),
                            Align2::LEFT_CENTER,
                            format!("{} 局 · 赢 {} 局 · 胜率 {}%", pair.played, pair.wins, rate),
                            FontId::new(12.5, FontFamily::Proportional),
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
                                Pos2::new(cr.left() + 16.0 + k as f32 * (bw + bg), cr.top() + 52.0),
                                Vec2::new(bw, 48.0),
                            );
                            p.rect_filled(br, Rounding::same(12.0), pal.surface4);
                            p.text(
                                Pos2::new(br.center().x, br.top() + 12.0),
                                Align2::CENTER_CENTER,
                                *label,
                                FontId::new(11.5, FontFamily::Proportional),
                                pal.on_variant,
                            );
                            let val = best.get(*key).map_or("—".to_string(), |&v| fmt_ms(v));
                            p.text(
                                Pos2::new(br.center().x, br.bottom() - 13.0),
                                Align2::CENTER_CENTER,
                                val,
                                FontId::new(14.0, FontFamily::Proportional),
                                pal.on_bg,
                            );
                        }
                        y += 116.0 + 10.0;
                    }
                }
                StatsTab::History => {
                    // 筛选分段
                    {
                        let sr = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 40.0));
                        p.rect_filled(sr, Rounding::same(999.0), pal.surface3);
                        p.rect_stroke(
                            sr,
                            Rounding::same(999.0),
                            Stroke::new(
                                1.0_f32,
                                theme::mix_color(pal.border, Color32::TRANSPARENT, 0.7),
                            ),
                        );
                        let inner = sr.shrink(4.0);
                        let each = inner.width() / 3.0;
                        let opts = [
                            (HistFilter::All, "全部"),
                            (HistFilter::Traditional, "传统"),
                            (HistFilter::NoGuess, "无猜"),
                        ];
                        for (i, (f, label)) in opts.iter().enumerate() {
                            let br = Rect::from_min_size(
                                Pos2::new(inner.left() + i as f32 * each, inner.top()),
                                Vec2::new(each, inner.height()),
                            );
                            let resp =
                                ui.interact(br, ui.id().with(("hist_filter", i)), Sense::click());
                            if *filter == *f {
                                p.rect_filled(br, Rounding::same(999.0), pal.secondary_container);
                            }
                            p.text(
                                br.center(),
                                Align2::CENTER_CENTER,
                                *label,
                                FontId::new(13.0, FontFamily::Proportional),
                                if *filter == *f {
                                    pal.on_secondary_container
                                } else {
                                    pal.on_variant
                                },
                            );
                            if resp.clicked() {
                                *filter = *f;
                            }
                        }
                    }
                    y += 40.0 + 10.0;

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
                            Vec2::new(content_w, 58.0),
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
                        p.text(
                            badge.center(),
                            Align2::CENTER_CENTER,
                            if e.w { "胜" } else { "负" },
                            FontId::new(13.0, FontFamily::Proportional),
                            bf,
                        );
                        let tx = badge.right() + 12.0;
                        let size_tag = if e.d == Difficulty::Custom {
                            format!(" {}×{}", e.r, e.c)
                        } else {
                            String::new()
                        };
                        let mode_tag = if e.m == "n" { "无猜" } else { "传统" };
                        p.text(
                            Pos2::new(tx, r.top() + 20.0),
                            Align2::LEFT_CENTER,
                            format!("{}{} · {}", e.d.display_name(), size_tag, mode_tag),
                            FontId::new(14.0, FontFamily::Proportional),
                            pal.on_bg,
                        );
                        let mut sub = date_label(e.t);
                        if e.x {
                            sub.push_str(" · 辅助");
                        }
                        if e.f {
                            sub.push_str(" · 回退");
                        }
                        p.text(
                            Pos2::new(tx, r.top() + 38.0),
                            Align2::LEFT_CENTER,
                            sub,
                            FontId::new(12.0, FontFamily::Proportional),
                            pal.on_variant,
                        );
                        // 时间（右对齐）
                        let tw = p
                            .layout_no_wrap(
                                fmt_ms(e.ms),
                                FontId::new(14.0, FontFamily::Proportional),
                                Color32::WHITE,
                            )
                            .size()
                            .x;
                        p.text(
                            Pos2::new(r.right() - 14.0 - tw, r.center().y),
                            Align2::LEFT_CENTER,
                            fmt_ms(e.ms),
                            FontId::new(14.0, FontFamily::Proportional),
                            pal.on_bg,
                        );
                        // 回放按钮 36×36
                        if e.rp.is_some() {
                            let pr = Rect::from_min_size(
                                Pos2::new(r.right() - 14.0 - tw - 44.0, r.center().y - 18.0),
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
                        }
                        y += 58.0 + 10.0;
                    }
                    if shown == 0 {
                        p.text(
                            Pos2::new(left + 4.0, y + 8.0),
                            Align2::LEFT_CENTER,
                            "还没有记录",
                            FontId::new(13.0, FontFamily::Proportional),
                            pal.on_variant,
                        );
                        y += 24.0;
                    }
                    if !meta.hist.is_empty() {
                        y += 4.0;
                        let br = Rect::from_min_size(
                            Pos2::new(left, y),
                            Vec2::new(content_w, 34.0),
                        );
                        let resp = ui.interact(br, ui.id().with("clear_hist"), Sense::click());
                        p.rect_stroke(br, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
                        p.text(
                            br.center(),
                            Align2::CENTER_CENTER,
                            "清空历史",
                            FontId::new(13.0, FontFamily::Proportional),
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
    let res = crate::ui_pages::draw_sub_shell(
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
                    Vec2::new(content_w, grid_h + 24.0),
                );
                p.rect_filled(cr, Rounding::same(20.0), pal.surface1);
                let gx = cr.center().x - grid_w * 0.5;
                let gy = cr.top() + 12.0;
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
                            p.text(
                                cell.center(),
                                Align2::CENTER_CENTER,
                                n,
                                FontId::new(15.0, FontFamily::Proportional),
                                pal.numbers[num.min(8)],
                            );
                        }
                    }
                }
                y += grid_h + 24.0 + 8.0;
            }

            // --- `.th-label{margin:18px 4px 8px; font-size:13px/600; color:var(--muted)}` ---
            let th_label = |y: &mut f32, text: &str| {
                *y += 18.0;
                p.text(
                    Pos2::new(left + 4.0, *y + 8.0),
                    Align2::LEFT_CENTER,
                    text,
                    FontId::new(13.0, FontFamily::Proportional),
                    pal.on_variant,
                );
                *y += 16.0 + 8.0;
            };

            // 外观
            th_label(&mut y, "外观");
            {
                let sr = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 40.0));
                p.rect_filled(sr, Rounding::same(999.0), pal.surface3);
                p.rect_stroke(
                    sr,
                    Rounding::same(999.0),
                    Stroke::new(1.0_f32, theme::mix_color(pal.border, Color32::TRANSPARENT, 0.7)),
                );
                let inner = sr.shrink(4.0);
                let each = inner.width() / 3.0;
                let opts = [
                    (AppearanceMode::Auto, "跟随系统"),
                    (AppearanceMode::Light, "浅色"),
                    (AppearanceMode::Dark, "深色"),
                ];
                for (i, (m, label)) in opts.iter().enumerate() {
                    let br = Rect::from_min_size(
                        Pos2::new(inner.left() + i as f32 * each, inner.top()),
                        Vec2::new(each, inner.height()),
                    );
                    let resp = ui.interact(br, ui.id().with(("appear", i)), Sense::click());
                    if state.appearance == *m {
                        p.rect_filled(br, Rounding::same(999.0), pal.secondary_container);
                    }
                    p.text(
                        br.center(),
                        Align2::CENTER_CENTER,
                        *label,
                        FontId::new(13.0, FontFamily::Proportional),
                        if state.appearance == *m {
                            pal.on_secondary_container
                        } else {
                            pal.on_variant
                        },
                    );
                    if resp.clicked() {
                        state.appearance = *m;
                        out.changed = true;
                    }
                }
            }
            y += 40.0;

            // 配色预设
            th_label(&mut y, "配色预设");
            {
                // `.th-grid{grid-template-columns:repeat(auto-fill,minmax(92px,1fr)); gap:10px}`
                let cols = ((content_w + 10.0) / 102.0).floor().max(2.0) as usize;
                let gap = 10.0;
                let cw = (content_w - gap * (cols as f32 - 1.0)) / cols as f32;
                let ch = 92.0;
                for (i, &(id, name, hex)) in crate::theme::THEME_PRESETS.iter().enumerate() {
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
                    // `.th-sw{width:44px;height:44px;border-radius:50%;
                    //   background:linear-gradient(135deg,var(--sw1) 50%,var(--sw2) 50%)}`
                    let sw_c = Pos2::new(cr.center().x, cr.top() + 12.0 + 22.0);
                    // 用两色三角近似对角渐变
                    let rgb = crate::theme::parse_hex(hex).unwrap_or([103, 80, 164]);
                    let sw1 = pal.bg;
                    let sw2 = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
                    let mut mesh = egui::Mesh::with_texture(egui::TextureId::default());
                    let rr = 22.0;
                    mesh.colored_vertex(Pos2::new(sw_c.x, sw_c.y - rr), sw1);
                    mesh.colored_vertex(Pos2::new(sw_c.x - rr, sw_c.y), sw1);
                    mesh.colored_vertex(Pos2::new(sw_c.x, sw_c.y + rr), sw2);
                    mesh.colored_vertex(Pos2::new(sw_c.x + rr, sw_c.y), sw2);
                    mesh.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
                    p.add(egui::Shape::mesh(mesh));
                    p.circle_stroke(sw_c, rr, Stroke::new(1.0_f32, Color32::from_black_alpha(77)));

                    p.text(
                        Pos2::new(cr.center().x, cr.bottom() - 16.0),
                        Align2::CENTER_CENTER,
                        name,
                        FontId::new(13.0, FontFamily::Proportional),
                        pal.on_bg,
                    );
                    if resp.clicked() {
                        state.preset = id.to_string();
                        state.custom_hex = None;
                        out.changed = true;
                    }
                }
                let rows = (crate::theme::THEME_PRESETS.len() + cols - 1) / cols;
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
                    .unwrap_or_else(|| crate::theme::active_hex(state).to_string());
                let rgb = crate::theme::parse_hex(&cur_hex).unwrap_or([103, 80, 164]);
                p.rect_filled(
                    sw_rect,
                    Rounding::same(12.0),
                    Color32::from_rgb(rgb[0], rgb[1], rgb[2]),
                );
                p.rect_stroke(sw_rect, Rounding::same(12.0), Stroke::new(2.0_f32, pal.border));

                let rand_r = Rect::from_min_size(
                    Pos2::new(sw_rect.right() + 12.0, y),
                    Vec2::new(80.0, 44.0),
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
                p.text(
                    rand_r.center(),
                    Align2::CENTER_CENTER,
                    "随机一个",
                    FontId::new(13.0, FontFamily::Proportional),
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
                p.text(
                    Pos2::new(rand_r.right() + 12.0, y + 22.0),
                    Align2::LEFT_CENTER,
                    hint,
                    FontId::new(12.0, FontFamily::Proportional),
                    pal.on_variant,
                );
            }
            y += 44.0;

            // 深色模式（AMOLED）
            th_label(&mut y, "深色模式");
            {
                let tr = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 42.0));
                p.text(
                    Pos2::new(tr.left() + 16.0, tr.center().y),
                    Align2::LEFT_CENTER,
                    "纯黑背景（OLED 更省电）",
                    FontId::new(14.0, FontFamily::Proportional),
                    pal.on_bg,
                );
                let sw = Rect::from_min_size(
                    Pos2::new(tr.right() - 16.0 - 52.0, tr.center().y - 16.0),
                    Vec2::new(52.0, 32.0),
                );
                let resp = ui.interact(sw, ui.id().with("amoled"), Sense::click());
                let (tb, bd) = if state.amoled {
                    (pal.primary, pal.primary)
                } else {
                    (pal.surface4, pal.outline)
                };
                p.rect_filled(sw, Rounding::same(999.0), tb);
                p.rect_stroke(sw, Rounding::same(999.0), Stroke::new(2.0_f32, bd));
                p.circle_filled(
                    Pos2::new(
                        if state.amoled {
                            sw.left() + 32.0
                        } else {
                            sw.left() + 16.0
                        },
                        sw.center().y,
                    ),
                    10.0,
                    if state.amoled {
                        pal.on_primary
                    } else {
                        pal.outline
                    },
                );
                if resp.clicked() {
                    state.amoled = !state.amoled;
                    out.changed = true;
                }
                y += 42.0;
            }

            // 数字配色
            th_label(&mut y, "数字配色");
            {
                let sr = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 40.0));
                p.rect_filled(sr, Rounding::same(999.0), pal.surface3);
                p.rect_stroke(
                    sr,
                    Rounding::same(999.0),
                    Stroke::new(1.0_f32, theme::mix_color(pal.border, Color32::TRANSPARENT, 0.7)),
                );
                let inner = sr.shrink(4.0);
                let each = inner.width() / 3.0;
                let opts = [
                    (NumberPaletteKind::Classic, "经典"),
                    (NumberPaletteKind::Colorblind, "色盲友好"),
                    (NumberPaletteKind::HighContrast, "高对比"),
                ];
                for (i, (k, label)) in opts.iter().enumerate() {
                    let br = Rect::from_min_size(
                        Pos2::new(inner.left() + i as f32 * each, inner.top()),
                        Vec2::new(each, inner.height()),
                    );
                    let resp = ui.interact(br, ui.id().with(("nums", i)), Sense::click());
                    if state.nums == *k {
                        p.rect_filled(br, Rounding::same(999.0), pal.secondary_container);
                    }
                    p.text(
                        br.center(),
                        Align2::CENTER_CENTER,
                        *label,
                        FontId::new(13.0, FontFamily::Proportional),
                        if state.nums == *k {
                            pal.on_secondary_container
                        } else {
                            pal.on_variant
                        },
                    );
                    if resp.clicked() {
                        state.nums = *k;
                        out.changed = true;
                    }
                }
            }
            y += 40.0;

            // `.btn#th-reset{margin-top:20px; width:100%}`
            y += 20.0;
            {
                let br = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 34.0));
                let resp = ui.interact(br, ui.id().with("th_reset"), Sense::click());
                if resp.hovered() {
                    p.rect_filled(
                        br,
                        Rounding::same(999.0),
                        theme::mix_opaque(pal.primary, Color32::TRANSPARENT, 0.08),
                    );
                }
                p.rect_stroke(br, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
                p.text(
                    br.center(),
                    Align2::CENTER_CENTER,
                    "恢复默认主题",
                    FontId::new(13.0, FontFamily::Proportional),
                    pal.primary,
                );
                if resp.clicked() {
                    out.reset = true;
                }
            }
        },
    );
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
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("rp_layer"),
    ));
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

    // 返回按钮 36×36
    let back_r = Rect::from_min_size(
        Pos2::new(bar.left() + 14.0, bar.center().y - 18.0),
        Vec2::splat(36.0),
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
        let items: [(Option<&crate::svg::LazyIcon>, Color32, String, &str); 3] = [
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
                ic.draw(&painter, Pos2::new(rx + 6.5, ry), 13.0, icon_color);
            }
            painter.text(
                Pos2::new(rx + iw + tw * 0.5, ry),
                Align2::CENTER_CENTER,
                value,
                FontId::new(vs, FontFamily::Proportional),
                pal.on_bg,
            );
            painter.text(
                Pos2::new(r.center().x, r.bottom() - 9.0),
                Align2::CENTER_CENTER,
                label,
                FontId::new(10.0, FontFamily::Proportional),
                pal.on_variant,
            );
            x += w + gap;
        }

        // 重置视角按钮
        let rr = Rect::from_min_size(
            Pos2::new(stats_right + 8.0, bar.center().y - 18.0),
            Vec2::splat(36.0),
        );
        let resp = ui.interact(rr, ui.id().with("rp_reset"), Sense::click());
        painter.rect_stroke(rr, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
        stroke_icons::RESET_VIEW.draw(&painter, rr.center(), 16.0, pal.primary);
        if resp.clicked() {
            out.reset_view = true;
        }
    }

    // --- 棋盘区（.rp-board-scroll）---
    let dock_h = 132.0;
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
    let (_, repaint) = crate::renderer::render_replay_board(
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
    painter.text(
        Pos2::new(dock.left() + 14.0, dock.top() + 10.0 + 10.0),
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
        FontId::new(13.0, FontFamily::Proportional),
        pal.on_variant,
    );

    // 进度条（`.rp-range`）
    let range = Rect::from_min_size(
        Pos2::new(dock.left() + 14.0, dock.top() + 34.0),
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
        let cy = dock.top() + 34.0 + 20.0 + 8.0 + 21.0;
        let ctrl_w = dock.width().min(560.0) - 28.0;
        let cx0 = dock.center().x - ctrl_w * 0.5;
        let btn_h = 42.0;
        let btn_y = cy - btn_h * 0.5;

        // 上一步 42×42
        let prev = Rect::from_min_size(Pos2::new(cx0, btn_y), Vec2::splat(42.0));
        let r1 = ui.interact(prev, ui.id().with("rp_prev"), Sense::click());
        painter.rect_stroke(prev, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
        icons::SKIP.draw(&painter, prev.center(), 18.0, pal.primary);
        if r1.clicked() && cur_step > 0 {
            out.seek = Some(cur_step - 1);
        }

        // 播放/暂停（flex:1）
        let play_w = ctrl_w - 42.0 * 3.0 - 8.0 * 3.0;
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
        painter.text(
            Pos2::new(sx + 18.0 + 6.0, play.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::new(13.0, FontFamily::Proportional),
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
        painter.text(
            sp.center(),
            Align2::CENTER_CENTER,
            format!("{}×", replay.speed),
            FontId::new(13.0, FontFamily::Proportional),
            pal.primary,
        );
        if r4.clicked() {
            out.speed_cycle = true;
        }
    }

    out
}