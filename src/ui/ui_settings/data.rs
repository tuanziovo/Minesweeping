//! 导入导出确认弹窗、战绩统计与对局回放页。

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

const DATA_IMPORT_KEY: &str = "settings_data_import_state";
const DATA_IMPORT_CONFIRM_KEY: &str = "settings_data_import_confirm_state";

#[derive(Clone, Debug, Default)]
struct DataImportModalState {
    buf: String,
    err: Option<String>,
}

#[derive(Clone)]
struct DataImportConfirmState {
    settings: Option<Settings>,
    meta: Option<crate::core::models::MetaData>,
    theme: Option<ThemeState>,
}

/// 当前是否有数据导入弹窗（或确认弹窗）处于打开状态。
pub fn is_data_import_modal_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| {
        d.get_temp::<DataImportModalState>(egui::Id::new(DATA_IMPORT_KEY)).is_some()
            || d.get_temp::<DataImportConfirmState>(egui::Id::new(DATA_IMPORT_CONFIRM_KEY)).is_some()
    })
}

pub(super) fn open_data_import_modal(ctx: &egui::Context) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(DATA_IMPORT_KEY), DataImportModalState::default()));
}

/// 关闭并清理数据导入弹窗及确认弹窗状态。
pub fn close_data_import_modal(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove::<DataImportModalState>(egui::Id::new(DATA_IMPORT_KEY));
        d.remove::<DataImportConfirmState>(egui::Id::new(DATA_IMPORT_CONFIRM_KEY));
    });
    crate::ui::md3::reset_enter_anim(ctx, "imp_enter");
    crate::ui::md3::reset_enter_anim(ctx, "imp_cfm_enter");
}

/// 解析成功后打开导入确认弹窗（提供合并/覆盖/取消）。
pub fn open_data_import_confirm(
    ctx: &egui::Context,
    settings: Option<Settings>,
    meta: Option<crate::core::models::MetaData>,
    theme: Option<ThemeState>,
) {
    ctx.data_mut(|d| {
        d.remove::<DataImportModalState>(egui::Id::new(DATA_IMPORT_KEY));
        d.insert_temp(
            egui::Id::new(DATA_IMPORT_CONFIRM_KEY),
            DataImportConfirmState { settings, meta, theme },
        );
    });
}

/// 在数据导入弹窗中显示校验错误。
pub fn set_data_import_error(ctx: &egui::Context, msg: String) {
    ctx.data_mut(|d| {
        if let Some(mut st) = d.get_temp::<DataImportModalState>(egui::Id::new(DATA_IMPORT_KEY)) {
            st.err = Some(msg);
            d.insert_temp(egui::Id::new(DATA_IMPORT_KEY), st);
        }
    });
}

pub(super) fn draw_data_import_modal(ctx: &egui::Context, pal: &Palette) -> (Option<String>, bool) {
    let id = egui::Id::new(DATA_IMPORT_KEY);
    let Some(mut st) = ctx.data(|d| d.get_temp::<DataImportModalState>(id)) else {
        return (None, false);
    };

    let mut cancel = false;
    let mut submit = false;
    let mut pick_file = false;
    ctx.input(|i| {
        if i.key_pressed(egui::Key::Escape) {
            cancel = true;
        }
    });

    let screen = crate::ui::md3::safe_content_rect(ctx);
    let pw = (screen.width() - 32.0).min(380.0).max(220.0);
    let ph = (screen.height() - 24.0).min(368.0).max(240.0);
    let enter_t = crate::ui::md3::ease_out_cubic(crate::ui::md3::enter_anim_t(ctx, "imp_enter", 0.20));
    let pr = Rect::from_center_size(screen.center() + Vec2::new(0.0, 16.0 * (1.0 - enter_t)), Vec2::new(pw, ph));
    if backdrop_click_outside(ctx, "imp", pr) {
        cancel = true;
    }

    let p = crate::ui::ui_pages::ordered_painter(ctx, "imp_panel");
    p.rect_filled(pr, Rounding::same(24.0), pal.surface1);
    p.rect_stroke(pr, Rounding::same(24.0), Stroke::new(1.0_f32, pal.border));

    let mut ui = crate::ui::ui_pages::layer_ui_over(ctx, "imp_ui", pr);
    let left = pr.left() + 18.0;
    let inner_w = pr.width() - 36.0;
    let mut y = pr.top() + 18.0;

    p.text_w(
        Pos2::new(left, y + 12.0),
        Align2::LEFT_CENTER,
        "导入数据（JSON）",
        FontId::new(15.0, crate::ui::md3::wf(700)),
        pal.on_bg,
    );
    y += 32.0;

    // 快捷来源：从文件选择 / 从剪贴板读取
    let src_w = (inner_w - 10.0) * 0.5;
    let file_r = Rect::from_min_size(Pos2::new(left, y), Vec2::new(src_w, 40.0));
    let clip_r = Rect::from_min_size(Pos2::new(file_r.right() + 10.0, y), Vec2::new(src_w, 40.0));
    let file_resp = ui.interact(file_r, ui.id().with("imp_pick_file"), Sense::click());
    let clip_resp = ui.interact(clip_r, ui.id().with("imp_read_clip"), Sense::click());
    for (r, resp, lbl) in [(file_r, &file_resp, "从文件选择"), (clip_r, &clip_resp, "粘贴剪贴板")] {
        if resp.hovered() || resp.is_pointer_button_down_on() {
            p.rect_filled(r, Rounding::same(999.0), theme::mix_opaque(pal.primary, Color32::TRANSPARENT, 0.08));
        }
        p.rect_stroke(r, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
        p.text_w(r.center(), Align2::CENTER_CENTER, lbl, FontId::new(12.0, crate::ui::md3::wf(600)), pal.primary);
    }
    if file_resp.clicked() {
        pick_file = true;
    }
    if clip_resp.clicked() {
        if let Some(txt) = crate::platform::android_input::read_clipboard_android() {
            if txt.trim().is_empty() {
                st.err = Some("剪贴板为空".to_string());
            } else {
                st.buf = txt;
                st.err = None;
            }
        } else {
            st.err = Some("粘贴 JSON 到下方，或从文件选择".to_string());
        }
    }
    y += 48.0;

    let err_h = if st.err.is_some() { 24.0 } else { 0.0 };
    let box_h = (pr.bottom() - 18.0 - TOUCH_TARGET - 12.0 - err_h - y).max(68.0);
    let box_r = Rect::from_min_size(Pos2::new(left, y), Vec2::new(inner_w, box_h));
    p.rect_filled(box_r, Rounding::same(16.0), pal.surface0);
    p.rect_stroke(box_r, Rounding::same(16.0), Stroke::new(1.0_f32, pal.border));
    let mut edit_ui = ui.new_child(egui::UiBuilder::new().max_rect(box_r.shrink(8.0)));
    egui::ScrollArea::vertical()
        .id_salt("imp_scroll")
        .max_height(box_h - 16.0)
        .show(&mut edit_ui, |eui| {
            let te = egui::TextEdit::multiline(&mut st.buf)
                .desired_width(f32::INFINITY)
                .frame(false)
                .hint_text("粘贴导出的 JSON（兼容网页版）");
            if eui.add(te).changed() {
                st.err = None;
            }
        });
    y += box_h + 6.0;

    if let Some(err) = &st.err {
        p.text_w(
            Pos2::new(left, y + 9.0),
            Align2::LEFT_CENTER,
            err.as_str(),
            FontId::new(12.0, crate::ui::md3::wf(600)),
            pal.error,
        );
        y += err_h;
    } else {
        y += 6.0;
    }

    let bw = (inner_w - 10.0) * 0.5;
    let btn_y = (pr.bottom() - 18.0 - TOUCH_TARGET).max(y);
    let cancel_r = Rect::from_min_size(Pos2::new(left, btn_y), Vec2::new(bw, TOUCH_TARGET));
    let ok_r = Rect::from_min_size(Pos2::new(left + bw + 10.0, btn_y), Vec2::new(bw, TOUCH_TARGET));
    let cr = ui.interact(cancel_r, ui.id().with("imp_cancel"), Sense::click());
    let okr = ui.interact(ok_r, ui.id().with("imp_ok"), Sense::click());
    p.rect_stroke(cancel_r, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
    p.text_w(cancel_r.center(), Align2::CENTER_CENTER, "取消", FontId::new(14.0, crate::ui::md3::wf(600)), pal.primary);
    p.rect_filled(ok_r, Rounding::same(999.0), pal.primary);
    p.text_w(ok_r.center(), Align2::CENTER_CENTER, "下一步", FontId::new(14.0, crate::ui::md3::wf(700)), pal.on_primary);
    if cr.clicked() { cancel = true; }
    if okr.clicked() { submit = true; }

    if cancel {
        ctx.data_mut(|d| d.remove::<DataImportModalState>(id));
        return (None, false);
    }
    if pick_file {
        ctx.data_mut(|d| d.insert_temp(id, st));
        return (None, true);
    }
    if submit {
        if st.buf.trim().is_empty() {
            st.err = Some("请先导入文件或粘贴 JSON".to_string());
            ctx.data_mut(|d| d.insert_temp(id, st));
            return (None, false);
        }
        let payload = st.buf.clone();
        ctx.data_mut(|d| d.insert_temp(id, st));
        return (Some(payload), false);
    }
    ctx.data_mut(|d| d.insert_temp(id, st));
    (None, false)
}

pub(super) fn draw_data_import_confirm_modal(ctx: &egui::Context, pal: &Palette) -> Option<PendingImportPayload> {
    let id = egui::Id::new(DATA_IMPORT_CONFIRM_KEY);
    let st = ctx.data(|d| d.get_temp::<DataImportConfirmState>(id))?;

    let mut cancel = false;
    ctx.input(|i| {
        if i.key_pressed(egui::Key::Escape) {
            cancel = true;
        }
    });

    let screen = crate::ui::md3::safe_content_rect(ctx);
    let pw = (screen.width() - 32.0).min(360.0).max(220.0);
    let ph = (screen.height() - 24.0).min(278.0).max(210.0);
    let enter_t = crate::ui::md3::ease_out_cubic(crate::ui::md3::enter_anim_t(ctx, "imp_cfm_enter", 0.20));
    let pr = Rect::from_center_size(screen.center() + Vec2::new(0.0, 16.0 * (1.0 - enter_t)), Vec2::new(pw, ph));
    if backdrop_click_outside(ctx, "imp_cfm", pr) {
        cancel = true;
    }

    let p = crate::ui::ui_pages::ordered_painter(ctx, "imp_cfm_panel");
    p.rect_filled(pr, Rounding::same(24.0), pal.surface1);
    p.rect_stroke(pr, Rounding::same(24.0), Stroke::new(1.0_f32, pal.border));

    let ui = crate::ui::ui_pages::layer_ui_over(ctx, "imp_cfm_ui", pr);
    let left = pr.left() + 18.0;
    let inner_w = pr.width() - 36.0;
    let mut y = pr.top() + 18.0;

    p.text_w(
        Pos2::new(left, y + 12.0),
        Align2::LEFT_CENTER,
        "确认导入数据",
        FontId::new(16.0, crate::ui::md3::wf(700)),
        pal.on_bg,
    );
    y += 34.0;

    let mut parts: Vec<String> = Vec::new();
    if st.settings.is_some() {
        parts.push("游戏设置".to_string());
    }
    if let Some(m) = &st.meta {
        parts.push(format!("战绩（{} 局 / {} 条记录）", m.played, m.hist.len()));
    }
    if st.theme.is_some() {
        parts.push("主题配色".to_string());
    }
    parts.push("导入前自动备份当前数据".to_string());
    let summary = parts.join("\n");
    y = wrapped_text(&p, Pos2::new(left, y), summary, 13.0, pal.on_variant, inner_w).bottom() + 14.0;

    let mut chosen: Option<ImportApplyMode> = None;
    let btn_y = (pr.bottom() - 18.0 - TOUCH_TARGET * 2.0 - 8.0).max(y);
    let half_w = (inner_w - 10.0) * 0.5;
    let merge_r = Rect::from_min_size(Pos2::new(left, btn_y), Vec2::new(half_w, TOUCH_TARGET));
    let over_r = Rect::from_min_size(Pos2::new(merge_r.right() + 10.0, btn_y), Vec2::new(half_w, TOUCH_TARGET));
    let cancel_r = Rect::from_min_size(Pos2::new(left, btn_y + TOUCH_TARGET + 8.0), Vec2::new(inner_w, TOUCH_TARGET));

    let mr = ui.interact(merge_r, ui.id().with("imp_merge"), Sense::click());
    let or = ui.interact(over_r, ui.id().with("imp_over"), Sense::click());
    let cr = ui.interact(cancel_r, ui.id().with("imp_cfm_cancel"), Sense::click());

    p.rect_filled(merge_r, Rounding::same(999.0), pal.primary);
    p.text_w(merge_r.center(), Align2::CENTER_CENTER, "合并导入", FontId::new(13.0, crate::ui::md3::wf(700)), pal.on_primary);
    p.rect_stroke(over_r, Rounding::same(999.0), Stroke::new(1.0_f32, pal.error));
    p.text_w(over_r.center(), Align2::CENTER_CENTER, "覆盖导入", FontId::new(13.0, crate::ui::md3::wf(600)), pal.error);
    p.rect_stroke(cancel_r, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
    p.text_w(cancel_r.center(), Align2::CENTER_CENTER, "取消", FontId::new(13.0, crate::ui::md3::wf(600)), pal.primary);

    if mr.clicked() { chosen = Some(ImportApplyMode::Merge); }
    if or.clicked() { chosen = Some(ImportApplyMode::Overwrite); }
    if cr.clicked() { cancel = true; }

    if cancel {
        ctx.data_mut(|d| d.remove::<DataImportConfirmState>(id));
        return None;
    }
    if let Some(mode) = chosen {
        ctx.data_mut(|d| d.remove::<DataImportConfirmState>(id));
        return Some(PendingImportPayload {
            settings: st.settings,
            meta: st.meta,
            theme: st.theme,
            mode,
        });
    }
    None
}

// ============================================================================
// #sub 子页面：成就
// ============================================================================

/// 绘制成就页（对应 `MineHome.paint()` 的 `ach` 分支）。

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
    meta: &crate::core::models::MetaData,
    tab: &mut StatsTab,
    filter: &mut HistFilter,
) -> StatsResult {
    let mut out = StatsResult::default();
    let res = crate::ui::ui_pages::draw_sub_shell(
        ctx,
        pal,
        "战绩",
        |ui, p, left, top| {
            let content_w = ui.max_rect().width();
            let mut y = top;

            // `.seg`（统计 / 历史）：42px 高，其后 gap 10
            {
                let sr = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 50.0));
                let act = if matches!(*tab, StatsTab::Summary) { 0 } else { 1 };
                if let Some(i) = crate::ui::ui_pages::outline_seg(ui, p, pal, sr, &["统计", "历史"], act, false, "stats_tab") {
                    *tab = if i == 0 { StatsTab::Summary } else { StatsTab::History };
                }
            }
            y += 50.0 + 10.0;

            match *tab {
                StatsTab::Summary => {
                    for (title, pair, best) in [
                        ("传统模式", &meta.mp_t, &meta.best),
                        ("无猜模式", &meta.mp_n, &meta.best_ng),
                    ] {
                        // `.st-card{padding:14px 16px; border-radius:20px; background:var(--s3)}`
                        let cr =
                            Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 139.0));
                        p.rect_filled(cr, Rounding::same(24.0), pal.surface3);
                        p.text_w(
                            Pos2::new(cr.left() + 16.0, cr.top() + 24.5),
                            Align2::LEFT_CENTER,
                            title,
                            FontId::new(15.0, crate::ui::md3::wf(700)),
                            pal.on_bg,
                        );
                        let rate = if pair.played > 0 {
                            (100 * pair.wins) / pair.played
                        } else {
                            0
                        };
                        p.text_w(
                            Pos2::new(cr.left() + 16.0, cr.top() + 54.5),
                            Align2::LEFT_CENTER,
                            format!("{} 局 · 赢 {} 局 · 胜率 {}%", pair.played, pair.wins, rate),
                            FontId::new(12.5, crate::ui::md3::wf(400)),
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
                                Pos2::new(cr.left() + 16.0 + k as f32 * (bw + bg), cr.top() + 74.0),
                                Vec2::new(bw, 51.0),
                            );
                            p.rect_filled(br, Rounding::same(16.0), pal.surface4);
                            p.text_w(
                                Pos2::new(br.center().x, br.top() + 16.0),
                                Align2::CENTER_CENTER,
                                *label,
                                FontId::new(12.0, crate::ui::md3::wf(400)),
                                pal.on_variant,
                            );
                            let val = best.get(*key).map_or("—".to_string(), |&v| fmt_ms(v));
                            p.text_w(
                                Pos2::new(br.center().x, br.top() + 34.5),
                                Align2::CENTER_CENTER,
                                val,
                                FontId::new(14.0, crate::ui::md3::wf(700)),
                                pal.on_bg,
                            );
                        }
                        y += 139.0 + 10.0;
                    }
                }
                StatsTab::History => {
                    // 筛选分段
                    {
                        let sr = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, 50.0));
                        let opts = [HistFilter::All, HistFilter::Traditional, HistFilter::NoGuess];
                        let act = opts.iter().position(|f| *f == *filter).unwrap_or(0);
                        if let Some(i) = crate::ui::ui_pages::outline_seg(ui, p, pal, sr, &["全部", "传统", "无猜"], act, false, "hist_filter") {
                            *filter = opts[i];
                        }
                    }
                    y += 50.0 + 10.0;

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
                        // Give metadata its own lines; reserve a separate 48dp replay target.
                        let text_w = content_w - 92.0;
                        let size_tag = if e.d == Difficulty::Custom {
                            format!(" {}×{}", e.r, e.c)
                        } else { String::new() };
                        let mode_tag = if e.m == "n" { "无猜" } else { "传统" };
                        let title = format!("{}{} · {}", e.d.display_name(), size_tag, mode_tag);
                        let mut sub = date_label(e.t);
                        if e.x { sub.push_str(" · 辅助"); }
                        if e.f { sub.push_str(" · 回退"); }
                        let title_g = p.layout(title, FontId::proportional(14.0), pal.on_bg, text_w);
                        let sub_g = p.layout(sub, FontId::proportional(12.0), pal.on_variant, text_w);
                        let row_h = (title_g.size().y + sub_g.size().y + 56.0).max(92.0);
                        let r = Rect::from_min_size(Pos2::new(left, y), Vec2::new(content_w, row_h));
                        p.rect_filled(r, Rounding::same(16.0), pal.surface3);
                        let tx = r.left() + 14.0;
                        p.galley(Pos2::new(tx, r.top() + 12.0), title_g.clone(), pal.on_bg);
                        let sub_y = r.top() + 18.0 + title_g.size().y;
                        p.galley(Pos2::new(tx, sub_y), sub_g, pal.on_variant);
                        p.text_w(Pos2::new(tx, r.bottom() - 18.0), Align2::LEFT_CENTER,
                            format!("{} · {}", if e.w { "胜" } else { "负" }, fmt_ms(e.ms)),
                            FontId::new(14.0, crate::ui::md3::wf(700)), pal.on_bg);
                        if e.rp.is_some() {
                            let pr = Rect::from_center_size(
                                Pos2::new(r.right() - 36.0, r.center().y), Vec2::splat(TOUCH_TARGET));
                            let resp = ui.interact(pr, ui.id().with(("hist_rp", idx)), Sense::click());
                            p.rect_stroke(pr, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
                            icons::PLAY.draw(p, pr.center(), 18.0, pal.primary);
                            if resp.clicked() { out.open_replay = Some(idx); }
                        }
                        y += row_h + 10.0;
                    }
                    if shown == 0 {
                        p.text_w(
                            Pos2::new(left + 4.0, y + 8.0),
                            Align2::LEFT_CENTER,
                            "暂无对局记录",
                            FontId::new(13.0, crate::ui::md3::wf(400)),
                            pal.on_variant,
                        );
                        y += 24.0;
                    }
                    if !meta.hist.is_empty() {
                        y += 4.0;
                        let br = Rect::from_min_size(
                            Pos2::new(left, y),
                            Vec2::new(content_w, TOUCH_TARGET),
                        );
                        let resp = ui.interact(br, ui.id().with("clear_hist"), Sense::click());
                        p.rect_stroke(br, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
                        p.text_w(
                            br.center(),
                            Align2::CENTER_CENTER,
                            "清空历史",
                            FontId::new(13.0, crate::ui::md3::wf(600)),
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

/// Clear capture when leaving replay or suspending the application.
pub fn cancel_replay_gestures(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<crate::ui::gestures::GestureState>(egui::Id::new("replay_gestures")));
}

/// 绘制回放页。
pub fn draw_replay(
    ctx: &egui::Context,
    pal: &Palette,
    replay: &mut ReplayPlayer,
) -> ReplayResult {
    let screen = crate::ui::md3::safe_content_rect(ctx);
    let mut out = ReplayResult::default();
    let painter = crate::ui::ui_pages::ordered_painter(ctx, "rp_layer");
    painter.rect_filled(ctx.screen_rect(), Rounding::ZERO, pal.bg);

    let mut ui = layer_ui(ctx, "rp_ui", screen);

    // --- `#rp-bar{min-height:56px; padding:8px 14px; background:var(--s1);
    //   border-bottom:1px solid var(--border); box-shadow:0 1px 2px #0000000f}` ---
    let compact_bar = screen.width() < 480.0;
    let bar_h = if compact_bar { 112.0 } else { 64.0 };
    let bar = Rect::from_min_size(screen.min, Vec2::new(screen.width(), bar_h));
    painter.rect_filled(bar, Rounding::ZERO, pal.surface1);
    painter.hline(
        bar.x_range(),
        bar.bottom() - 0.5,
        Stroke::new(1.0_f32, pal.border),
    );

    // 返回按钮 36×34
    let back_r = Rect::from_min_size(
        Pos2::new(bar.left() + 8.0, bar.top() + 8.0),
        Vec2::splat(TOUCH_TARGET),
    );
    let resp = ui.interact(back_r, ui.id().with("rp_back"), Sense::click());
    painter.rect_stroke(back_r, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
    icons::BACK.draw(&painter, back_r.center(), 18.0, pal.primary);
    if resp.clicked() {
        out.back = true;
    }

    if compact_bar {
        painter.text_w(Pos2::new(bar.center().x, bar.top() + 32.0), Align2::CENTER_CENTER,
            "对局回放", FontId::new(18.0, crate::ui::md3::wf(700)), pal.on_bg);
    }
    // 三个统计项
    {
        let stats_left = if compact_bar { bar.left() + 8.0 } else { back_r.right() + 8.0 };
        let reset_w = TOUCH_TARGET;
        let stats_right = if compact_bar { bar.right() - 8.0 } else { bar.right() - 8.0 - reset_w - 8.0 };
        let total = (stats_right - stats_left).max(60.0);
        let gap = 6.0;
        let timer_flex = 1.45_f32;
        let base = (total - gap * 2.0) / (1.0 + timer_flex + 1.0);
        let widths = [base, base * timer_flex, base];
        let flag_count = replay.flag_count();
        let rem = replay.mine_total.saturating_sub(flag_count);
        let items: [(Option<&crate::ui::svg::LazyIcon>, Color32, String, &str); 3] = [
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
                Pos2::new(x, bar.top() + if compact_bar { 64.0 } else { 12.0 }),
                Vec2::new(w, 40.0),
            );
            painter.rect_filled(r, Rounding::same(16.0), pal.surface2);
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
                let icon_center = Pos2::new(rx + 6.5, ry);
                if std::ptr::eq(ic, &icons::MINE_SMALL) {
                    crate::ui::renderer::draw_mine_icon(&painter, icon_center, 13.0, icon_color);
                } else {
                    ic.draw(&painter, icon_center, 13.0, icon_color);
                }
            }
            painter.text_w(
                Pos2::new(rx + iw + tw * 0.5, ry),
                Align2::CENTER_CENTER,
                value,
                FontId::new(vs, crate::ui::md3::wf(800)),
                pal.on_bg,
            );
            painter.text_w(
                Pos2::new(r.center().x, r.bottom() - 9.0),
                Align2::CENTER_CENTER,
                label,
                FontId::new(12.0, crate::ui::md3::wf(400)),
                pal.on_variant,
            );
            x += w + gap;
        }

        // 重置视角按钮
        let rr = Rect::from_min_size(
            Pos2::new(bar.right() - 8.0 - reset_w, bar.top() + 8.0),
            Vec2::splat(TOUCH_TARGET),
        );
        let resp = ui.interact(rr, ui.id().with("rp_reset"), Sense::click());
        painter.rect_stroke(rr, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
        stroke_icons::RESET_VIEW.draw(&painter, rr.center(), 16.0, pal.primary);
        if resp.clicked() {
            out.reset_view = true;
        }
    }

    // --- 棋盘区（.rp-board-scroll）---
    let dock_h = 140.0;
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
    use crate::ui::gestures::{GestureState, ViewTransform};
    let gesture_id = egui::Id::new("replay_gestures");
    let mut gestures = ctx.data_mut(|d| d.get_temp::<GestureState>(gesture_id)).unwrap_or_default();
    let mut transform = ViewTransform { scale: replay.scale, offset: replay.offset };
    let frame = ctx.input(|i| gestures.update(&i.events, i.time, board_area, &mut transform, f64::MAX));
    if !frame.touch_frame && board_resp.hovered() {
        ctx.input(|i| {
            let wheel = i.raw_scroll_delta.y;
            let factor = if wheel.abs() > 0.1 { (wheel * 0.003).exp() } else { i.zoom_delta() };
            if (factor - 1.0).abs() > 0.001 {
                let anchor = i.pointer.hover_pos().unwrap_or(board_area.center());
                transform.anchor(board_area.center(), anchor, anchor, factor);
            }
        });
        if board_resp.double_clicked() { out.reset_view = true; }
    }
    replay.scale = transform.scale;
    replay.offset = transform.offset;
    if out.back || !replay.active { gestures.cancel(); }
    ctx.data_mut(|d| d.insert_temp(gesture_id, gestures));
    let (_, repaint) = crate::ui::renderer::render_replay_board(
        &mut ui,
        board_area,
        replay,
        pal,
        std::time::Instant::now(),
    );
    if repaint {
        ctx.request_repaint_after(std::time::Duration::from_millis(16));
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
    painter.text_w(
        Pos2::new(dock.left() + 14.0, dock.top() + 11.0 + 9.5),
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
        FontId::new(13.0, crate::ui::md3::wf(600)),
        pal.on_variant,
    );

    // 进度条（`.rp-range`）
    let range = Rect::from_min_size(
        Pos2::new(dock.left() + 14.0, dock.top() + 52.0),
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
            Pos2::new(dock.left() + 14.0, range.center().y - 24.0),
            Pos2::new(dock.right() - 14.0, range.center().y + 24.0),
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
        let ctrl_w = dock.width().min(560.0) - 28.0;
        let cx0 = dock.center().x - ctrl_w * 0.5;
        let btn_h = TOUCH_TARGET;
        let btn_y = dock.top() + 84.0;

        // 上一步 42×42
        let prev = Rect::from_min_size(Pos2::new(cx0, btn_y), Vec2::splat(TOUCH_TARGET));
        let r1 = ui.interact(prev, ui.id().with("rp_prev"), Sense::click());
        painter.rect_stroke(prev, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
        icons::SKIP.draw(&painter, prev.center(), 18.0, pal.primary);
        if r1.clicked() && cur_step > 0 {
            out.seek = Some(cur_step - 1);
        }

        // 播放/暂停（flex:1，速度按钮宽 48）
        let play_w = ctrl_w - TOUCH_TARGET * 2.0 - 48.0 - 8.0 * 3.0;
        let play = Rect::from_min_size(
            Pos2::new(prev.right() + 8.0, btn_y),
            Vec2::new(play_w, btn_h),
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
        painter.text_w(
            Pos2::new(sx + 18.0 + 6.0, play.center().y),
            Align2::LEFT_CENTER,
            label,
            FontId::new(13.0, crate::ui::md3::wf(600)),
            pal.on_primary,
        );
        if r2.clicked() {
            out.play_toggle = true;
        }

        // 下一步
        let next = Rect::from_min_size(
            Pos2::new(play.right() + 8.0, btn_y),
            Vec2::splat(TOUCH_TARGET),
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
        painter.text_w(
            sp.center(),
            Align2::CENTER_CENTER,
            format!("{}×", replay.speed),
            FontId::new(13.0, crate::ui::md3::wf(700)),
            pal.primary,
        );
        if r4.clicked() {
            out.speed_cycle = true;
        }
    }

    out
}

