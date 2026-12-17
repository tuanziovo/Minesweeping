//! 棋盘渲染 —— 与网页版 `index.html` 的 `drawCellBase()` / `drawCells()`
//! **逐像素等价**。
//!
//! 网页版原实现（Canvas 2D）关键参数：
//!
//! ```js
//! const radius = clamp(Math.round(0.22 * cs), 2, 10);   // 格子圆角
//! const fontPx = Math.max(5, Math.round(0.56 * cs));    // 数字字号
//! // 阴影：未翻开且未按下时，向下偏移 1px 的 rgba(0,0,0,.09)
//! if (!rev && !prs) { fillStyle="rgba(0,0,0,.09)"; roundRect(x, y+1, cs, cs, radius); }
//! // 主体
//! fillStyle = bg; roundRect(x, y, cs, cs, radius);
//! // 未翻开时描边 1px
//! if (!rev) { strokeStyle = pal.border; lineWidth=1; roundRect(x+.5, y+.5, cs-1, cs-1, radius-.5); }
//! // 数字：800 字重，基线居中偏下 5%
//! ctx.font = `800 ${fontPx}px ...`; fillText(num, midX, midY + 0.05*fontPx);
//! ```
//!
//! 动画曲线（`keyframe` 线性插值）：
//!
//! | 动画 | 时长 | 缩放曲线 | 透明度曲线 |
//! |---|---|---|---|
//! | 翻开 | 0.26s | 0.62 → 1.06 → 1 | 0 → 1 → 1 |
//! | 插旗 | 0.18s | (旗) 0 → 1.18 → 1，旋转 -35° → 7° → 0 | – |
//! | 拔旗 | 0.12s | 0.84 → 1.045 → 1 | 0.42 → 1 |
//! | 爆炸 | 0.35s | 1 → 1.25 → 0.96 → 1 | – |
//! | 地雷显现 | 0.12s | – | 0.45 → 1 |

use crate::ui::theme::Palette;
use egui::{Color32, Pos2, Rect, Rounding, Stroke, Vec2};

// ============================================================================
// 几何参数
// ============================================================================

/// 棋盘几何参数 —— 对应网页版 `calcGeo()` 返回值。
#[derive(Debug, Clone, Copy)]
pub struct Geo {
    /// 单格边长（逻辑像素）。
    pub cs: f32,
    /// 格子间距。
    pub gap: f32,
    /// 步长 = cs + gap。
    pub step: f32,
    /// 棋盘总宽（不含外框 padding）。
    pub width: f32,
    /// 棋盘总高。
    pub height: f32,
    /// 格子圆角 —— `clamp(round(0.22*cs), 2, 10)`。
    pub radius: f32,
    /// 数字字号 —— `max(5, round(0.56*cs))`。
    pub font_px: f32,
}

impl Geo {
    /// 对应网页版 `calcGeo(rows, cols, cs, gap, ...)`。
    pub fn new(rows: usize, cols: usize, cs: f32, gap: f32) -> Self {
        let width = cols as f32 * cs + (cols as f32 - 1.0) * gap;
        let height = rows as f32 * cs + (rows as f32 - 1.0) * gap;
        Self {
            cs,
            gap,
            step: cs + gap,
            width,
            height,
            radius: (0.22 * cs).round().clamp(2.0, 10.0),
            font_px: (0.56 * cs).round().max(5.0),
        }
    }

    /// 计算某格左上角（未考虑 padding 偏移）。
    pub fn cell_pos(&self, row: usize, col: usize) -> Pos2 {
        Pos2::new(col as f32 * self.step, row as f32 * self.step)
    }

    /// 在给定区域内，按网页版 `layoutBoard()` 的算法算出格子边长。
    ///
    /// 网页版原文：
    /// ```js
    /// const { gap, px, py } = boardPad();       // gap=1.5
    ///                                              // px = area.paddingL+R + wrapper.paddingL+R
    /// const aw = Math.max(240, dom.area.clientWidth  - px);
    /// const ah = Math.max(240, dom.area.clientHeight - py);
    /// const cs = Math.floor(Math.min((aw - (cols-1)*gap) / cols,
    ///                                (ah - (rows-1)*gap) / rows));
    /// const mob = innerWidth < 640;
    /// R.cellSize = clamp(cs, mob ? 21 : 28, mob ? 46 : 56);
    /// ```
    ///
    /// 注意两点，旧版都漏了：
    /// 1. 可用尺寸有 **240px 下限**（`Math.max(240, …)`）；
    /// 2. 格子边长有 **双向 clamp**（移动端 21–46，桌面端 28–56），
    ///    屏幕足够大时格子不会无限变大，而是居中留白。
    pub fn fit(area: Rect, rows: usize, cols: usize, pad: f32, gap: f32, mobile: bool) -> Self {
        // `px` = area 左右 padding(8+8) + wrapper 左右 padding(pad*2)
        let px = 8.0 * 2.0 + pad * 2.0;
        let py = 8.0 * 2.0 + pad * 2.0;
        let aw = (area.width() - px).max(240.0);
        let ah = (area.height() - py).max(240.0);
        let cs_w = (aw - (cols as f32 - 1.0) * gap) / cols as f32;
        let cs_h = (ah - (rows as f32 - 1.0) * gap) / rows as f32;
        let raw = cs_w.min(cs_h).floor();
        // `clamp(cs, mob ? 21 : 28, mob ? 46 : 56)`
        let (lo, hi) = if mobile { (21.0, 46.0) } else { (28.0, 56.0) };
        let cs = raw.clamp(lo, hi);
        Self::new(rows, cols, cs, gap)
    }
}

// ============================================================================
// 动画关键帧
// ============================================================================

/// 对应网页版 `keyframe(t, pts)`：分段线性插值。
///
/// `pts` 为 `(x, y)` 序列，按 `x` 升序。
pub fn keyframe(t: f32, pts: &[(f32, f32)]) -> f32 {
    if pts.is_empty() {
        return 0.0;
    }
    if t >= 1.0 {
        return pts[pts.len() - 1].1;
    }
    if t <= 0.0 {
        return pts[0].1;
    }
    for i in 1..pts.len() {
        let (x1, y1) = pts[i];
        if t <= x1 {
            let (x0, y0) = pts[i - 1];
            if (x1 - x0).abs() < f32::EPSILON {
                return y1;
            }
            // 网页版每段是 ease-out 三次曲线：y0 + (y1-y0) * (1-(1-k)^3)
            let k = (t - x0) / (x1 - x0);
            let ease = 1.0 - (1.0 - k).powi(3);
            return y0 + (y1 - y0) * ease;
        }
    }
    pts[pts.len() - 1].1
}

// --- 网页版各动画曲线（数值逐项照抄） ---

/// 翻开：0.62 → 1.06 → 1
const REVEAL_SCALE: &[(f32, f32)] = &[(0.0, 0.62), (0.6, 1.06), (1.0, 1.0)];
/// 翻开透明度：0 → 1 → 1
const REVEAL_ALPHA: &[(f32, f32)] = &[(0.0, 0.0), (0.6, 1.0), (1.0, 1.0)];
/// 拔旗缩放：0.84 → 1.045 → 1
const UNFLAG_SCALE: &[(f32, f32)] = &[(0.0, 0.84), (0.55, 1.045), (1.0, 1.0)];
/// 拔旗透明度：0.42 → 1
const UNFLAG_ALPHA: &[(f32, f32)] = &[(0.0, 0.42), (1.0, 1.0)];
/// 爆炸缩放：1 → 1.25 → 0.96 → 1
const EXPLODE_SCALE: &[(f32, f32)] = &[(0.0, 1.0), (0.35, 1.25), (0.7, 0.96), (1.0, 1.0)];
/// 插旗缩放：0 → 1.18 → 1
const FLAG_SCALE: &[(f32, f32)] = &[(0.0, 0.0), (0.65, 1.18), (1.0, 1.0)];
/// 插旗旋转（度）：-35 → 7 → 0
const FLAG_ROT: &[(f32, f32)] = &[(0.0, -35.0), (0.65, 7.0), (1.0, 0.0)];

/// 各动画时长（秒）—— 对应网页版 `TIMED_ANIMS`。
pub const REVEAL_DUR: f32 = 0.26;
pub const MINE_REVEAL_DUR: f32 = 0.12;
pub const FLAG_ANIM_DUR: f32 = 0.18;
pub const UNFLAG_DUR: f32 = 0.12;
pub const EXPLODE_DUR: f32 = 0.35;
pub const HINT_FLASH_DUR: f32 = 1.0;

// ============================================================================
// 旗子多边形
// ============================================================================

/// 网页版 `FLAG_POLY`：单位坐标（0..1）。
pub const FLAG_POLY: [(f32, f32); 10] = [
    (0.12, 0.00),
    (0.62, 0.00),
    (0.66, 0.12),
    (1.00, 0.12),
    (1.00, 0.64),
    (0.48, 0.64),
    (0.44, 0.52),
    (0.24, 0.52),
    (0.24, 1.00),
    (0.12, 1.00),
];

/// 绘制旗子 —— 对应网页版 `drawFlag(cx, cy, size, color, scale, rot, alpha)`。
///
/// 旗子以 `(cx, cy)` 为中心、`size` 为基准边长绘制，
/// 先按 `scale` 缩放、按 `rot`（角度）旋转。
pub fn draw_flag(
    painter: &egui::Painter,
    cx: f32,
    cy: f32,
    size: f32,
    color: Color32,
    scale: f32,
    rot_deg: f32,
    alpha: Option<f32>,
) {
    if scale.abs() < 1e-4 {
        return;
    }
    let color = match alpha {
        Some(a) => Color32::from_rgba_unmultiplied(
            color.r(),
            color.g(),
            color.b(),
            (color.a() as f32 * a.clamp(0.0, 1.0)) as u8,
        ),
        None => color,
    };

    let rad = rot_deg.to_radians();
    let (sin_r, cos_r) = rad.sin_cos();

    const FLAG_INDICES: [u32; 24] = [
        0, 1, 2, 2, 3, 4, 0, 2, 4, 4, 5, 6, 0, 4, 6, 0, 6, 7, 9, 0, 7, 7, 8, 9,
    ];
    let mut mesh = egui::Mesh::with_texture(egui::TextureId::default());
    for (px, py) in FLAG_POLY {
        // 单位坐标 → 以中心为原点
        let x = (px - 0.5) * size * scale;
        let y = (py - 0.5) * size * scale;
        // 绕中心旋转
        let rx = x * cos_r - y * sin_r;
        let ry = x * sin_r + y * cos_r;
        mesh.colored_vertex(Pos2::new(cx + rx, cy + ry), color);
    }
    mesh.indices.extend_from_slice(&FLAG_INDICES);
    painter.add(egui::Shape::mesh(mesh));
}

/// 用 earcut 填充任意（可凹）多边形。
pub fn paint_polygon(painter: &egui::Painter, pts: &[Pos2], color: Color32) {
    if pts.len() < 3 {
        return;
    }
    let mut flat: Vec<f32> = Vec::with_capacity(pts.len() * 2);
    for p in pts {
        flat.push(p.x);
        flat.push(p.y);
    }
    let Ok(idx) = earcutr::earcut(&flat, &[], 2) else {
        return;
    };
    let mut mesh = egui::Mesh::with_texture(egui::TextureId::default());
    for p in pts {
        mesh.colored_vertex(*p, color);
    }
    for tri in idx.chunks(3) {
        mesh.indices.push(tri[0] as u32);
        mesh.indices.push(tri[1] as u32);
        mesh.indices.push(tri[2] as u32);
    }
    painter.add(egui::Shape::mesh(mesh));
}

// ============================================================================
// 单个格子的绘制
// ============================================================================

/// 格子的视觉状态 —— 对应网页版 `Cell.mask` 的语义。
#[derive(Debug, Clone, Copy, Default)]
pub struct CellVisual {
    pub revealed: bool,
    pub flagged: bool,
    pub questioned: bool,
    pub mine_show: bool,
    pub exploded: bool,
    pub wrong_flag: bool,
    pub pressing: bool,
    /// 数字 0..=8；0 表示空白格。
    pub num: u8,
    /// 是否被提示高亮。
    pub hint: bool,
    /// 是否处于提示变暗状态。
    pub hint_dim: bool,
    pub kb_focus: bool,
}

/// 单格绘制的动画状态（时间进度 0..=1）。
#[derive(Debug, Clone, Copy, Default)]
pub struct CellAnim {
    /// 翻开动画进度（`None` 表示无动画）。
    pub reveal: Option<f32>,
    /// 地雷显现动画进度。
    pub mine_reveal: Option<f32>,
    /// 插旗动画进度。
    pub flag: Option<f32>,
    /// 拔旗动画进度。
    pub unflag: Option<f32>,
    /// 爆炸动画进度。
    pub explode: Option<f32>,
}

impl CellAnim {
    /// 计算最终的 (缩放, 透明度, 旗子缩放, 旗子旋转)。
    fn resolve(&self) -> (f32, f32, f32, f32) {
        let mut sc = 1.0f32;
        let mut al = 1.0f32;
        let mut f_sc = 1.0f32;
        let mut f_rot = 0.0f32;

        if let Some(p) = self.reveal {
            sc = keyframe(p, REVEAL_SCALE);
            al = keyframe(p, REVEAL_ALPHA);
        }
        if let Some(p) = self.mine_reveal {
            al = 0.45 + 0.55 * p.min(1.0);
        }
        if let Some(p) = self.unflag {
            sc = keyframe(p, UNFLAG_SCALE);
            al = keyframe(p, UNFLAG_ALPHA);
        }
        if let Some(p) = self.explode {
            if p < 1.0 {
                sc = keyframe(p, EXPLODE_SCALE);
            }
        }
        if let Some(p) = self.flag {
            f_sc = keyframe(p, FLAG_SCALE);
            f_rot = keyframe(p, FLAG_ROT);
        }
        (sc, al, f_sc, f_rot)
    }
}

/// 绘制单个格子 —— 对应网页版 `drawCellBase()`。
///
/// `origin` 为该格左上角在屏幕上的坐标。
#[allow(clippy::too_many_arguments)]
pub fn draw_cell(
    painter: &egui::Painter,
    origin: Pos2,
    geo: &Geo,
    vis: &CellVisual,
    anim: &CellAnim,
    pal: &Palette,
    hovered: bool,
) {
    let cs = geo.cs;
    let radius = geo.radius;
    let (mut sc, al, f_sc, f_rot) = anim.resolve();
    if vis.pressing {
        sc *= 0.92;
    }

    let mid = Pos2::new(origin.x + cs * 0.5, origin.y + cs * 0.5);

    // --- 背景色判定（顺序与网页版完全一致）---
    let mut bg = pal.hidden;
    if hovered && !vis.revealed && !vis.flagged && !vis.questioned {
        bg = pal.hover;
    }
    if vis.revealed {
        bg = pal.open;
    }
    if vis.flagged {
        bg = pal.flagged_bg;
    }
    if vis.questioned {
        bg = pal.question_bg;
    }
    if vis.mine_show {
        bg = pal.mine_bg;
    }
    if vis.exploded {
        bg = pal.boom;
    }
    if vis.wrong_flag {
        bg = pal.wrong;
    }
    if vis.pressing {
        bg = pal.warn_soft;
    }

    // 整体透明度加成（提示变暗）
    let global_alpha = al * if vis.hint_dim { 0.72 } else { 1.0 };
    let apply_alpha = |c: Color32| -> Color32 {
        Color32::from_rgba_unmultiplied(
            c.r(),
            c.g(),
            c.b(),
            (c.a() as f32 * global_alpha.clamp(0.0, 1.0)) as u8,
        )
    };

    // 缩放变换（绕格子中心）
    let scaled = (sc - 1.0).abs() > 0.004;
    let xform = |p: Pos2| -> Pos2 {
        if !scaled {
            return p;
        }
        Pos2::new(
            mid.x + (p.x - mid.x) * sc,
            mid.y + (p.y - mid.y) * sc,
        )
    };
    let cs_s = cs * sc;
    let left = mid.x - cs_s * 0.5;
    let top = mid.y - cs_s * 0.5;
    let cell_rect = Rect::from_min_size(Pos2::new(left, top), Vec2::splat(cs_s));
    let rounding = Rounding::same(radius * sc);

    // --- 1. 未翻开且未按下：先画 1px 向下的阴影 ---
    if !vis.revealed && !vis.pressing {
        let shadow_rect = cell_rect.translate(Vec2::new(0.0, 1.0));
        painter.rect_filled(
            shadow_rect,
            rounding,
            apply_alpha(Color32::from_rgba_unmultiplied(0, 0, 0, 23)), // rgba(0,0,0,.09)
        );
    }

    // --- 2. 主体背景 ---
    painter.rect_filled(cell_rect, rounding, apply_alpha(bg));

    // --- 3. 未翻开：1px 描边（内缩 0.5px，圆角减 0.5）---
    if !vis.revealed {
        let inset = 0.5 * sc;
        let stroke_rect = cell_rect.shrink(inset);
        painter.rect_stroke(
            stroke_rect,
            Rounding::same((radius * sc - 0.5 * sc).max(0.0)),
            Stroke::new(1.0_f32, apply_alpha(pal.border)),
        );
    }

    // --- 4. 前景内容 ---
    if vis.flagged {
        // 旗子：大小 0.6*cs，可带缩放/旋转动画
        let flag_alpha = if vis.wrong_flag { Some(0.4) } else { None };
        draw_flag(
            painter,
            mid.x,
            mid.y,
            cs * 0.6 * sc,
            apply_alpha(pal.flag),
            f_sc,
            f_rot,
            flag_alpha,
        );
    }

    if vis.wrong_flag {
        // 错误旗标：红色 X
        draw_x_icon(painter, mid, cs * 0.66 * sc, apply_alpha(pal.error));
    } else if vis.questioned && !vis.flagged {
        // 问号：0.6*cs，线宽 2.2
        draw_question_icon(painter, mid, cs * 0.6 * sc, apply_alpha(pal.accent));
    } else if vis.mine_show {
        // 地雷：0.63*cs
        let fg = if vis.exploded {
            Color32::WHITE
        } else {
            pal.mine_fg
        };
        draw_mine_icon(painter, mid, cs * 0.63 * sc, apply_alpha(fg));
    } else if vis.revealed && vis.num > 0 {
        // 数字：不随格子缩放（抵消缩放）
        let num = vis.num.min(8) as usize;
        let color = pal.numbers[num];
        let font = egui::FontId::new(geo.font_px, crate::ui::md3::wf(800)); // 网页版 `800 ${fontPx}px`
        let pos = Pos2::new(mid.x, mid.y + 0.05 * geo.font_px);
        crate::ui::md3::PainterW::text_w(
            painter,
            pos,
            egui::Align2::CENTER_CENTER,
            num.to_string(),
            font,
            apply_alpha(color),
        );
    }

    let _ = xform; // 缩放已通过几何直接计算
}

// ============================================================================
// 小图标（Canvas 版矢量绘制，与网页版 drawIcon24 等价）
// ============================================================================

/// 地雷：8 条射线 + 圆 + 高光 —— 对应网页版 `P_MINE_RAYS` 与绘制逻辑。
pub fn draw_mine_icon(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let s = size / 24.0;
    let ox = center.x - size * 0.5;
    let oy = center.y - size * 0.5;
    let to = |x: f32, y: f32| Pos2::new(ox + x * s, oy + y * s);

    // 射线（stroke-width 1.9，圆头）
    let rays: [(f32, f32, f32, f32); 8] = [
        (12.0, 1.5, 12.0, 4.5),
        (12.0, 19.5, 12.0, 22.5),
        (1.5, 12.0, 4.5, 12.0),
        (19.5, 12.0, 22.5, 12.0),
        (4.58, 4.58, 6.70, 6.70),
        (19.42, 19.42, 17.30, 17.30),
        (19.42, 4.58, 17.30, 6.70),
        (4.58, 19.42, 6.70, 17.30),
    ];
    let ray_cap_r = 0.95 * s;
    for (x1, y1, x2, y2) in rays {
        let p1 = to(x1, y1);
        let p2 = to(x2, y2);
        painter.line_segment([p1, p2], Stroke::new(1.9 * s, color));
        painter.circle_filled(p1, ray_cap_r, color);
        painter.circle_filled(p2, ray_cap_r, color);
    }
    // 主圆 r=5.8
    painter.circle_filled(
        to(12.0, 12.0),
        5.8 * s,
        color,
    );
    // 高光椭圆（白色 35%）
    let hl = Color32::from_rgba_unmultiplied(255, 255, 255, 90);
    paint_ellipse(
        painter,
        to(9.8, 9.8),
        1.6 * s,
        1.0 * s,
        -35.0f32.to_radians(),
        hl,
    );
}

/// 绘制旋转椭圆。
fn paint_ellipse(
    painter: &egui::Painter,
    center: Pos2,
    rx: f32,
    ry: f32,
    rot: f32,
    color: Color32,
) {
    let (sin_r, cos_r) = rot.sin_cos();
    let n = 24;
    let mut pts = Vec::with_capacity(n);
    for i in 0..n {
        let t = std::f32::consts::TAU * i as f32 / n as f32;
        let x = rx * t.cos();
        let y = ry * t.sin();
        pts.push(Pos2::new(
            center.x + x * cos_r - y * sin_r,
            center.y + x * sin_r + y * cos_r,
        ));
    }
    paint_polygon(painter, &pts, color);
}

/// 错误旗标 X —— 对应网页版 `P_X = "M18 6L6 18M6 6l12 12"`，线宽 2.4。
pub fn draw_x_icon(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let s = size / 24.0;
    let ox = center.x - size * 0.5;
    let oy = center.y - size * 0.5;
    let to = |x: f32, y: f32| Pos2::new(ox + x * s, oy + y * s);
    let w = 2.4 * s;
    painter.line_segment([to(18.0, 6.0), to(6.0, 18.0)], Stroke::new(w, color));
    painter.line_segment([to(6.0, 6.0), to(18.0, 18.0)], Stroke::new(w, color));
}

/// 问号 —— 用连续贝塞尔曲线绘制，避免圆弧与折线连接处产生破碎形状。
pub fn draw_question_icon(painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
    let s = size / 24.0;
    let ox = center.x - size * 0.5;
    let oy = center.y - size * 0.5;
    let to = |x: f32, y: f32| Pos2::new(ox + x * s, oy + y * s);
    let stroke = Stroke::new(2.2 * s, color);

    // M9 9 C9 5.1 15 5.1 15 9 C15 11.2 12 11.6 12 14
    let cubic = |p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2| {
        let mut pts = Vec::with_capacity(17);
        for i in 0..=16 {
            let t = i as f32 / 16.0;
            let u = 1.0 - t;
            pts.push(Pos2::new(
                u * u * u * p0.x
                    + 3.0 * u * u * t * p1.x
                    + 3.0 * u * t * t * p2.x
                    + t * t * t * p3.x,
                u * u * u * p0.y
                    + 3.0 * u * u * t * p1.y
                    + 3.0 * u * t * t * p2.y
                    + t * t * t * p3.y,
            ));
        }
        pts
    };
    let first = cubic(to(9.0, 9.0), to(9.0, 5.1), to(15.0, 5.1), to(15.0, 9.0));
    let second = cubic(to(15.0, 9.0), to(15.0, 11.2), to(12.0, 11.6), to(12.0, 14.0));
    for pts in [first, second] {
        for pair in pts.windows(2) {
            painter.line_segment([pair[0], pair[1]], stroke);
        }
    }
    painter.circle_filled(to(12.0, 18.0), 1.0 * s, color);
}

/// Cull outside cells before producing shapes; retain room for expanding animation rings.
fn visible_cells(clip: Rect, origin: Pos2, geo: &Geo, rows: usize, cols: usize) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
    let clip = clip.expand(geo.cs * 1.2 + 4.0);
    let first_col = ((clip.left() - origin.x) / geo.step).floor().max(0.0) as usize;
    let first_row = ((clip.top() - origin.y) / geo.step).floor().max(0.0) as usize;
    let last_col = (((clip.right() - origin.x) / geo.step).ceil().max(0.0) as usize).min(cols);
    let last_row = (((clip.bottom() - origin.y) / geo.step).ceil().max(0.0) as usize).min(rows);
    (first_row.min(last_row)..last_row, first_col.min(last_col)..last_col)
}

/// 绘制棋盘所有格子。
#[allow(clippy::too_many_arguments)]
pub fn draw_board(
    painter: &egui::Painter,
    board_origin: Pos2,
    geo: &Geo,
    rows: usize,
    cols: usize,
    cells: &[CellVisual],
    anims: &[CellAnim],
    pal: &Palette,
    hover: Option<(usize, usize)>,
) {
    let (row_range, col_range) = visible_cells(painter.clip_rect(), board_origin, geo, rows, cols);
    for r in row_range {
        for c in col_range.clone() {
            let idx = r * cols + c;
            if idx >= cells.len() {
                continue;
            }
            let pos = geo.cell_pos(r, c);
            let origin = Pos2::new(board_origin.x + pos.x, board_origin.y + pos.y);
            let hovered = hover == Some((r, c));
            draw_cell(
                painter,
                origin,
                geo,
                &cells[idx],
                &anims[idx],
                pal,
                hovered,
            );
        }
    }
}

/// 图标绘制辅助。
pub mod icons_support {
    /// 图标引用包装。
    pub struct IconRef(pub &'static crate::ui::svg::LazyIcon);
}

// ============================================================================
// 覆盖层 —— 对应网页版 drawCellOverlay()（在所有格子基础层之后统一绘制，
// 保证溢出描边不被相邻格子的底色盖住）
// ============================================================================

/// 单个格子的溢出/覆盖效果（绘制在棋盘基础层之上）。
#[derive(Debug, Clone, Copy, Default)]
pub struct CellOverlay {
    pub pressing: bool,
    pub hint: bool,
    pub hint_dim: bool,
    pub kb_focus: bool,
    /// hint-flash 进度（0..=1）；None 表示不在闪。
    pub hint_flash: Option<f32>,
    /// 爆炸冲击波进度（0..=1）；None 表示无。
    pub explode_ring: Option<f32>,
}

fn stroke_round_rect(
    painter: &egui::Painter,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    stroke: Stroke,
) {
    painter.rect_stroke(
        Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, h)),
        Rounding::same(r.max(0.0)),
        stroke,
    );
}

/// 对应网页版 `drawCellOverlay(ctx, cell, now, pal, g)`。
pub fn draw_cell_overlay(
    painter: &egui::Painter,
    origin: Pos2,
    geo: &Geo,
    ov: &CellOverlay,
    pal: &Palette,
) {
    let cs = geo.cs;
    let radius = geo.radius;
    let x = origin.x;
    let y = origin.y;

    // 按下：0.92 缩放的 warn 描边（lw 2，外扩 1）
    if ov.pressing {
        let s = 0.92;
        painter.rect_stroke(
            Rect::from_center_size(
                Pos2::new(x + cs / 2.0, y + cs / 2.0),
                Vec2::new(cs * s + 2.0, cs * s + 2.0),
            ),
            Rounding::same(radius + 1.0),
            Stroke::new(2.0_f32, pal.warn),
        );
    }

    // 提示：accent 描边（lw 2.5，外扩 1.25）
    if ov.hint {
        stroke_round_rect(
            painter,
            x - 1.25,
            y - 1.25,
            cs + 2.5,
            cs + 2.5,
            radius + 1.25,
            Stroke::new(2.5_f32, pal.accent),
        );
    } else if ov.hint_dim {
        // 变暗：outline 描边，72% 不透明度（lw 2，外扩 1）
        let mut col = pal.outline;
        col = Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), (col.a() as f32 * 0.72) as u8);
        stroke_round_rect(
            painter,
            x - 1.0,
            y - 1.0,
            cs + 2.0,
            cs + 2.0,
            radius + 1.0,
            Stroke::new(2.0_f32, col),
        );
    }

    // 键盘焦点：accent 描边（lw 3，内缩 0.5）
    if ov.kb_focus {
        stroke_round_rect(
            painter,
            x + 0.5,
            y + 0.5,
            cs - 1.0,
            cs - 1.0,
            radius,
            Stroke::new(3.0_f32, pal.accent),
        );
    }

    // 冲击波环：hint-flash（accentRing，1s）与 anim-explode（红 55%，0.6s）
    let rings = [
        (ov.hint_flash, HINT_FLASH_DUR, pal.accent_ring),
        (
            ov.explode_ring,
            EXPLODE_RING_DUR,
            Color32::from_rgba_unmultiplied(179, 38, 30, 140), // rgba(179,38,30,.55)
        ),
    ];
    for (prog, _dur, col) in rings {
        if let Some(p) = prog {
            if p < 1.0 {
                let sc = keyframe(p, &[(0.0, 1.0), (1.0, 2.2)]);
                let sz = cs * sc;
                let alpha = 1.0 - keyframe(p, &[(0.0, 0.0), (1.0, 1.0)]);
                let col = Color32::from_rgba_unmultiplied(
                    col.r(),
                    col.g(),
                    col.b(),
                    (col.a() as f32 * alpha) as u8,
                );
                stroke_round_rect(
                    painter,
                    x + cs / 2.0 - sz / 2.0 - 1.5,
                    y + cs / 2.0 - sz / 2.0 - 1.5,
                    sz + 3.0,
                    sz + 3.0,
                    radius * sc + 1.5,
                    Stroke::new(3.0_f32, col),
                );
            }
        }
    }
}

/// 爆炸冲击波环时长 —— 对应网页版 `TIMED_ANIMS` 中 `anim-explode` 的 0.6s。
pub const EXPLODE_RING_DUR: f32 = 0.6;

/// 绘制所有格子的覆盖层（在 `draw_board` 之后调用）。
#[allow(clippy::too_many_arguments)]
pub fn draw_overlays(
    painter: &egui::Painter,
    board_origin: Pos2,
    geo: &Geo,
    rows: usize,
    cols: usize,
    overlays: &[CellOverlay],
    pal: &Palette,
) {
    let (row_range, col_range) = visible_cells(painter.clip_rect(), board_origin, geo, rows, cols);
    for r in row_range {
        for c in col_range.clone() {
            let idx = r * cols + c;
            if idx >= overlays.len() {
                continue;
            }
            let pos = geo.cell_pos(r, c);
            let origin = Pos2::new(board_origin.x + pos.x, board_origin.y + pos.y);
            draw_cell_overlay(painter, origin, geo, &overlays[idx], pal);
        }
    }
}
// ============================================================================
// 与 UI 层对接的接口
// ============================================================================

use crate::core::game::{GameState, WaveAnimKind};
use crate::core::replay::ReplayPlayer;
use std::time::Instant;

/// 棋盘的视图状态（缩放、平移、手势）。
pub struct BoardViewState {
    pub scale: f32,
    pub offset: Vec2,
    pub press_cell: Option<usize>,
    pub press_started: Option<Instant>,
    pub press_pos: Option<Pos2>,
    pub long_press_fired: bool,
    pub dragging: bool,
    pub chord_cell: Option<(usize, usize)>,
    pub gestures: crate::ui::gestures::GestureState,
    pub reduce_motion: bool,
    render_cache: std::cell::RefCell<BoardRenderCache>,
    /// chord 提示高亮 —— 对应网页版 showChordHints()（hint=满足可快开 / hint-dim=不满足）。
    pub chord_hints: Vec<usize>,
}

impl Default for BoardViewState {
    fn default() -> Self {
        Self {
            scale: 1.0,
            offset: Vec2::ZERO,
            press_cell: None,
            press_started: None,
            press_pos: None,
            long_press_fired: false,
            dragging: false,
            chord_cell: None,
            gestures: crate::ui::gestures::GestureState::default(),
            reduce_motion: false,
            render_cache: Default::default(),
            chord_hints: Vec::new(),
        }
    }
}

impl BoardViewState {
    pub fn reset_view(&mut self) {
        self.scale = 1.0;
        self.offset = Vec2::ZERO;
        self.cancel_input();
    }

    pub fn cancel_input(&mut self) {
        self.gestures.cancel();
        self.press_cell = None;
        self.press_started = None;
        self.press_pos = None;
        self.long_press_fired = false;
        self.dragging = false;
        self.chord_cell = None;
        self.chord_hints.clear();
    }
}

#[derive(Default)]
struct BoardRenderCache {
    visuals: Vec<CellVisual>,
    anims: Vec<CellAnim>,
    overlays: Vec<CellOverlay>,
}

/// Hit testing excludes the cell gutters and the clipped portion of the board.
pub fn hit_board_cell(pos: Pos2, area: Rect, board: Rect, cs: f32, step: f32, rows: usize, cols: usize) -> Option<(usize, usize)> {
    if !area.contains(pos) || !board.contains(pos) || step <= 0.0 {
        return None;
    }
    let local = pos - board.min;
    let c = (local.x / step).floor() as usize;
    let r = (local.y / step).floor() as usize;
    (r < rows && c < cols && local.x - c as f32 * step < cs && local.y - r as f32 * step < cs)
        .then_some((r, c))
}

/// 棋盘几何计算 —— 与网页版布局参数对齐。
///
/// 网页版：`--board-pad: 8px`（外框内边距）。
/// 这里取 `gap = 2.0`，并保留 `pad` 让棋盘不贴边。
pub fn compute_board_geometry(
    area: Rect,
    rows: usize,
    cols: usize,
    scale: f32,
    offset: Vec2,
) -> (f32, f32, Rect) {
    // 网页版 `--board-gap:1.5`、`--board-pad:8px`
    let gap = 1.5_f32;
    let pad = 8.0_f32;
    // `boardPad()` 把 `#game-area` 的 padding(8) 与 `#board-wrapper` 的 padding(pad) 都计入
    let px = 8.0 * 2.0 + pad * 2.0;
    let py = 8.0 * 2.0 + pad * 2.0;
    let aw = (area.width() - px).max(240.0);
    let ah = (area.height() - py).max(240.0);
    let raw = ((aw - (cols as f32 - 1.0) * gap) / cols as f32)
        .min((ah - (rows as f32 - 1.0) * gap) / rows as f32)
        .floor();
    // `clamp(cs, mob ? 21 : 28, mob ? 46 : 56)` —— 移动端以 640px 为界
    let mobile = area.width() < 640.0;
    let (lo, hi) = if mobile { (21.0, 46.0) } else { (28.0, 56.0) };
    let base_cs = raw.clamp(lo, hi);
    let cs = base_cs * scale;
    let scaled_gap = gap * scale;
    let step = cs + scaled_gap;
    let total_w = cols as f32 * cs + (cols as f32 - 1.0) * scaled_gap;
    let total_h = rows as f32 * cs + (rows as f32 - 1.0) * scaled_gap;
    let center = area.center() + offset;
    let board_rect = Rect::from_center_size(center, Vec2::new(total_w, total_h));
    (cs, step, board_rect)
}

/// 把 `GameState` 转换成渲染用的视觉状态。
fn to_visuals(
    game: &GameState,
    now: Instant,
    press_cell: Option<usize>,
    reduce_motion: bool,
    cache: &mut BoardRenderCache,
) {
    let total = game.rows * game.cols;
    cache.visuals.resize(total, CellVisual::default());
    cache.anims.resize(total, CellAnim::default());
    cache.overlays.resize(total, CellOverlay::default());
    cache.anims.fill(CellAnim::default());
    cache.overlays.fill(CellOverlay::default());
    let (vis, anims, overs) = (&mut cache.visuals, &mut cache.anims, &mut cache.overlays);

    for i in 0..total {
        let mut v = CellVisual {
            revealed: game.revealed[i],
            flagged: game.flagged[i],
            questioned: game.questioned[i],
            exploded: game.exploded_idx == Some(i),
            wrong_flag: game.wrong_flags.get(i).copied().unwrap_or(false),
            ..Default::default()
        };

        if v.revealed && game.board[i] < 0 {
            v.mine_show = true;
        }
        if v.revealed && game.board[i] > 0 {
            v.num = game.board[i] as u8;
        }
        if let Some((hi, flash_at)) = game.hint_flash {
            if hi == i {
                v.hint = true;
                // hint-flash 冲击波：1s 内扩散的 accent 环
                let elapsed = now.saturating_duration_since(flash_at).as_secs_f32();
                if elapsed < HINT_FLASH_DUR {
                    overs[i].hint_flash = Some(elapsed / HINT_FLASH_DUR);
                }
            }
        }
        if let Some((boom_i, boom_at)) = game.explode_anim_start {
            if boom_i == i {
                let elapsed = now.saturating_duration_since(boom_at).as_secs_f32();
                if elapsed < EXPLODE_DUR {
                    anims[i].explode = Some(elapsed / EXPLODE_DUR);
                }
                // anim-explode 冲击波：0.6s 内扩散一次的红环
                if elapsed < EXPLODE_RING_DUR {
                    overs[i].explode_ring = Some(elapsed / EXPLODE_RING_DUR);
                }
            }
        }
        if game.kb_row >= 0 && game.kb_col >= 0 {
            let kb = game.kb_row as usize * game.cols + game.kb_col as usize;
            v.kb_focus = kb == i;
            overs[i].kb_focus = kb == i;
        }
        // 按下状态：对应网页版 MASK.pressing（底色 warnSoft + 0.92 缩放 + warn 描边）
        if press_cell == Some(i) && !game.game_over {
            v.pressing = true;
            overs[i].pressing = true;
        }

        if let Some(Some((start, kind))) = game.cell_anim_start.get(i) {
            if !reduce_motion && now < *start {
                // 波浪尚未到达该格：保持展开前的外观，避免提前出现空白洞或瞬间露雷/亮旗底
                match kind {
                    WaveAnimKind::Reveal => {
                        v.revealed = false;
                        v.mine_show = false;
                        v.num = 0;
                    }
                    WaveAnimKind::MineReveal => {
                        v.revealed = false;
                        v.mine_show = false;
                    }
                    WaveAnimKind::FlagReveal => {
                        v.flagged = false;
                    }
                }
            } else {
                let elapsed = now.saturating_duration_since(*start).as_secs_f32();
                match kind {
                    WaveAnimKind::Reveal => {
                        let p = (elapsed / REVEAL_DUR).min(1.0);
                        if p < 1.0 {
                            anims[i].reveal = Some(p);
                        }
                    }
                    WaveAnimKind::MineReveal => {
                        let p = (elapsed / MINE_REVEAL_DUR).min(1.0);
                        if p < 1.0 {
                            anims[i].mine_reveal = Some(p);
                        }
                    }
                    WaveAnimKind::FlagReveal => {
                        let p = (elapsed / FLAG_ANIM_DUR).min(1.0);
                        if p < 1.0 {
                            anims[i].flag = Some(p);
                        }
                    }
                }
            }
        }
        if let Some(Some((start, is_flagging))) = game.flag_anim_start.get(i) {
            let elapsed = now.saturating_duration_since(*start).as_secs_f32();
            if *is_flagging {
                let p = (elapsed / FLAG_ANIM_DUR).min(1.0);
                if p < 1.0 {
                    anims[i].flag = Some(p);
                }
            } else {
                let p = (elapsed / UNFLAG_DUR).min(1.0);
                if p < 1.0 {
                    anims[i].unflag = Some(p);
                }
            }
        }

        if reduce_motion {
            anims[i] = CellAnim::default();
            overs[i].hint_flash = None;
            overs[i].explode_ring = None;
        }
        vis[i] = v;
    }
}

/// 渲染主棋盘。返回 `(cs, step, board_rect, needs_repaint)`。
#[allow(clippy::too_many_arguments)]
pub fn render_game_board(
    ui: &mut egui::Ui,
    area: Rect,
    game: &GameState,
    view: &BoardViewState,
    pal: &Palette,
    hover_idx: Option<usize>,
    now: Instant,
) -> (f32, f32, Rect, bool) {
    let (cs, step, mut board_rect) =
        compute_board_geometry(area, game.rows, game.cols, view.scale, view.offset);
    if !view.reduce_motion {
        if let Some((_, boom_at)) = game.explode_anim_start {
            let elapsed = now.saturating_duration_since(boom_at).as_secs_f32();
            if elapsed < 0.28 {
                let p = elapsed / 0.28;
                let dx = (1.0 - p).powi(2) * 5.0 * (elapsed * 55.0).sin();
                board_rect = board_rect.translate(Vec2::new(dx, 0.0));
            }
        }
    }
    let painter = ui.painter_at(area);

    // 棋盘外框（对应网页版 #board-wrapper）
    //
    // CSS：`padding:var(--board-pad); background:var(--wrap-bg); border-radius:12px;
    //       box-shadow:0 1px 3px #0000001f; border:1px solid var(--border)`
    // 深色：`box-shadow:0 1px 2px #00000059, 0 8px 24px #00000047`
    let wrapper = board_rect.expand(8.0);
    if pal.dark {
        // 下移 1px、模糊 2px 的紧贴阴影
        painter.rect_filled(
            wrapper.translate(Vec2::new(0.0, 1.0)).expand(1.0),
            Rounding::same(16.0),
            Color32::from_black_alpha(0x59),
        );
        // 大范围柔和阴影（8px 下移、24px 扩散）
        for i in (1..=10).rev() {
            let grow = i as f32 * 2.4;
            let a = (0x47 as f32 / 10.0 * (11 - i) as f32 * 0.55) as u8;
            painter.rect_filled(
                wrapper.translate(Vec2::new(0.0, 8.0)).expand(grow),
                Rounding::same(16.0 + grow),
                Color32::from_black_alpha(a),
            );
        }
    } else {
        // `0 1px 3px #0000001f`
        for i in (1..=4).rev() {
            let grow = i as f32 * 0.75;
            let a = (0x1f as f32 / 4.0 * (5 - i) as f32) as u8;
            painter.rect_filled(
                wrapper.translate(Vec2::new(0.0, 1.0)).expand(grow),
                Rounding::same(16.0 + grow),
                Color32::from_black_alpha(a),
            );
        }
    }
    painter.rect_filled(wrapper, Rounding::same(16.0), pal.surface1);
    painter.rect_stroke(
        wrapper,
        Rounding::same(16.0),
        Stroke::new(1.0_f32, pal.border),
    );

    let geo = Geo::new(game.rows, game.cols, cs, step - cs);
    let mut cache = view.render_cache.borrow_mut();
    to_visuals(game, now, view.press_cell, view.reduce_motion, &mut cache);
    let BoardRenderCache { visuals, anims, overlays } = &mut *cache;

    // chord 提示 —— 对应网页版 showChordHints()：按住数字格时高亮未翻开的邻居，
    // 旗数等于数字（可快开）用 hint，否则用 hint-dim。
    if let Some((cr, cc)) = view.chord_cell {
        if cr < game.rows && cc < game.cols {
            let ci = cr * game.cols + cc;
            if game.revealed[ci] && game.board[ci] > 0 {
                let mut flag_cnt = 0usize;
                let mut hint_cells = Vec::new();
                crate::core::solver::neighbors(cr, cc, game.rows, game.cols, |nr, nc| {
                    let ni = nr * game.cols + nc;
                    if game.flagged[ni] {
                        flag_cnt += 1;
                    } else if !game.revealed[ni] {
                        hint_cells.push(ni);
                    }
                });
                let ok = flag_cnt == game.board[ci] as usize;
                for ni in hint_cells {
                    if ni < overlays.len() {
                        if ok {
                            overlays[ni].hint = true;
                        } else {
                            overlays[ni].hint_dim = true;
                        }
                    }
                }
            }
        }
    }

    let hover = hover_idx.map(|i| (i / game.cols, i % game.cols));

    draw_board(
        &painter,
        board_rect.min,
        &geo,
        game.rows,
        game.cols,
        &visuals,
        &anims,
        pal,
        hover,
    );

    // 溢出覆盖层（pressing/hint/kb-focus/冲击波）画在所有底格之后
    draw_overlays(
        &painter,
        board_rect.min,
        &geo,
        game.rows,
        game.cols,
        &overlays,
        pal,
    );

    let pending_wave = !view.reduce_motion
        && game
            .cell_anim_start
            .iter()
            .any(|s| matches!(s, Some((t, _)) if now < *t));
    let animating = pending_wave
        || anims.iter().any(|a| {
            a.reveal.is_some()
                || a.mine_reveal.is_some()
                || a.flag.is_some()
                || a.unflag.is_some()
                || a.explode.is_some()
        })
        || overlays.iter().any(|o| o.hint_flash.is_some() || o.explode_ring.is_some());

    (cs, step, board_rect, animating)
}

#[cfg(test)]
mod board_tests {
    use super::*;

    #[test]
    fn free_pan_offset_moves_board_without_implicit_clamping() {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(360.0, 540.0));
        let offset = Vec2::new(10_000.0, -10_000.0);
        let (_, _, board) = compute_board_geometry(area, 5, 5, 1.0, offset);
        assert_eq!(board.center(), area.center() + offset);
    }

    #[test]
    fn hit_test_excludes_gutters_clipping_and_far_edge() {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::splat(100.0));
        let board = Rect::from_min_size(Pos2::new(-10.0, 10.0), Vec2::splat(42.0));
        assert_eq!(hit_board_cell(Pos2::new(1.0, 11.0), area, board, 20.0, 22.0, 2, 2), Some((0, 0)));
        assert_eq!(hit_board_cell(Pos2::new(-1.0, 11.0), area, board, 20.0, 22.0, 2, 2), None);
        assert_eq!(hit_board_cell(Pos2::new(11.0, 11.0), area, board, 20.0, 22.0, 2, 2), None);
        assert_eq!(hit_board_cell(Pos2::new(32.0, 11.0), area, board, 20.0, 22.0, 2, 2), None);
    }

    #[test]
    fn settled_animations_stop_and_reduce_motion_disables_active_effects() {
        let mut game = GameState::new(&crate::core::models::Settings::default());
        let now = Instant::now();
        let past = now - std::time::Duration::from_secs(2);
        game.cell_anim_start[0] = Some((past, WaveAnimKind::MineReveal));
        game.cell_anim_start[1] = Some((past, WaveAnimKind::FlagReveal));
        let mut cache = BoardRenderCache::default();
        to_visuals(&game, now, None, false, &mut cache);
        assert!(cache.anims.iter().all(|a| a.mine_reveal.is_none() && a.flag.is_none()));
        let allocation = cache.visuals.as_ptr();
        game.cell_anim_start[0] = Some((now, WaveAnimKind::Reveal));
        game.hint_flash = Some((0, now));
        to_visuals(&game, now, None, true, &mut cache);
        assert!(cache.anims[0].reveal.is_none());
        assert!(cache.overlays[0].hint_flash.is_none());
        assert!(cache.visuals[0].hint);
        assert_eq!(cache.visuals.as_ptr(), allocation);
    }

    #[test]
    fn culling_does_not_visit_entire_large_board() {
        let geo = Geo::new(100, 100, 40.0, 1.5);
        let (rows, cols) = visible_cells(Rect::from_min_size(Pos2::ZERO, Vec2::splat(300.0)), Pos2::ZERO, &geo, 100, 100);
        assert!(rows.len() < 12 && cols.len() < 12);
    }
}

/// 渲染回放棋盘。
pub fn render_replay_board(
    ui: &mut egui::Ui,
    area: Rect,
    rp: &ReplayPlayer,
    pal: &Palette,
    now: Instant,
) -> (Rect, bool) {
    let (cs, step, board_rect) =
        compute_board_geometry(area, rp.rows, rp.cols, rp.scale, rp.offset);
    let painter = ui.painter_at(area);

    let wrapper = board_rect.expand(8.0);
    painter.rect_filled(wrapper, Rounding::same(16.0), pal.surface1);
    painter.rect_stroke(
        wrapper,
        Rounding::same(16.0),
        Stroke::new(1.0_f32, pal.border),
    );

    let geo = Geo::new(rp.rows, rp.cols, cs, step - cs);
    let bytes = rp.board.as_bytes();
    let total = rp.rows * rp.cols;
    let mut vis = vec![CellVisual::default(); total];
    let anims = vec![CellAnim::default(); total];

    for i in 0..total.min(rp.state.len()) {
        let st = rp.state[i];
        let b = *bytes.get(i).unwrap_or(&b'0');
        let mut v = CellVisual {
            revealed: st == 1,
            flagged: st == 2,
            questioned: st == 3,
            exploded: rp.exploded_idx == Some(i),
            wrong_flag: rp.wrong_flags.get(i).copied().unwrap_or(false),
            ..Default::default()
        };
        if v.revealed && b == b'm' {
            v.mine_show = true;
        }
        if v.revealed && b.is_ascii_digit() {
            v.num = b - b'0';
        }
        vis[i] = v;
    }

    draw_board(
        &painter,
        board_rect.min,
        &geo,
        rp.rows,
        rp.cols,
        &vis,
        &anims,
        pal,
        None,
    );

    let scale_root = rp.scale.sqrt().max(1.0);
    let radius = (0.28 * cs).max(4.5 * rp.scale) / scale_root;
    let stroke = 2.0 * rp.scale / scale_root;
    let mut pulsing = false;
    if let Some((cell, start)) = rp.pulse {
        let t = now.saturating_duration_since(start).as_secs_f32() / 0.24;
        if cell < total && t < 1.0 && !crate::ui::md3::reduce_motion(ui.ctx()) {
            let center = board_rect.min + egui::vec2(
                (cell % rp.cols) as f32 * step + cs * 0.5,
                (cell / rp.cols) as f32 * step + cs * 0.5,
            );
            let color = Color32::from_white_alpha((140.0 * (1.0 - t)) as u8);
            painter.circle_stroke(center, radius * (1.0 + 1.1 * t), Stroke::new(stroke, color));
            pulsing = true;
        }
    }
    if let Some((x, y)) = rp.cursor_pos() {
        let gap = step - cs;
        let center = Pos2::new(
            board_rect.left() + x * step - gap * 0.5,
            board_rect.top() + y * step - gap * 0.5,
        );
        painter.circle_filled(center, radius + 2.0 * rp.scale, Color32::from_black_alpha(46));
        painter.circle_filled(center, radius, Color32::WHITE);
        painter.circle_stroke(
            center,
            radius,
            Stroke::new(stroke, Color32::from_rgba_unmultiplied(40, 35, 48, 140)),
        );
    }

    (board_rect, rp.playing || pulsing)
}

#[cfg(test)]
mod replay_render_tests {
    use super::*;

    fn has_white_cursor(shape: &egui::epaint::Shape, center: Pos2) -> bool {
        match shape {
            egui::epaint::Shape::Circle(circle) => {
                circle.fill == Color32::WHITE && circle.radius >= 4.5 && circle.center.distance(center) < 0.01
            }
            egui::epaint::Shape::Vec(shapes) => shapes.iter().any(|shape| has_white_cursor(shape, center)),
            _ => false,
        }
    }

    #[test]
    fn replay_renderer_draws_white_ball_at_cursor_track_position() {
        let ctx = egui::Context::default();
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::splat(360.0));
        let mut replay = ReplayPlayer::new();
        replay.active = true;
        replay.rows = 5;
        replay.cols = 5;
        replay.board = "0".repeat(25);
        replay.state = vec![0; 25];
        replay.wrong_flags = vec![false; 25];
        replay.track = vec![[0.0, 0.5, 0.5]];
        replay.playhead_ms = 0.0;
        let start = Instant::now();
        replay.pulse = Some((0, start));
        let pal = crate::ui::theme::build_palette(&Default::default(), true);
        let mut expected = Pos2::ZERO;
        for (ms, reduced, animate) in [(120, false, true), (240, false, false), (120, true, false)] {
            crate::ui::md3::set_reduce_motion(&ctx, reduced);
            let now = start + std::time::Duration::from_millis(ms);
            let output = ctx.run(egui::RawInput { screen_rect: Some(area), ..Default::default() }, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let board_area = ui.available_rect_before_wrap();
                    let (board, repaint) = render_replay_board(ui, board_area, &replay, &pal, now);
                    assert_eq!(repaint, animate);
                    let (cs, step, _) = compute_board_geometry(board_area, replay.rows, replay.cols, replay.scale, replay.offset);
                    let gap = step - cs;
                    expected = Pos2::new(board.left() + 0.5 * step - gap * 0.5, board.top() + 0.5 * step - gap * 0.5);
                });
            });
            assert!(output.shapes.iter().any(|clipped| has_white_cursor(&clipped.shape, expected)));
        }
    }
}
