//! 成就展示页（3.0：6 大类 × 36 项成就 + 铜/银/金等级徽章，兼容旧版 `meta.ach` 记录）。

use crate::core::content::achievement_pack;
use crate::core::models::MetaData;
use crate::ui::md3::PainterW;
use crate::ui::svg::icons;
use crate::ui::theme::{self, Palette};
use crate::ui::ui_pages::wrapped_text;
use egui::{Align2, Color32, FontId, Pos2, Rect, Rounding, Sense, Vec2};

fn eval_achievement_progress(condition: &str, meta: &MetaData) -> u32 {
    match condition {
        "win_1" | "win_10" | "win_50" | "win_100" | "win_300" | "win_1000" => meta.wins,
        "bvs_1_0" | "bvs_1_8" | "bvs_2_5" => (meta.best_3bvs * 100.0).round() as u32,
        "ioe_0_75" | "ioe_0_90" | "ioe_0_98" => (meta.best_ioe * 100.0).round() as u32,
        "ng_1" | "ng_10" | "ng_50" => meta.ng,
        "clean_1" | "clean_20" | "clean_100" => meta.clean,
        "daily_1" | "daily_7" | "daily_30" | "daily_100" => meta.daily.len() as u32,
        "daily_streak_7" | "daily_streak_30" => {
            crate::core::models::max_daily_streak(&meta.daily)
        }
        "camp_10" | "camp_25" | "camp_50" => {
            meta.camp_stars.values().filter(|&&s| s > 0).count().max(meta.camp) as u32
        }
        "stars_90" => meta.total_campaign_stars(),
        "endgame_50" | "endgame_500" => meta.endgames_done,
        "tut_5" | "tut_15" => meta.tutorials_done,
        "theme_3" => meta.themes_used,
        "sfx_4" => meta.sfx_used,
        "replay_5" | "replay_25" => meta.replays_watched,
        _ => 0,
    }
}

pub fn draw_achievements(ctx: &egui::Context, pal: &Palette, meta: &MetaData) -> bool {
    let pack = achievement_pack();
    let cat_id = egui::Id::new("achievements_active_cat");
    let mut active_cat: String = ctx
        .data_mut(|d| d.get_temp::<String>(cat_id))
        .unwrap_or_else(|| "all".to_string());

    let result = crate::ui::ui_pages::draw_sub_shell(ctx, pal, "成就", |ui, p, left, top| {
        let content_w = ui.max_rect().width();
        let mut y = top;

        let unlocked_count = pack
            .achievements
            .iter()
            .filter(|a| {
                meta.ach.contains_key(&a.title)
                    || eval_achievement_progress(&a.condition, meta) >= a.target
            })
            .count();

        y = wrapped_text(
            p,
            Pos2::new(left + 4.0, y),
            format!(
                "已解锁 {}/{} · 共 {} 局 · 胜 {} 局",
                unlocked_count,
                pack.achievements.len(),
                meta.played,
                meta.wins
            ),
            13.0,
            pal.on_variant,
            content_w - 8.0,
        )
        .bottom()
            + 10.0;

        // 分类筛选胶囊（全部 + 6 大类，两行自适应）
        let cats: [(&str, &str); 7] = [
            ("all", "全部"),
            ("wins", "胜场"),
            ("speed", "效率"),
            ("logic", "无猜"),
            ("daily", "每日"),
            ("campaign", "战役"),
            ("explore", "探索"),
        ];
        let cols = if content_w < 340.0 { 4 } else { 7 };
        let gap = 6.0;
        let cw = (content_w - gap * (cols as f32 - 1.0)) / cols as f32;
        let ch = 30.0;
        for (i, (cid, label)) in cats.iter().enumerate() {
            let col = i % cols;
            let row = i / cols;
            let cr = Rect::from_min_size(
                Pos2::new(left + col as f32 * (cw + gap), y + row as f32 * (ch + gap)),
                Vec2::new(cw, ch),
            );
            let resp = ui.interact(cr, ui.id().with(("ach_cat", *cid)), Sense::click());
            let selected = active_cat == *cid;
            p.rect_filled(
                cr,
                Rounding::same(10.0),
                if selected { pal.primary_container } else { pal.surface3 },
            );
            p.text_w(
                cr.center(),
                Align2::CENTER_CENTER,
                *label,
                FontId::new(11.5, crate::ui::md3::wf(if selected { 700 } else { 500 })),
                if selected { pal.primary } else { pal.on_bg },
            );
            if resp.clicked() {
                active_cat = (*cid).to_string();
            }
        }
        let rows = (cats.len() + cols - 1) / cols;
        y += rows as f32 * (ch + gap) + 6.0;

        for def in &pack.achievements {
            if active_cat != "all" && def.category != active_cat {
                continue;
            }
            let cur = eval_achievement_progress(&def.condition, meta);
            let ok = meta.ach.contains_key(&def.title) || cur >= def.target;
            let has_bar = !ok && def.target > 1;
            let desc = p.layout(
                def.desc.clone(),
                FontId::proportional(12.5),
                pal.on_variant,
                content_w - 94.0,
            );
            let h = (52.0 + desc.size().y + if has_bar { 32.0 } else { 0.0 }).max(74.0);
            let r = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, h));
            let dim = |c: Color32| {
                if ok {
                    c
                } else {
                    theme::mix_color(c, pal.bg, 0.6)
                }
            };
            p.rect_filled(r, Rounding::same(22.0), dim(pal.surface3));

            let ic = Rect::from_min_size(
                Pos2::new(r.left() + 14.0, r.center().y - 22.0),
                Vec2::splat(44.0),
            );
            let tier_color = match def.tier.as_str() {
                "gold" => Color32::from_rgb(212, 158, 34),
                "silver" => Color32::from_rgb(120, 134, 152),
                _ => Color32::from_rgb(180, 110, 62),
            };
            let (ic_bg, ic_fg) = if ok {
                (tier_color, Color32::WHITE)
            } else {
                (pal.surface4, pal.on_variant)
            };
            p.rect_filled(ic, Rounding::same(14.0), dim(ic_bg));
            let icon = if ok { &icons::CUP } else { &icons::TROPHY_LOCKED };
            icon.draw(p, ic.center(), 22.0, dim(ic_fg));

            let tx = ic.right() + 14.0;
            let tier_label = match def.tier.as_str() {
                "gold" => "金",
                "silver" => "银",
                _ => "铜",
            };
            p.text_w(
                Pos2::new(tx, r.top() + 23.0),
                Align2::LEFT_CENTER,
                format!("{} · {}", def.title, tier_label),
                FontId::new(14.5, crate::ui::md3::wf(600)),
                dim(pal.on_bg),
            );
            p.galley(Pos2::new(tx, r.top() + 39.0), desc.clone(), dim(pal.on_variant));

            if has_bar {
                let progress_y = r.top() + 45.0 + desc.size().y;
                let br = Rect::from_min_size(
                    Pos2::new(tx, progress_y),
                    Vec2::new((r.right() - tx - 16.0).max(40.0), 4.0),
                );
                p.rect_filled(br, Rounding::same(8.0), dim(pal.surface4));
                let ratio = (cur as f32 / def.target.max(1) as f32).clamp(0.0, 1.0);
                p.rect_filled(
                    Rect::from_min_size(br.min, Vec2::new(br.width() * ratio, 4.0)),
                    Rounding::same(8.0),
                    dim(tier_color),
                );
                p.text_w(
                    Pos2::new(tx, progress_y + 16.0),
                    Align2::LEFT_CENTER,
                    format!("{}/{}", cur.min(def.target), def.target),
                    FontId::new(12.0, crate::ui::md3::wf(400)),
                    dim(pal.on_variant),
                );
            }
            y += h + 10.0;
        }
    });

    ctx.data_mut(|d| d.insert_temp(cat_id, active_cat));
    result.back
}
