//! SVG 路径解析与图标渲染。
//!
//! 目标：与网页版 `index.html` 中的 Material Symbols 图标**逐像素等价**。
//! 网页版用的是 `<svg><path d="..."/></svg>`，这里直接把原始 `d` 字符串
//! 解析成三角化网格，用 egui 的 `Mesh` 绘制，从而保证形状完全一致。
//!
//! 关键点：epaint 自带的 `Shape::Path` 填充用的是扇形三角化，
//! 对 Material 图标这种**凹多边形 + 带洞**路径会渲染错误，
//! 因此这里用 `earcutr` 自行三角化。

use earcutr::earcut;
use egui::{Color32, Mesh, Pos2, Vec2};

/// 一条已三角化的 SVG 路径（24×24 视口坐标）。
///
/// 一个 SVG path 可能包含多个互相独立或嵌套的子路径，
/// 因此内部按"填充块"（part）组织，每个 part 是一组三角化结果。
#[derive(Clone, Default)]
pub struct SvgPath {
    /// 各个独立填充块。同一颜色下叠加渲染即为正确外观。
    pub parts: Vec<SvgPart>,
}

/// 一个填充块：顶点 + 三角形索引。
#[derive(Clone, Default)]
pub struct SvgPart {
    pub vertices: Vec<Pos2>,
    pub indices: Vec<u32>,
    /// 外环与洞环的轮廓折线（24×24 坐标），用于绘制抗锯齿描边，
    /// 因为 egui 的 `Mesh` 本身不做抗锯齿，边缘会出现锯齿。
    pub rings: Vec<Vec<Pos2>>,
}

impl SvgPath {
    pub fn is_empty(&self) -> bool {
        self.parts.iter().all(|p| p.indices.is_empty())
    }
}

/// SVG 路径段。
#[derive(Clone, Copy, Debug)]
pub enum Seg {
    MoveTo(f32, f32),
    LineTo(f32, f32),
    /// 椭圆弧（已扁平化为折线的中间结果）。
    Close,
}

struct PathScanner<'a> {
    s: &'a [u8],
    i: usize,
}

impl<'a> PathScanner<'a> {
    fn new(s: &'a str) -> Self {
        PathScanner { s: s.as_bytes(), i: 0 }
    }

    fn skip_ws(&mut self) {
        while self.i < self.s.len() {
            let c = self.s[self.i];
            if c == b' ' || c == b'\t' || c == b'\n' || c == b'\r' || c == b',' {
                self.i += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.s.get(self.i).copied()
    }

    /// 读取一个数字（支持 `1.5`, `-1.5`, `.5`, `1e-3`）。
    fn number(&mut self) -> Option<f32> {
        self.skip_ws();
        let start = self.i;
        if self.i < self.s.len() && (self.s[self.i] == b'-' || self.s[self.i] == b'+') {
            self.i += 1;
        }
        while self.i < self.s.len() && self.s[self.i].is_ascii_digit() {
            self.i += 1;
        }
        if self.i < self.s.len() && self.s[self.i] == b'.' {
            self.i += 1;
            while self.i < self.s.len() && self.s[self.i].is_ascii_digit() {
                self.i += 1;
            }
        }
        // 指数部分
        if self.i < self.s.len() && (self.s[self.i] == b'e' || self.s[self.i] == b'E') {
            let save = self.i;
            self.i += 1;
            if self.i < self.s.len() && (self.s[self.i] == b'-' || self.s[self.i] == b'+') {
                self.i += 1;
            }
            let ds = self.i;
            while self.i < self.s.len() && self.s[self.i].is_ascii_digit() {
                self.i += 1;
            }
            if ds == self.i {
                self.i = save; // 不是有效指数，回退
            }
        }
        if start == self.i {
            return None;
        }
        std::str::from_utf8(&self.s[start..self.i])
            .ok()?
            .parse::<f32>()
            .ok()
    }

    fn flag(&mut self) -> Option<f32> {
        self.skip_ws();
        let c = *self.s.get(self.i)?;
        if c == b'0' || c == b'1' {
            self.i += 1;
            Some(c as f32 - b'0' as f32)
        } else {
            None
        }
    }

    /// 读取一个命令字母。
    fn cmd(&mut self) -> Option<u8> {
        self.skip_ws();
        let c = *self.s.get(self.i)?;
        if c.is_ascii_alphabetic() {
            self.i += 1;
            Some(c)
        } else {
            None
        }
    }
}

/// 将 SVG 椭圆弧参数转换为折线点序列（不含起点）。
///
/// 按 W3C SVG 1.1 规范 F.6.5 节的端点参数化 → 中心参数化算法实现，
/// 再按弧长均匀采样为直线段。
fn arc_to_points(
    x1: f32, y1: f32,
    rx: f32, ry: f32,
    x_axis_rotation_deg: f32,
    large_arc: f32,
    sweep: f32,
    x2: f32, y2: f32,
) -> Vec<(f32, f32)> {
    if rx == 0.0 || ry == 0.0 || (x1 == x2 && y1 == y2) {
        return vec![(x2, y2)];
    }
    let rx = rx.abs();
    let ry = ry.abs();
    let phi = x_axis_rotation_deg.to_radians();
    let (cos_phi, sin_phi) = (phi.cos(), phi.sin());

    // F.6.5.1: (x1', y1')
    let dx2 = (x1 - x2) / 2.0;
    let dy2 = (y1 - y2) / 2.0;
    let x1p = cos_phi * dx2 + sin_phi * dy2;
    let y1p = -sin_phi * dx2 + cos_phi * dy2;

    // F.6.6: 修正过大半径
    let lambda = x1p * x1p / (rx * rx) + y1p * y1p / (ry * ry);
    let (rx, ry) = if lambda > 1.0 {
        let s = lambda.sqrt();
        (rx * s, ry * s)
    } else {
        (rx, ry)
    };

    // F.6.5.2: (cx', cy')
    let sign = if large_arc != sweep { 1.0 } else { -1.0 };
    let num = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p;
    let den = rx * rx * y1p * y1p + ry * ry * x1p * x1p;
    let co = if den == 0.0 { 0.0 } else { sign * (num / den).max(0.0).sqrt() };
    let cxp = co * rx * y1p / ry;
    let cyp = -co * ry * x1p / rx;

    // F.6.5.3: (cx, cy)
    let cx = cos_phi * cxp - sin_phi * cyp + (x1 + x2) / 2.0;
    let cy = sin_phi * cxp + cos_phi * cyp + (y1 + y2) / 2.0;

    // F.6.5.4: theta1 与 delta_theta
    let angle = |ux: f32, uy: f32, vx: f32, vy: f32| -> f32 {
        let dot = ux * vx + uy * vy;
        let len = (ux * ux + uy * uy).sqrt() * (vx * vx + vy * vy).sqrt();
        let mut a = (dot / len).clamp(-1.0, 1.0).acos();
        if ux * vy - uy * vx < 0.0 {
            a = -a;
        }
        a
    };
    let theta1 = angle(1.0, 0.0, (x1p - cxp) / rx, (y1p - cyp) / ry);
    let mut delta = angle(
        (x1p - cxp) / rx, (y1p - cyp) / ry,
        (-x1p - cxp) / rx, (-y1p - cyp) / ry,
    );
    if sweep == 0.0 && delta > 0.0 {
        delta -= std::f32::consts::TAU;
    } else if sweep != 0.0 && delta < 0.0 {
        delta += std::f32::consts::TAU;
    }

    // 按角度均匀采样：每 ~15° 一段，保证视觉平滑
    let segments = ((delta.abs() / (15.0_f32.to_radians())).ceil() as usize).max(2);
    let mut pts = Vec::with_capacity(segments);
    for i in 1..=segments {
        let t = theta1 + delta * (i as f32) / (segments as f32);
        let (cos_t, sin_t) = (t.cos(), t.sin());
        let px = cos_phi * rx * cos_t - sin_phi * ry * sin_t + cx;
        let py = sin_phi * rx * cos_t + cos_phi * ry * sin_t + cy;
        pts.push((px, py));
    }
    pts
}

/// 三次贝塞尔曲线扁平化（不含起点）。
fn cubic_to_points(
    x0: f32, y0: f32,
    x1: f32, y1: f32,
    x2: f32, y2: f32,
    x3: f32, y3: f32,
) -> Vec<(f32, f32)> {
    // 根据控制多边形长度估算分段数
    let approx_len = (x1 - x0).hypot(y1 - y0)
        + (x2 - x1).hypot(y2 - y1)
        + (x3 - x2).hypot(y3 - y2);
    let segments = ((approx_len / 3.0).ceil() as usize).clamp(2, 64);
    let mut pts = Vec::with_capacity(segments);
    for i in 1..=segments {
        let t = i as f32 / segments as f32;
        let mt = 1.0 - t;
        let a = mt * mt * mt;
        let b = 3.0 * mt * mt * t;
        let c = 3.0 * mt * t * t;
        let d = t * t * t;
        pts.push((
            a * x0 + b * x1 + c * x2 + d * x3,
            a * y0 + b * y1 + c * y2 + d * y3,
        ));
    }
    pts
}

/// 二次贝塞尔曲线扁平化（不含起点）。
fn quadratic_to_points(
    x0: f32, y0: f32,
    x1: f32, y1: f32,
    x2: f32, y2: f32,
) -> Vec<(f32, f32)> {
    let approx_len = (x1 - x0).hypot(y1 - y0) + (x2 - x1).hypot(y2 - y1);
    let segments = ((approx_len / 3.0).ceil() as usize).clamp(2, 48);
    let mut pts = Vec::with_capacity(segments);
    for i in 1..=segments {
        let t = i as f32 / segments as f32;
        let mt = 1.0 - t;
        let a = mt * mt;
        let b = 2.0 * mt * t;
        let c = t * t;
        pts.push((a * x0 + b * x1 + c * x2, a * y0 + b * y1 + c * y2));
    }
    pts
}

/// 解析 SVG path 的 `d` 属性。
///
/// 支持网页版实际用到的全部命令：`M/m L/l H/h V/v C/c S/s Q/q T/t A/a Z/z`。
/// 曲线命令在解析阶段就扁平化为直线段，形状与浏览器渲染一致。
pub fn parse_path(d: &str) -> Vec<Vec<Seg>> {
    let mut sc = PathScanner::new(d);
    let mut subpaths: Vec<Vec<Seg>> = Vec::new();
    let mut current: Vec<Seg> = Vec::new();
    let mut cx = 0.0f32;
    let mut cy = 0.0f32;
    let mut start_x = 0.0f32;
    let mut start_y = 0.0f32;

    macro_rules! flush {
        () => {
            if !current.is_empty() {
                subpaths.push(std::mem::take(&mut current));
            }
        };
    }

    // 上一条曲线命令的末端控制点（供 S/s、T/t 做反射）
    let mut prev_c: Option<(f32, f32)> = None;
    let mut prev_q: Option<(f32, f32)> = None;

    while let Some(c) = sc.cmd() {
        let last_c = prev_c.take();
        let last_q = prev_q.take();
        match c {
            b'M' => {
                flush!();
                let mut x = sc.number().unwrap_or(0.0);
                let mut y = sc.number().unwrap_or(0.0);
                cx = x;
                cy = y;
                start_x = x;
                start_y = y;
                current.push(Seg::MoveTo(x, y));
                // 后续的隐式 L
                while let (Some(x2), Some(y2)) = (sc.number(), sc.number()) {
                    x = x2;
                    y = y2;
                    cx = x;
                    cy = y;
                    current.push(Seg::LineTo(x, y));
                }
            }
            b'm' => {
                flush!();
                let mut dx = sc.number().unwrap_or(0.0);
                let mut dy = sc.number().unwrap_or(0.0);
                cx += dx;
                cy += dy;
                start_x = cx;
                start_y = cy;
                current.push(Seg::MoveTo(cx, cy));
                while let (Some(dx2), Some(dy2)) = (sc.number(), sc.number()) {
                    dx = dx2;
                    dy = dy2;
                    cx += dx;
                    cy += dy;
                    current.push(Seg::LineTo(cx, cy));
                }
            }
            b'L' => {
                while let (Some(x), Some(y)) = (sc.number(), sc.number()) {
                    cx = x;
                    cy = y;
                    current.push(Seg::LineTo(x, y));
                }
            }
            b'l' => {
                while let (Some(dx), Some(dy)) = (sc.number(), sc.number()) {
                    cx += dx;
                    cy += dy;
                    current.push(Seg::LineTo(cx, cy));
                }
            }
            b'H' => {
                while let Some(x) = sc.number() {
                    cx = x;
                    current.push(Seg::LineTo(cx, cy));
                }
            }
            b'h' => {
                while let Some(dx) = sc.number() {
                    cx += dx;
                    current.push(Seg::LineTo(cx, cy));
                }
            }
            b'V' => {
                while let Some(y) = sc.number() {
                    cy = y;
                    current.push(Seg::LineTo(cx, cy));
                }
            }
            b'v' => {
                while let Some(dy) = sc.number() {
                    cy += dy;
                    current.push(Seg::LineTo(cx, cy));
                }
            }
            b'Z' | b'z' => {
                // SVG 规范：Z 从当前点画直线回到子路径起点。
                // 显式加入这个 LineTo，否则闭合边会丢失（形状缺一块）。
                current.push(Seg::Close);
                cx = start_x;
                cy = start_y;
                flush!();
            }
            // 网页版图标中出现的曲线命令：完整扁平化支持
            b'A' | b'a' => {
                // A: rx ry x-axis-rotation large-arc-flag sweep-flag x y
                let rel = c == b'a';
                loop {
                    let (Some(rx), Some(ry), Some(rot), Some(la), Some(sw)) = (
                        sc.number(), sc.number(), sc.number(), sc.flag(), sc.flag(),
                    ) else {
                        break;
                    };
                    let (Some(x), Some(y)) = (sc.number(), sc.number()) else {
                        break;
                    };
                    let (ax, ay) = if rel { (cx + x, cy + y) } else { (x, y) };
                    for (px, py) in arc_to_points(cx, cy, rx, ry, rot, la, sw, ax, ay) {
                        current.push(Seg::LineTo(px, py));
                    }
                    cx = ax;
                    cy = ay;
                    // 检查后续是否还有隐式重复的弧参数组
                    sc.skip_ws();
                    match sc.peek() {
                        Some(n) if n.is_ascii_digit() || n == b'-' || n == b'+' || n == b'.' => continue,
                        _ => break,
                    }
                }
            }
            b'C' | b'c' => {
                let rel = c == b'c';
                loop {
                    let (Some(x1), Some(y1), Some(x2), Some(y2), Some(x), Some(y)) = (
                        sc.number(), sc.number(), sc.number(), sc.number(), sc.number(), sc.number(),
                    ) else {
                        break;
                    };
                    let (ax1, ay1, ax2, ay2, ax, ay) = if rel {
                        (cx + x1, cy + y1, cx + x2, cy + y2, cx + x, cy + y)
                    } else {
                        (x1, y1, x2, y2, x, y)
                    };
                    for (px, py) in cubic_to_points(cx, cy, ax1, ay1, ax2, ay2, ax, ay) {
                        current.push(Seg::LineTo(px, py));
                    }
                    prev_c = Some((ax2, ay2));
                    cx = ax;
                    cy = ay;
                    sc.skip_ws();
                    match sc.peek() {
                        Some(n) if n.is_ascii_digit() || n == b'-' || n == b'+' || n == b'.' => continue,
                        _ => break,
                    }
                }
            }
            b'S' | b's' => {
                // 平滑三次贝塞尔：x2 y2 x y；第一控制点为上一条三次曲线
                // 第二控制点关于当前点的反射。
                let rel = c == b's';
                let mut last = last_c;
                loop {
                    let (Some(x2), Some(y2), Some(x), Some(y)) =
                        (sc.number(), sc.number(), sc.number(), sc.number())
                    else {
                        break;
                    };
                    let (ax2, ay2, ax, ay) = if rel {
                        (cx + x2, cy + y2, cx + x, cy + y)
                    } else {
                        (x2, y2, x, y)
                    };
                    let (ax1, ay1) = match last {
                        Some((px, py)) => (2.0 * cx - px, 2.0 * cy - py),
                        None => (cx, cy),
                    };
                    for (px, py) in cubic_to_points(cx, cy, ax1, ay1, ax2, ay2, ax, ay) {
                        current.push(Seg::LineTo(px, py));
                    }
                    last = Some((ax2, ay2));
                    prev_c = last;
                    cx = ax;
                    cy = ay;
                    match sc.peek() {
                        Some(n) if n.is_ascii_digit() || n == b'-' || n == b'+' || n == b'.' => continue,
                        _ => break,
                    }
                }
            }
            b'Q' | b'q' => {
                let rel = c == b'q';
                loop {
                    let (Some(x1), Some(y1), Some(x), Some(y)) =
                        (sc.number(), sc.number(), sc.number(), sc.number())
                    else {
                        break;
                    };
                    let (qx, qy, ax, ay) = if rel {
                        (cx + x1, cy + y1, cx + x, cy + y)
                    } else {
                        (x1, y1, x, y)
                    };
                    for (px, py) in quadratic_to_points(cx, cy, qx, qy, ax, ay) {
                        current.push(Seg::LineTo(px, py));
                    }
                    prev_q = Some((qx, qy));
                    cx = ax;
                    cy = ay;
                    match sc.peek() {
                        Some(n) if n.is_ascii_digit() || n == b'-' || n == b'+' || n == b'.' => continue,
                        _ => break,
                    }
                }
            }
            b'T' | b't' => {
                // 平滑二次贝塞尔：x y；控制点为上一条二次曲线控制点的反射。
                let rel = c == b't';
                let mut last = last_q;
                loop {
                    let (Some(x), Some(y)) = (sc.number(), sc.number()) else {
                        break;
                    };
                    let (ax, ay) = if rel { (cx + x, cy + y) } else { (x, y) };
                    let (qx, qy) = match last {
                        Some((px, py)) => (2.0 * cx - px, 2.0 * cy - py),
                        None => (cx, cy),
                    };
                    for (px, py) in quadratic_to_points(cx, cy, qx, qy, ax, ay) {
                        current.push(Seg::LineTo(px, py));
                    }
                    last = Some((qx, qy));
                    prev_q = last;
                    cx = ax;
                    cy = ay;
                    match sc.peek() {
                        Some(n) if n.is_ascii_digit() || n == b'-' || n == b'+' || n == b'.' => continue,
                        _ => break,
                    }
                }
            }
            _ => {}
        }
    }
    flush!();
    subpaths
}

/// 解析 `d` 并三角化，得到可直接绘制的网格。
///
/// ## 填充规则
///
/// SVG 默认使用 **nonzero** 规则：某点被填充，当且仅当该点被路径
/// 边界穿越的次数为奇数（按绕向计）。Material 图标里"镂空"的表现形式
/// 正是靠反向绕向的内环实现的，例如：
///
/// - 调色板图标：外轮廓 + 4 个反向小圆（画成眼睛）
/// - 齿轮图标：外齿轮廓 + 反向内圆（中心镂空）
/// - 奖杯图标：杯体 + 反向杯口内壁
///
/// 因此这里必须严格按绕向处理，而不能简单地把"小环"当洞。
///
/// 实现方式：
/// 1. 解析出所有子路径环；
/// 2. 计算每个环的有向面积，正为逆时针、负为顺时针；
/// 3. 把**外环**（逆时针）与属于它的**内环**（顺时针）组成一组，
///    内层再套外层则递归处理；
/// 4. 用 earcut 三角化每组。
pub fn triangulate(d: &str) -> SvgPath {
    let subpaths = parse_path(d);

    // 收集所有环
    let mut points: Vec<[f32; 2]> = Vec::new();
    let mut rings: Vec<Ring> = Vec::new();

    for sp in &subpaths {
        let mut idxs: Vec<usize> = Vec::new();
        for seg in sp {
            match *seg {
                Seg::MoveTo(x, y) => {
                    points.push([x, y]);
                    idxs.push(points.len() - 1);
                }
                Seg::LineTo(x, y) => {
                    let first = idxs.is_empty();
                    if first {
                        points.push([x, y]);
                        idxs.push(points.len() - 1);
                    } else {
                        let last = points[idxs[idxs.len() - 1]];
                        if (last[0] - x).abs() > 1e-6 || (last[1] - y).abs() > 1e-6 {
                            points.push([x, y]);
                            idxs.push(points.len() - 1);
                        }
                    }
                }
                Seg::Close => {}
            }
        }
        if idxs.len() >= 3 {
            let area = signed_area(&idxs, &points);
            rings.push(Ring { idxs, area });
        }
    }

    if rings.is_empty() {
        return SvgPath::default();
    }

    // 按**包含关系**建立嵌套层次，再按绕向决定每对环之间是"填充"还是"洞"。
    //
    // nonzero 规则的完整语义：
    //   某点的净穿越数 = Σ(所有包含该点的环的绕向符号)
    //   非 0 → 填充；0 → 镂空。
    //
    // 对 Material 图标这种"一个主体 + 若干镂空"的结构：
    //   主体环 + 内部反向环 = 镂空区域
    //
    // 因此分组策略：
    //   1. 用射线法找出每个环的"父环"（包含它的最小环）；
    //   2. 父环与子环若绕向相反 → 子环是洞；相同 → 子环是独立的实心块。

    let n = rings.len();
    let mut parent: Vec<Option<usize>> = vec![None; n];

    for i in 0..n {
        let mut best: Option<usize> = None;
        let mut best_area = f32::MAX;
        for j in 0..n {
            if i == j {
                continue;
            }
            let a_j = rings[j].area.abs();
            let a_i = rings[i].area.abs();
            // j 必须严格更大（避免同尺寸互相包含），且包含 i
            if a_j > a_i && contains_ring(&rings[j], &rings[i], &points) && a_j < best_area {
                best = Some(j);
                best_area = a_j;
            }
        }
        parent[i] = best;
    }

    // 顶层环（无父环）是外环候选
    let mut parts = Vec::new();
    for i in 0..n {
        if parent[i].is_some() {
            continue;
        }
        // 收集该外环下所有"洞"：子孙环中，相对父环绕向相反的那些
        let mut holes = Vec::new();
        collect_holes(i, &rings, &parent, &mut holes);
        if let Some(part) = triangulate_group(&points, &rings, &[i], &holes) {
            parts.push(part);
        }
    }

    // 没有顶层环（理论上不会发生）时退化为逐环处理
    if parts.is_empty() {
        for i in 0..n {
            if let Some(part) = triangulate_group(&points, &rings, &[i], &[]) {
                parts.push(part);
            }
        }
    }

    SvgPath { parts }
}

/// 递归收集 `root` 下所有应作为"洞"的环。
///
/// 规则：子环与父环绕向相反时，子环是洞；相同则视为独立实心块，
/// 但它内部的反向环仍是洞 → 递归处理。
fn collect_holes(
    root: usize,
    rings: &[Ring],
    parent: &[Option<usize>],
    holes: &mut Vec<usize>,
) {
    for (i, p) in parent.iter().enumerate() {
        if *p != Some(root) {
            continue;
        }
        let same_dir = (rings[i].area >= 0.0) == (rings[root].area >= 0.0);
        if same_dir {
            // 同向 → 这是"洞中的实心"，不作为洞加入，
            // 但它内部的反向环仍是洞 → 递归处理
            collect_holes(i, rings, parent, holes);
        } else {
            // 反向 → 洞
            holes.push(i);
        }
    }
}

/// 一个子路径环。
struct Ring {
    /// 在 `points` 中的顶点索引。
    idxs: Vec<usize>,
    /// 有向面积（逆时针为正）。
    area: f32,
}

fn signed_area(idxs: &[usize], points: &[[f32; 2]]) -> f32 {
    let mut a = 0.0f32;
    for i in 0..idxs.len() {
        let p = points[idxs[i]];
        let q = points[idxs[(i + 1) % idxs.len()]];
        a += p[0] * q[1] - q[0] * p[1];
    }
    a * 0.5
}

/// 判断环 `inner` 是否位于环 `outer` 内部。
///
/// 用**奇偶射线穿越法**：从 `inner` 的首个顶点向 +x 方向发射射线，
/// 统计与 `outer` 各边的交点个数，奇数表示在内部。
/// 使用半开区间规则处理顶点边界，避免重复计数。
fn contains_ring(outer: &Ring, inner: &Ring, points: &[[f32; 2]]) -> bool {
    let Some(&probe) = inner.idxs.first() else {
        return false;
    };
    let p = points[probe];
    let mut crossings = 0u32;
    let n = outer.idxs.len();
    for i in 0..n {
        let a = points[outer.idxs[i]];
        let b = points[outer.idxs[(i + 1) % n]];
        // 半开区间：a.y <= p.y < b.y 或 b.y <= p.y < a.y
        let cond = (a[1] <= p[1] && p[1] < b[1]) || (b[1] <= p[1] && p[1] < a[1]);
        if !cond {
            continue;
        }
        let t = (p[1] - a[1]) / (b[1] - a[1]);
        let x = a[0] + t * (b[0] - a[0]);
        if x > p[0] {
            crossings += 1;
        }
    }
    crossings % 2 == 1
}

/// 用 earcut 三角化一个外环 + 其洞环。
fn triangulate_group(
    points: &[[f32; 2]],
    rings: &[Ring],
    outer: &[usize],
    holes: &[usize],
) -> Option<SvgPart> {
    if outer.is_empty() {
        return None;
    }

    // 构造 earcut 所需的扁平顶点数组与洞索引
    let mut flat: Vec<f32> = Vec::new();
    let mut hole_indices: Vec<usize> = Vec::new();
    let mut base = 0usize;

    for (oi, &ring_idx) in outer.iter().enumerate() {
        if oi > 0 {
            // 多个外环（本项目不会出现），仍按独立洞处理以保证几何正确
            hole_indices.push(base);
        }
        for &vi in &rings[ring_idx].idxs {
            flat.push(points[vi][0]);
            flat.push(points[vi][1]);
        }
        base += rings[ring_idx].idxs.len();
    }

    // 洞环：earcut 要求洞与外环绕向相反。
    // SVG 数据里内环本来就已经与外环反向（这正是 nonzero 规则下
    // 形成镂空的原因），因此**无需再次反转**。
    for &hi in holes {
        hole_indices.push(base);
        let idxs = &rings[hi].idxs;
        for &vi in idxs {
            flat.push(points[vi][0]);
            flat.push(points[vi][1]);
        }
        base += idxs.len();
    }

    let indices = match earcut(&flat, &hole_indices, 2) {
        Ok(idx) => idx,
        Err(_) => return None,
    };
    if indices.is_empty() {
        return None;
    }

    // 把 flat 坐标还原成顶点表
    let vertices: Vec<Pos2> = flat
        .chunks(2)
        .map(|c| Pos2::new(c[0], c[1]))
        .collect();

    let mut ring_pts: Vec<Vec<Pos2>> = Vec::new();
    for &ri in outer.iter().chain(holes.iter()) {
        let pts: Vec<Pos2> = rings[ri]
            .idxs
            .iter()
            .map(|&vi| Pos2::new(points[vi][0], points[vi][1]))
            .collect();
        if pts.len() >= 3 {
            ring_pts.push(pts);
        }
    }

    Some(SvgPart {
        vertices,
        indices: indices.into_iter().map(|i| i as u32).collect(),
        rings: ring_pts,
    })
}

/// 把三角化后的图标绘制到画布上。
///
/// `center` 为图标中心点，`size` 为图标边长（像素），
/// `color` 为填充色。图标按 24×24 视口等比缩放。
pub fn draw_icon(
    painter: &egui::Painter,
    path: &SvgPath,
    center: Pos2,
    size: f32,
    color: Color32,
) {
    if path.is_empty() || size <= 0.0 {
        return;
    }
    let scale = size / 24.0;
    let origin = center - Vec2::splat(size * 0.5);

    for part in &path.parts {
        if part.indices.is_empty() {
            continue;
        }
        let mut mesh = Mesh::with_texture(egui::TextureId::default());
        // 顶点只添加一次，三角形索引直接引用顶点表。
        // （旧实现按索引逐个重复添加顶点，却仍把原始索引写进 mesh，
        //  导致三角形错位，图标显示为残缺的色块。）
        mesh.vertices.reserve(part.vertices.len());
        for p in &part.vertices {
            mesh.colored_vertex(
                Pos2::new(origin.x + p.x * scale, origin.y + p.y * scale),
                color,
            );
        }
        let n = part.vertices.len() as u32;
        for tri in part.indices.chunks_exact(3) {
            if tri.iter().all(|&i| i < n) {
                mesh.indices.extend_from_slice(tri);
            }
        }
        if !mesh.indices.is_empty() {
            painter.add(egui::Shape::mesh(mesh));
        }
        // 轮廓抗锯齿：沿外环/洞环描一圈极细的同色线（egui 会对线条做羽化）。
        let stroke = egui::Stroke::new(0.7_f32, color);
        for ring in &part.rings {
            let pts: Vec<Pos2> = ring
                .iter()
                .map(|p| Pos2::new(origin.x + p.x * scale, origin.y + p.y * scale))
                .collect();
            painter.add(egui::Shape::closed_line(pts, stroke));
        }
    }
}

/// 描边型图标（仅线条，无填充）。
///
/// 网页版中这类图标使用 `fill="none" stroke="currentColor"`，
/// 例如撤销、提示、时钟、全屏等。这里用线段近似绘制。
pub fn draw_stroke_icon(
    painter: &egui::Painter,
    center: Pos2,
    size: f32,
    color: Color32,
    width: f32,
    lines: &[Vec<(f32, f32)>],
    circles: &[(f32, f32, f32)],
) {
    let scale = size / 24.0;
    let origin = center - Vec2::splat(size * 0.5);
    let to_screen = |x: f32, y: f32| -> Pos2 {
        Pos2::new(origin.x + x * scale, origin.y + y * scale)
    };

    for line in lines {
        if line.len() < 2 {
            continue;
        }
        let mut pts: Vec<Pos2> = line.iter().map(|(x, y)| to_screen(*x, *y)).collect();
        // 闭合路径
        if let (Some(&a), Some(&b)) = (pts.first(), pts.last()) {
            if (a - b).length() > 1e-6 {
                pts.push(a);
            }
        }
        for w in pts.windows(2) {
            painter.line_segment(
                [w[0], w[1]],
                egui::Stroke::new(width.max(1.0), color),
            );
        }
    }
    for &(cx, cy, r) in circles {
        painter.circle(
            to_screen(cx, cy),
            r * scale,
            Color32::TRANSPARENT,
            egui::Stroke::new(width.max(1.0), color),
        );
    }
}

// ============================================================================
// 图标定义 —— 路径数据直接取自网页版 index.html，保证形状完全一致。
// ============================================================================

/// 实心图标（Material Symbols fill 变体）。
pub struct Icon {
    pub path: SvgPath,
}

/// 惰性缓存图标：首次使用时解析并三角化。
pub struct LazyIcon {
    /// SVG path 的 `d` 属性（取自网页版 `index.html`）。
    pub d: &'static str,
    cache: std::sync::OnceLock<SvgPath>,
}

impl LazyIcon {
    pub const fn new(d: &'static str) -> Self {
        LazyIcon {
            d,
            cache: std::sync::OnceLock::new(),
        }
    }

    pub fn get(&self) -> &SvgPath {
        self.cache.get_or_init(|| triangulate(self.d))
    }

    pub fn draw(&self, painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
        draw_icon(painter, self.get(), center, size, color);
    }
}

/// 描边型图标（网页版 `fill="none" stroke="currentColor"`）。
///
/// 这类图标无法用填充三角化表达，因此用折线 + 圆的形式描述，
/// 折线坐标同样位于 24×24 视口。
pub struct StrokeIcon {
    /// 每条折线的点序列。
    pub lines: &'static [&'static [(f32, f32)]],
    /// 圆：(cx, cy, r)。
    pub circles: &'static [(f32, f32, f32)],
    /// 描边宽度（24 视口单位）。
    pub width: f32,
}

impl StrokeIcon {
    /// 绘制到 `center`，`size` 为图标边长像素。
    pub fn draw(&self, painter: &egui::Painter, center: Pos2, size: f32, color: Color32) {
        if size <= 0.0 {
            return;
        }
        let scale = size / 24.0;
        let origin = center - Vec2::splat(size * 0.5);
        let stroke_w = (self.width * scale).max(1.0);

        for line in self.lines {
            for w in line.windows(2) {
                painter.line_segment(
                    [
                        Pos2::new(origin.x + w[0].0 * scale, origin.y + w[0].1 * scale),
                        Pos2::new(origin.x + w[1].0 * scale, origin.y + w[1].1 * scale),
                    ],
                    egui::Stroke::new(stroke_w, color),
                );
            }
        }
        for &(cx, cy, r) in self.circles {
            painter.circle(
                Pos2::new(origin.x + cx * scale, origin.y + cy * scale),
                r * scale,
                Color32::TRANSPARENT,
                egui::Stroke::new(stroke_w, color),
            );
        }
    }
}

/// 描边图标集合（形状取自网页版内联 SVG）。
pub mod stroke_icons {
    use super::StrokeIcon;

    /// 撤销 ── `M3 7v6h6 M21 17a9 9 0 0 0-9-9 9 9 0 0 0-6 2.3L3 13`
    pub const UNDO: StrokeIcon = StrokeIcon {
        lines: &[
            &[(3.0, 7.0), (3.0, 13.0), (9.0, 13.0)],
            &[
                (21.0, 17.0),
                (20.69, 14.67),
                (19.79, 12.5),
                (18.36, 10.64),
                (16.5, 9.21),
                (14.33, 8.31),
                (12.0, 8.0),
                (9.67, 8.31),
                (7.5, 9.21),
                (6.0, 10.27),
                (3.0, 13.0),
            ],
        ],
        circles: &[],
        width: 2.2,
    };

    /// 提示灯泡 ── `M9 18h6 M10 22h4 M12 2a7 7 0 0 0-4 12.7c.6.5 1 1.2 1 2.3h6c0-1.1.4-1.8 1-2.3A7 7 0 0 0 12 2z`
    pub const HINT: StrokeIcon = StrokeIcon {
        lines: &[
            &[
                (12.0, 2.0),
                (8.5, 2.94),
                (5.94, 5.5),
                (5.0, 9.0),
                (5.94, 12.5),
                (7.98, 14.73),
                (9.0, 17.0),
                (9.0, 18.0),
            ],
            &[
                (12.0, 2.0),
                (15.5, 2.94),
                (18.06, 5.5),
                (19.0, 9.0),
                (18.06, 12.5),
                (16.02, 14.73),
                (15.0, 17.0),
                (15.0, 18.0),
            ],
            &[(9.0, 18.0), (15.0, 18.0)],
            &[(10.0, 22.0), (14.0, 22.0)],
        ],
        circles: &[],
        width: 2.0,
    };

    /// 时钟 ── `<circle cx=12 cy=12 r=10/><path d="M12 6v6l4 2"/>`
    pub const CLOCK: StrokeIcon = StrokeIcon {
        lines: &[&[(12.0, 6.0), (12.0, 12.0), (16.0, 14.0)]],
        circles: &[(12.0, 12.0, 10.0)],
        width: 2.0,
    };

    /// 重置视角 / 全屏 ── `M15 3h6v6 M9 21H3v-6 M21 3l-7 7 M3 21l7-7`
    pub const RESET_VIEW: StrokeIcon = StrokeIcon {
        lines: &[
            &[(15.0, 3.0), (21.0, 3.0), (21.0, 9.0)],
            &[(9.0, 21.0), (3.0, 21.0), (3.0, 15.0)],
            &[(21.0, 3.0), (14.0, 10.0)],
            &[(3.0, 21.0), (10.0, 14.0)],
        ],
        circles: &[],
        width: 2.0,
    };

    /// 通关对勾 ── `<polyline points="13,28 23,38 43,18"/>`（56 视口）
    pub const CHECK: StrokeIcon = StrokeIcon {
        lines: &[&[(5.57, 12.0), (9.86, 16.29), (18.43, 7.71)]],
        circles: &[],
        width: 2.36,
    };
}

/// 所有网页版用到的图标。
///
/// `d` 字符串与 `index.html` 中的 `<path d="..."/>` **逐字符一致**。
pub mod icons {
    use super::LazyIcon;

    // --- 顶栏 ---
    /// 撤销（描边）—— 用 `draw_stroke_icon` 绘制
    pub static UNDO: LazyIcon = LazyIcon::new("");
    /// 提示灯泡（描边）—— 用 `draw_stroke_icon` 绘制
    pub static HINT: LazyIcon = LazyIcon::new("");
    /// 地雷小图标（顶栏 13px 用）
    ///
    /// 对应网页版 `<use href="#ic-mine"/>`：
    /// 8 条射线 + 主圆 + 高光。射线部分用描边绘制，
    /// 这里把主圆和高光近似为实心圆。
    pub static MINE_SMALL: LazyIcon = LazyIcon::new(
        "M12 6.2a5.8 5.8 0 1 0 0 11.6a5.8 5.8 0 1 0 0-11.6z\
         M10.5 1.5h3v3h-3zM10.5 19.5h3v3h-3zM1.5 10.5h3v3h-3zM19.5 10.5h3v3h-3z\
         M4.3 4.3l2.1 2.1l2.1-2.1l-2.1-2.1zM17.6 4.3l2.1 2.1l-2.1 2.1l-2.1-2.1z\
         M4.3 19.7l2.1-2.1l2.1 2.1l-2.1 2.1zM17.6 19.7l2.1-2.1l-2.1-2.1l-2.1 2.1z",
    );
    /// 时钟（描边）—— 用 `draw_stroke_icon` 绘制
    pub static CLOCK: LazyIcon = LazyIcon::new("");
    /// 设置齿轮（实心）
    pub static SETTINGS: LazyIcon = LazyIcon::new(
        "M12 15.5A3.5 3.5 0 0 1 8.5 12 3.5 3.5 0 0 1 12 8.5a3.5 3.5 0 0 1 3.5 3.5 3.5 3.5 0 0 1-3.5 3.5m7.43-2.92c.04-.36.07-.73.07-1.08s-.03-.73-.07-1.08l2.32-1.81c.21-.16.27-.46.13-.7l-2.2-3.81c-.13-.24-.42-.32-.66-.24l-2.74 1.1c-.57-.44-1.18-.8-1.86-1.08L14.22 2.4c-.04-.26-.26-.4-.5-.4h-4.4c-.24 0-.46.14-.5.4l-.41 2.48c-.68.28-1.3.64-1.86 1.08l-2.74-1.1c-.24-.09-.53 0-.66.24L1.95 8.41c-.14.24-.08.54.13.7l2.32 1.81C4.36 11.27 4.33 11.64 4.33 12s.03.73.07 1.08L2.08 14.89c-.21.16-.27.46-.13.7l2.2 3.81c.13.24.42.32.66.24l2.74-1.1c.57.44 1.18.8 1.86 1.08l.41 2.48c.04.26.26.4.5.4h4.4c.24 0 .46-.14.5-.4l.41-2.48c.68-.28 1.3-.64 1.86-1.08l2.74 1.1c.24.09.53 0 .66-.24l2.2-3.81c.14-.24.08-.54-.13-.7l-2.32-1.81z",
    );
    /// 主页（实心）
    pub static HOME: LazyIcon = LazyIcon::new("M10 20v-6h4v6h5v-8h3L12 3 2 12h3v8z");
    /// 播放（实心）
    pub static PLAY: LazyIcon = LazyIcon::new("M8 5v14l11-7z");
    /// 战绩柱状图（实心）
    pub static STATS: LazyIcon = LazyIcon::new(
        "M5 9.2h3V19H5V9.2zM10.6 5h2.8v14h-2.8V5zm5.6 8H19v6h-2.8v-6z",
    );
    /// 调色板（实心，带洞）
    pub static PALETTE: LazyIcon = LazyIcon::new(
        "M12 3a9 9 0 0 0 0 18c.83 0 1.5-.67 1.5-1.5 0-.39-.15-.74-.39-1.01-.23-.26-.38-.61-.38-.99 0-.83.67-1.5 1.5-1.5H16c2.76 0 5-2.24 5-5 0-4.42-4.03-8-9-8zm-5.5 9c-.83 0-1.5-.67-1.5-1.5S5.67 9 6.5 9 8 9.67 8 10.5 7.33 12 6.5 12zm3-4C8.67 8 8 7.33 8 6.5S8.67 5 9.5 5s1.5.67 1.5 1.5S10.33 8 9.5 8zm5 0c-.83 0-1.5-.67-1.5-1.5S13.67 5 14.5 5s1.5.67 1.5 1.5S15.33 8 14.5 8zm3 4c-.83 0-1.5-.67-1.5-1.5S16.67 9 17.5 9s1.5.67 1.5 1.5-.67 1.5-1.5 1.5z",
    );
    /// 调色板 / 设置混合（实心）
    pub static TUNE: LazyIcon = LazyIcon::new(
        "M3 17v2h6v-2H3zM3 5v2h10V5H3zm10 16v-2h8v-2h-8v-2h-2v6h2zM7 9v2H3v2h4v2h2V9H7zm14 4v-2H11v2h10zm-6-4h2V7h4V5h-4V3h-2v6z",
    );
    /// 返回箭头（实心）
    pub static BACK: LazyIcon = LazyIcon::new(
        "M20 11H7.83l5.59-5.59L12 4l-8 8 8 8 1.41-1.41L7.83 13H20v-2z",
    );
    /// 奖杯（实心，带洞）
    pub static CUP: LazyIcon = LazyIcon::new(
        "M19 5h-2V3H7v2H5c-1.1 0-2 .9-2 2v1c0 2.55 1.92 4.63 4.39 4.94.63 1.5 1.98 2.63 3.61 2.96V19H7v2h10v-2h-4v-3.1c1.63-.33 2.98-1.46 3.61-2.96C19.08 12.63 21 10.55 21 8V7c0-1.1-.9-2-2-2zM5 8V7h2v3.82C5.84 10.4 5 9.3 5 8zm14 0c0 1.3-.84 2.4-2 2.82V7h2v1z",
    );
    /// 奖杯（成就解锁，实心带洞）
    pub static TROPHY: LazyIcon = LazyIcon::new(
        "M19 5h-2V3H7v2H5c-1.1 0-2 .9-2 2v1c0 2.55 1.92 4.63 4.39 4.94.63 1.5 1.98 2.63 3.61 2.96V19H7v2h10v-2h-4v-3.1c1.63-.33 2.98-1.46 3.61-2.96C19.08 12.63 21 10.55 21 8V7c0-1.1-.9-2-2-2zm-7 0H7v1.82C7.84 10.4 8.5 11 9 11.54V7h3zm7 1c0 1.3-.84 2.4-2 2.82V7h2v1z",
    );
    /// 奖杯（成就未解锁，实心带洞）
    pub static TROPHY_LOCKED: LazyIcon = LazyIcon::new(
        "M18 8h-1V6c0-2.76-2.24-5-5-5S7 3.24 7 6v2H6c-1.1 0-2 .9-2 2v10c0 1.1.9 2 2 2h12c1.1 0 2-.9 2-2V10c0-1.1-.9-2-2-2zm-6 9c-1.1 0-2-.9-2-2s.9-2 2-2 2 .9 2 2-.9 2-2 2zm3.1-9H8.9V6c0-1.71 1.39-3.1 3.1-3.1 1.71 0 3.1 1.39 3.1 3.1v2z",
    );
    /// 旗帜（实心）
    pub static FLAG: LazyIcon = LazyIcon::new(
        "M14.4 6 14 4H5v17h2v-7h5.6l.4 2h7V6z",
    );
    /// 旗帜（描边用）
    pub static FLAG_OUTLINE: LazyIcon = LazyIcon::new(
        "M14.4 6 14 4H5v17h2v-7h5.6l.4 2h7V6z",
    );
    /// 跳过 / 下一个（实心）
    pub static SKIP: LazyIcon = LazyIcon::new("M6 6h2v12H6zm3.5 6 8.5 6V6z");
    /// 下一个（实心）
    pub static NEXT: LazyIcon = LazyIcon::new("m6 18 8.5-6L6 6v12zM16 6v12h2V6h-2z");
    /// 快速前进（实心）
    pub static FAST_FORWARD: LazyIcon = LazyIcon::new(
        "M4 18l8.5-6L4 6v12zM13 6v12h2V6h-2z",
    );
    /// 减速播放（实心）
    pub static SLOW: LazyIcon = LazyIcon::new(
        "M8 5v14l11-7z",
    );

    // --- 首页模式卡图标（取自 `MineHome.register`）---
    /// 经典模式 —— 四宫格
    pub static MODE_CLASSIC: LazyIcon = LazyIcon::new(
        "M3 3h8v8H3V3zm10 0h8v8h-8V3zM3 13h8v8H3v-8zm10 0h8v8h-8v-8z",
    );
    /// 无猜模式 —— 灯泡（实心）
    pub static MODE_NOGUESS: LazyIcon = LazyIcon::new(
        "M9 21c0 .55.45 1 1 1h4c.55 0 1-.45 1-1v-1H9v1zm3-19C8.14 2 5 5.14 5 9c0 2.38 1.19 4.47 3 5.74V17c0 .55.45 1 1 1h6c.55 0 1-.45 1-1v-2.26c1.81-1.27 3-3.36 3-5.74 0-3.86-3.14-7-7-7z",
    );
    /// 自定义棋盘 —— 表单网格
    pub static MODE_CUSTOM: LazyIcon = LazyIcon::new(
        "M20 2H4c-1.1 0-2 .9-2 2v16c0 1.1.9 2 2 2h16c1.1 0 2-.9 2-2V4c0-1.1-.9-2-2-2zM8 20H4v-4h4v4zm0-6H4v-4h4v4zm0-6H4V4h4v4zm6 12h-4v-4h4v4zm0-6h-4v-4h4v4zm0-6h-4V4h4v4zm6 12h-4v-4h4v4zm0-6h-4v-4h4v4zm0-6h-4V4h4v4z",
    );
    /// 每日挑战 —— 日历
    pub static MODE_DAILY: LazyIcon = LazyIcon::new(
        "M19 3h-1V1h-2v2H8V1H6v2H5c-1.11 0-1.99.9-1.99 2L3 19c0 1.1.89 2 2 2h14c1.1 0 2-.9 2-2V5c0-1.1-.9-2-2-2zm0 16H5V8h14v11z",
    );
    /// 战役闯关 —— 旗帜
    pub static MODE_CAMPAIGN: LazyIcon = LazyIcon::new("M14.4 6 14 4H5v17h2v-7h5.6l.4 2h7V6z");
    /// 选中对勾 —— `<use href="#ic-chk"/>`
    pub static CHECK: LazyIcon = LazyIcon::new(
        "M9 16.17 4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41z",
    );
}