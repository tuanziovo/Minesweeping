//! MD3 组件库 —— 与网页版 `index.html` 的 CSS 规格**一一对应**。
//!
//! 网页版所有可见组件的样式都取自其 `<style>` 块，本模块逐条翻译：
//!
//! | 网页版 CSS | Rust 组件 |
//! |---|---|
//! | `.btn` | `button()` —— 胶囊轮廓按钮，1px 边框，13px/600 字重 |
//! | `.btn-primary` / `.btn.active` | `button_primary()` —— 实心主色按钮 |
//! | `.icon-btn` | `icon_button()` —— 36×36 方形图标按钮 |
//! | `.btn-close` | `close_button()` —— 32×32 无边框圆形按钮 |
//! | `.stat-item` | `stat_item()` —— 圆角 12px 卡片，数值 16px/800 |
//! | `.setting-option` | `setting_option()` —— 44px 高的列表项 |
//! | `.toggle-switch` | `toggle_switch()` —— 52×32 开关 |
//! | `.seg` | `segmented()` —— 胶囊分段控件 |
//! | `.mode-card` | `mode_card()` —— 圆角 16px 图标+文字卡片 |
//! | `.th-card` | `theme_card()` —— 圆角 18px 主题卡 |
//! | `.ach` | `achievement_row()` —— 圆角 20px 成就行 |
//! | `.lv` | `campaign_level()` —— 4 列网格关卡按钮 |
//! | `.hs-row` | `history_row()` —— 圆角 18px 历史记录行 |
//! | `.st-card` | `stat_card()` —— 圆角 20px 统计卡 |

use crate::ui::theme::Palette;
use egui::{
    Color32, FontId, FontFamily, Layout, Pos2, Rect, Response, RichText, Rounding, Sense,
    Stroke, Ui, Vec2,
};

// ============================================================================
// 字体规格
// ============================================================================

/// 网页版正文字体族。
///
/// `system-ui, -apple-system, Segoe UI, Noto Sans SC, PingFang SC, Microsoft YaHei, sans-serif`
pub const FONT_FAMILY: &str = "system-ui, -apple-system, Segoe UI, Noto Sans SC, PingFang SC, Microsoft YaHei, sans-serif";

/// 常用字号 —— 全部取自网页版 CSS。
pub mod font_size {
    /// `.stat-value` 16px / 800
    pub const STAT_VALUE: f32 = 16.0;
    /// `.stat-label` 10px
    pub const STAT_LABEL: f32 = 10.0;
    /// `.btn` 13px / 600
    pub const BUTTON: f32 = 13.0;
    /// `.modal-text-section h2` 28px / 800
    pub const TITLE: f32 = 28.0;
    /// `.modal-text-section p` 16px
    pub const BODY: f32 = 16.0;
    /// `.modal-stat-label` 11px / 600
    pub const STAT_LABEL_IN_MODAL: f32 = 11.0;
    /// `.modal-stat-value` 18px / 800
    pub const STAT_VALUE_IN_MODAL: f32 = 18.0;
    /// `.quick-stat-label` 10px / 600
    pub const QUICK_LABEL: f32 = 10.0;
    /// `.quick-stat-value` 15px / 800
    pub const QUICK_VALUE: f32 = 15.0;
    /// `.home-hero h1` 30px / 700
    pub const HERO: f32 = 30.0;
    /// `.home-label` 13px / 600
    pub const SECTION_LABEL: f32 = 13.0;
    /// `.mode-card b` 15px / 600
    pub const CARD_TITLE: f32 = 15.0;
    /// `.home-hint` 12px
    pub const HINT: f32 = 12.0;
    /// `.setting-option span` 13px / 700
    pub const OPTION: f32 = 13.0;
    /// `.setting-option small` 10px / 500
    pub const OPTION_SMALL: f32 = 10.0;
    /// `.settings-header h3` 22px / 700
    pub const PANEL_TITLE: f32 = 22.0;
    /// `.settings-label` 13px / 800
    pub const GROUP_LABEL: f32 = 13.0;
    /// `.toggle-row label` 14px / 650
    pub const TOGGLE: f32 = 14.0;
    /// `.ach-tx b` 15px / 600
    pub const ACH_TITLE: f32 = 15.0;
    /// `.ach-tx small` 12.5px
    pub const ACH_DESC: f32 = 12.5;
    /// `.lv` 20px / 700
    pub const LEVEL: f32 = 20.0;
    /// `.lv small` 11px
    pub const LEVEL_SMALL: f32 = 11.0;
    /// `.st-card h4` 15px
    pub const CARD_H4: f32 = 15.0;
    /// `.st-sub` 12.5px
    pub const CARD_SUB: f32 = 12.5;
    /// `.hs-tx` 14px
    pub const HISTORY: f32 = 14.0;
    /// `.hs-time` 14px / 700
    pub const HISTORY_TIME: f32 = 14.0;
    /// `.th-card` 13px
    pub const THEME_CARD: f32 = 13.0;
}


// ============================================================================
// 字重（font-weight）
// ============================================================================
//
// egui 没有字重概念，`RichText::strong()` 只改颜色，所以旧版所有“600/700/800”
// 的文字都画成了 400 的细体 —— 这是和网页版“看起来不像”的最大来源。
// 这里用“同一份字体多画几次、错开设备像素”来模拟加粗（faux bold）：
// FontId 的 family 里携带字重（`wf(700)`），`PainterW::text_w` 读出后叠画。

/// 携带字重信息的 FontFamily。实际字形仍来自 Proportional（见 ui.rs 的字体注册）。
pub fn wf(weight: u16) -> FontFamily {
    FontFamily::Name(format!("w{weight}").into())
}

/// 从 FontFamily 读出字重（非 `wf` 家族一律 400）。
pub fn weight_of(f: &FontFamily) -> u16 {
    match f {
        FontFamily::Name(n) => n.strip_prefix('w').and_then(|s| s.parse().ok()).unwrap_or(400),
        _ => 400,
    }
}

/// 支持字重的文字绘制，签名与 `Painter::text` 相同。
pub trait PainterW {
    fn text_w(
        &self,
        pos: Pos2,
        anchor: egui::Align2,
        text: impl ToString,
        font: FontId,
        color: Color32,
    ) -> Rect;
}

impl PainterW for egui::Painter {
    fn text_w(
        &self,
        pos: Pos2,
        anchor: egui::Align2,
        text: impl ToString,
        font: FontId,
        color: Color32,
    ) -> Rect {
        let w = weight_of(&font.family);
        let base = FontId::new(font.size, FontFamily::Proportional);
        let galley = self.layout_no_wrap(text.to_string(), base, color);
        let rect = anchor.anchor_size(pos, galley.size());
        // 设备像素 → 逻辑点
        let px = 1.0 / self.ctx().pixels_per_point().max(1.0);
        // 额外叠画的偏移（单位：设备像素）。600≈+1px，700≈+1.5px，800≈+2px。
        let offs: &[f32] = match w {
            0..=550 => &[],
            551..=650 => &[1.0],
            651..=750 => &[1.0, 1.5],
            _ => &[1.0, 2.0],
        };
        self.galley(rect.min, galley.clone(), color);
        for o in offs {
            self.galley(rect.min + Vec2::new(o * px, 0.0), galley.clone(), color);
        }
        rect
    }
}

/// 粗体版本（800 字重）。
fn bold(s: impl Into<String>, size: f32, color: Color32) -> RichText {
    RichText::new(s).size(size).color(color).strong()
}

// ============================================================================
// 基础按钮
// ============================================================================

/// MD3 轮廓按钮 —— 对应网页版 `.btn`。
///
/// 规格：`min-height:34px; border:1px solid var(--out); border-radius:999px;
///       background:none; color:var(--p); padding:7px 16px; font-size:13px; font-weight:600`
pub fn button(ui: &mut Ui, label: &str, pal: &Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(
            ui.spacing().interact_size.x.max(64.0),
            34.0,
        ),
        Sense::click(),
    );
    draw_outline_button(ui.painter(), &resp, rect, label, pal, false);
    resp
}

/// MD3 主色按钮 —— 对应网页版 `.btn.btn-primary`。
///
/// 规格：`background:var(--p); color:var(--onp); box-shadow:0 1px 2px #0000002e`
pub fn button_primary(ui: &mut Ui, label: &str, pal: &Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(ui.spacing().interact_size.x.max(64.0), 34.0),
        Sense::click(),
    );
    draw_filled_button(ui.painter(), &resp, rect, label, pal, true);
    resp
}

/// 自定义宽度的按钮。
pub fn button_sized(ui: &mut Ui, label: &str, width: f32, height: f32, pal: &Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), Sense::click());
    draw_outline_button(ui.painter(), &resp, rect, label, pal, false);
    resp
}

/// 自定义宽度的主色按钮。
pub fn button_primary_sized(
    ui: &mut Ui,
    label: &str,
    width: f32,
    height: f32,
    pal: &Palette,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), Sense::click());
    draw_filled_button(ui.painter(), &resp, rect, label, pal, true);
    resp
}

/// 绘制轮廓按钮的内容。
fn draw_outline_button(
    painter: &egui::Painter,
    resp: &Response,
    rect: Rect,
    label: &str,
    pal: &Palette,
    active: bool,
) {
    let bg = if active {
        pal.secondary_container
    } else if resp.hovered() {
        crate::ui::theme::mix_opaque(pal.primary, Color32::TRANSPARENT, 0.08)
    } else {
        Color32::TRANSPARENT
    };
    let fg = if active {
        pal.on_secondary_container
    } else {
        pal.primary
    };
    painter.rect_filled(rect, Rounding::same(999.0), bg);
    if !active {
        painter.rect_stroke(rect, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
    }
    painter.text_w(
        rect.center(),
        ALIGN2_CENTER,
        label,
        FontId::new(font_size::BUTTON, crate::ui::md3::wf(600)),
        fg,
    );
}

/// 绘制实心主色按钮的内容。
fn draw_filled_button(
    painter: &egui::Painter,
    resp: &Response,
    rect: Rect,
    label: &str,
    pal: &Palette,
    primary: bool,
) {
    let bg = if primary {
        if resp.hovered() {
            pal.accent_hover
        } else {
            pal.primary
        }
    } else {
        pal.secondary_container
    };
    let fg = if primary { pal.on_primary } else { pal.on_secondary_container };
    painter.rect_filled(rect, Rounding::same(999.0), bg);
    painter.text_w(
        rect.center(),
        ALIGN2_CENTER,
        label,
        FontId::new(font_size::BUTTON, crate::ui::md3::wf(600)),
        fg,
    );
}

/// egui 的居中对齐常量。
const ALIGN2_CENTER: egui::Align2 = egui::Align2::CENTER_CENTER;

// ============================================================================
// 图标按钮
// ============================================================================

/// 36×36 图标按钮 —— 对应网页版 `.btn.icon-btn`。
pub fn icon_button(
    ui: &mut Ui,
    icon: &crate::ui::svg::LazyIcon,
    pal: &Palette,
    enabled: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), Sense::click());
    if enabled {
        let painter = ui.painter();
        let bg = if resp.hovered() {
            crate::ui::theme::mix_opaque(pal.primary, Color32::TRANSPARENT, 0.08)
        } else {
            Color32::TRANSPARENT
        };
        painter.rect_filled(rect, Rounding::same(999.0), bg);
        painter.rect_stroke(rect, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
        icon.draw(&painter, rect.center(), 15.0, pal.primary);
    } else {
        // `.icon-btn:disabled{opacity:.38}`
        ui.painter().rect_stroke(
            rect,
            Rounding::same(999.0),
            Stroke::new(1.0_f32, crate::ui::theme::mix_opaque(pal.outline, pal.bg, 0.38)),
        );
    }
    resp
}

/// 32×32 无边框关闭按钮 —— 对应网页版 `.btn-close`。
pub fn close_button(ui: &mut Ui, pal: &Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(32.0, 32.0), Sense::click());
    let painter = ui.painter();
    if resp.hovered() {
        painter.rect_filled(
            rect,
            Rounding::same(999.0),
            crate::ui::theme::mix_opaque(pal.on_bg, Color32::TRANSPARENT, 0.08),
        );
    }
    draw_x(painter, rect.center(), 5.5, 1.8, pal.on_variant);
    resp
}

/// 用两条线段画“×”，不依赖字体里有没有 ✕ (U+2715) 字形
/// （Android 系统字体常缺这个字符，会显示成豆腐块）。
pub fn draw_x(painter: &egui::Painter, c: Pos2, half: f32, width: f32, color: Color32) {
    let s = egui::Stroke::new(width, color);
    painter.line_segment([Pos2::new(c.x - half, c.y - half), Pos2::new(c.x + half, c.y + half)], s);
    painter.line_segment([Pos2::new(c.x - half, c.y + half), Pos2::new(c.x + half, c.y - half)], s);
}

/// 圆形图标按钮（主页导航用）—— 对应网页版 `.home-nav button i`。
pub fn nav_icon_button(
    ui: &mut Ui,
    icon: &crate::ui::svg::LazyIcon,
    label: &str,
    pal: &Palette,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(56.0, 46.0), Sense::click());
    let painter = ui.painter();
    // 选中态背景：`.home-nav button i{width:56px;height:26px;border-radius:13px}`
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 13.0),
        Vec2::new(56.0, 26.0),
    );
    painter.rect_filled(icon_rect, Rounding::same(13.0), pal.secondary_container);
    icon.draw(&painter, icon_rect.center(), 24.0, pal.on_secondary_container);
    painter.text_w(
        Pos2::new(rect.center().x, rect.bottom() - 8.0),
        ALIGN2_CENTER,
        label,
        FontId::new(12.0, crate::ui::md3::wf(600)),
        pal.on_variant,
    );
    resp
}

// ============================================================================
// 顶栏统计项
// ============================================================================

/// 顶栏统计卡片 —— 对应网页版 `.stat-item`。
///
/// 规格：`flex:1; padding:4px 8px; border-radius:12px; background:var(--s2);
///       font-size:11px; color:var(--muted)`
/// `.stat-value` → 16px/800，`.stat-label` → 10px
pub fn stat_item(
    ui: &mut Ui,
    icon: Option<&crate::ui::svg::LazyIcon>,
    icon_color: Color32,
    value: &str,
    label: &str,
    pal: &Palette,
    flex: f32,
) -> Response {
    let width = (ui.available_width() * flex).max(40.0);
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 40.0), Sense::click());
    let painter = ui.painter();

    painter.rect_filled(rect, Rounding::same(12.0), pal.surface2);

    // 数值行：图标 + 数值
    let icon_size = 12.0;
    let value_size = font_size::STAT_VALUE;
    let text_width = painter.layout_no_wrap(value.to_string(), egui::FontId::new(value_size, FontFamily::Proportional), Color32::WHITE).size().x;
    let icon_w = if icon.is_some() { icon_size + 4.0 } else { 0.0 };
    let row_w = icon_w + text_width;
    let row_x = rect.center().x - row_w * 0.5;
    let row_y = rect.top() + 4.0 + value_size * 0.5;

    if let Some(ic) = icon {
        ic.draw(
            &painter,
            Pos2::new(row_x + icon_size * 0.5, row_y),
            icon_size,
            icon_color,
        );
    }
    painter.text_w(
        Pos2::new(row_x + icon_w + text_width * 0.5, row_y),
        ALIGN2_CENTER,
        value,
        FontId::new(value_size, crate::ui::md3::wf(800)),
        pal.on_bg,
    );

    // 标签
    painter.text_w(
        Pos2::new(rect.center().x, rect.bottom() - 9.0),
        ALIGN2_CENTER,
        label,
        FontId::new(font_size::STAT_LABEL, crate::ui::md3::wf(400)),
        pal.on_variant,
    );

    resp
}

// ============================================================================
// 列表项 / 分段控件 / 开关
// ============================================================================

/// 设置项 —— 对应网页版 `.setting-option`。
///
/// 规格：`min-height:44px; padding:9px 12px; border-bottom:1px solid ...;
///       font-size:13px/700` + `small` 10px/500
pub fn setting_option(
    ui: &mut Ui,
    title: &str,
    subtitle: &str,
    selected: bool,
    pal: &Palette,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 44.0),
        Sense::click(),
    );
    let painter = ui.painter();

    if selected {
        painter.rect_filled(rect, Rounding::ZERO, pal.secondary_container);
    } else if resp.hovered() {
        painter.rect_filled(
            rect,
            Rounding::ZERO,
            crate::ui::theme::mix_opaque(pal.primary, Color32::TRANSPARENT, 0.07),
        );
    }

    let fg = if selected {
        pal.on_secondary_container
    } else {
        pal.on_bg
    };
    let sub_fg = if selected {
        crate::ui::theme::mix_opaque(pal.on_secondary_container, Color32::TRANSPARENT, 0.72)
    } else {
        pal.on_variant
    };

    painter.text_w(
        Pos2::new(rect.left() + 12.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        title,
        FontId::new(font_size::OPTION, crate::ui::md3::wf(700)),
        fg,
    );
    // 副标题右对齐
    let w = painter.layout_no_wrap(subtitle.to_string(), egui::FontId::new(font_size::OPTION_SMALL, FontFamily::Proportional), Color32::WHITE).size().x;
    painter.text_w(
        Pos2::new(rect.right() - 12.0 - w * 0.5, rect.center().y),
        ALIGN2_CENTER,
        subtitle,
        FontId::new(font_size::OPTION_SMALL, crate::ui::md3::wf(500)),
        sub_fg,
    );

    resp
}

/// 分段控件 —— 对应网页版 `.settings-buttons.segmented` / `.seg`。
///
/// 规格：`padding:4px; border-radius:999px; border:1px solid ...`
/// 选中项：`background:var(--sc); color:var(--onsc); box-shadow:0 1px 2px #0000001a`
pub fn segmented(
    ui: &mut Ui,
    options: &[(&str, bool)],
    pal: &Palette,
) -> Vec<Response> {
    let mut out = Vec::with_capacity(options.len());
    let h = 40.0;
    let avail = ui.available_width();
    let each = avail / options.len().max(1) as f32;

    ui.horizontal(|ui| {
        for (label, selected) in options {
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(each, h), Sense::click());
            let painter = ui.painter();

            if *selected {
                painter.rect_filled(rect, Rounding::same(999.0), pal.secondary_container);
            } else if resp.hovered() {
                painter.rect_filled(
                    rect,
                    Rounding::same(999.0),
                    crate::ui::theme::mix_opaque(pal.secondary_container, Color32::TRANSPARENT, 0.45),
                );
            }
            let fg = if *selected {
                pal.on_secondary_container
            } else {
                pal.on_bg
            };
            painter.text_w(
                rect.center(),
                ALIGN2_CENTER,
                *label,
                FontId::new(14.0, crate::ui::md3::wf(600)),
                fg,
            );
            out.push(resp);
        }
    });
    out
}

/// 开关 —— 对应网页版 `.toggle-switch`。
///
/// 规格：`width:52px; height:32px; border-radius:99px;`
/// 轨道：`background:var(--s4); border:2px solid var(--out)`
/// 滑块：20px 圆，`background:var(--out)`，选中时 `translate(20px)` 且为 `var(--onp)`
pub fn toggle_switch(ui: &mut Ui, on: bool, pal: &Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(52.0, 32.0), Sense::click());
    let painter = ui.painter();

    let track = Rect::from_min_size(rect.min, Vec2::new(52.0, 32.0));
    let (track_bg, track_border) = if on {
        (pal.primary, pal.primary)
    } else {
        (pal.surface4, pal.outline)
    };
    painter.rect_filled(track, Rounding::same(999.0), track_bg);
    painter.rect_stroke(track, Rounding::same(999.0), Stroke::new(2.0_f32, track_border));

    // 滑块
    let knob_x = if on { track.left() + 24.0 } else { track.left() + 14.0 };
    let knob_color = if on { pal.on_primary } else { pal.outline };
    painter.circle_filled(
        Pos2::new(knob_x, track.center().y),
        10.0,
        knob_color,
    );

    resp
}

/// 带文字标签的开关行 —— 对应网页版 `.toggle-row`。
pub fn toggle_row(ui: &mut Ui, label: &str, on: &mut bool, pal: &Palette) {
    let avail: f32 = ui.available_width();
    ui.horizontal(|ui| {
        // 左侧文字占满剩余宽度
        let label_w = (avail - 68.0).max(60.0);
        let (rect, _) = ui.allocate_exact_size(egui::vec2(label_w, 32.0), Sense::hover());
        ui.painter().text_w(
            Pos2::new(rect.left(), rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            FontId::new(font_size::TOGGLE, crate::ui::md3::wf(600)),
            pal.on_bg,
        );
        let resp = toggle_switch(ui, *on, pal);
        if resp.clicked() {
            *on = !*on;
        }
    });
}

// ============================================================================
// 卡片
// ============================================================================

/// 模式卡片 —— 对应网页版 `.mode-card`。
///
/// 规格：`display:flex; align-items:center; gap:12px; padding:14px;
///       border-radius:16px; background:var(--s3)`
/// `.mc-icon` → 40×40, border-radius:12px, background:var(--sc), color:var(--onsc)
pub fn mode_card(
    ui: &mut Ui,
    icon: &crate::ui::svg::LazyIcon,
    title: &str,
    pal: &Palette,
) -> Response {
    let h = 68.0;
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), Sense::click());
    let painter = ui.painter();

    let bg = if resp.hovered() {
        pal.surface4
    } else {
        pal.surface3
    };
    painter.rect_filled(rect, Rounding::same(16.0), bg);

    // 图标底座
    let icon_box = Rect::from_min_size(
        Pos2::new(rect.left() + 14.0, rect.center().y - 20.0),
        Vec2::splat(40.0),
    );
    painter.rect_filled(icon_box, Rounding::same(12.0), pal.secondary_container);
    icon.draw(&painter, icon_box.center(), 24.0, pal.on_secondary_container);

    // 标题
    painter.text_w(
        Pos2::new(icon_box.right() + 12.0, rect.center().y - 8.0),
        egui::Align2::LEFT_CENTER,
        title,
        FontId::new(font_size::CARD_TITLE, crate::ui::md3::wf(600)),
        pal.on_bg,
    );

    resp
}

/// 成就行 —— 对应网页版 `.ach`。
///
/// 规格：`display:flex; gap:14px; padding:14px 16px; border-radius:20px;
///       background:var(--s3)`，未解锁时 `opacity:.6`
/// `.ach-ic` → 44×44, border-radius:14px
pub fn achievement_row(
    ui: &mut Ui,
    icon: &crate::ui::svg::LazyIcon,
    title: &str,
    desc: &str,
    unlocked: bool,
    progress: Option<(u32, u32)>,
    pal: &Palette,
) {
    // `.ach{padding:14px 16px; gap:14px; border-radius:20px; opacity:.6(未解锁)}`
    let h = if progress.is_some() { 96.0 } else { 72.0 };
    let w = ui.available_width();
    let (rect, _resp) = ui.allocate_exact_size(egui::vec2(w, h), Sense::hover());
    let painter = ui.painter();

    // 未解锁整体 opacity:.6 —— 背景和文字、图标都向页面底色混合
    let dim = |c: Color32| if unlocked { c } else { crate::ui::theme::mix_opaque(c, pal.bg, 0.6) };
    painter.rect_filled(rect, Rounding::same(20.0), dim(pal.surface3));

    let icon_box = Rect::from_min_size(
        Pos2::new(rect.left() + 16.0, rect.center().y - 22.0),
        Vec2::splat(44.0),
    );
    let (icon_bg, icon_fg) = if unlocked {
        (pal.primary, pal.on_primary)
    } else {
        (pal.surface4, pal.on_variant)
    };
    painter.rect_filled(icon_box, Rounding::same(14.0), dim(icon_bg));
    icon.draw(&painter, icon_box.center(), 22.0, dim(icon_fg));

    let tx = icon_box.right() + 14.0;
    let (ty, dy) = if progress.is_some() { (24.5, 47.5) } else { (25.0, 48.0) };
    painter.text_w(
        Pos2::new(tx, rect.top() + ty),
        egui::Align2::LEFT_CENTER,
        title,
        FontId::new(font_size::ACH_TITLE, crate::ui::md3::wf(600)),
        dim(pal.on_bg),
    );
    painter.text_w(
        Pos2::new(tx, rect.top() + dy),
        egui::Align2::LEFT_CENTER,
        desc,
        FontId::new(font_size::ACH_DESC, crate::ui::md3::wf(400)),
        dim(pal.on_variant),
    );

    if let Some((cur, total)) = progress {
        let bar_rect = Rect::from_min_size(
            Pos2::new(tx, rect.top() + 60.0),
            Vec2::new(rect.right() - tx - 16.0, 4.0),
        );
        painter.rect_filled(bar_rect, Rounding::same(2.0), dim(pal.surface4));
        let ratio = if total == 0 { 0.0 } else { (cur as f32 / total as f32).clamp(0.0, 1.0) };
        let fill = Rect::from_min_size(bar_rect.min, Vec2::new(bar_rect.width() * ratio, 4.0));
        painter.rect_filled(fill, Rounding::same(2.0), dim(pal.primary));
        painter.text_w(
            Pos2::new(tx, rect.top() + 74.5),
            egui::Align2::LEFT_CENTER,
            format!("{}/{}", cur.min(total), total),
            FontId::new(11.0, crate::ui::md3::wf(400)),
            dim(pal.on_variant),
        );
    }
}

/// 战役关卡按钮 —— 对应网页版 `.lv`。
///
/// 规格：`grid 4 列; gap:10px; padding:12px 4px; border-radius:16px;
///       background:var(--s3); font-size:20px/700`
/// 已通关 `background:var(--pc)`，当前 `border-color:var(--p)`
pub fn campaign_level(
    ui: &mut Ui,
    index: usize,
    size_text: &str,
    done: bool,
    current: bool,
    enabled: bool,
    pal: &Palette,
) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 64.0), Sense::click());
    let painter = ui.painter();

    let bg = if done {
        pal.primary_container
    } else {
        pal.surface3
    };
    let alpha = if enabled { 1.0 } else { 0.4 };
    painter.rect_filled(
        rect,
        Rounding::same(16.0),
        crate::ui::theme::mix_opaque(bg, pal.bg, alpha),
    );
    if current {
        painter.rect_stroke(rect, Rounding::same(16.0), Stroke::new(1.0_f32, pal.primary));
    }

    painter.text_w(
        Pos2::new(rect.center().x, rect.top() + 22.0),
        ALIGN2_CENTER,
        (index + 1).to_string(),
        FontId::new(font_size::LEVEL, crate::ui::md3::wf(700)),
        pal.on_bg,
    );
    painter.text_w(
        Pos2::new(rect.center().x, rect.bottom() - 14.0),
        ALIGN2_CENTER,
        size_text,
        FontId::new(font_size::LEVEL_SMALL, crate::ui::md3::wf(500)),
        pal.on_variant,
    );

    resp
}

/// 历史记录行 —— 对应网页版 `.hs-row`。
pub fn history_row(
    ui: &mut Ui,
    badge: &str,
    title: &str,
    subtitle: &str,
    time: &str,
    won: bool,
    pal: &Palette,
) {
    let w = ui.available_width();
    let (rect, _resp) = ui.allocate_exact_size(egui::vec2(w, 58.0), Sense::hover());
    let painter = ui.painter();

    painter.rect_filled(rect, Rounding::same(18.0), pal.surface3);

    // 徽章
    let badge_box = Rect::from_min_size(
        Pos2::new(rect.left() + 14.0, rect.center().y - 17.0),
        Vec2::splat(34.0),
    );
    let (bbg, bfg) = if won {
        (pal.primary, pal.on_primary)
    } else {
        (pal.error_container, pal.on_error_container)
    };
    painter.rect_filled(badge_box, Rounding::same(11.0), bbg);
    painter.text_w(
        badge_box.center(),
        ALIGN2_CENTER,
        badge,
        FontId::new(13.0, crate::ui::md3::wf(700)),
        bfg,
    );

    // 文本
    let tx = badge_box.right() + 12.0;
    painter.text_w(
        Pos2::new(tx, rect.top() + 20.0),
        egui::Align2::LEFT_CENTER,
        title,
        FontId::new(font_size::HISTORY, crate::ui::md3::wf(600)),
        pal.on_bg,
    );
    painter.text_w(
        Pos2::new(tx, rect.top() + 38.0),
        egui::Align2::LEFT_CENTER,
        subtitle,
        FontId::new(12.0, crate::ui::md3::wf(400)),
        pal.on_variant,
    );

    // 时间（右对齐）
    let tw = painter.layout_no_wrap(time.to_string(), egui::FontId::new(font_size::HISTORY_TIME, FontFamily::Proportional), Color32::WHITE).size().x;
    painter.text_w(
        Pos2::new(rect.right() - 14.0 - tw * 0.5, rect.center().y),
        ALIGN2_CENTER,
        time,
        FontId::new(font_size::HISTORY_TIME, crate::ui::md3::wf(700)),
        pal.on_bg,
    );
}

/// 统计卡片 —— 对应网页版 `.st-card`。
pub fn stat_card(ui: &mut Ui, title: &str, pal: &Palette) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 96.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(20.0), pal.surface3);
    painter.text_w(
        Pos2::new(rect.left() + 16.0, rect.top() + 16.0),
        egui::Align2::LEFT_CENTER,
        title,
        FontId::new(font_size::CARD_H4, crate::ui::md3::wf(700)),
        pal.on_bg,
    );
    resp
}

/// 主题卡 —— 对应网页版 `.th-card`。
///
/// 规格：`padding:12px 6px 10px; border:2px solid transparent; border-radius:18px;
///       background:var(--s1)`
/// `.th-sw` → 44×44 圆形，两色对角渐变
pub fn theme_card(
    ui: &mut Ui,
    name: &str,
    sw1: Color32,
    sw2: Color32,
    active: bool,
    pal: &Palette,
) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, 92.0), Sense::click());
    let painter = ui.painter();

    let bg = if active {
        pal.secondary_container
    } else if resp.hovered() {
        pal.surface4
    } else {
        pal.surface1
    };
    painter.rect_filled(rect, Rounding::same(18.0), bg);
    if active {
        painter.rect_stroke(rect, Rounding::same(18.0), Stroke::new(2.0_f32, pal.primary));
    }

    // 圆形双色渐变（用两个半圆近似）
    let sw = Rect::from_min_size(
        Pos2::new(rect.center().x - 22.0, rect.top() + 12.0),
        Vec2::splat(44.0),
    );
    let mut mesh = egui::Mesh::with_texture(egui::TextureId::default());
    let _steps = 32;
    let c = sw.center();
    let r = 22.0;
    // 左上三角 sw1，右下三角 sw2
    mesh.colored_vertex(Pos2::new(c.x, c.y - r), sw1);
    mesh.colored_vertex(Pos2::new(c.x - r, c.y), sw1);
    mesh.colored_vertex(Pos2::new(c.x, c.y + r), sw2);
    mesh.colored_vertex(Pos2::new(c.x + r, c.y), sw2);
    mesh.indices.push(0);
    mesh.indices.push(1);
    mesh.indices.push(2);
    mesh.indices.push(0);
    mesh.indices.push(2);
    mesh.indices.push(3);
    painter.add(egui::Shape::mesh(mesh));
    // 内描边 `inset 0 0 0 1px #0003`
    painter.circle_stroke(c, r, Stroke::new(1.0_f32, Color32::from_black_alpha(77)));

    painter.text_w(
        Pos2::new(rect.center().x, rect.bottom() - 16.0),
        ALIGN2_CENTER,
        name,
        FontId::new(font_size::THEME_CARD, crate::ui::md3::wf(400)),
        pal.on_bg,
    );

    resp
}

/// 分组标签 —— 对应网页版 `.settings-label`（带 8px 圆点）。
pub fn group_label(ui: &mut Ui, label: &str, pal: &Palette) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), Sense::hover());
        ui.painter().circle_filled(rect.center(), 4.0, pal.primary);
        ui.label(bold(label, font_size::GROUP_LABEL, pal.primary));
    });
}

/// 模态框 —— 对应网页版 `.modal-content`。
///
/// 规格：`width:min(92vw,420px); border-radius:16px; background:var(--s1);
///       box-shadow:0 2px 8px #0000002e`
pub fn modal_panel(ui: &mut Ui, width: f32, pal: &Palette) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 1.0), Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(16.0), pal.surface1);
    resp
}

/// 结算图标圆底 —— 对应网页版 `.modal-icon-circle`。
///
/// 规格：`72×72; border-radius:24px; background:var(--s3)`，胜利时 `var(--tc)`
pub fn modal_icon_circle(
    ui: &mut Ui,
    icon: &crate::ui::svg::LazyIcon,
    win: bool,
    pal: &Palette,
) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(72.0, 72.0), Sense::hover());
    let painter = ui.painter();
    let bg = if win {
        pal.tertiary_container
    } else {
        pal.surface3
    };
    painter.rect_filled(rect, Rounding::same(24.0), bg);
    icon.draw(&painter, rect.center(), 44.0, pal.on_bg);
}

/// 模态统计小卡 —— 对应网页版 `.modal-stat-card`。
pub fn modal_stat_card(ui: &mut Ui, label: &str, value: &str, pal: &Palette) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 56.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(16.0), pal.surface2);
    painter.text_w(
        Pos2::new(rect.center().x, rect.top() + 13.0),
        ALIGN2_CENTER,
        label,
        FontId::new(font_size::STAT_LABEL_IN_MODAL, crate::ui::md3::wf(600)),
        pal.on_variant,
    );
    painter.text_w(
        Pos2::new(rect.center().x, rect.bottom() - 14.0),
        ALIGN2_CENTER,
        value,
        FontId::new(font_size::STAT_VALUE_IN_MODAL, crate::ui::md3::wf(800)),
        pal.on_bg,
    );
}

/// 居中标签。
pub fn label_centered(ui: &mut Ui, t: RichText) {
    ui.with_layout(Layout::centered_and_justified(egui::Direction::TopDown), |ui| {
        ui.label(t);
    });
}

// ============================================================================
// 网页版专用控件（补全）
// ============================================================================

/// 圆角分段控件 —— 对应网页版 `.seg` 与 `.settings-buttons.segmented`。
///
/// * `.seg`：`border:1px solid var(--out); border-radius:999px; overflow:hidden`，
///   子项 `flex:1; min-height:40px; font-size:14px`，相邻项有 1px 左分隔线。
/// * `.settings-buttons.segmented`：`padding:4px; border-radius:999px;
///   border:1px solid color-mix(var(--border) 70%)`，子项 `min-width:72px; padding:8px 10px`，
///   选中项 `background:var(--sc); color:var(--onsc)`。
pub fn seg_box(
    ui: &mut Ui,
    options: &[&str],
    active: usize,
    height: f32,
    font_size: f32,
    dividers: bool,
    pal: &Palette,
) -> Option<usize> {
    let n = options.len().max(1);
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, height), Sense::hover());
    let painter = ui.painter().clone();
    painter.rect_stroke(
        rect,
        Rounding::same(999.0),
        Stroke::new(1.0_f32, pal.outline),
    );

    let each = w / n as f32;
    let mut clicked = None;
    for (i, label) in options.iter().enumerate() {
        let r = Rect::from_min_size(
            Pos2::new(rect.left() + i as f32 * each, rect.top()),
            egui::vec2(each, height),
        );
        let resp = ui.interact(r, ui.id().with(("segbox", i)), Sense::click());
        if i == active {
            painter.rect_filled(r.shrink(3.0), Rounding::same(999.0), pal.secondary_container);
        } else if resp.hovered() {
            painter.rect_filled(
                r.shrink(3.0),
                Rounding::same(999.0),
                crate::ui::theme::mix_opaque(pal.secondary_container, Color32::TRANSPARENT, 0.45),
            );
        }
        if dividers && i > 0 {
            painter.vline(
                r.left(),
                r.y_range().shrink(6.0),
                Stroke::new(1.0_f32, pal.outline),
            );
        }
        let fg = if i == active {
            pal.on_secondary_container
        } else {
            pal.on_bg
        };
        painter.text_w(
            r.center(),
            ALIGN2_CENTER,
            *label,
            FontId::new(font_size, crate::ui::md3::wf(600)),
            fg,
        );
        if resp.clicked() {
            clicked = Some(i);
        }
    }
    clicked
}

/// 底部导航按钮 —— 对应网页版 `.home-nav button`。
///
/// 规格：`flex:1; padding:2px; flex-direction:column; gap:2px;
///       font-size:12px; font-weight:600; color:var(--muted)`
/// 图标容器 `i`：`width:56px; height:26px; border-radius:13px`，默认透明。
pub fn nav_button(
    ui: &mut Ui,
    icon: &crate::ui::svg::LazyIcon,
    label: &str,
    width: f32,
    pal: &Palette,
) -> Response {
    // `.home-nav button{padding:2px; flex-direction:column; gap:2px}` → 49px 高
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 49.0), Sense::click());
    let painter = ui.painter();
    // `.home-nav button i{width:56px; height:26px; border-radius:13px}`，仅按下时着色
    let icon_rect = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 2.0 + 13.0),
        egui::vec2(56.0, 26.0),
    );
    if resp.is_pointer_button_down_on() {
        painter.rect_filled(icon_rect, Rounding::same(13.0), pal.secondary_container);
    }
    let fg = if resp.is_pointer_button_down_on() { pal.on_secondary_container } else { pal.on_variant };
    icon.draw(&painter, icon_rect.center(), 24.0, fg);
    painter.text_w(
        Pos2::new(rect.center().x, rect.top() + 2.0 + 26.0 + 2.0 + 8.5),
        ALIGN2_CENTER,
        label,
        FontId::new(12.0, crate::ui::md3::wf(600)),
        pal.on_variant,
    );
    resp
}

/// 滑杆行 —— 对应网页版 `.range-row` + `.range-head` + `.range-input`。
///
/// 规格：`padding:10px; border-radius:20px; background:var(--s3)`；
/// 标题 13px/700，数值胶囊 12px/800 主色；
/// 轨道 8px，滑块 22px 圆（3px 底色描边）。
pub fn range_row(
    ui: &mut Ui,
    label: &str,
    value_text: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    pal: &Palette,
) -> bool {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, 74.0), Sense::hover());
    let painter = ui.painter().clone();
    painter.rect_filled(rect, Rounding::same(20.0), pal.surface3);

    // 标题行
    painter.text_w(
        Pos2::new(rect.left() + 10.0, rect.top() + 10.0 + 8.0),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::new(13.0, crate::ui::md3::wf(700)),
        pal.on_bg,
    );
    let pill_w = painter
        .layout_no_wrap(
            value_text.to_string(),
            FontId::new(12.0, FontFamily::Proportional),
            Color32::WHITE,
        )
        .size()
        .x
        + 16.0;
    let pill = Rect::from_min_size(
        Pos2::new(rect.right() - 10.0 - pill_w, rect.top() + 8.0),
        egui::vec2(pill_w, 20.0),
    );
    painter.rect_filled(
        pill,
        Rounding::same(999.0),
        crate::ui::theme::mix_opaque(pal.primary, Color32::TRANSPARENT, 0.12),
    );
    painter.text_w(
        pill.center(),
        ALIGN2_CENTER,
        value_text,
        FontId::new(12.0, crate::ui::md3::wf(800)),
        pal.primary,
    );

    // 轨道
    let track = Rect::from_min_size(
        Pos2::new(rect.left() + 10.0, rect.top() + 44.0),
        egui::vec2(rect.width() - 20.0, 8.0),
    );
    painter.rect_filled(track, Rounding::same(999.0), pal.surface4);
    let ratio = ((*value - min) / (max - min).max(1e-6)).clamp(0.0, 1.0);
    let fill = Rect::from_min_size(track.min, egui::vec2(track.width() * ratio, 8.0));
    painter.rect_filled(fill, Rounding::same(999.0), pal.primary);

    // 滑块
    let knob = Pos2::new(track.left() + track.width() * ratio, track.center().y);
    painter.circle_filled(knob, 11.0, pal.surface0);
    painter.circle_filled(knob, 8.0, pal.primary);

    let resp = ui.interact(
        Rect::from_min_max(
            Pos2::new(rect.left(), track.top() - 12.0),
            Pos2::new(rect.right(), track.bottom() + 12.0),
        ),
        ui.id().with(("range", label)),
        Sense::click_and_drag(),
    );
    let mut changed = false;
    if let Some(p) = resp.interact_pointer_pos() {
        if resp.dragged() || resp.clicked() {
            let t = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
            *value = min + t * (max - min);
            changed = true;
        }
    }
    changed
}

/// 数字输入框 —— 对应网页版 `.custom-row input`。
/// 规格：`padding:8px 10px; border:1px solid var(--border); border-radius:14px;
///       background:var(--s0); text-align:center; font-size:14px; font-weight:700`
///       background:var(--s0); text-align:center; font-size:14px; font-weight:700`
pub fn num_field(
    ui: &mut Ui,
    id: egui::Id,
    value: &mut usize,
    min: usize,
    max: usize,
    pal: &Palette,
) -> bool {
    let mut buf = value.to_string();
    let mut changed = false;
    ui.scope(|ui| {
        ui.visuals_mut().extreme_bg_color = pal.surface0;
        ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1.0_f32, pal.border);
        ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::new(1.0_f32, pal.primary);
        ui.visuals_mut().widgets.active.bg_stroke = Stroke::new(1.0_f32, pal.primary);
        ui.visuals_mut().widgets.inactive.rounding = Rounding::same(14.0);
        ui.visuals_mut().widgets.hovered.rounding = Rounding::same(14.0);
        ui.visuals_mut().widgets.active.rounding = Rounding::same(14.0);
        let resp = ui.add(
            egui::TextEdit::singleline(&mut buf)
                .id(id)
                .horizontal_align(egui::Align::Center)
                .font(FontId::new(14.0, FontFamily::Proportional))
                .margin(egui::vec2(8.0, 9.0)),
        );
        if resp.changed() {
            if let Ok(v) = buf.trim().parse::<usize>() {
                let nv = v.clamp(min, max);
                if nv != *value {
                    *value = nv;
                    changed = true;
                }
            }
        }
    });
    changed
}// ============================================================================
// 顶栏专用组件（带尺寸参数，适配响应式）
// ============================================================================

/// 顶栏统计卡片（可指定尺寸）—— 对应 `.stat-item`。
///
/// CSS：`flex:1; padding:4px 8px; border-radius:12px; background:var(--s2);
///      font-size:11px; color:var(--muted)`（窄屏 `padding:3px 5px`）
/// `.stat-row{gap:4px}`、`.stat-value{font-size:16px/800; line-height:1.1}`、
/// `.stat-label{font-size:10px; margin-top:1px}`
pub fn stat_item_sized(
    ui: &mut Ui,
    icon: Option<&crate::ui::svg::LazyIcon>,
    icon_color: Color32,
    value: &str,
    label: &str,
    pal: &Palette,
    width: f32,
    height: f32,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(12.0), pal.surface2);

    let value_size = font_size::STAT_VALUE;
    let icon_size = 13.0;
    let gap = 4.0;
    let text_w = painter
        .layout_no_wrap(
            value.to_string(),
            FontId::new(value_size, FontFamily::Proportional),
            Color32::WHITE,
        )
        .size()
        .x;
    let icon_w = if icon.is_some() { icon_size + gap } else { 0.0 };
    let row_w = icon_w + text_w;
    let row_x = rect.center().x - row_w * 0.5;
    // `padding:4px 8px` → 内容从 top+4 开始，stat-value 行高 1.1
    let row_cy = rect.top() + 4.0 + value_size * 1.1 * 0.5;

    if let Some(ic) = icon {
        let icon_center = Pos2::new(row_x + icon_size * 0.5, row_cy);
        if std::ptr::eq(ic, &crate::ui::svg::icons::MINE_SMALL) {
            crate::ui::renderer::draw_mine_icon(&painter, icon_center, icon_size, icon_color);
        } else {
            ic.draw(&painter, icon_center, icon_size, icon_color);
        }
    }
    painter.text_w(
        Pos2::new(row_x + icon_w + text_w * 0.5, row_cy),
        egui::Align2::CENTER_CENTER,
        value,
        FontId::new(value_size, crate::ui::md3::wf(800)),
        pal.on_bg,
    );
    // `.stat-label{margin-top:1px}`
    painter.text_w(
        Pos2::new(
            rect.center().x,
            rect.top() + 4.0 + value_size * 1.1 + 1.0 + font_size::STAT_LABEL * 0.5,
        ),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::new(font_size::STAT_LABEL, crate::ui::md3::wf(400)),
        pal.on_variant,
    );
    resp
}

/// 顶栏计时器统计项 —— 对应 `.stat-item.stat-item-timer`。
///
/// 特殊之处是小数部分用 `.cs{font-size:.58em; font-weight:700; opacity:.72; margin-left:1px}`
/// 缩小显示，且窄屏时隐藏时钟图标。
pub fn stat_item_timer(
    ui: &mut Ui,
    icon_color: Color32,
    main: &str,
    frac: &str,
    label: &str,
    pal: &Palette,
    width: f32,
    height: f32,
    show_icon: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, height), Sense::click());
    let painter = ui.painter();
    painter.rect_filled(rect, Rounding::same(12.0), pal.surface2);

    let value_size = font_size::STAT_VALUE;
    let icon_size = 12.0;
    let gap = 4.0;

    let main_w = painter
        .layout_no_wrap(
            main.to_string(),
            FontId::new(value_size, FontFamily::Proportional),
            Color32::WHITE,
        )
        .size()
        .x;
    let frac_w = if frac.is_empty() {
        0.0
    } else {
        painter
            .layout_no_wrap(
                frac.to_string(),
                FontId::new(value_size * 0.58, FontFamily::Proportional),
                Color32::WHITE,
            )
            .size()
            .x
    };
    let icon_w = if show_icon { icon_size + gap } else { 0.0 };
    let row_w = icon_w + main_w + frac_w;
    let row_x = rect.center().x - row_w * 0.5;
    let row_cy = rect.top() + 4.0 + value_size * 1.1 * 0.5;

    if show_icon {
        crate::ui::svg::stroke_icons::CLOCK.draw(
            &painter,
            Pos2::new(row_x + icon_size * 0.5, row_cy),
            icon_size,
            icon_color,
        );
    }
    painter.text_w(
        Pos2::new(row_x + icon_w, row_cy),
        egui::Align2::LEFT_CENTER,
        main,
        FontId::new(value_size, crate::ui::md3::wf(800)),
        pal.on_bg,
    );
    if !frac.is_empty() {
        // `.cs{opacity:.72}` —— 用与背景混合近似
        painter.text_w(
            Pos2::new(row_x + icon_w + main_w + 1.0, row_cy + value_size * 0.05),
            egui::Align2::LEFT_CENTER,
            frac,
            FontId::new(value_size * 0.58, crate::ui::md3::wf(700)),
            crate::ui::theme::mix_opaque(pal.on_bg, pal.surface2, 0.72),
        );
    }
    painter.text_w(
        Pos2::new(
            rect.center().x,
            rect.top() + 4.0 + value_size * 1.1 + 1.0 + font_size::STAT_LABEL * 0.5,
        ),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::new(font_size::STAT_LABEL, crate::ui::md3::wf(400)),
        pal.on_variant,
    );
    resp
}

/// 图标按钮（可指定宽度）—— 对应 `.btn.icon-btn`。
///
/// CSS：`width:36px; padding:0; display:flex; align-items:center;
///      justify-content:center; border:1px solid var(--out); border-radius:999px`
/// 禁用：`.icon-btn:disabled{opacity:.38}`（图标与边框都变淡）
pub fn icon_button_sized(
    ui: &mut Ui,
    icon: &crate::ui::svg::LazyIcon,
    pal: &Palette,
    enabled: bool,
    width: f32,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 34.0), Sense::click());
    let painter = ui.painter();
    let (fg, border) = if enabled {
        (pal.primary, pal.outline)
    } else {
        (
            crate::ui::theme::mix_opaque(pal.primary, pal.surface1, 0.38),
            crate::ui::theme::mix_opaque(pal.outline, pal.surface1, 0.38),
        )
    };
    if resp.hovered() && enabled {
        painter.rect_filled(
            rect,
            Rounding::same(999.0),
            crate::ui::theme::mix_opaque(pal.primary, Color32::TRANSPARENT, 0.08),
        );
    }
    painter.rect_stroke(rect, Rounding::same(999.0), Stroke::new(1.0_f32, border));
    icon.draw(&painter, rect.center(), 15.0, fg);
    resp
}

/// 描边图标按钮 —— 同 `icon_button_sized`，但图标是描边型。
pub fn icon_button_stroke_sized(
    ui: &mut Ui,
    icon: &crate::ui::svg::StrokeIcon,
    pal: &Palette,
    enabled: bool,
    width: f32,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 34.0), Sense::click());
    let painter = ui.painter();
    let (fg, border) = if enabled {
        (pal.primary, pal.outline)
    } else {
        (
            crate::ui::theme::mix_opaque(pal.primary, pal.surface1, 0.38),
            crate::ui::theme::mix_opaque(pal.outline, pal.surface1, 0.38),
        )
    };
    if resp.hovered() && enabled {
        painter.rect_filled(
            rect,
            Rounding::same(999.0),
            crate::ui::theme::mix_opaque(pal.primary, Color32::TRANSPARENT, 0.08),
        );
    }
    painter.rect_stroke(rect, Rounding::same(999.0), Stroke::new(1.0_f32, border));
    icon.draw(&painter, rect.center(), 15.0, fg);
    resp
}

// ============================================================================
// UI 过渡动画辅助（60fps 平滑缓动 + 弹窗弹性入场）
// ============================================================================

/// Content bounds excluding only the remaining platform occlusion. Insets are
/// physical pixels; egui rectangles are logical points. Backdrops should continue
/// using `ctx.screen_rect()` so they cover and intercept the entire window.
pub fn safe_content_rect(ctx: &egui::Context) -> Rect {
    let screen = ctx.screen_rect();
    let insets = crate::platform::android_input::platform_state(ctx).safe_insets_px;
    let scale = ctx.pixels_per_point().max(0.1);
    let min = Pos2::new(
        (screen.left() + insets.left / scale).min(screen.right()),
        (screen.top() + insets.top / scale).min(screen.bottom()),
    );
    let max = Pos2::new(
        (screen.right() - insets.right / scale).max(min.x),
        (screen.bottom() - insets.bottom / scale).max(min.y),
    );
    Rect::from_min_max(min, max)
}

/// Effective preference: the caller combines the saved user switch with the
/// platform accessibility preference before drawing any UI for this frame.
pub fn set_reduce_motion(ctx: &egui::Context, enabled: bool) {
    let id = egui::Id::new("md3_reduce_motion");
    let changed = ctx.data_mut(|data| {
        let previous = data.get_temp::<bool>(id).unwrap_or(false);
        data.insert_temp(id, enabled);
        previous != enabled
    });
    if changed {
        ctx.clear_animations();
        ctx.request_repaint();
    }
}

pub fn reduce_motion(ctx: &egui::Context) -> bool {
    ctx.data(|data| data.get_temp::<bool>(egui::Id::new("md3_reduce_motion")))
        .unwrap_or(false)
}

/// Shared switch/toast transition; reduced motion returns its endpoint without
/// asking egui's animation manager to schedule intermediate frames.
pub fn animate_bool(ctx: &egui::Context, id: egui::Id, on: bool, dur_secs: f32) -> f32 {
    if reduce_motion(ctx) {
        if on { 1.0 } else { 0.0 }
    } else {
        ctx.animate_bool_with_time(id, on, dur_secs)
    }
}

/// 三次方减速缓动：`0..=1 -> 0..=1`。
pub fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

/// 过冲弹性缩放（对应网页版 `@keyframes icon-pop`：`0.55 -> 1.08 -> 1.0`）。
pub fn spring_pop(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.7 {
        let k = ease_out_cubic(t / 0.7);
        0.55 + (1.08 - 0.55) * k
    } else {
        let k = (t - 0.7) / 0.3;
        1.08 - 0.08 * ease_out_cubic(k)
    }
}

/// 记录并推进一次性入场动画进度（返回 `0.0..=1.0` 线性时间，未结束时自动请求重绘）。
pub fn enter_anim_t(ctx: &egui::Context, key: &str, dur_secs: f32) -> f32 {
    let id = egui::Id::new(("md3_enter_anim", key));
    if reduce_motion(ctx) {
        // Keep this entry completed if motion is re-enabled while still visible.
        let completed = std::time::Instant::now()
            .checked_sub(std::time::Duration::from_secs_f32(dur_secs.max(0.01)))
            .unwrap_or_else(std::time::Instant::now);
        ctx.data_mut(|data| data.insert_temp(id, completed));
        return 1.0;
    }
    let now = std::time::Instant::now();
    let start = ctx.data_mut(|d| {
        if let Some(t0) = d.get_temp::<std::time::Instant>(id) {
            t0
        } else {
            d.insert_temp(id, now);
            now
        }
    });
    let t = (now.saturating_duration_since(start).as_secs_f32() / dur_secs.max(0.01)).clamp(0.0, 1.0);
    if t < 1.0 {
        ctx.request_repaint();
    }
    t
}

/// 重置指定入场动画，使其下次绘制重新播放。
pub fn reset_enter_anim(ctx: &egui::Context, key: &str) {
    let id = egui::Id::new(("md3_enter_anim", key));
    ctx.data_mut(|d| d.remove::<std::time::Instant>(id));
}

#[cfg(test)]
mod motion_tests {
    use super::*;

    #[test]
    fn reduced_motion_completes_enter_and_switch_transitions() {
        let ctx = egui::Context::default();
        assert!(!reduce_motion(&ctx));
        assert!(enter_anim_t(&ctx, "test", 0.25) < 1.0);
        set_reduce_motion(&ctx, true);
        assert_eq!(enter_anim_t(&ctx, "test", 0.25), 1.0);
        assert_eq!(animate_bool(&ctx, egui::Id::new("toggle"), true, 0.18), 1.0);
        assert_eq!(animate_bool(&ctx, egui::Id::new("toggle"), false, 0.18), 0.0);
        set_reduce_motion(&ctx, false);
        assert_eq!(enter_anim_t(&ctx, "test", 0.25), 1.0);
        reset_enter_anim(&ctx, "test");
        assert!(enter_anim_t(&ctx, "test", 0.25) < 1.0);
    }
}
