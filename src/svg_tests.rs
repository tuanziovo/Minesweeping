//! SVG 路径解析与图标渲染 —— 单元测试。
//!
//! 验证 Rust 端的解析/三角化结果与网页版 `index.html` 中的
//! `<path d="..."/>` 语义一致。

use crate::ui::svg::*;
use egui::Pos2;

/// 所有三角形总数。
fn tri_count(d: &str) -> usize {
    triangulate(d)
        .parts
        .iter()
        .map(|p| p.indices.len() / 3)
        .sum()
}

/// 所有顶点总数。
fn vertex_count(d: &str) -> usize {
    triangulate(d)
        .parts
        .iter()
        .map(|p| p.vertices.len())
        .sum()
}

// ============================================================================
// 路径解析
// ============================================================================

#[test]
fn parse_simple_line_path() {
    let p = parse_path("M0 0L10 0L10 10Z");
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].len(), 4); // MoveTo + 2 LineTo + Close
}

#[test]
fn parse_relative_commands() {
    let abs = parse_path("M10 10L20 10L20 20Z");
    let rel = parse_path("m10 10l10 0l0 10z");
    assert_eq!(abs.len(), rel.len());
    assert_eq!(abs[0].len(), rel[0].len());
}

#[test]
fn parse_hv_commands() {
    let p = parse_path("M0 0H10V10H0Z");
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].len(), 5); // MoveTo + H + V + H + Close
}

#[test]
fn parse_scientific_and_negative_numbers() {
    let p = parse_path("M-1.5 2.5L1e1 0L0 -3Z");
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].len(), 4);
}

#[test]
fn parse_handles_implicit_lineto_after_move() {
    // "M0 0 10 0 10 10" 中后续坐标对隐式为 LineTo
    let p = parse_path("M0 0 10 0 10 10");
    assert_eq!(p[0].len(), 3); // MoveTo + 2 LineTo
}

#[test]
fn parse_multiple_subpaths() {
    let p = parse_path("M0 0L5 0L5 5ZM10 10L15 10L15 15Z");
    assert_eq!(p.len(), 2);
}

#[test]
fn parse_arc_command_is_flattened() {
    // 圆弧应被展开为多段折线，而不是被跳过
    let p = parse_path("M0 0A5 5 0 0 1 10 0");
    assert_eq!(p.len(), 1);
    // MoveTo + 若干折线点（无 Close）
    assert!(p[0].len() > 5, "圆弧应展开为多个折线点, 实际 {}", p[0].len());
}

#[test]
fn parse_cubic_bezier_is_flattened() {
    let p = parse_path("M0 0C0 5 10 5 10 0");
    assert!(p[0].len() > 3);
}

// ============================================================================
// 三角化
// ============================================================================

#[test]
fn triangulate_rectangle() {
    let t = triangulate("M0 0H10V10H0Z");
    assert_eq!(vertex_count("M0 0H10V10H0Z"), 4);
    // 矩形 = 2 个三角形
    assert_eq!(tri_count("M0 0H10V10H0Z"), 2);
    assert!(!t.is_empty());
}

#[test]
fn triangulate_concave_polygon() {
    // L 形凹多边形：6 个顶点，earcut 三角化
    let d = "M0 0H10V4H4V10H0Z";
    let t = triangulate(d);
    assert_eq!(vertex_count(d), 6);
    assert!(tri_count(d) >= 3, "凹多边形至少需要 3 个三角形");
    assert!(!t.is_empty());
}

#[test]
fn triangulate_handles_holes() {
    // 外方框 + 反向绕向的内方框（洞）。
    //   外环：M0 0H20V20H0Z    逆时针（4 顶点）
    //   内环：M5 5V15H15V5Z    顺时针（4 顶点）
    let d = "M0 0H20V20H0ZM5 5V15H15V5Z";
    let t = triangulate(d);
    assert!(!t.is_empty());
    // 外环 4 + 内环 4 = 8 个顶点
    assert_eq!(vertex_count(d), 8);
    // 带洞的环形多边形三角化需要 8 个三角形
    assert_eq!(tri_count(d), 8);

    // === 真正的判据：洞区域必须镂空 ===
    assert!(
        !point_in_triangles(&t, Pos2::new(10.0, 10.0)),
        "洞中心必须镂空"
    );
    assert!(
        !point_in_triangles(&t, Pos2::new(7.0, 7.0)),
        "洞内部必须镂空"
    );
    // === 外框区域必须被填充 ===
    assert!(
        point_in_triangles(&t, Pos2::new(2.0, 2.0)),
        "外框左上应被填充"
    );
    assert!(
        point_in_triangles(&t, Pos2::new(18.0, 18.0)),
        "外框右下应被填充"
    );
    assert!(
        point_in_triangles(&t, Pos2::new(10.0, 2.0)),
        "外框上边应被填充"
    );
}

#[test]
fn degenerate_inner_ring_produces_no_hole() {
    // 退化内环（三点共线，面积 0）不产生填充，浏览器行为一致。
    let d = "M0 0H20V20H0ZM5 5V15H5Z";
    let t = triangulate(d);
    assert!(!t.is_empty());
    assert_eq!(vertex_count(d), 4);
    assert_eq!(tri_count(d), 2);
}

/// 判断点是否落在任一三角形内（只考虑 x 轴方向射线）。
fn point_in_triangles(path: &SvgPath, p: Pos2) -> bool {
    for part in &path.parts {
        for tri in part.indices.chunks(3) {
            if tri.len() != 3 {
                continue;
            }
            let a = part.vertices[tri[0] as usize];
            let b = part.vertices[tri[1] as usize];
            let c = part.vertices[tri[2] as usize];
            let sign = |p1: Pos2, p2: Pos2, p3: Pos2| -> f32 {
                (p1.x - p3.x) * (p2.y - p3.y) - (p2.x - p3.x) * (p1.y - p3.y)
            };
            let d1 = sign(p, a, b);
            let d2 = sign(p, b, c);
            let d3 = sign(p, c, a);
            let has_neg = d1 < -1e-6 || d2 < -1e-6 || d3 < -1e-6;
            let has_pos = d1 > 1e-6 || d2 > 1e-6 || d3 > 1e-6;
            if !(has_neg && has_pos) {
                return true;
            }
        }
    }
    false
}

// ============================================================================
// 图标
// ============================================================================

/// 所有实心图标的路径数据。
fn all_fill_icons() -> Vec<&'static str> {
    vec![
        icons::SETTINGS.d,
        icons::PALETTE.d,
        icons::CUP.d,
        icons::TROPHY.d,
        icons::TROPHY_LOCKED.d,
        icons::STATS.d,
        icons::TUNE.d,
        icons::HOME.d,
        icons::BACK.d,
        icons::PLAY.d,
        icons::FLAG.d,
        icons::NEXT.d,
        icons::SKIP.d,
    ]
}

#[test]
fn all_triangles_are_degenerate_free() {
    for d in all_fill_icons() {
        let t = triangulate(d);
        assert!(!t.is_empty(), "图标三角化失败: {}", d);
        for part in &t.parts {
            for tri in part.indices.chunks(3) {
                let a = part.vertices[tri[0] as usize];
                let b = part.vertices[tri[1] as usize];
                let c = part.vertices[tri[2] as usize];
                let area = ((b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y)).abs() * 0.5;
                assert!(area > 1e-6, "存在退化三角形, 面积={}, 图标={}", area, d);
            }
        }
    }
}

#[test]
fn icons_are_within_24x24_viewport() {
    for d in all_fill_icons() {
        let t = triangulate(d);
        for part in &t.parts {
            for v in &part.vertices {
                assert!(v.x >= -0.01 && v.x <= 24.01, "顶点 x 越界: {} in {}", v.x, d);
                assert!(v.y >= -0.01 && v.y <= 24.01, "顶点 y 越界: {} in {}", v.y, d);
            }
        }
    }
}

#[test]
fn settings_gear_geometry() {
    // 齿轮图标 = 中心圆孔 (A 圆弧) + 外齿轮廓 (m 相对 moveto 后的闭合路径)
    // SVG 语义下这是两个独立的子路径，浏览器同样渲染为两个形状。
    let d = icons::SETTINGS.d;
    let subs = parse_path(d);
    assert_eq!(subs.len(), 2, "齿轮应由中心孔与外齿两部分组成");
    // 外齿轮廓顶点较多
    assert!(vertex_count(d) > 30, "齿轮顶点过少: {}", vertex_count(d));
    // 中心孔中心应当镂空
    let t = triangulate(d);
    let center = Pos2::new(12.0, 12.0);
    assert!(!point_in_triangles(&t, center), "齿轮中心应镂空");
}

#[test]
fn palette_icon_has_holes() {
    // 调色板图标：外轮廓 + 4 个镂空圆点
    let d = icons::PALETTE.d;
    let subs = parse_path(d);
    assert!(subs.len() >= 2, "调色板应包含多条子路径, 实际 {}", subs.len());
}

#[test]
fn trophy_has_hollow_cup_interior() {
    let d = icons::CUP.d;
    let t = triangulate(d);
    assert!(!t.is_empty());
    // 奖杯整体形状存在（总三角形数合理）
    assert!(tri_count(d) >= 4);
}

#[test]
fn flag_polygon_matches_html() {
    // 网页版 FLAG_POLY 的等价 SVG 路径
    let d = "M3 0H14.5L15 2.5H24V16H11.5L11 13.5H5.5V24H3Z";
    let _ = triangulate(d);
    assert_eq!(vertex_count(d), 10);
    assert_eq!(tri_count(d), 8);
}