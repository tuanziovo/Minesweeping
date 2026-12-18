//! 战役关卡选择页（兼容 2.x 8 关接口，并支持 3.0 的 5 章 × 50 关 + 1–3 星评价视图）。

use crate::core::content::campaign_pack;
use crate::core::models::{MetaData, CAMPAIGN_LEVELS};
use crate::ui::md3::PainterW;
use crate::ui::theme::{self, Palette};
use crate::ui::ui_pages::wrapped_text;
use egui::{Align2, FontId, Pos2, Rect, Rounding, Sense, Stroke, Vec2};

#[derive(Default)]
pub struct CampaignResult {
    pub back: bool,
    pub start_level: Option<usize>,
}

/// 兼容旧版 8 关战役签名（保留给单测与既有调用方）。
pub fn draw_campaign(
    ctx: &egui::Context,
    pal: &Palette,
    camp_done: usize,
) -> CampaignResult {
    let mut meta = MetaData::default();
    meta.camp = camp_done.min(CAMPAIGN_LEVELS.len());
    meta.migrate_legacy_campaign();
    draw_campaign_v3(ctx, pal, &meta)
}

/// 3.0 新版 5 章 × 50 关战役页（带章节切换与星级/词条展示）。
pub fn draw_campaign_v3(
    ctx: &egui::Context,
    pal: &Palette,
    meta: &MetaData,
) -> CampaignResult {
    let mut out = CampaignResult::default();
    let pack = campaign_pack();
    let ch_id = egui::Id::new("campaign_active_chapter");
    let mut active_chapter: u8 = ctx
        .data_mut(|d| d.get_temp::<u8>(ch_id))
        .unwrap_or(1)
        .clamp(1, 5);

    let res = crate::ui::ui_pages::draw_sub_shell(
        ctx,
        pal,
        "战役闯关",
        |ui, p, left, top| {
            let content_w = ui.max_rect().width();
            let mut y = top;
            let cleared = meta.camp_stars.values().filter(|&&s| s > 0).count();
            let total_stars = meta.total_campaign_stars();
            let total_levels = pack.levels.len().max(CAMPAIGN_LEVELS.len());

            y = wrapped_text(
                p,
                Pos2::new(left + 4.0, y),
                format!(
                    "已通关 {}/{} 关 · 共 {} / {} 星",
                    cleared,
                    total_levels,
                    total_stars,
                    total_levels * 3
                ),
                13.0,
                pal.on_variant,
                content_w - 8.0,
            )
            .bottom()
                + 10.0;

            // 章节切换胶囊条（1–5 章）
            let ch_gap = 6.0;
            let ch_w = (content_w - ch_gap * 4.0) / 5.0;
            let ch_h = 34.0;
            for ch in 1u8..=5u8 {
                let cr = Rect::from_min_size(
                    Pos2::new(left + (ch - 1) as f32 * (ch_w + ch_gap), y),
                    Vec2::new(ch_w, ch_h),
                );
                let resp = ui.interact(cr, ui.id().with(("camp_ch", ch)), Sense::click());
                let selected = active_chapter == ch;
                let bg = if selected {
                    pal.primary_container
                } else {
                    pal.surface3
                };
                p.rect_filled(cr, Rounding::same(12.0), bg);
                if selected {
                    p.rect_stroke(cr, Rounding::same(12.0), Stroke::new(1.0_f32, pal.primary));
                }
                p.text_w(
                    cr.center(),
                    Align2::CENTER_CENTER,
                    format!("第{}章", ch),
                    FontId::new(12.0, crate::ui::md3::wf(if selected { 700 } else { 500 })),
                    if selected { pal.primary } else { pal.on_bg },
                );
                if resp.clicked() {
                    active_chapter = ch;
                }
            }
            y += ch_h + 10.0;

            if let Some(ch_def) = pack.chapters.iter().find(|c| c.id == active_chapter) {
                y = wrapped_text(
                    p,
                    Pos2::new(left + 4.0, y),
                    format!("{}（{}–{} 关）", ch_def.name, ch_def.range[0], ch_def.range[1]),
                    13.0,
                    pal.on_bg,
                    content_w - 8.0,
                )
                .bottom()
                    + 10.0;
            }

            let levels: Vec<_> = pack
                .levels
                .iter()
                .filter(|lv| lv.chapter == active_chapter)
                .collect();

            let cols = if content_w < 340.0 { 3 } else { 4 };
            let gap = 10.0;
            let cell_w = (content_w - gap * (cols as f32 - 1.0)) / cols as f32;
            let cell_h = 78.0;

            for (idx, lv) in levels.iter().enumerate() {
                let col = idx % cols;
                let row = idx / cols;
                let cr = Rect::from_min_size(
                    Pos2::new(
                        left + col as f32 * (cell_w + gap),
                        y + row as f32 * (cell_h + gap),
                    ),
                    Vec2::new(cell_w, cell_h),
                );
                let stars = meta
                    .camp_stars
                    .get(&lv.id.to_string())
                    .copied()
                    .unwrap_or(0)
                    .min(3);
                let done = stars > 0;
                let unlocked = lv.id == 1
                    || done
                    || lv.id <= meta.camp + 1
                    || meta
                        .camp_stars
                        .get(&(lv.id - 1).to_string())
                        .copied()
                        .unwrap_or(0)
                        > 0;
                let current = unlocked && !done;

                let resp = ui.interact(cr, ui.id().with(("lv50", lv.id)), Sense::click());
                let bg = if done {
                    pal.primary_container
                } else {
                    pal.surface3
                };
                let bg = if unlocked {
                    bg
                } else {
                    theme::mix_opaque(bg, pal.bg, 0.4)
                };
                p.rect_filled(cr, Rounding::same(16.0), bg);
                if current {
                    p.rect_stroke(cr, Rounding::same(16.0), Stroke::new(1.0_f32, pal.primary));
                }
                let fg = if unlocked {
                    pal.on_bg
                } else {
                    theme::mix_opaque(pal.on_bg, pal.bg, 0.4)
                };

                p.text_w(
                    Pos2::new(cr.center().x, cr.top() + 22.0),
                    Align2::CENTER_CENTER,
                    lv.id.to_string(),
                    FontId::new(19.0, crate::ui::md3::wf(700)),
                    fg,
                );
                let star_str = match stars {
                    3 => "★★★",
                    2 => "★★☆",
                    1 => "★☆☆",
                    _ => "☆☆☆",
                };
                p.text_w(
                    Pos2::new(cr.center().x, cr.top() + 42.0),
                    Align2::CENTER_CENTER,
                    star_str,
                    FontId::new(11.0, crate::ui::md3::wf(600)),
                    if done { pal.primary } else { pal.on_variant },
                );
                let tag = if lv.no_guess { "无猜" } else if lv.time_limit_sec.is_some() { "限时" } else { "标准" };
                p.text_w(
                    Pos2::new(cr.center().x, cr.bottom() - 14.0),
                    Align2::CENTER_CENTER,
                    format!("{}×{} {}", lv.rows, lv.cols, tag),
                    FontId::new(10.5, crate::ui::md3::wf(500)),
                    if unlocked { pal.on_variant } else { fg },
                );
                if resp.clicked() && unlocked {
                    out.start_level = Some(lv.id.saturating_sub(1));
                }
            }
        },
    );

    ctx.data_mut(|d| d.insert_temp(ch_id, active_chapter));
    out.back = res.back;
    out
}
