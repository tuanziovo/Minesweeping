//! 主题与配色页及取色器弹窗。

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
