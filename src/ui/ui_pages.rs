//! 页面层 —— 与网页版 `index.html` 的 DOM 结构**逐层对应**。
//!
//! 网页版不是"弹窗"结构，而是：
//!
//! ```text
//! body
//!  ├── #top-bar           顶栏（56px，统计 3 项 + 4 个按钮）
//!  ├── #warning-bar       警告条（条件显示）
//!  ├── #game-area         棋盘区（flex:1）
//!  ├── #modal             结算弹窗（居中，max-width 420px）
//!  ├── #settings-overlay  设置面板（居中，max-width 560px）
//!  ├── #home              首页（**全屏**，背景 var(--bg)，向上滚动）
//!  ├── #sub               子页面（**全屏**，成就/战役/主题/战绩/回放共用）
//!  └── #status-toast      底部提示条
//! ```
//!
//! 关键点：`#home` 与 `#sub` 是**整屏铺满**的，不是小窗口。
//! 这正是旧版 Rust 版"丑"的主要原因 —— 旧版用 `egui::Window` 画小窗，
//! 视觉上和网页版完全不是一个东西。

use crate::ui::md3;
use crate::ui::md3::PainterW;
use crate::core::models::{fmt_sec, ActiveOverlay, Difficulty};
use crate::ui::svg::{icons, stroke_icons};
use crate::ui::theme::Palette;
use egui::{
    Align2, Color32, FontFamily, FontId, Pos2, Rect, Rounding, Sense, Stroke, Vec2,
};

/// 面板最大宽度 —— 对应网页版 `width:min(94vw,560px)`（设置）
/// 与 `width:min(92vw,420px)`（结算）。
pub const SHEET_MAX_W: f32 = 560.0;
pub const MODAL_MAX_W: f32 = 420.0;
pub const TOUCH_TARGET: f32 = 48.0;

/// Wrap prose to its available column instead of clipping or shrinking the font.
pub fn wrapped_text(
    painter: &egui::Painter,
    pos: Pos2,
    text: impl ToString,
    size: f32,
    color: Color32,
    width: f32,
) -> Rect {
    let galley = painter.layout(text.to_string(), FontId::proportional(size), color, width.max(1.0));
    let rect = Rect::from_min_size(pos, galley.size());
    painter.galley(pos, galley, color);
    rect
}

// ============================================================================
// 通用绘制骨架
// ============================================================================

/// 铺满整个屏幕的一层（对应 `.overlay`）。
///
/// 返回该层的 `Ui`，供内部继续铺内容。
pub fn full_screen_layer(
    ctx: &egui::Context,
    id: &str,
    bg: Color32,
    _dim_backdrop: bool,
) -> (Rect, egui::Painter) {
    let screen = ctx.screen_rect();
    let painter = ordered_painter(ctx, id);
    painter.rect_filled(screen, Rounding::ZERO, bg);
    (screen, painter)
}

/// 按层级分档。egui 每帧结束时会把“本帧未显示”的层排到同档的最底部，
/// 再次显示时**不会**回到上面，因此凡是会同时出现的页面/弹窗，
/// 上下关系不能依赖登记先后，必须用不同的 `Order` 固定下来：
/// 首页（可能垫在设置页下面）< 普通页面与面板 < 弹窗。Toast 用 `Debug` 压在最上。
fn layer_order(id: &str) -> egui::Order {
    if id.starts_with("home_") {
        egui::Order::Middle
    } else if ["nk_", "imp_", "cp_"].iter().any(|p| id.starts_with(p)) {
        egui::Order::Tooltip
    } else {
        egui::Order::Foreground
    }
}

/// 取得指定层的 painter，并**按调用顺序**登记层级。
///
/// egui 对没有登记到 area 顺序表里的 painter 层，是按 HashMap 迭代顺序绘制的，
/// 即同一帧里“先创建的层”不一定在下面。旧版本因此出现过：
/// 首页底部导航栏被画到了全屏背景**下面**，整排按钮不可见。
/// `move_to_top` 把层登记进顺序表，之后每帧稳定地按首次登记顺序叠放，
/// 绘制顺序与命中测试顺序也保持一致。
pub fn ordered_layer(ctx: &egui::Context, id: &str) -> egui::LayerId {
    let layer_id = egui::LayerId::new(layer_order(id), egui::Id::new(id));
    ctx.move_to_top(layer_id);
    layer_id
}

/// 同 [`ordered_layer`]，直接返回 painter。
pub fn ordered_painter(ctx: &egui::Context, id: &str) -> egui::Painter {
    ctx.layer_painter(ordered_layer(ctx, id))
}

/// 在指定层内创建一个可交互的 `Ui`，并铺一个全屏的“吸点击”区域，
/// 保证 overlay 不会把点击穿透到下层棋盘 —— 网页版 `.overlay` 是
/// `position:fixed` 全屏元素，本身就是个拦截层。
///
/// 同一页面里有多个 Ui 层时，只有**最底下那个**应当吸点击；
/// 其余层（导航栏、子页面正文等）用 [`layer_ui_over`]，
/// 否则上层的全屏吸附区会盖住下层所有按钮，导致点不到。
pub fn layer_ui(ctx: &egui::Context, id: &str, rect: Rect) -> egui::Ui {
    let screen = ctx.screen_rect();
    // The backdrop needs its own full-screen clip and registered Area bounds.
    // Putting this interaction in the panel Ui clips it to `rect`, allowing
    // toolbar buttons outside the panel to receive clicks through the overlay.
    let absorb = layer_ui_over(ctx, &format!("{id}__backdrop_input"), screen);
    let _ = absorb.interact(
        screen,
        absorb.id().with("__absorb"),
        Sense::click_and_drag(),
    );
    // Register the panel after the backdrop so its controls and later attached
    // body/navigation layers remain above the full-screen input barrier.
    layer_ui_over(ctx, id, rect)
}

/// 不吸点击的 `layer_ui`：用于叠在另一个已吸点击的层之上的附属层。
pub fn layer_ui_over(ctx: &egui::Context, id: &str, rect: Rect) -> egui::Ui {
    // Register the actual area bounds as well as its paint order. Ui::new alone
    // does not populate Areas, so rect_contains_pointer (and wheel scrolling)
    // otherwise sees the background layer even while buttons can receive clicks.
    egui::Area::new(egui::Id::new(id))
        .order(layer_order(id))
        .fixed_pos(rect.min)
        .constrain(false)
        .movable(false)
        .fade_in(false)
        .sense(Sense::hover())
        .show(ctx, |area_ui| { area_ui.allocate_space(rect.size()); });
    let layer_id = ordered_layer(ctx, id);
    let mut ui = egui::Ui::new(
        ctx.clone(),
        layer_id,
        egui::Id::new(id),
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Min)),
    );
    ui.set_clip_rect(rect);
    ui
}

/// 铺一层半透明遮罩并吸掉点击 —— 对应 `.overlay{background:#00000080}`。
pub fn backdrop(ctx: &egui::Context, id: &str, color: Color32) {
    let screen = ctx.screen_rect();
    let painter = ordered_painter(ctx, id);
    painter.rect_filled(screen, Rounding::ZERO, color);
}

/// 抽屉式面板矩形的规格 —— 对应 `.modal-content,.settings-panel`。
pub struct SheetSpec {
    /// `width:min(94vw, Xpx)`
    pub max_w: f32,
    /// `max-height:Yvh`
    pub max_h_ratio: f32,
    /// `border-radius:Zpx`
    pub radius: f32,
    /// 阴影扩散（`box-shadow:0 2px 8px #0000002e`）
    pub shadow: f32,
}

/// 按规格算出居中面板矩形。
pub fn sheet_rect(screen: Rect, spec: &SheetSpec) -> Rect {
    let w = (screen.width() * 0.94).min(spec.max_w);
    let h = screen.height() * spec.max_h_ratio;
    Rect::from_center_size(screen.center(), Vec2::new(w, h))
}

/// 画面板底板（背景 + 圆角 + 阴影 + 可选 1px 描边）。
pub fn draw_sheet(
    painter: &egui::Painter,
    rect: Rect,
    _pal: &Palette,
    spec: &SheetSpec,
    fill: Color32,
) {
    // `box-shadow:0 2px 8px #0000002e` —— 用多层半透明圆角矩形近似
    let layers = 6;
    for i in (1..=layers).rev() {
        let t = i as f32 / layers as f32;
        let grow = spec.shadow * t;
        let alpha = (10.0 * (1.0 - t) + 3.0) as u8;
        painter.rect_filled(
            rect.expand(grow),
            Rounding::same(spec.radius + grow),
            Color32::from_black_alpha(alpha),
        );
    }
    painter.rect_filled(rect, Rounding::same(spec.radius), fill);
}

/// 结算弹窗规格 —— `width:min(92vw,420px); max-height:min(86vh,...)`。
pub const MODAL_SPEC: SheetSpec = SheetSpec {
    max_w: 420.0,
    max_h_ratio: 0.86,
    radius: 16.0,
    shadow: 8.0,
};

/// 设置面板规格 —— `width:min(94vw,560px); max-height:88vh`。
pub const SETTINGS_SPEC: SheetSpec = SheetSpec {
    max_w: 560.0,
    max_h_ratio: 0.88,
    radius: 16.0,
    shadow: 8.0,
};

// ============================================================================
// #modal 结算弹窗
// ============================================================================

/// 结算弹窗所需数据（对应网页版 `showEndModal`）。
pub struct EndModalData {
    pub win: bool,
    pub cheated: bool,
    pub new_record: bool,
    pub ms: u64,
    pub flag_count: usize,
    pub useful_clicks: usize,
    pub bv3: usize,
    pub hints_used: usize,
    pub can_undo: bool,
    pub rows: usize,
    pub cols: usize,
    pub mines: usize,
    pub difficulty_name: &'static str,
}

/// 结算弹窗交互结果。
#[derive(Default)]
pub struct EndModalResult {
    pub replay_again: bool,
    pub undo: bool,
    pub home: bool,
    pub close: bool,
}

/// 绘制结算弹窗（对应 `#modal .modal-content`）。
///
/// 结构：
/// ```text
/// .modal-icon-wrap      padding:24px 24px 8px   → .modal-icon-circle 72×72 r24
/// .modal-text-section   padding:0 24px 12px     → 标题栏 + 右侧 quick-stats
/// .modal-stats-section  padding:0 24px 10px     → 2 列统计卡
/// .modal-actions-section padding:8px 24px 24px  → 4 个按钮，44px 高
/// ```
pub fn draw_end_modal(
    ctx: &egui::Context,
    pal: &Palette,
    d: &EndModalData,
) -> EndModalResult {
    let screen = md3::safe_content_rect(ctx);
    let enter_t = crate::ui::md3::enter_anim_t(ctx, "modal_enter", 0.24);
    let enter_ease = crate::ui::md3::ease_out_cubic(enter_t);
    let icon_t = crate::ui::md3::enter_anim_t(ctx, "modal_icon_pop", 0.36);
    let icon_scale = crate::ui::md3::spring_pop(icon_t);
    let bd_alpha = (128.0 * (0.45 + 0.55 * enter_ease)) as u8;
    backdrop(ctx, "modal_backdrop", Color32::from_rgba_unmultiplied(0, 0, 0, bd_alpha));
    // `@media (max-width:420px)`: pad=20, title=24px, width=min(94vw, 380px)
    let mobile_modal = screen.width() <= 420.0;
    let pad = if mobile_modal { 20.0 } else { 24.0 };
    let icon_top = if mobile_modal { 20.0 } else { 24.0 };
    let icon_bot = if mobile_modal { 6.0 } else { 8.0 };
    let icon_size = 72.0;
    let badge = if d.cheated {
        Some("本局使用了辅助")
    } else if d.win && d.new_record {
        Some("新纪录")
    } else {
        None
    };
    let title_fs = if mobile_modal { 24.0 } else { 28.0 };
    let title_h = if mobile_modal { 28.5 } else { 33.0 };
    let card_h = 60.0;
    let card_gap = 8.0;
    let btn_h = TOUCH_TARGET;
    let btn_gap = 8.0;

    // 精确计算内容高度（网页版自适应内容高度居中）
    let mut content_h: f32 = icon_top + icon_size + icon_bot;
    let mut text_h: f32 = 0.0;
    if badge.is_some() {
        text_h += 22.0 + 8.0;
    }
    text_h += title_h + 8.0;
    if d.cheated {
        text_h += 23.0;
    }
    text_h = text_h.max(6.0 + 18.0 * 4.0);
    content_h += text_h + 12.0;
    content_h += card_h + card_gap + card_h + 10.0;
    content_h += 8.0 + btn_h * 4.0 + btn_gap * 3.0 + pad;

    let w = if mobile_modal {
        (screen.width() * 0.94).min(380.0)
    } else {
        (screen.width() * 0.92).min(420.0)
    };
    let h = content_h.min(screen.height() * 0.86);
    let slide_y = 18.0 * (1.0 - enter_ease);
    let rect = Rect::from_center_size(screen.center() + Vec2::new(0.0, slide_y), Vec2::new(w, h));
    let painter = ordered_painter(ctx, "modal_panel");
    draw_sheet(&painter, rect, pal, &MODAL_SPEC, pal.surface1);

    let mut res = EndModalResult::default();
    let mut ui = layer_ui(ctx, "modal_ui", rect);
    ui.set_clip_rect(rect);

    let inner_w = rect.width() - pad * 2.0;
    egui::ScrollArea::vertical()
        .id_salt("end_modal_scroll")
        .auto_shrink([false, false])
        .show(&mut ui, |ui| {
    let painter = painter.with_clip_rect(ui.clip_rect().intersect(rect));
    let origin_y = ui.max_rect().top();
    let mut y = origin_y;

    // --- .modal-icon-wrap ---
    let icon_rect = Rect::from_min_size(
        Pos2::new(rect.left() + pad, y + icon_top),
        Vec2::splat(icon_size),
    );
    let icon_bg = if d.win {
        pal.tertiary_container
    } else {
        pal.mine_bg
    };
    let pop_rect = Rect::from_center_size(icon_rect.center(), Vec2::splat(icon_size * icon_scale));
    painter.rect_filled(pop_rect, Rounding::same(24.0 * icon_scale), icon_bg);
    if d.win {
        stroke_icons::CHECK.draw(&painter, pop_rect.center(), 48.0 * icon_scale, pal.on_bg);
    } else {
        crate::ui::renderer::draw_mine_icon(&painter, pop_rect.center(), 44.0 * icon_scale, pal.mine_fg);
    }
    y += icon_top + icon_size + icon_bot;

    // --- .modal-text-section ---
    let left_x = rect.left() + pad;
    let text_sec_top = y;
    let quick_w = 72.0;
    let _title_w = inner_w - quick_w - 10.0;

    if let Some(b) = badge {
        let bw = painter
            .layout_no_wrap(
                b.to_string(),
                FontId::new(12.0, FontFamily::Proportional),
                Color32::WHITE,
            )
            .size()
            .x
            + 20.0;
        let br = Rect::from_min_size(Pos2::new(left_x, y), Vec2::new(bw, 22.0));
        painter.rect_filled(br, Rounding::same(999.0), pal.tertiary_container);
        painter.text_w(
            br.center(),
            Align2::CENTER_CENTER,
            b,
            FontId::new(12.0, crate::ui::md3::wf(800)),
            pal.on_bg,
        );
        y += 22.0 + 8.0;
    }

    painter.text_w(
        Pos2::new(left_x, y + title_h * 0.5),
        Align2::LEFT_CENTER,
        if d.win { "通关" } else { "踩雷" },
        FontId::new(title_fs, crate::ui::md3::wf(800)),
        pal.on_bg,
    );
    y += title_h + 8.0;

    y = y.max(text_sec_top + 6.0 + 18.0 * 4.0);
    if d.cheated {
        let text_rect = wrapped_text(
            &painter, Pos2::new(left_x, y + 4.0),
            "辅助局 · 不计成绩", 14.0, pal.on_variant, inner_w,
        );
        y = text_rect.bottom() + 4.0;
    }

    // --- .modal-quick-stats（右上角 4 行小字）---
    {
        let ms = d.ms;
        let bv3s = if ms > 0 {
            format!("{:.2}", d.bv3 as f64 / (ms as f64 / 1000.0))
        } else {
            "0.00".to_string()
        };
        let ioe = if d.useful_clicks > 0 {
            format!("{:.2}", d.bv3 as f64 / d.useful_clicks as f64)
        } else {
            "0.00".to_string()
        };
        let rows = [
            ("3BV", d.bv3.to_string()),
            ("3BV/s", bv3s),
            ("IOE", ioe),
            ("提示", format!("{}次", d.hints_used)),
        ];
        let qx = rect.right() - pad;
        let mut qy = text_sec_top + 6.0;
        for (k, v) in rows {
            let vw = painter
                .layout_no_wrap(
                    v.clone(),
                    FontId::new(15.0, FontFamily::Proportional),
                    Color32::WHITE,
                )
                .size()
                .x;
            let kw = painter
                .layout_no_wrap(
                    k.to_string(),
                    FontId::new(12.0, FontFamily::Proportional),
                    Color32::WHITE,
                )
                .size()
                .x;
            // `.quick-stat{justify-content:flex-end; align-items:baseline; gap:7px}`
            painter.text_w(
                Pos2::new(qx, qy + 9.0),
                Align2::RIGHT_CENTER,
                v,
                FontId::new(15.0, crate::ui::md3::wf(800)),
                pal.on_bg,
            );
            painter.text_w(
                Pos2::new(qx - vw - 7.0, qy + 9.5),
                Align2::RIGHT_CENTER,
                k,
                FontId::new(12.0, crate::ui::md3::wf(600)),
                pal.on_variant,
            );
            let _ = kw;
            qy += 18.0;
        }
    }

    y += 12.0;

    // --- .modal-stats-section ---
    // `.modal-stats{grid-template-columns:repeat(2,1fr); gap:8px}`
    let card_w = (inner_w - card_gap) * 0.5;

    // 用时卡（跨两列）
    {
        let cr = Rect::from_min_size(Pos2::new(rect.left() + pad, y), Vec2::new(inner_w, card_h));
        painter.rect_filled(cr, Rounding::same(16.0), pal.surface2);
        painter.text_w(
            Pos2::new(cr.center().x, cr.top() + 13.0),
            Align2::CENTER_CENTER,
            "用时",
            FontId::new(12.0, crate::ui::md3::wf(600)),
            pal.on_variant,
        );
        let sec = d.ms / 1000;
        let cs = (d.ms % 1000) / 10;
        let main = fmt_sec(sec);
        let frac = format!(".{:02}", cs);
        // 主数值 18px/800，小数部分 `.cs{font-size:.58em;opacity:.72}`
        let mw = painter
            .layout_no_wrap(
                main.clone(),
                FontId::new(18.0, FontFamily::Proportional),
                Color32::WHITE,
            )
            .size()
            .x;
        let fw = painter
            .layout_no_wrap(
                frac.clone(),
                FontId::new(18.0 * 0.58, FontFamily::Proportional),
                Color32::WHITE,
            )
            .size()
            .x;
        let unit = if d.ms < 60_000 { " 秒" } else { "" };
        let uw = if unit.is_empty() {
            0.0
        } else {
            painter
                .layout_no_wrap(
                    unit.to_string(),
                    FontId::new(12.0, FontFamily::Proportional),
                    Color32::WHITE,
                )
                .size()
                .x
        };
        let total = mw + fw + uw;
        let sx = cr.center().x - total * 0.5;
        painter.text_w(
            Pos2::new(sx, cr.bottom() - 14.0),
            Align2::LEFT_CENTER,
            main,
            FontId::new(18.0, crate::ui::md3::wf(800)),
            pal.on_bg,
        );
        painter.text_w(
            Pos2::new(sx + mw, cr.bottom() - 15.0),
            Align2::LEFT_CENTER,
            frac,
            FontId::new(18.0 * 0.58, crate::ui::md3::wf(700)),
            crate::ui::theme::mix_opaque(pal.on_bg, pal.surface2, 0.72),
        );
        if !unit.is_empty() {
            painter.text_w(
                Pos2::new(sx + mw + fw, cr.bottom() - 14.0),
                Align2::LEFT_CENTER,
                unit,
                FontId::new(12.0, crate::ui::md3::wf(600)),
                pal.on_variant,
            );
        }
        y += card_h + card_gap;
    }

    // 插旗 / 有效点击
    for (i, (label, value, unit)) in [
        ("插旗", d.flag_count.to_string(), "个"),
        ("有效点击", d.useful_clicks.to_string(), "次"),
    ]
    .iter()
    .enumerate()
    {
        let cr = Rect::from_min_size(
            Pos2::new(rect.left() + pad + i as f32 * (card_w + card_gap), y),
            Vec2::new(card_w, card_h),
        );
        painter.rect_filled(cr, Rounding::same(16.0), pal.surface2);
        painter.text_w(
            Pos2::new(cr.center().x, cr.top() + 13.0),
            Align2::CENTER_CENTER,
            *label,
            FontId::new(12.0, crate::ui::md3::wf(600)),
            pal.on_variant,
        );
        let vw = painter
            .layout_no_wrap(
                value.clone(),
                FontId::new(18.0, FontFamily::Proportional),
                Color32::WHITE,
            )
            .size()
            .x;
        let uw = painter
            .layout_no_wrap(
                format!(" {}", unit),
                FontId::new(12.0, FontFamily::Proportional),
                Color32::WHITE,
            )
            .size()
            .x;
        let sx = cr.center().x - (vw + uw) * 0.5;
        painter.text_w(
            Pos2::new(sx, cr.bottom() - 14.0),
            Align2::LEFT_CENTER,
            value.clone(),
            FontId::new(18.0, crate::ui::md3::wf(800)),
            pal.on_bg,
        );
        painter.text_w(
            Pos2::new(sx + vw, cr.bottom() - 14.0),
            Align2::LEFT_CENTER,
            format!(" {}", unit),
            FontId::new(12.0, crate::ui::md3::wf(600)),
            pal.on_variant,
        );
    }
    y += card_h + 10.0;

    // --- .modal-actions-section ---
    // 按钮 `width:100%; min-height:44px; font-size:15px`
    y += 8.0;
    let actions = [
        (true, "再来一局"),
        (d.can_undo, "撤销最后一步"),
        (true, "主页"),
        (true, "关闭"),
    ];
    for (i, (enabled, label)) in actions.iter().enumerate() {
        let br = Rect::from_min_size(Pos2::new(rect.left() + pad, y), Vec2::new(inner_w, btn_h));
        let resp = ui.interact(br, ui.id().with(("modal_btn", i)), Sense::click());
        let is_primary = i == 0;
        if is_primary {
            let bg = if resp.is_pointer_button_down_on() {
                pal.accent_hover
            } else {
                pal.primary
            };
            painter.rect_filled(br, Rounding::same(999.0), bg);
            painter.text_w(
                br.center(),
                Align2::CENTER_CENTER,
                *label,
                FontId::new(15.0, crate::ui::md3::wf(600)),
                pal.on_primary,
            );
        } else {
            let fg = if *enabled {
                pal.primary
            } else {
                crate::ui::theme::mix_opaque(pal.outline, pal.surface1, 0.38)
            };
            if (resp.hovered() || resp.is_pointer_button_down_on()) && *enabled {
                painter.rect_filled(
                    br,
                    Rounding::same(999.0),
                    crate::ui::theme::mix_opaque(pal.primary, Color32::TRANSPARENT, 0.08),
                );
            }
            painter.rect_stroke(br, Rounding::same(999.0), Stroke::new(1.0_f32, fg));
            painter.text_w(
                br.center(),
                Align2::CENTER_CENTER,
                *label,
                FontId::new(15.0, crate::ui::md3::wf(600)),
                fg,
            );
        }
        if resp.clicked() && *enabled {
            match i {
                0 => res.replay_again = true,
                1 => res.undo = true,
                2 => res.home = true,
                _ => res.close = true,
            }
        }
        y += btn_h + 8.0;
    }
    ui.allocate_space(Vec2::new(rect.width(), y - origin_y + pad - 8.0));
    });

    res
}

// ============================================================================
// #home 首页 —— 全屏
// ============================================================================

/// 首页模式卡定义（对应 `MineHome.register(...)`）。
pub struct ModeDef {
    pub icon: fn() -> &'static crate::ui::svg::LazyIcon,
    pub title: &'static str,
    pub subtitle: &'static str,
    /// 点击后要做的事。
    pub action: ModeAction,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ModeAction {
    StartTraditional,
    StartNoGuess,
    OpenCustom,
    Daily,
    Campaign,
    Puzzles,
    Tutorial,
}

/// 首页模式卡列表（3.0 扩展为 7 张卡片：新增「残局精选」与「定式学堂」）。
pub fn mode_defs() -> [ModeDef; 7] {
    [
        ModeDef {
            icon: || &icons::MODE_CLASSIC,
            title: "经典模式",
            subtitle: "随机布雷",
            action: ModeAction::StartTraditional,
        },
        ModeDef {
            icon: || &icons::MODE_NOGUESS,
            title: "无猜模式",
            subtitle: "纯逻辑可解",
            action: ModeAction::StartNoGuess,
        },
        ModeDef {
            icon: || &icons::MODE_CUSTOM,
            title: "自定义棋盘",
            subtitle: "自由设雷数",
            action: ModeAction::OpenCustom,
        },
        ModeDef {
            icon: || &icons::MODE_DAILY,
            title: "每日挑战",
            subtitle: "每日固定局",
            action: ModeAction::Daily,
        },
        ModeDef {
            icon: || &icons::MODE_CAMPAIGN,
            title: "战役闯关",
            subtitle: "50 关 · 星级评价",
            action: ModeAction::Campaign,
        },
        ModeDef {
            icon: || &icons::MODE_NOGUESS,
            title: "残局精选",
            subtitle: "1,000 道无猜残局",
            action: ModeAction::Puzzles,
        },
        ModeDef {
            icon: || &icons::MODE_CUSTOM,
            title: "定式学堂",
            subtitle: "15 关交互定式",
            action: ModeAction::Tutorial,
        },
    ]
}

/// 首页底部导航（`.home-nav`）。
pub struct HomeNav {
    pub icon: fn() -> &'static crate::ui::svg::LazyIcon,
    pub label: &'static str,
    pub target: ActiveOverlay,
}

/// 首页导航列表 —— 顺序：战绩 / 成就 / 主题 / 设置。
pub fn home_nav() -> [HomeNav; 4] {
    [
        HomeNav {
            icon: || &icons::STATS,
            label: "战绩",
            target: ActiveOverlay::Stats,
        },
        HomeNav {
            icon: || &icons::CUP,
            label: "成就",
            target: ActiveOverlay::Achievements,
        },
        HomeNav {
            icon: || &icons::PALETTE,
            label: "主题",
            target: ActiveOverlay::Theme,
        },
        HomeNav {
            icon: || &icons::TUNE,
            label: "设置",
            target: ActiveOverlay::Settings,
        },
    ]
}

/// 首页交互结果。
#[derive(Default)]
pub struct HomeResult {
    pub continue_game: bool,
    pub difficulty: Option<Difficulty>,
    pub mode_action: Option<ModeAction>,
    pub nav: Option<ActiveOverlay>,
}

/// 绘制首页（对应 `#home`）。
///
/// 结构（`.home-panel`，`max-width:560px`，`padding:20px 16px 0`，`gap:12px`）：
/// 1. `.home-hero` → `h1` 30px/700
/// 2. `#home-continue`（条件显示）→ 主色大按钮 52px 高
/// 3. `.home-label` 难度 + `.seg` 三段
/// 4. `.home-hint` 12px
/// 5. `.home-label` 玩法 + `.home-grid` 两列模式卡
/// 6. `.home-nav` 底部导航（sticky）
pub fn draw_home(
    ctx: &egui::Context,
    pal: &Palette,
    can_continue: bool,
    difficulty: Difficulty,
    hint_text: &str,
    scroll_y: &mut f32,
) -> HomeResult {
    draw_home_with_campaign(ctx, pal, can_continue, difficulty, hint_text, None, None, scroll_y)
}

pub fn draw_home_with_campaign(
    ctx: &egui::Context,
    pal: &Palette,
    can_continue: bool,
    difficulty: Difficulty,
    hint_text: &str,
    campaign_passed: Option<usize>,
    campaign_stars: Option<u32>,
    scroll_y: &mut f32,
) -> HomeResult {
    let screen = md3::safe_content_rect(ctx);
    let (_, painter) = full_screen_layer(ctx, "home_layer", pal.bg, false);

    // 面板宽度：`max-width:560px`，`@media(min-width:640px){max-width:min(760px,92vw)}`
    let panel_w = if screen.width() >= 640.0 {
        (screen.width() * 0.92).min(760.0)
    } else {
        screen.width().min(SHEET_MAX_W)
    };
    let pad_x = if screen.width() >= 640.0 { 24.0 } else { 16.0 };
    let content_w = panel_w - pad_x * 2.0;
    let left = screen.center().x - panel_w * 0.5 + pad_x;

    let mut res = HomeResult::default();

    // 底栏高度：`.home-nav{padding:6px 16px 6px}` + 46px 内容
    let nav_h = 61.0;
    let body_top = screen.top() + 20.0;
    let body_bottom = screen.bottom() - nav_h;

    let mut ui2 = layer_ui(
        ctx,
        "home_body",
        Rect::from_min_max(
            Pos2::new(left, body_top),
            Pos2::new(left + content_w, body_bottom),
        ),
    );

    // --- 内容（可滚动）---
    // 内容用 painter 绝对定位绘制，滚动区域本身看不到它们的尺寸，
    // 所以：① 以滚动区内容原点（已含滚动偏移）为基准排版；
    // ② 排版结束后用 allocate_space 告诉 ScrollArea 真实内容高度；
    // ③ 不再每帧强制 vertical_scroll_offset（旧代码把偏移设成内容高度，
    //    既无法滚动，也会在小屏上把内容顶出可视区）。
    let body_rect = Rect::from_min_max(
        Pos2::new(screen.left(), body_top),
        Pos2::new(screen.right(), body_bottom),
    );
    let full_painter = painter.clone();
    let painter = painter.with_clip_rect(body_rect);
    let scroll_out = egui::ScrollArea::vertical()
        .id_salt("home_scroll")
        .auto_shrink([false, false])
        .show(&mut ui2, |ui| {
            let origin_y = ui.max_rect().top();
            let mut y = origin_y;

            // 1. `.home-hero{padding:16px 4px 8px}` h1 30px/700
            painter.text_w(
                Pos2::new(left + 4.0, y + 16.0 + 16.5),
                Align2::LEFT_CENTER,
                "扫雷",
                FontId::new(30.0, crate::ui::md3::wf(700)),
                pal.on_bg,
            );
            y += 16.0 + 33.0 + 8.0 + 12.0; // hero 末尾 + `.home-panel{gap:12px}`

            // 2. `#home-continue`：`min-height:52px; border-radius:16px; font-size:15px`
            if can_continue {
                let r = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 52.0));
                let resp = ui.interact(r, ui.id().with("home_continue"), Sense::click());
                let bg = if resp.is_pointer_button_down_on() {
                    pal.accent_hover
                } else {
                    pal.primary
                };
                painter.rect_filled(r, Rounding::same(16.0), bg);
                // 图标 24px + 8px 间距 + 文字
                let icon_sz = 24.0;
                let txt = "继续当前游戏";
                let tw = painter
                    .layout_no_wrap(
                        txt.to_string(),
                        FontId::new(15.0, FontFamily::Proportional),
                        Color32::WHITE,
                    )
                    .size()
                    .x;
                let total = icon_sz + 8.0 + tw;
                let sx = r.center().x - total * 0.5;
                icons::PLAY.draw(
                    &painter,
                    Pos2::new(sx + icon_sz * 0.5, r.center().y),
                    icon_sz,
                    pal.on_primary,
                );
                painter.text_w(
                    Pos2::new(sx + icon_sz + 8.0, r.center().y),
                    Align2::LEFT_CENTER,
                    txt,
                    FontId::new(15.0, crate::ui::md3::wf(600)),
                    pal.on_primary,
                );
                if resp.clicked() {
                    res.continue_game = true;
                }
                y += 52.0 + 12.0;
            }

            // 3. `.home-label{margin:10px 4px 0; font-size:13px/600; letter-spacing:.04em}`
            // `.home-label{margin:10px 4px 0}` 文字高 19px，其后 gap 12px
            y += 10.0;
            painter.text_w(
                Pos2::new(left + 4.0, y + 9.5),
                Align2::LEFT_CENTER,
                "难度",
                FontId::new(13.0, crate::ui::md3::wf(600)),
                pal.on_variant,
            );
            y += 19.0 + 12.0;

            // `.seg{border:1px solid var(--out); border-radius:999px; overflow:hidden}`
            // `.seg .btn{flex:1; min-height:40px; border-radius:0; font-size:14px/600}`
            // `.seg .btn.active{background:var(--sc); color:var(--onsc)}`，激活项左侧显示 18px 对勾，
            // `.seg .btn+.btn{border-left:1px solid var(--out)}`（整格高度的竖线）。
            let diff_options = ["简单", "中等", "困难"];
            let active_idx = match difficulty {
                Difficulty::Easy => 0,
                Difficulty::Medium => 1,
                Difficulty::Hard => 2,
                _ => usize::MAX,
            };
            {
                let r = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 50.0));
                let inner = r.shrink(1.0);
                let each = inner.width() / 3.0;
                if active_idx < 3 {
                    let anim_dur = if md3::reduce_motion(ctx) { 0.0 } else { 0.18 };
                    let pill_pos = ctx.animate_value_with_time(
                        egui::Id::new("home_diff_pill_x"),
                        active_idx as f32,
                        anim_dur,
                    );
                    let px = inner.left() + pill_pos * each;
                    let pill_r = Rect::from_min_size(Pos2::new(px, inner.top()), Vec2::new(each, inner.height()));
                    let pill_rnd = Rounding {
                        nw: if pill_pos < 0.5 { 23.0 } else { 0.0 },
                        sw: if pill_pos < 0.5 { 23.0 } else { 0.0 },
                        ne: if pill_pos > 1.5 { 23.0 } else { 0.0 },
                        se: if pill_pos > 1.5 { 23.0 } else { 0.0 },
                    };
                    painter.rect_filled(pill_r, pill_rnd, pal.secondary_container);
                }
                for i in 0..3 {
                    let cr = Rect::from_min_size(
                        Pos2::new(inner.left() + i as f32 * each, inner.top()),
                        Vec2::new(each, inner.height()),
                    );
                    let resp = ui.interact(cr, ui.id().with(("home_diff", i)), Sense::click());
                    // 只有两端的格子会被外层胶囊裁出圆角
                    let rnd = Rounding {
                        nw: if i == 0 { 20.0 } else { 0.0 },
                        sw: if i == 0 { 20.0 } else { 0.0 },
                        ne: if i == 2 { 20.0 } else { 0.0 },
                        se: if i == 2 { 20.0 } else { 0.0 },
                    };
                    if i != active_idx && (resp.is_pointer_button_down_on() || resp.hovered()) {
                        painter.rect_filled(
                            cr,
                            rnd,
                            crate::ui::theme::mix_opaque(pal.secondary_container, Color32::TRANSPARENT, 0.45),
                        );
                    }
                    let fg = if i == active_idx { pal.on_secondary_container } else { pal.on_bg };
                    // 文字 + （激活时）18px 对勾 + 6px 间距，整体居中
                    let tw = painter
                        .layout_no_wrap(
                            diff_options[i].to_string(),
                            FontId::new(14.0, FontFamily::Proportional),
                            fg,
                        )
                        .size()
                        .x;
                    let icon_w = if i == active_idx { 18.0 + 6.0 } else { 0.0 };
                    let sx = cr.center().x - (tw + icon_w) * 0.5;
                    if i == active_idx {
                        icons::CHECK.draw(
                            &painter,
                            Pos2::new(sx + 9.0, cr.center().y),
                            18.0,
                            fg,
                        );
                    }
                    painter.text_w(
                        Pos2::new(sx + icon_w, cr.center().y),
                        Align2::LEFT_CENTER,
                        diff_options[i],
                        FontId::new(14.0, crate::ui::md3::wf(600)),
                        fg,
                    );
                    if resp.clicked() {
                        res.difficulty = Some(match i {
                            0 => Difficulty::Easy,
                            2 => Difficulty::Hard,
                            _ => Difficulty::Medium,
                        });
                    }
                }
                for i in 1..3 {
                    let x = inner.left() + i as f32 * each;
                    painter.vline(x, inner.y_range(), Stroke::new(1.0_f32, pal.outline));
                }
                painter.rect_stroke(r, Rounding::same(24.0), Stroke::new(1.0_f32, pal.outline));
            }
            y += 50.0 + 12.0;

            // 4. `.home-hint{margin:0 4px; font-size:12px; color:var(--muted)}`
            if !hint_text.is_empty() {
                painter.text_w(
                    Pos2::new(left + 4.0, y + 8.5),
                    Align2::LEFT_CENTER,
                    hint_text,
                    FontId::new(12.0, crate::ui::md3::wf(400)),
                    pal.on_variant,
                );
                y += 17.0 + 12.0;
            }

            // 5. `.home-label` 玩法
            y += 10.0;
            painter.text_w(
                Pos2::new(left + 4.0, y + 9.5),
                Align2::LEFT_CENTER,
                "玩法",
                FontId::new(13.0, crate::ui::md3::wf(600)),
                pal.on_variant,
            );
            y += 19.0 + 12.0;

            // `.home-grid{grid-template-columns:1fr 1fr; gap:10px}`（≥640px 时 3 列）
            // 战役卡自动通栏/补齐末行，避免落单半行卡片。
            let cols = if screen.width() >= 640.0 { 3 } else { 2 };
            let gap = 10.0;
            let card_w = (content_w - gap * (cols as f32 - 1.0)) / cols as f32;
            let stacked = card_w < 190.0;
            let card_h = if stacked { 100.0 } else { 72.0 };
            let full_row_h = 72.0;
            let defs = mode_defs();
            for (i, m) in defs.iter().enumerate() {
                let is_campaign = m.action == ModeAction::Campaign;
                let (cr, card_stacked) = if is_campaign && cols == 2 {
                    let row = 2_f32;
                    (
                        Rect::from_min_size(
                            Pos2::new(left, y + row * (card_h + gap)),
                            Vec2::new(content_w, full_row_h),
                        ),
                        false,
                    )
                } else if is_campaign && cols == 3 {
                    (
                        Rect::from_min_size(
                            Pos2::new(left, y + 2.0 * (card_h + gap)),
                            Vec2::new(content_w, full_row_h),
                        ),
                        false,
                    )
                } else if i > 4 {
                    let idx = i - 5;
                    let (col, top_y) = if cols == 2 {
                        (idx % 2, y + 2.0 * (card_h + gap) + full_row_h + gap)
                    } else {
                        // 3 列布局下第 2 行前 4 张之外的两张（残局/定式）直接补齐第 2 行后两列，避免右下留空。
                        (1 + (idx % 2), y + (card_h + gap))
                    };
                    (
                        Rect::from_min_size(
                            Pos2::new(left + col as f32 * (card_w + gap), top_y),
                            Vec2::new(card_w, card_h),
                        ),
                        stacked,
                    )
                } else {
                    let col = i % cols;
                    let row = i / cols;
                    (
                        Rect::from_min_size(
                            Pos2::new(
                                left + col as f32 * (card_w + gap),
                                y + row as f32 * (card_h + gap),
                            ),
                            Vec2::new(card_w, card_h),
                        ),
                        stacked,
                    )
                };
                let resp = ui.interact(cr, ui.id().with(("mode_card", i)), Sense::click());
                let bg = if resp.hovered() || resp.is_pointer_button_down_on() {
                    pal.surface4
                } else {
                    pal.surface3
                };
                painter.rect_filled(cr, Rounding::same(16.0), bg);
                // `.mc-icon{width:40px;height:40px;border-radius:12px;background:var(--sc)}`
                let icon_box = Rect::from_min_size(
                    if card_stacked {
                        Pos2::new(cr.center().x - 20.0, cr.top() + 10.0)
                    } else {
                        Pos2::new(cr.left() + 15.0, cr.center().y - 20.0)
                    },
                    Vec2::splat(40.0),
                );
                painter.rect_filled(icon_box, Rounding::same(16.0), pal.secondary_container);
                (m.icon)().draw(
                    &painter,
                    icon_box.center(),
                    24.0,
                    pal.on_secondary_container,
                );
                let sub = if is_campaign {
                    if let Some(passed) = campaign_passed {
                        crate::core::i18n::t_fmt(
                            "mode.campaign.sub",
                            &[
                                ("done", passed.to_string()),
                                ("total", "50".to_string()),
                                ("stars", campaign_stars.unwrap_or(passed as u32).to_string()),
                            ],
                        )
                    } else {
                        m.subtitle.to_string()
                    }
                } else {
                    m.subtitle.to_string()
                };
                if card_stacked {
                    painter.text_w(
                        Pos2::new(cr.center().x, cr.bottom() - 31.0),
                        Align2::CENTER_CENTER,
                        m.title,
                        FontId::new(15.0, md3::wf(600)),
                        pal.on_bg,
                    );
                    painter.text_w(
                        Pos2::new(cr.center().x, cr.bottom() - 14.0),
                        Align2::CENTER_CENTER,
                        &sub,
                        FontId::new(12.0, md3::wf(400)),
                        pal.on_variant,
                    );
                } else {
                    painter.text_w(
                        Pos2::new(icon_box.right() + 12.0, cr.center().y - 9.0),
                        Align2::LEFT_CENTER,
                        m.title,
                        FontId::new(15.0, md3::wf(600)),
                        pal.on_bg,
                    );
                    painter.text_w(
                        Pos2::new(icon_box.right() + 12.0, cr.center().y + 11.0),
                        Align2::LEFT_CENTER,
                        &sub,
                        FontId::new(12.0, md3::wf(400)),
                        pal.on_variant,
                    );
                }
                if resp.clicked() {
                    res.mode_action = Some(m.action);
                }
            }
            if cols == 2 {
                y += 3.0 * (card_h + gap) + full_row_h + 12.0;
            } else {
                y += 2.0 * (card_h + gap) + full_row_h + 12.0;
            }

            // `.home-keys`（桌面端才显示）—— 移动端隐藏，这里省略

            // 告知 ScrollArea 内容总高度（含底部留白），使其可滚动
            let total_h = (y - origin_y).max(0.0);
            ui.allocate_space(Vec2::new(content_w, total_h));
        });
    *scroll_y = scroll_out.state.offset.y;

    // --- 6. `.home-nav` 底部导航（sticky）---
    let nav_rect = Rect::from_min_max(
        Pos2::new(screen.left(), screen.bottom() - nav_h),
        Pos2::new(screen.right(), screen.bottom()),
    );
    full_painter
        .rect_filled(nav_rect, Rounding::ZERO, pal.surface2);
    // `.home-nav{padding:6px 16px}`：按钮区与内容区同宽（左右各 16px），4 等分
    let nav_inner = Rect::from_min_size(
        Pos2::new(left, nav_rect.top() + 6.0),
        Vec2::new(content_w, 49.0),
    );
    let mut nav_ui = layer_ui_over(ctx, "home_nav", nav_inner);
    nav_ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let each = content_w / 4.0;
        for item in home_nav().iter() {
            if md3::nav_button(ui, (item.icon)(), item.label, each, pal).clicked() {
                res.nav = Some(item.target);
            }
        }
    });

    res
}

// ============================================================================
// #sub 子页面外壳 —— 全屏
// ============================================================================

/// 子页面绘制结果。
#[derive(Default)]
pub struct SubResult {
    pub back: bool,
}

/// 子页面外壳（对应 `.sub-panel` + `.sub-head`）。
pub fn draw_sub_shell(
    ctx: &egui::Context,
    pal: &Palette,
    title: &str,
    body: impl FnOnce(&mut egui::Ui, &egui::Painter, f32, f32),
) -> SubResult {
    let screen = md3::safe_content_rect(ctx);
    let (_, painter) = full_screen_layer(ctx, "sub_layer", pal.bg, false);

    let panel_w = if screen.width() >= 640.0 {
        (screen.width() * 0.92).min(760.0)
    } else {
        screen.width().min(SHEET_MAX_W)
    };
    let pad_x = if screen.width() >= 640.0 { 24.0 } else { 16.0 };
    let content_w = panel_w - pad_x * 2.0;
    let left = screen.center().x - panel_w * 0.5 + pad_x;

    let mut res = SubResult::default();

    // `.sub-head{display:flex; align-items:center; gap:8px; padding:4px 0 6px}`
    let sub_t = crate::ui::md3::ease_out_cubic(crate::ui::md3::enter_anim_t(ctx, "sub_enter", 0.20));
    let sub_slide = 14.0 * (1.0 - sub_t);
    let head_top = screen.top() + 12.0 + sub_slide;
    let head_h = 58.0;
    let mut head_ui = layer_ui(
        ctx,
        "sub_head",
        Rect::from_min_size(Pos2::new(left, head_top + 5.0), Vec2::new(content_w, TOUCH_TARGET)),
    );
    head_ui.horizontal(|ui| {
        // `.btn-close{width:32px;height:32px}` 内含 22px 返回箭头
        let (r, resp) = ui.allocate_exact_size(Vec2::splat(TOUCH_TARGET), Sense::click());
        if resp.hovered() || resp.is_pointer_button_down_on() {
            ui.painter().rect_filled(
                r,
                Rounding::same(999.0),
                crate::ui::theme::mix_opaque(pal.on_bg, Color32::TRANSPARENT, 0.08),
            );
        }
        icons::BACK.draw(&ui.painter().clone(), r.center(), 22.0, pal.on_variant);
        if resp.clicked() {
            res.back = true;
        }
        ui.add_space(4.0);
        // `.sub-head h2{font-size:22px}`
        ui.painter().text_w(
            Pos2::new(r.right() + 8.0, r.center().y),
            Align2::LEFT_CENTER,
            title,
            FontId::new(22.0, crate::ui::md3::wf(700)),
            pal.on_bg,
        );
    });

    let body_top = head_top + head_h + 10.0;
    let body_rect = Rect::from_min_max(
        Pos2::new(left, body_top),
        Pos2::new(left + content_w, screen.bottom() - 28.0),
    );
    let mut body_ui2 = layer_ui_over(ctx, "sub_body", body_rect);
    // painter 也要裁剪到正文区域，否则滚动出去的内容会画到标题栏上。
    let painter = painter.with_clip_rect(body_rect.expand2(Vec2::new(pad_x, 2.0)));
    // 正文用 painter 绝对定位绘制，ScrollArea 自己不知道内容多高。
    // 做法：以滚动区内容原点（已含滚动偏移）为起点交给 `body`；
    // 事后统计这次 `body` 往图层里新增的图元的底边，据此 allocate_space，
    // 这样成就 / 战绩 / 主题 / 战役这些长页面才能真正滚动到底。
    let layer = painter.layer_id();
    egui::ScrollArea::vertical()
        .id_salt(("sub_scroll", title))
        .auto_shrink([false, false])
        .show(&mut body_ui2, |ui| {
            let origin_y = ui.max_rect().top();
            let before = ctx.graphics(|g| g.get(layer).map(|l| l.all_entries().len()).unwrap_or(0));
            body(ui, &painter, left, origin_y);
            let bottom = ctx.graphics(|g| {
                g.get(layer)
                    .map(|l| {
                        l.all_entries()
                            .skip(before)
                            .map(|e| e.shape.visual_bounding_rect().bottom())
                            .filter(|b| b.is_finite())
                            .fold(origin_y, f32::max)
                    })
                    .unwrap_or(origin_y)
            });
            let h = (bottom - origin_y + 16.0).max(0.0);
            ui.allocate_space(Vec2::new(content_w, h));
        });

    res
}

// ============================================================================
// #settings-overlay 设置面板
// ============================================================================

/// 设置面板交互结果。
#[derive(Default)]
pub struct SettingsResult {
    pub close: bool,
    pub go_home: bool,
    pub open_theme: bool,
    pub apply_custom: bool,
    pub reset_all: bool,
}
/// 网页版 `.seg`：1px 描边的胶囊，等分矩形格，激活格填 secondary-container，
/// 格间有整高竖线；`check` 为真时激活项前显示 18px 对勾。返回被点击的下标。
pub fn outline_seg(
    ui: &mut egui::Ui,
    painter: &egui::Painter,
    pal: &Palette,
    r: Rect,
    labels: &[&str],
    active: usize,
    check: bool,
    id: &str,
) -> Option<usize> {
    let n = labels.len();
    let inner = r.shrink(1.0);
    let each = inner.width() / n as f32;
    let mut clicked = None;
    for i in 0..n {
        let cr = Rect::from_min_size(
            Pos2::new(inner.left() + i as f32 * each, inner.top()),
            Vec2::new(each, inner.height()),
        );
        let resp = ui.interact(cr, ui.id().with((id, i)), Sense::click());
        let rnd = Rounding {
            nw: if i == 0 { 20.0 } else { 0.0 },
            sw: if i == 0 { 20.0 } else { 0.0 },
            ne: if i + 1 == n { 20.0 } else { 0.0 },
            se: if i + 1 == n { 20.0 } else { 0.0 },
        };
        if i == active {
            painter.rect_filled(cr, rnd, pal.secondary_container);
        } else if resp.is_pointer_button_down_on() {
            painter.rect_filled(cr, rnd, crate::ui::theme::mix_opaque(pal.secondary_container, Color32::TRANSPARENT, 0.45));
        }
        let fg = if i == active { pal.on_secondary_container } else { pal.on_bg };
        let tw = painter
            .layout_no_wrap(labels[i].to_string(), FontId::new(14.0, FontFamily::Proportional), fg)
            .size()
            .x;
        let iw = if check && i == active { 24.0 } else { 0.0 };
        let sx = cr.center().x - (tw + iw) * 0.5;
        if iw > 0.0 {
            icons::CHECK.draw(painter, Pos2::new(sx + 9.0, cr.center().y), 18.0, fg);
        }
        painter.text_w(
            Pos2::new(sx + iw, cr.center().y),
            Align2::LEFT_CENTER,
            labels[i],
            FontId::new(14.0, crate::ui::md3::wf(600)),
            fg,
        );
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    for i in 1..n {
        let x = inner.left() + i as f32 * each;
        painter.vline(x, inner.y_range(), Stroke::new(1.0_f32, pal.outline));
    }
    painter.rect_stroke(r, Rounding::same(24.0), Stroke::new(1.0_f32, pal.outline));
    clicked
}
