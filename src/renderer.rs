use crate::game::{GameState, WaveAnimKind};
use crate::replay::ReplayPlayer;
use crate::solver::neighbors;
use crate::theme::Palette;
use egui::{Color32, Rounding, FontId, Painter, Pos2, Rect, Stroke, Vec2};
use std::f32::consts::TAU;
use std::time::Instant;

pub struct BoardViewState {
    pub scale: f32,
    pub offset: Vec2,
    pub press_cell: Option<usize>,
    pub press_started: Option<Instant>,
    pub press_pos: Option<Pos2>,
    pub long_press_fired: bool,
    pub dragging: bool,
    pub chord_cell: Option<(usize, usize)>,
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
        }
    }
}

impl BoardViewState {
    pub fn reset_view(&mut self) {
        self.scale = 1.0;
        self.offset = Vec2::ZERO;
    }
}

fn keyframe(t: f32, pts: &[(f32, f32)]) -> f32 {
    if t >= 1.0 {
        return pts.last().unwrap().1;
    }
    if t <= 0.0 {
        return pts[0].1;
    }
    for i in 1..pts.len() {
        let (x1, y1) = pts[i];
        if t <= x1 {
            let (x0, y0) = pts[i - 1];
            let u = (t - x0) / (x1 - x0).max(1e-4);
            let ease = 1.0 - (1.0 - u).powi(3);
            return y0 + (y1 - y0) * ease;
        }
    }
    pts.last().unwrap().1
}

pub fn draw_flag(painter: &Painter, center: Pos2, size: f32, color: Color32, scale: f32, rot_deg: f32, alpha: f32) {
    const FLAG_POLY: [(f32, f32); 10] = [
        (0.12, 0.0), (0.62, 0.0), (0.66, 0.12), (1.0, 0.12), (1.0, 0.64),
        (0.48, 0.64), (0.44, 0.52), (0.24, 0.52), (0.24, 1.0), (0.12, 1.0),
    ];
    let rad = rot_deg.to_radians();
    let (sin_r, cos_r) = rad.sin_cos();
    let pts: Vec<Pos2> = FLAG_POLY
        .iter()
        .map(|&(px, py)| {
            let x = (px - 0.5) * size * scale;
            let y = (py - 0.5) * size * scale;
            Pos2::new(
                center.x + x * cos_r - y * sin_r,
                center.y + x * sin_r + y * cos_r,
            )
        })
        .collect();
    let c = Color32::from_rgba_unmultiplied(
        color.r(),
        color.g(),
        color.b(),
        ((color.a() as f32) * alpha).round() as u8,
    );
    painter.add(egui::Shape::convex_polygon(pts, c, Stroke::NONE));
}

pub fn draw_mine(painter: &Painter, center: Pos2, size: f32, fg: Color32, alpha: f32) {
    let r = size * 0.24;
    let ray_inner = size * 0.20;
    let ray_outer = size * 0.44;
    let c = Color32::from_rgba_unmultiplied(
        fg.r(),
        fg.g(),
        fg.b(),
        ((fg.a() as f32) * alpha).round() as u8,
    );
    let stroke = Stroke::new((size * 0.08).max(1.4), c);
    for i in 0..8 {
        let ang = (i as f32) * (TAU / 8.0);
        let (s, co) = ang.sin_cos();
        painter.line_segment(
            [
                Pos2::new(center.x + co * ray_inner, center.y + s * ray_inner),
                Pos2::new(center.x + co * ray_outer, center.y + s * ray_outer),
            ],
            stroke,
        );
    }
    painter.circle_filled(center, r, c);
    let spec = Color32::from_rgba_unmultiplied(255, 255, 255, (90.0 * alpha) as u8);
    painter.circle_filled(
        Pos2::new(center.x - r * 0.35, center.y - r * 0.35),
        r * 0.28,
        spec,
    );
}

fn draw_wrong_x(painter: &Painter, center: Pos2, size: f32, color: Color32) {
    let half = size * 0.26;
    let stroke = Stroke::new((size * 0.1).max(2.0), color);
    painter.line_segment(
        [
            Pos2::new(center.x - half, center.y - half),
            Pos2::new(center.x + half, center.y + half),
        ],
        stroke,
    );
    painter.line_segment(
        [
            Pos2::new(center.x + half, center.y - half),
            Pos2::new(center.x - half, center.y + half),
        ],
        stroke,
    );
}

pub fn compute_board_geometry(
    area: Rect,
    rows: usize,
    cols: usize,
    scale: f32,
    offset: Vec2,
) -> (f32, f32, Rect) {
    let gap = 2.0_f32;
    let pad = 16.0_f32;
    let aw = (area.width() - pad).max(180.0);
    let ah = (area.height() - pad).max(180.0);
    let base_cs = ((aw - (cols as f32 - 1.0) * gap) / cols as f32)
        .min((ah - (rows as f32 - 1.0) * gap) / rows as f32)
        .floor()
        .clamp(22.0, 54.0);
    let cs = base_cs * scale;
    let scaled_gap = gap * scale;
    let step = cs + scaled_gap;
    let total_w = cols as f32 * cs + (cols as f32 - 1.0) * scaled_gap;
    let total_h = rows as f32 * cs + (rows as f32 - 1.0) * scaled_gap;
    let center = area.center() + offset;
    let board_rect = Rect::from_center_size(center, Vec2::new(total_w, total_h));
    (cs, step, board_rect)
}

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
    let (cs, step, board_rect) = compute_board_geometry(area, game.rows, game.cols, view.scale, view.offset);
    let painter = ui.painter_at(area);
    let radius = (0.22 * cs).clamp(2.0, 10.0 * view.scale);
    let font_px = (0.56 * cs).max(8.0);
    let mut needs_repaint = false;

    let mut chord_neighbors = Vec::new();
    let mut chord_ok = false;
    if let Some((cr, cc)) = view.chord_cell {
        let cidx = cr * game.cols + cc;
        if game.revealed[cidx] && game.board[cidx] > 0 {
            let mut flg_cnt = 0i8;
            neighbors(cr, cc, game.rows, game.cols, |nr, nc| {
                let ni = nr * game.cols + nc;
                if game.flagged[ni] {
                    flg_cnt += 1;
                } else if !game.revealed[ni] {
                    chord_neighbors.push(ni);
                }
            });
            chord_ok = flg_cnt == game.board[cidx];
        }
    }

    for r in 0..game.rows {
        for c in 0..game.cols {
            let idx = r * game.cols + c;
            let x = board_rect.left() + c as f32 * step;
            let y = board_rect.top() + r as f32 * step;
            let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::splat(cs));
            if !rect.intersects(area) {
                continue;
            }

            let rev = game.revealed[idx];
            let flg = game.flagged[idx];
            let qm = game.questioned[idx];
            let is_mine = game.board[idx] == -1;
            let exploded = game.exploded_idx == Some(idx);
            let wrong_flag = game.game_over && flg && !is_mine;
            let mine_show = rev && is_mine;
            let pressing = view.press_cell == Some(idx) && !rev && !flg;
            let is_chord_target = chord_neighbors.contains(&idx);

            let mut sc = 1.0_f32;
            let mut al = 1.0_f32;
            let mut f_sc = 1.0_f32;
            let mut f_rot = 0.0_f32;

            if let Some((start, kind)) = game.cell_anim_start[idx] {
                if now >= start {
                    let age = (now - start).as_secs_f32();
                    match kind {
                        WaveAnimKind::Reveal => {
                            if age < 0.26 {
                                needs_repaint = true;
                                let p = age / 0.26;
                                sc = keyframe(p, &[(0.0, 0.62), (0.6, 1.06), (1.0, 1.0)]);
                                al = keyframe(p, &[(0.0, 0.0), (0.6, 1.0), (1.0, 1.0)]);
                            }
                        }
                        WaveAnimKind::MineReveal => {
                            if age < 0.14 {
                                needs_repaint = true;
                                al = 0.45 + 0.55 * (age / 0.14).min(1.0);
                            }
                        }
                        WaveAnimKind::FlagReveal => {
                            if age < 0.18 {
                                needs_repaint = true;
                                let p = age / 0.18;
                                f_sc = keyframe(p, &[(0.0, 0.0), (0.65, 1.18), (1.0, 1.0)]);
                                f_rot = keyframe(p, &[(0.0, -35.0), (0.65, 7.0), (1.0, 0.0)]);
                            }
                        }
                    }
                } else {
                    needs_repaint = true;
                }
            }

            if let Some((fstart, is_up)) = game.flag_anim_start[idx] {
                let age = (now - fstart).as_secs_f32();
                if is_up && age < 0.18 {
                    needs_repaint = true;
                    let p = age / 0.18;
                    f_sc = keyframe(p, &[(0.0, 0.0), (0.65, 1.18), (1.0, 1.0)]);
                    f_rot = keyframe(p, &[(0.0, -35.0), (0.65, 7.0), (1.0, 0.0)]);
                } else if !is_up && age < 0.12 {
                    needs_repaint = true;
                    let p = age / 0.12;
                    sc = keyframe(p, &[(0.0, 0.84), (0.55, 1.045), (1.0, 1.0)]);
                    al = keyframe(p, &[(0.0, 0.42), (1.0, 1.0)]);
                }
            }

            if pressing {
                sc *= 0.92;
            }

            let mut bg = pal.hidden;
            if hover_idx == Some(idx) && !rev && !flg && !qm {
                bg = pal.hover;
            }
            if rev {
                bg = pal.open;
            }
            if flg {
                bg = pal.flagged_bg;
            }
            if qm {
                bg = pal.question_bg;
            }
            if mine_show {
                bg = pal.mine_bg;
            }
            if exploded {
                bg = pal.boom;
            }
            if wrong_flag {
                bg = pal.wrong;
            }
            if pressing {
                bg = pal.warn_soft;
            }

            let draw_rect = if (sc - 1.0).abs() > 0.004 {
                Rect::from_center_size(rect.center(), rect.size() * sc)
            } else {
                rect
            };
            let cr = Rounding::same(radius * sc);

            if !rev && !pressing {
                let shadow_rect = draw_rect.translate(Vec2::new(0.0, 1.2 * view.scale));
                painter.rect_filled(
                    shadow_rect,
                    cr,
                    Color32::from_rgba_unmultiplied(0, 0, 0, (23.0 * al) as u8),
                );
            }

            let bg_alpha = Color32::from_rgba_unmultiplied(
                bg.r(),
                bg.g(),
                bg.b(),
                ((bg.a() as f32) * al).round() as u8,
            );
            painter.rect_filled(draw_rect, cr, bg_alpha);
            if !rev {
                painter.rect_stroke(draw_rect, cr, Stroke::new(1.0, pal.border));
            }

            if flg {
                draw_flag(
                    &painter,
                    draw_rect.center(),
                    0.6 * cs * sc,
                    pal.flag,
                    f_sc,
                    f_rot,
                    if wrong_flag { 0.4 } else { al },
                );
            }
            if wrong_flag {
                draw_wrong_x(&painter, draw_rect.center(), 0.66 * cs * sc, pal.error);
            } else if qm {
                painter.text(
                    draw_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "?",
                    FontId::proportional(font_px * 1.05),
                    pal.accent,
                );
            } else if mine_show {
                let fg = if exploded { Color32::WHITE } else { pal.mine_fg };
                draw_mine(&painter, draw_rect.center(), 0.65 * cs * sc, fg, al);
            } else if rev && game.board[idx] > 0 {
                let num = game.board[idx] as usize;
                painter.text(
                    draw_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    num.to_string(),
                    FontId::proportional(font_px),
                    pal.numbers[num],
                );
            }

            if pressing {
                painter.rect_stroke(
                    draw_rect.expand(1.0),
                    cr,
                    Stroke::new(2.0, pal.warn),
                );
            }
            if is_chord_target {
                let ring_col = if chord_ok { pal.accent } else { pal.outline };
                painter.rect_stroke(
                    rect,
                    cr,
                    Stroke::new(if chord_ok { 2.5 } else { 1.8 }, ring_col),
                );
            }
            if game.kb_row >= 0
                && game.kb_col >= 0
                && game.kb_row as usize == r
                && game.kb_col as usize == c
            {
                painter.rect_stroke(
                    rect,
                    cr,
                    Stroke::new(2.8, pal.accent),
                );
            }
            if let Some((hidx, htime)) = game.hint_flash {
                if hidx == idx {
                    let age = (now - htime).as_secs_f32();
                    if age < 1.0 {
                        needs_repaint = true;
                        let p = age;
                        let hsc = 1.0 + 1.2 * p;
                        let hr = Rect::from_center_size(rect.center(), rect.size() * hsc);
                        let ha = ((1.0 - p) * 200.0).round() as u8;
                        painter.rect_stroke(
                            hr,
                            Rounding::same((radius * hsc).min(24.0)),
                            Stroke::new(
                                3.0,
                                Color32::from_rgba_unmultiplied(pal.accent.r(), pal.accent.g(), pal.accent.b(), ha),
                            ),
                        );
                    }
                }
            }
        }
    }

    (cs, step, board_rect, needs_repaint)
}

pub fn render_replay_board(
    ui: &mut egui::Ui,
    area: Rect,
    rp: &ReplayPlayer,
    pal: &Palette,
    now: Instant,
) -> (Rect, bool) {
    let (cs, step, board_rect) = compute_board_geometry(area, rp.rows, rp.cols, rp.scale, rp.offset);
    let painter = ui.painter_at(area);
    let radius = (0.22 * cs).clamp(2.0, 10.0 * rp.scale);
    let font_px = (0.56 * cs).max(8.0);
    let bytes = rp.board.as_bytes();
    let mut needs_repaint = rp.playing;

    for r in 0..rp.rows {
        for c in 0..rp.cols {
            let idx = r * rp.cols + c;
            let x = board_rect.left() + c as f32 * step;
            let y = board_rect.top() + r as f32 * step;
            let rect = Rect::from_min_size(Pos2::new(x, y), Vec2::splat(cs));
            if !rect.intersects(area) {
                continue;
            }
            let st = rp.state[idx];
            let b = bytes[idx];
            let rev = st == 1;
            let flg = st == 2;
            let qm = st == 3;
            let mine_show = rev && b == b'm';
            let exploded = rp.exploded_idx == Some(idx);
            let wrong_flag = rp.wrong_flags[idx];

            let mut bg = pal.hidden;
            if rev {
                bg = pal.open;
            }
            if flg {
                bg = pal.flagged_bg;
            }
            if qm {
                bg = pal.question_bg;
            }
            if mine_show {
                bg = pal.mine_bg;
            }
            if exploded {
                bg = pal.boom;
            }
            if wrong_flag {
                bg = pal.wrong;
            }

            let cr = Rounding::same(radius);
            painter.rect_filled(rect, cr, bg);
            if !rev {
                painter.rect_stroke(rect, cr, Stroke::new(1.0, pal.border));
            }

            if flg {
                draw_flag(
                    &painter,
                    rect.center(),
                    0.6 * cs,
                    pal.flag,
                    1.0,
                    0.0,
                    if wrong_flag { 0.4 } else { 1.0 },
                );
            }
            if wrong_flag {
                draw_wrong_x(&painter, rect.center(), 0.66 * cs, pal.error);
            } else if qm {
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "?",
                    FontId::proportional(font_px * 1.05),
                    pal.accent,
                );
            } else if mine_show {
                let fg = if exploded { Color32::WHITE } else { pal.mine_fg };
                draw_mine(&painter, rect.center(), 0.65 * cs, fg, 1.0);
            } else if rev && b >= b'1' && b <= b'8' {
                let num = (b - b'0') as usize;
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    num.to_string(),
                    FontId::proportional(font_px),
                    pal.numbers[num],
                );
            }
        }
    }

    if let Some((pidx, pt0)) = rp.pulse {
        let age = (now - pt0).as_secs_f32();
        if age < 0.24 {
            needs_repaint = true;
            let e = age / 0.24;
            let pr = pidx / rp.cols;
            let pc = pidx % rp.cols;
            let px = board_rect.left() + pc as f32 * step + cs * 0.5;
            let py = board_rect.top() + pr as f32 * step + cs * 0.5;
            let r0 = (0.28 * cs).max(4.5);
            let alpha = (0.55 * (1.0 - e) * 255.0).round() as u8;
            painter.circle_stroke(
                Pos2::new(px, py),
                r0 * (1.0 + 1.1 * e),
                Stroke::new(2.0, Color32::from_rgba_unmultiplied(255, 255, 255, alpha)),
            );
        }
    }

    if let Some((cx_cell, cy_cell)) = rp.cursor_pos() {
        let px = board_rect.left() + cx_cell * step - 1.0;
        let py = board_rect.top() + cy_cell * step - 1.0;
        let r0 = (0.28 * cs).max(4.5);
        let center = Pos2::new(px, py);
        painter.circle_filled(center, r0 + 2.0, Color32::from_rgba_unmultiplied(0, 0, 0, 46));
        painter.circle_filled(center, r0, Color32::WHITE);
        painter.circle_stroke(
            center,
            r0,
            Stroke::new(2.0, Color32::from_rgba_unmultiplied(40, 35, 48, 140)),
        );
    }

    (board_rect, needs_repaint)
}
