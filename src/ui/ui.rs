use crate::platform::audio::{AudioEngine, SoundEvent};
use crate::core::game::{ActiveRun, GameState};
use crate::core::models::{
    fmt_sec, ActionMode, ActiveOverlay, BoardConfig, Difficulty, GameMode, MetaData, Settings,
    ThemeState,
};
use crate::ui::renderer::{compute_board_geometry, render_game_board, BoardViewState};
use crate::ui::md3;
use crate::ui::md3::PainterW;
use crate::core::replay::ReplayPlayer;
use crate::platform::storage;
use crate::ui::theme::{active_hex, build_palette, Palette};
use egui::{
    Color32, Rounding, FontData, FontDefinitions, FontFamily, Key, Pos2, Rect,
    RichText, Sense, Stroke, Vec2, Visuals,
};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum StatsTab {
    Summary,
    History,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HistoryFilter {
    All,
    Traditional,
    NoGuess,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SettingsSnap {
    pub difficulty: Difficulty,
    pub mode: GameMode,
    pub custom: (usize, usize, usize),
}

pub struct MinesweeperApp {
    pub settings: Settings,
    pub theme_state: ThemeState,
    pub meta: MetaData,
    pub game: GameState,
    pub view: BoardViewState,
    pub replay: ReplayPlayer,
    pub audio: AudioEngine,
    pub overlay: ActiveOverlay,
    /// 设置面板是从首页底部导航打开的（网页版 `MineHome.open`：此时背后是首页，且不显示“返回主页”）。
    pub settings_from_home: bool,
    pub stats_tab: StatsTab,
    pub hist_filter: HistoryFilter,
    pub confirm_reset_at: Option<Instant>,
    pub confirm_clear_hist_at: Option<Instant>,
    pub confirm_restart_at: Option<Instant>,
    /// 网页版 `R.snap`：打开设置时记下难度 / 模式 / 自定义参数，关闭时据此判断是否需要重开。
    pub settings_snap: Option<SettingsSnap>,
    /// 网页版 `R.closeConfirm`：关闭设置时“再关闭一次确认”的时间戳。
    pub close_confirm_at: Option<Instant>,
    pub last_area_size: Vec2,
    pub last_board_area: Rect,
    pub custom_hex_input: String,
    pub fonts_loaded: bool,
    /// 首页滚动偏移（网页版 `#home{overflow-y:auto}`）。
    pub home_scroll: f32,
    pub prev_overlay: ActiveOverlay,
    lifecycle: LifecycleState,
    palette_cache: Option<(String, Palette)>,
    inactive_total: Duration,
    pending_settings_save_at: Option<Instant>,
    pending_theme_save_at: Option<Instant>,
    last_saved_game_fp: Option<u64>,
}

#[derive(Default)]
struct LifecycleState {
    suspended: bool,
    generation: u64,
    resume_game: bool,
    resume_replay: bool,
}

impl LifecycleState {
    fn apply(&mut self, active: bool, generation: u64, inactive_delta: Duration, overlay: ActiveOverlay, game: &mut GameState, replay: &mut ReplayPlayer, now: Instant) -> bool {
        if game.timer_running {
            if let Some(anchor) = game.timer_anchor.as_mut() {
                *anchor += inactive_delta;
            }
        }
        let (clear, resume_game, resume_replay) = self.transition(active, generation, game.timer_running, replay.playing);
        if clear {
            game.stop_timer();
            replay.playing = false;
        }
        if resume_game && overlay == ActiveOverlay::None && !game.game_over && !game.first_click && !game.placing {
            game.start_timer();
        }
        if resume_replay && overlay == ActiveOverlay::Replay && replay.active {
            replay.playing = true;
            replay.last_tick = now;
        }
        clear
    }

    fn transition(&mut self, active: bool, generation: u64, game_running: bool, replay_playing: bool) -> (bool, bool, bool) {
        let interrupted = generation != self.generation;
        self.generation = generation;
        if !active || interrupted {
            if !self.suspended {
                self.resume_game = game_running;
                self.resume_replay = replay_playing;
            }
            self.suspended = true;
        }
        let clear = self.suspended;
        let mut resume = (false, false);
        if active && self.suspended {
            resume = (self.resume_game, self.resume_replay);
            self.resume_game = false;
            self.resume_replay = false;
            self.suspended = false;
        }
        (clear, resume.0, resume.1)
    }
}

fn compute_kb_scroll_delta(
    area: Rect,
    rows: usize,
    cols: usize,
    scale: f32,
    offset: Vec2,
    kb_row: isize,
    kb_col: isize,
) -> Vec2 {
    if kb_row < 0 || kb_col < 0 || area.width() <= 0.0 || area.height() <= 0.0 {
        return Vec2::ZERO;
    }
    let (cs, step, board) = compute_board_geometry(area, rows, cols, scale, offset);
    if cs <= 0.0 || step <= 0.0 {
        return Vec2::ZERO;
    }
    let r = kb_row as usize;
    let c = kb_col as usize;
    let cell_min = board.min + Vec2::new(c as f32 * step, r as f32 * step);
    let cell_rect = Rect::from_min_size(cell_min, Vec2::splat(cs));
    let pad = 40.0_f32
        .min(area.width() * 0.25)
        .min(area.height() * 0.25);
    let safe = area.shrink(pad);
    let mut delta = Vec2::ZERO;
    if cell_rect.left() < safe.left() {
        delta.x += safe.left() - cell_rect.left();
    } else if cell_rect.right() > safe.right() {
        delta.x -= cell_rect.right() - safe.right();
    }
    if cell_rect.top() < safe.top() {
        delta.y += safe.top() - cell_rect.top();
    } else if cell_rect.bottom() > safe.bottom() {
        delta.y -= cell_rect.bottom() - safe.bottom();
    }
    delta
}

impl MinesweeperApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        load_cjk_fonts(&cc.egui_ctx);
        let settings = storage::load_settings();
        let theme_state = storage::load_theme();
        let meta = storage::load_meta();
        let restored = storage::load_active_game();
        let (game, last_saved_game_fp) = match restored {
            Some(g) => {
                let fp = g.save_fingerprint();
                (g, Some(fp))
            }
            None => (GameState::new(&settings), None),
        };
        let mut audio = AudioEngine::new();
        audio.set_haptics_enabled(settings.haptics_enabled);
        audio.set_sfx_pack(&settings.sfx_pack);
        audio.set_bgm(&settings.bgm_track, settings.bgm_volume, settings.sound_enabled);
        let custom_hex_input = theme_state
            .custom_hex
            .clone()
            .unwrap_or_else(|| "#6750A4".to_string());
        Self {
            settings,
            theme_state,
            meta,
            game,
            view: BoardViewState::default(),
            replay: ReplayPlayer::new(),
            audio,
            overlay: ActiveOverlay::Home,
            settings_from_home: false,
            stats_tab: StatsTab::Summary,
            hist_filter: HistoryFilter::All,
            confirm_reset_at: None,
            confirm_clear_hist_at: None,
            confirm_restart_at: None,
            settings_snap: None,
            close_confirm_at: None,
            last_area_size: Vec2::new(360.0, 560.0),
            last_board_area: Rect::from_min_size(Pos2::ZERO, Vec2::new(360.0, 560.0)),
            custom_hex_input,
            fonts_loaded: true,
            home_scroll: 0.0,
            prev_overlay: ActiveOverlay::Home,
            lifecycle: LifecycleState::default(),
            palette_cache: None,
            inactive_total: Duration::ZERO,
            pending_settings_save_at: None,
            pending_theme_save_at: None,
            last_saved_game_fp,
        }
    }

    fn schedule_settings_save(&mut self, now: Instant) {
        let at = now + Duration::from_millis(250);
        self.pending_settings_save_at = Some(at);
        self.pending_theme_save_at = Some(at);
    }

    fn flush_pending_saves(&mut self, now: Option<Instant>, ctx: Option<&egui::Context>) {
        if let Some(at) = self.pending_settings_save_at {
            if now.map_or(true, |n| n >= at) {
                storage::save_settings(&self.settings);
                self.pending_settings_save_at = None;
            } else if let (Some(n), Some(c)) = (now, ctx) {
                c.request_repaint_after(at.saturating_duration_since(n));
            }
        }
        if let Some(at) = self.pending_theme_save_at {
            if now.map_or(true, |n| n >= at) {
                storage::save_theme(&self.theme_state);
                self.pending_theme_save_at = None;
            } else if let (Some(n), Some(c)) = (now, ctx) {
                c.request_repaint_after(at.saturating_duration_since(n));
            }
        }
        // 自动保存/清理未完成对局：前台仅在操作状态变化时落盘，切后台时强制更新最新用时
        if now.is_none()
            || self.game.game_over
            || self.game.can_continue()
            || self.last_saved_game_fp.is_some()
        {
            self.sync_active_game_save(now.is_none());
        }
    }

    fn sync_active_game_save(&mut self, force: bool) {
        if self.game.game_over || !self.game.can_continue() {
            if self.last_saved_game_fp.is_some() {
                storage::clear_active_game();
                self.last_saved_game_fp = None;
            }
            return;
        }
        let fp = self.game.save_fingerprint();
        if !force && self.last_saved_game_fp == Some(fp) {
            return;
        }
        if let Some(saved) = self.game.to_saved_game() {
            if storage::save_active_game(&saved) {
                self.last_saved_game_fp = Some(fp);
            }
        }
    }

    fn scroll_kb_cell_into_view(&mut self) {
        self.view.offset += compute_kb_scroll_delta(
            self.last_board_area,
            self.game.rows,
            self.game.cols,
            self.view.scale,
            self.view.offset,
            self.game.kb_row,
            self.game.kb_col,
        );
    }

    fn screen_dims(&self) -> (usize, usize) {
        // 与网页版 `computeScreenPreset()` 逐项对齐：
        //   boardPad(2) → px/py = area.padding(8)×2 + wrapper.padding(--board-pad:8)×2 + extra(2) = 34
        //   gap = --board-gap = 1.5
        //   minCell = innerWidth < 640 ? 32 : 36
        //   fit(space) = clamp(floor((space + gap) / (minCell + gap)), 5, 100)
        // 注意：last_area_size 对应 dom.area 的 client 尺寸（含其 padding），
        // 因此扣减口径与 compute_board_geometry 一致（34），不能再只扣 16。
        let gap = 1.5_f32;
        let px = 8.0 * 2.0 + 8.0 * 2.0 + 2.0; // 34.0
        let min_cell = if self.last_area_size.x < 640.0 { 32.0 } else { 36.0 };
        let fit = |space: f32| -> f32 {
            (((space + gap) / (min_cell + gap)).floor()).clamp(5.0, 100.0)
        };
        let cols = fit((self.last_area_size.x - px).max(160.0)) as usize;
        let rows = fit((self.last_area_size.y - px).max(160.0)) as usize;
        (rows, cols)
    }

    fn take_settings_snap(&self) -> SettingsSnap {
        SettingsSnap {
            difficulty: self.settings.difficulty,
            mode: self.settings.mode,
            custom: (
                self.settings.custom_rows,
                self.settings.custom_cols,
                self.settings.custom_mines,
            ),
        }
    }

    fn start_new_game(&mut self, diff: Difficulty, mode: GameMode, run: Option<ActiveRun>) {
        let dims = self.screen_dims();
        let cfg = GameState::config_for(diff, &self.settings, dims);
        self.game
            .new_game(cfg, diff, mode, run, &mut self.audio, self.settings.sound_enabled);
        self.view.reset_view();
    }

    fn primary_action(&mut self, r: usize, c: usize) {
        match self.settings.action_mode {
            ActionMode::Normal => {
                self.game
                    .reveal_cell(r, c, &self.settings, &mut self.audio, &mut self.meta);
            }
            ActionMode::Swap => {
                self.game.toggle_flag(r, c, &self.settings, &mut self.audio);
            }
        }
    }

    fn secondary_action(&mut self, r: usize, c: usize) {
        match self.settings.action_mode {
            ActionMode::Normal => {
                self.game.toggle_flag(r, c, &self.settings, &mut self.audio);
            }
            ActionMode::Swap => {
                self.game
                    .reveal_cell(r, c, &self.settings, &mut self.audio, &mut self.meta);
            }
        }
    }

    fn step_back(&mut self) {
        match self.overlay {
            ActiveOverlay::BackConfirm => self.overlay = ActiveOverlay::None,
            ActiveOverlay::Replay => {
                self.replay.close();
                self.stats_tab = StatsTab::History;
                self.overlay = ActiveOverlay::Stats;
            }
            ActiveOverlay::Stats
            | ActiveOverlay::Achievements
            | ActiveOverlay::Campaign
            | ActiveOverlay::Theme
            | ActiveOverlay::Puzzles
            | ActiveOverlay::Tutorial
            | ActiveOverlay::About => {
                self.settings_from_home = false;
                self.overlay = ActiveOverlay::Home;
            }
            ActiveOverlay::Settings if self.settings_from_home => {
                self.flush_pending_saves(None, None);
                storage::save_settings(&self.settings);
                self.settings_from_home = false;
                self.overlay = ActiveOverlay::Home;
            }
            ActiveOverlay::Settings => {
                self.flush_pending_saves(None, None);
                storage::save_settings(&self.settings);
                // 网页版 `closeSettings()`：难度 / 模式 / 自定义参数变了就重开；
                // 对局进行中需要 2.5 秒内再关闭一次确认。
                let now_snap = self.take_settings_snap();
                let changed = self.settings_snap.map_or(false, |s| {
                    s.difficulty != now_snap.difficulty
                        || s.mode != now_snap.mode
                        || (s.difficulty == Difficulty::Custom && s.custom != now_snap.custom)
                });
                if changed && self.game.can_continue() {
                    let armed = self
                        .close_confirm_at
                        .map_or(false, |t| t.elapsed() < Duration::from_millis(2500));
                    if !armed {
                        self.close_confirm_at = Some(Instant::now());
                        self.game.show_toast("改动会重开当前局，再关一次确认", 2200);
                        return;
                    }
                }
                self.close_confirm_at = None;
                self.settings_snap = None;
                self.overlay = ActiveOverlay::None;
                if changed {
                    self.start_new_game(self.settings.difficulty, self.settings.mode, None);
                } else if !self.game.game_over && !self.game.first_click && !self.game.placing {
                    self.game.start_timer();
                }
            }
            ActiveOverlay::EndModal => self.overlay = ActiveOverlay::None,
            ActiveOverlay::None => {
                if self.game.can_continue() {
                    self.game.stop_timer();
                    self.overlay = ActiveOverlay::BackConfirm;
                } else {
                    self.game.stop_timer();
                    self.overlay = ActiveOverlay::Home;
                }
            }
            ActiveOverlay::Home => {}
        }
    }

    fn handle_keyboard(&mut self, ctx: &egui::Context) {
        if (self.overlay == ActiveOverlay::Theme && crate::ui::ui_settings::is_color_picker_open(ctx))
            || (self.overlay == ActiveOverlay::Settings
                && (crate::ui::ui_settings::is_number_keypad_open(ctx)
                    || crate::ui::ui_settings::is_data_import_modal_open(ctx)))
        {
            return;
        }
        let mut esc = false;
        let mut undo = false;
        let mut restart = false;
        let mut hint = false;
        let mut flag_key = false;
        let mut reveal_key = false;
        let mut move_dir: Option<(isize, isize)> = None;

        ctx.input(|i| {
            if i.key_pressed(Key::Escape) {
                esc = true;
            }
            if (i.modifiers.ctrl || i.modifiers.command) && i.key_pressed(Key::Z) {
                undo = true;
            }
            if !i.modifiers.ctrl && !i.modifiers.command && !i.modifiers.alt {
                if i.key_pressed(Key::R) {
                    restart = true;
                }
                if i.key_pressed(Key::H) {
                    hint = true;
                }
                if i.key_pressed(Key::F) {
                    flag_key = true;
                }
                if i.key_pressed(Key::Space) || i.key_pressed(Key::Enter) {
                    reveal_key = true;
                }
                if i.key_pressed(Key::ArrowUp) {
                    move_dir = Some((-1, 0));
                } else if i.key_pressed(Key::ArrowDown) {
                    move_dir = Some((1, 0));
                } else if i.key_pressed(Key::ArrowLeft) {
                    move_dir = Some((0, -1));
                } else if i.key_pressed(Key::ArrowRight) {
                    move_dir = Some((0, 1));
                }
            }
        });

        if esc {
            self.step_back();
            return;
        }
        if self.overlay == ActiveOverlay::Replay {
            if reveal_key {
                self.replay.toggle_play();
            }
            if let Some((_, dc)) = move_dir {
                if dc != 0 {
                    let next = (self.replay.shown + dc).max(0) as usize;
                    self.replay.seek(next);
                }
            }
            return;
        }
        if self.overlay != ActiveOverlay::None {
            return;
        }
        if undo {
            self.game.perform_undo(&mut self.audio, self.settings.sound_enabled);
        }
        if restart {
            if self.game.can_continue()
                && self
                    .confirm_restart_at
                    .map_or(true, |t| t.elapsed() > Duration::from_millis(1800))
            {
                self.confirm_restart_at = Some(Instant::now());
                self.game.show_toast("再按一次 R 确认重开", 1600);
            } else {
                self.confirm_restart_at = None;
                self.start_new_game(self.game.difficulty, self.game.mode, None);
            }
        }
        if hint {
            self.game
                .request_hint(&self.settings, &mut self.audio, &mut self.meta);
        }
        if self.game.game_over || self.game.placing {
            return;
        }
        if move_dir.is_some() || flag_key || reveal_key {
            if self.game.kb_row < 0 || self.game.kb_col < 0 {
                self.game.kb_row = (self.game.rows / 2) as isize;
                self.game.kb_col = (self.game.cols / 2) as isize;
            }
            if let Some((dr, dc)) = move_dir {
                self.game.kb_row =
                    (self.game.kb_row + dr).clamp(0, self.game.rows as isize - 1);
                self.game.kb_col =
                    (self.game.kb_col + dc).clamp(0, self.game.cols as isize - 1);
                self.scroll_kb_cell_into_view();
            } else {
                let r = self.game.kb_row as usize;
                let c = self.game.kb_col as usize;
                let idx = r * self.game.cols + c;
                if reveal_key {
                    if self.game.revealed[idx] && self.game.board[idx] > 0 {
                        self.game
                            .chord_reveal(r, c, &self.settings, &mut self.audio, &mut self.meta);
                    } else {
                        self.game
                            .reveal_cell(r, c, &self.settings, &mut self.audio, &mut self.meta);
                    }
                } else if flag_key {
                    self.game.toggle_flag(r, c, &self.settings, &mut self.audio);
                }
            }
        }
    }

    fn apply_egui_visuals(&self, ctx: &egui::Context, pal: &Palette) {
        let mut visuals = if pal.dark {
            Visuals::dark()
        } else {
            Visuals::light()
        };
        visuals.panel_fill = pal.bg;
        visuals.window_fill = pal.surface2;
        visuals.extreme_bg_color = pal.surface0;
        visuals.widgets.inactive.bg_fill = pal.surface1;
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, pal.on_bg);
        visuals.widgets.hovered.bg_fill = pal.surface2;
        visuals.widgets.active.bg_fill = pal.primary_container;
        visuals.selection.bg_fill = pal.primary;
        visuals.selection.stroke = Stroke::new(1.0_f32, pal.on_primary);
        visuals.override_text_color = Some(pal.on_bg);
        ctx.set_visuals(visuals);
    }

        fn draw_top_bar(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        // 对应网页版 #top-bar：
        //   `min-height:56px; padding:8px 14px; background:var(--s1);
        //    border-bottom:1px solid var(--border); box-shadow:0 1px 2px #0000000f;
        //    display:flex; justify-content:space-between; align-items:center; gap:8px`
        //
        // 响应式（`@media (max-width:640px)`）：
        //   `padding:7px 8px; gap:5px`，#top-bar-stats/actions `gap:4px`，
        //   `.stat-item{padding:3px 5px}`，`.btn:not(.icon-btn){padding:7px 12px}`
        // 更窄（`@media (max-width:360px)`）：
        //   `gap:3px`，`.icon-btn{width:30px}`，`.stat-item-timer{flex:1.65}`
        let full_w = ui.available_width();
        let mobile = full_w < 640.0;
        let tiny = full_w < 360.0;

        let pad_x = if mobile { 8.0 } else { 14.0 };
        let pad_y = if mobile { 7.0 } else { 8.0 };
        let item_gap = if tiny {
            3.0
        } else if mobile {
            4.0
        } else {
            6.0
        };
        let bar_h = 56.0;
        let stat_h = 40.0;
        let icon_btn_w = if tiny { 30.0 } else { 36.0 };

        let (bar_rect, _) =
            ui.allocate_exact_size(egui::vec2(full_w, bar_h), egui::Sense::hover());
        let p = ui.painter();
        p.rect_filled(bar_rect, Rounding::ZERO, pal.surface1);
        // `box-shadow:0 1px 2px #0000000f`
        p.rect_filled(
            Rect::from_min_size(
                Pos2::new(bar_rect.left() + 1.0, bar_rect.bottom()),
                Vec2::new(bar_rect.width() - 2.0, 2.0),
            ),
            Rounding::ZERO,
            Color32::from_black_alpha(0x0f),
        );
        // `border-bottom:1px solid var(--border)`
        p.hline(
            bar_rect.x_range(),
            bar_rect.bottom() - 0.5,
            Stroke::new(1.0_f32, pal.border),
        );

        let mut bar_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(bar_rect.shrink2(egui::vec2(pad_x, pad_y)))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );

        // === 右侧操作区宽度先算，剩下的给统计区 ===
        // `.icon-btn{width:36px}` / `.btn-primary{min-height:34px; padding:7px 12px}`
        let bar_gap = if mobile { 5.0 } else { 8.0 };
        let restart_w = 52.0_f32;
        let actions_w = icon_btn_w * 3.0 + restart_w + item_gap * 3.0;
        let stats_w = (bar_rect.width() - pad_x * 2.0 - actions_w - bar_gap).max(80.0);

        // --- 左侧统计区（`#top-bar-stats{flex:1; gap:6px}`）---
        let mut stats_ui = bar_ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_size(
                    bar_ui.cursor().min,
                    egui::vec2(stats_w, stat_h),
                ))
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        stats_ui.spacing_mut().item_spacing.x = item_gap;

        // `.stat-item{flex:1; padding:4px 8px; border-radius:12px; background:var(--s2)}`
        // `.stat-item-timer{flex:1.45}`，窄屏 360 以下 `flex:1.65`
        let timer_flex = if tiny { 1.65 } else { 1.45 };
        let gap_total = item_gap * 2.0;
        let base = (stats_w - gap_total) / (1.0 + timer_flex + 1.0);

        let rem_mines = self.game.mines.saturating_sub(self.game.flag_count);
        md3::stat_item_sized(
            &mut stats_ui,
            Some(&crate::ui::svg::icons::MINE_SMALL),
            pal.boom,
            &rem_mines.to_string(),
            "雷",
            pal,
            base,
            stat_h,
        );

        let ms = self.game.current_time_ms();
        let sec = ms / 1000;
        let cs_part = (ms % 1000) / 10;
        let time_main = fmt_sec(sec);
        let time_frac = if self.game.first_click {
            String::new()
        } else {
            format!(".{:02}", cs_part)
        };
        md3::stat_item_timer(
            &mut stats_ui,
            pal.on_variant,
            &time_main,
            &time_frac,
            "用时",
            pal,
            base * timer_flex,
            stat_h,
            // `@media(max-width:640px){.stat-item-timer .stat-row>svg{display:none}}`
            !mobile,
        );

        md3::stat_item_sized(
            &mut stats_ui,
            Some(&crate::ui::svg::icons::FLAG),
            Color32::from_rgb(0xf5, 0x9e, 0x0b), // 网页版写死的 #f59e0b
            &self.game.flag_count.to_string(),
            "旗",
            pal,
            base,
            stat_h,
        );

        // --- 右侧操作区（`#top-bar-actions{display:flex; gap:6px}`）---
        let actions_left = bar_rect.right() - pad_x - actions_w;
        let mut act_ui = bar_ui.new_child(
            egui::UiBuilder::new()
                .max_rect(Rect::from_min_size(
                    Pos2::new(actions_left, bar_rect.top() + pad_y),
                    egui::vec2(actions_w, stat_h),
                ))
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        act_ui.spacing_mut().item_spacing.x = item_gap;

        // 设置（`.btn.icon-btn`，15px 图标）
        if md3::icon_button_sized(
            &mut act_ui,
            &crate::ui::svg::icons::SETTINGS,
            pal,
            true,
            icon_btn_w,
        )
        .clicked()
        {
            self.audio.play(SoundEvent::Tap, self.settings.sound_enabled);
            if self.game.timer_running && !self.game.game_over {
                self.game.stop_timer();
            }
            self.settings_from_home = false;
            self.settings_snap = Some(self.take_settings_snap());
            self.close_confirm_at = None;
            self.overlay = ActiveOverlay::Settings;
        }

        // 重开（`.btn.btn-primary`，`min-height:34px`）
        if md3::button_primary_sized(&mut act_ui, "重开", restart_w, 35.0, pal).clicked() {
            if self.game.can_continue()
                && self
                    .confirm_restart_at
                    .map_or(true, |t| t.elapsed() > Duration::from_millis(1800))
            {
                self.confirm_restart_at = Some(Instant::now());
                self.game.show_toast("再点一次重开确认", 1600);
            } else {
                self.confirm_restart_at = None;
                self.start_new_game(self.game.difficulty, self.game.mode, None);
            }
        }

        // 提示（描边灯泡图标）
        let hint_ok = !self.game.placing;
        if md3::icon_button_stroke_sized(
            &mut act_ui,
            &crate::ui::svg::stroke_icons::HINT,
            pal,
            hint_ok,
            icon_btn_w,
        )
        .clicked()
            && hint_ok
        {
            self.game
                .request_hint(&self.settings, &mut self.audio, &mut self.meta);
        }

        // 撤销（描边箭头图标）
        let undo_ok = self.game.can_undo();
        if md3::icon_button_stroke_sized(
            &mut act_ui,
            &crate::ui::svg::stroke_icons::UNDO,
            pal,
            undo_ok,
            icon_btn_w,
        )
        .clicked()
            && undo_ok
        {
            self.game
                .perform_undo(&mut self.audio, self.settings.sound_enabled);
        }
    }

    fn handle_board_input(&mut self, ui: &mut egui::Ui, resp: &egui::Response) {
        if self.overlay != ActiveOverlay::None {
            self.view.cancel_input();
            return;
        }
        let area = resp.rect;
        let (events, time, scroll, zoom) = ui.input(|i| (i.events.clone(), i.time, i.raw_scroll_delta.y, i.zoom_delta()));
        let mut transform = crate::ui::gestures::ViewTransform { scale: self.view.scale, offset: self.view.offset };
        let (initial_cs, initial_step, initial_board) = compute_board_geometry(area, self.game.rows, self.game.cols, self.view.scale, self.view.offset);
        let origin = self.view.gestures.press_origin().or_else(|| events.iter().find_map(|event| match event {
            egui::Event::Touch { phase: egui::TouchPhase::Start, pos, .. }
            | egui::Event::PointerButton { button: egui::PointerButton::Primary, pressed: true, pos, .. } => Some(*pos),
            _ => None,
        }));
        let long_press_cell = origin.and_then(|pos| crate::ui::renderer::hit_board_cell(pos, area, initial_board, initial_cs, initial_step, self.game.rows, self.game.cols));
        let long_press_delay = match long_press_cell {
            Some((r, c)) if !self.game.revealed[r * self.game.cols + c] => self.settings.long_press_delay_ms as f64 / 1000.0,
            // Holding a revealed number keeps chord hints until release; empty space only pans.
            _ => f64::MAX,
        };
        let frame = self.view.gestures.update(&events, time, area, &mut transform, long_press_delay);
        if !frame.touch_frame && resp.hovered() {
            let factor = if zoom != 1.0 { zoom } else if scroll.abs() > 0.1 { if scroll > 0.0 { 1.12 } else { 0.9 } } else { 1.0 };
            if let Some(pos) = resp.hover_pos() {
                transform.anchor(area.center(), pos, pos, factor);
            }
        }
        self.view.scale = transform.scale;
        self.view.offset = transform.offset;
        let (cs, step, board) = compute_board_geometry(area, self.game.rows, self.game.cols, self.view.scale, self.view.offset);
        let (rows, cols) = (self.game.rows, self.game.cols);
        let hit = |pos| crate::ui::renderer::hit_board_cell(pos, area, board, cs, step, rows, cols);
        for pos in replay_pointer_positions(&events, frame.touch_frame) {
            if let Some((r, c)) = hit(pos) {
                self.game.push_replay_pos(c as f64 + 0.5, r as f64 + 0.5, false);
            }
        }
        if !frame.touch_frame && resp.double_clicked() && resp.interact_pointer_pos().and_then(hit).is_none() {
            self.view.reset_view();
        }
        self.view.press_cell = None;
        self.view.chord_cell = None;
        // Inspection remains available after settlement; only game actions are disabled.
        if self.game.game_over || self.game.placing {
            return;
        }
        if let Some(pos) = frame.press_pos {
            if let Some((r, c)) = hit(pos) {
                let idx = r * cols + c;
                if self.game.revealed[idx] && self.game.board[idx] > 0 {
                    self.view.chord_cell = Some((r, c));
                } else {
                    self.view.press_cell = Some(idx);
                }
            }
        }
        if let Some(delay) = frame.next_wake.filter(|delay| *delay < 60.0) {
            ui.ctx().request_repaint_after(Duration::from_secs_f64(delay));
        }
        if !frame.touch_frame && resp.secondary_clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                if let Some((r, c)) = hit(pos) {
                    self.game.push_replay_pos(((pos.x - board.left()) / step) as f64, ((pos.y - board.top()) / step) as f64, false);
                    self.secondary_action(r, c);
                }
            }
        }
        if !frame.touch_frame && resp.middle_clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                if let Some((r, c)) = hit(pos) {
                    self.game.push_replay_pos(((pos.x - board.left()) / step) as f64, ((pos.y - board.top()) / step) as f64, false);
                    self.game.chord_reveal(r, c, &self.settings, &mut self.audio, &mut self.meta);
                }
            }
        }
        use crate::ui::gestures::GestureAction;
        let (pos, long) = match frame.action {
            Some(GestureAction::Tap { start, end }) if hit(start).is_some() && hit(start) == hit(end) => (end, false),
            Some(GestureAction::LongPress { pos }) => (pos, true),
            _ => return,
        };
        if let Some((r, c)) = hit(pos) {
            let idx = r * cols + c;
            self.game.push_replay_pos(((pos.x - board.left()) / step) as f64, ((pos.y - board.top()) / step) as f64, false);
            self.game.kb_row = -1;
            self.game.kb_col = -1;
            if self.game.first_click {
                self.game.reveal_cell(r, c, &self.settings, &mut self.audio, &mut self.meta);
            } else if self.game.revealed[idx] && self.game.board[idx] > 0 {
                self.game.chord_reveal(r, c, &self.settings, &mut self.audio, &mut self.meta);
            } else if long {
                self.secondary_action(r, c);
            } else {
                self.primary_action(r, c);
            }
        }
    }

    // ========================================================================
    // overlay 分发 —— 结构对齐网页版的 `#home` / `#sub` / `#settings-overlay` / `#modal`
    // ========================================================================

    fn draw_overlay(&mut self, ctx: &egui::Context, pal: &Palette) {
        match self.overlay {
            ActiveOverlay::Home => self.page_home(ctx, pal),
            ActiveOverlay::Settings => {
                if self.settings_from_home {
                    // 首页作为背景（只画，不响应）
                    let _ = self.page_home_backdrop(ctx, pal);
                }
                self.page_settings(ctx, pal)
            }
            ActiveOverlay::EndModal => self.page_end_modal(ctx, pal),
            ActiveOverlay::Stats
            | ActiveOverlay::Achievements
            | ActiveOverlay::Campaign
            | ActiveOverlay::Theme
            | ActiveOverlay::Puzzles
            | ActiveOverlay::Tutorial
            | ActiveOverlay::About => self.page_sub(ctx, pal),
            ActiveOverlay::Replay => self.page_replay(ctx, pal),
            ActiveOverlay::BackConfirm => self.page_back_confirm(ctx, pal),
            ActiveOverlay::None => {}
        }
    }

    // ---------------------------------------------------------------- 首页
    //
    // 网页版 `#home` 是**整屏** overlay（`background:var(--bg)`），
    // 不是居中弹窗。结构见 `ui_pages::draw_home`。

    fn can_continue_matching_settings(&self) -> bool {
        if !self.game.can_continue() {
            return false;
        }
        if self.game.active_run.is_some() {
            return true;
        }
        if self.settings.difficulty != self.game.difficulty || self.settings.mode != self.game.mode {
            return false;
        }
        if self.settings.difficulty == Difficulty::Custom {
            return self.settings.custom_rows == self.game.rows
                && self.settings.custom_cols == self.game.cols
                && self.settings.custom_mines == self.game.mines;
        }
        true
    }

    fn home_hint_text(&self) -> String {
        let best_map = match self.settings.mode {
            GameMode::NoGuess => &self.meta.best_ng,
            GameMode::Traditional => &self.meta.best,
        };
        let best_str = best_map
            .get(self.settings.difficulty.as_str())
            .copied()
            .map(crate::core::models::fmt_ms)
            .unwrap_or_else(|| "暂无".to_string());
        if self.settings.difficulty == Difficulty::Screen {
            format!("按屏幕尺寸自适应 · 最佳 {best_str}")
        } else {
            let cfg = GameState::config_for(
                self.settings.difficulty,
                &self.settings,
                self.screen_dims(),
            );
            format!("{}×{} · {} 雷 · 最佳 {}", cfg.rows, cfg.cols, cfg.mines, best_str)
        }
    }

    fn page_home(&mut self, ctx: &egui::Context, pal: &Palette) {
        let can_continue = self.can_continue_matching_settings();
        let hint = self.home_hint_text();

        let res = crate::ui::ui_pages::draw_home_with_campaign(
            ctx,
            pal,
            can_continue,
            self.settings.difficulty,
            &hint,
            Some(self.meta.camp),
            Some(self.meta.total_campaign_stars()),
            &mut self.home_scroll,
        );

        if res.continue_game {
            self.audio.play(SoundEvent::Tap, self.settings.sound_enabled);
            self.overlay = ActiveOverlay::None;
            self.game.start_timer();
        }
        if let Some(d) = res.difficulty {
            if d != self.settings.difficulty {
                self.audio.play(SoundEvent::Select, self.settings.sound_enabled);
                self.settings.difficulty = d;
                storage::save_settings(&self.settings);
            }
        }
        if let Some(nav) = res.nav {
            self.audio.play(SoundEvent::Tap, self.settings.sound_enabled);
            self.settings_from_home = nav == ActiveOverlay::Settings;
            self.overlay = nav;
        }
        if let Some(action) = res.mode_action {
            use crate::ui::ui_pages::ModeAction;
            self.audio.play(SoundEvent::Tap, self.settings.sound_enabled);
            match action {
                ModeAction::StartTraditional | ModeAction::StartNoGuess => {
                    let mode = if action == ModeAction::StartNoGuess {
                        GameMode::NoGuess
                    } else {
                        GameMode::Traditional
                    };
                    self.settings.mode = mode;
                    storage::save_settings(&self.settings);
                    self.overlay = ActiveOverlay::None;
                    self.start_new_game(self.settings.difficulty, mode, None);
                }
                ModeAction::OpenCustom => {
                    self.settings.difficulty = Difficulty::Custom;
                    storage::save_settings(&self.settings);
                    self.settings_from_home = true;
                    self.overlay = ActiveOverlay::Settings;
                }
                ModeAction::Daily => {
                    self.overlay = ActiveOverlay::None;
                    self.game.start_daily(&self.settings, &self.meta, &mut self.audio);
                    self.view.reset_view();
                }
                ModeAction::Campaign => {
                    self.overlay = ActiveOverlay::Campaign;
                }
                ModeAction::Puzzles => {
                    self.overlay = ActiveOverlay::Puzzles;
                }
                ModeAction::Tutorial => {
                    self.overlay = ActiveOverlay::Tutorial;
                }
            }
        }
    }

    // ------------------------------------------------------------ 子页面
    //
    // 网页版 `#sub` 是全屏容器，成就/战役/主题/战绩四个页面共用，
    // 只有 `sub-title` 和 `sub-body` 内容变化。

    fn page_sub(&mut self, ctx: &egui::Context, pal: &Palette) {
        match self.overlay {
            ActiveOverlay::Achievements => {
                let back = crate::ui::ui_settings::draw_achievements(ctx, pal, &self.meta);
                if back {
                    self.overlay = ActiveOverlay::Home;
                }
            }
            ActiveOverlay::Puzzles => {
                let mut back = false;
                let mut launch_idx: Option<usize> = None;
                let pack = crate::core::content::endgame_pack();
                let star_id = egui::Id::new("puzzles_star_filter");
                let mut selected_star: u8 = ctx
                    .data(|d| d.get_temp::<u8>(star_id))
                    .unwrap_or(1)
                    .clamp(1, 5);
                egui::CentralPanel::default()
                    .frame(egui::Frame::none().fill(pal.bg))
                    .show(ctx, |ui| {
                        ui.add_space(28.0);
                        ui.horizontal(|ui| {
                            ui.add_space(16.0);
                            if ui.button(crate::core::i18n::t("nav.back")).clicked() {
                                back = true;
                            }
                            ui.heading(crate::core::i18n::t("mode.puzzles.title"));
                        });
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.add_space(16.0);
                            ui.label(format!("{} · {} / {}", crate::core::i18n::t("puzzles.star_filter"), self.meta.endgames_done, pack.puzzles.len()));
                            for st in 1u8..=5u8 {
                                if ui.selectable_label(selected_star == st, format!("{}★", st)).clicked() {
                                    selected_star = st;
                                }
                            }
                        });
                        ctx.data_mut(|d| d.insert_temp(star_id, selected_star));
                        ui.add_space(8.0);
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            if pack.puzzles.is_empty() {
                                ui.label("暂无残局数据");
                            }
                            for (idx, entry) in pack.puzzles.iter().enumerate() {
                                if entry.stars != selected_star {
                                    continue;
                                }
                                egui::Frame::none()
                                    .fill(pal.surface3)
                                    .rounding(egui::Rounding::same(12.0))
                                    .inner_margin(egui::Margin::same(10.0))
                                    .show(ui, |ui| {
                                        ui.horizontal(|ui| {
                                            ui.label(format!(
                                                "#{}  {}×{} · {}雷 · 3BV {}",
                                                entry.id, entry.rows, entry.cols, entry.mines, entry.bv3
                                            ));
                                            if ui.button("挑战").clicked() {
                                                launch_idx = Some(idx);
                                            }
                                        });
                                    });
                                ui.add_space(6.0);
                            }
                        });
                    });
                if let Some(idx) = launch_idx {
                    if let Some(entry) = pack.puzzles.get(idx) {
                        self.audio.play(SoundEvent::Tap, self.settings.sound_enabled);
                        self.overlay = ActiveOverlay::None;
                        self.game.start_endgame(entry, &self.settings, &mut self.audio, &mut self.meta);
                        self.view.reset_view();
                    }
                } else if back {
                    self.overlay = ActiveOverlay::Home;
                }
            }
            ActiveOverlay::Tutorial => {
                let mut back = false;
                let mut mark_done_id: Option<usize> = None;
                let pack = crate::core::content::tutorial_pack();
                egui::CentralPanel::default()
                    .frame(egui::Frame::none().fill(pal.bg))
                    .show(ctx, |ui| {
                        ui.add_space(28.0);
                        ui.horizontal(|ui| {
                            ui.add_space(16.0);
                            if ui.button(crate::core::i18n::t("nav.back")).clicked() {
                                back = true;
                            }
                            ui.heading(crate::core::i18n::t("mode.tutorial.title"));
                        });
                        ui.add_space(8.0);
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            ui.label(format!(
                                "{} · {} / {}",
                                crate::core::i18n::t("mode.tutorial.sub"),
                                self.meta.tutorials_done,
                                pack.lessons.len()
                            ));
                            ui.add_space(8.0);
                            for lesson in &pack.lessons {
                                egui::Frame::none()
                                    .fill(pal.surface3)
                                    .rounding(egui::Rounding::same(12.0))
                                    .inner_margin(egui::Margin::same(12.0))
                                    .show(ui, |ui| {
                                        ui.label(format!("{}. {}", lesson.id, lesson.title));
                                        ui.label(&lesson.tip);
                                        // 矢量示意网格（高亮 highlight_links 关联数字格）
                                        let cell = 24.0;
                                        let (rect, _) = ui.allocate_exact_size(
                                            egui::vec2(cell * 6.0, cell * 3.0),
                                            egui::Sense::hover(),
                                        );
                                        let p = ui.painter();
                                        for r in 0..3usize {
                                            for c in 0..6usize {
                                                let cr = egui::Rect::from_min_size(
                                                    rect.min + egui::vec2(c as f32 * cell, r as f32 * cell),
                                                    egui::vec2(cell - 2.0, cell - 2.0),
                                                );
                                                let is_hi = lesson.highlight_links.iter().any(|lk| lk[0] == r && lk[1] == c);
                                                p.rect_filled(
                                                    cr,
                                                    egui::Rounding::same(4.0),
                                                    if is_hi { pal.primary } else { pal.surface4 },
                                                );
                                                if is_hi {
                                                    p.text(
                                                        cr.center(),
                                                        egui::Align2::CENTER_CENTER,
                                                        (((r + c) % 3) + 1).to_string(),
                                                        egui::FontId::proportional(13.0),
                                                        pal.on_primary,
                                                    );
                                                }
                                            }
                                        }
                                        let done = self.meta.tutorials_cleared.contains(&lesson.id);
                                        if ui.selectable_label(done, crate::core::i18n::t("tutorial.completed")).clicked() {
                                            mark_done_id = Some(lesson.id);
                                        }
                                    });
                                ui.add_space(6.0);
                            }
                        });
                    });
                if let Some(lid) = mark_done_id {
                    if self.meta.tutorials_cleared.insert(lid) {
                        self.meta.tutorials_done =
                            self.meta.tutorials_done.max(self.meta.tutorials_cleared.len() as u32);
                        storage::save_meta(&self.meta);
                    }
                }
                if back {
                    self.overlay = ActiveOverlay::Home;
                }
            }
            ActiveOverlay::About => {
                let mut back = false;
                egui::CentralPanel::default()
                    .frame(egui::Frame::none().fill(pal.bg))
                    .show(ctx, |ui| {
                        ui.add_space(28.0);
                        ui.horizontal(|ui| {
                            ui.add_space(16.0);
                            if ui.button(crate::core::i18n::t("nav.back")).clicked() {
                                back = true;
                            }
                            ui.heading(crate::core::i18n::t("nav.about"));
                        });
                        ui.add_space(16.0);
                        ui.vertical_centered(|ui| {
                            ui.label(crate::core::i18n::t("about.version"));
                            ui.small("io.github.logicmine.sweep");
                            ui.add_space(10.0);
                            if ui.button(crate::core::i18n::t("about.privacy_policy")).clicked() {
                                let _ = crate::platform::jni_bridge::open_external_url(
                                    "https://logicmine-sweep.github.io/privacy.html",
                                );
                            }
                            ui.add_space(12.0);
                            ui.horizontal(|ui| {
                                for (lang, label) in [
                                    (crate::core::i18n::Lang::ZhCN, "简体中文"),
                                    (crate::core::i18n::Lang::ZhTW, "繁體中文"),
                                    (crate::core::i18n::Lang::En, "English"),
                                    (crate::core::i18n::Lang::Ja, "日本語"),
                                ] {
                                    let active = crate::core::i18n::current_lang() == lang;
                                    if ui.selectable_label(active, label).clicked() {
                                        crate::core::i18n::set_lang(lang);
                                    }
                                }
                            });
                            ui.add_space(8.0);
                            ui.label(crate::core::i18n::t("about.third_party"));
                            ui.small("Noto Sans CJK SC (SIL OFL 1.1) · JetBrains Mono (SIL OFL 1.1)");
                            ui.small("Kenney UI Audio (CC0 1.0) · Rust/egui (MIT/Apache-2.0)");
                        });
                    });
                if back {
                    self.overlay = ActiveOverlay::Home;
                }
            }
            ActiveOverlay::Campaign => {
                let r = crate::ui::ui_settings::draw_campaign_v3(ctx, pal, &self.meta);
                if r.back {
                    self.overlay = ActiveOverlay::Home;
                }
                if let Some(lv) = r.start_level {
                    self.audio.play(SoundEvent::Tap, self.settings.sound_enabled);
                    self.overlay = ActiveOverlay::None;
                    self.game
                        .start_campaign_level(lv, &self.settings, &mut self.audio);
                    self.view.reset_view();
                }
            }
            ActiveOverlay::Theme => {
                let prev_preset = self.theme_state.preset.clone();
                let r = crate::ui::ui_settings::draw_theme(ctx, pal, &mut self.theme_state);
                if r.changed {
                    storage::save_theme(&self.theme_state);
                    self.custom_hex_input = active_hex(&self.theme_state).to_string();
                    // 网页版点预设卡片：`showToast(\`已切换为「名称」\`, 1200)`
                    if self.theme_state.preset != prev_preset {
                        if self.meta.themes_seen.insert(self.theme_state.preset.clone()) {
                            self.meta.themes_used =
                                self.meta.themes_used.max(self.meta.themes_seen.len() as u32);
                            storage::save_meta(&self.meta);
                        }
                        if let Some((_, name, _)) = crate::ui::theme::THEME_PRESETS
                            .iter()
                            .find(|(id, _, _)| *id == self.theme_state.preset)
                        {
                            self.game.show_toast(&format!("已切换为「{}」", name), 1200);
                        }
                    }
                }
                if r.reset {
                    let prev_app = self.theme_state.appearance;
                    self.theme_state = ThemeState::default();
                    self.theme_state.appearance = prev_app;
                    self.custom_hex_input = active_hex(&self.theme_state).to_string();
                    storage::save_theme(&self.theme_state);
                    self.game.show_toast("已恢复默认主题", 1500);
                }
                if r.back {
                    self.overlay = ActiveOverlay::Home;
                }
            }
            ActiveOverlay::Stats => {
                let tab = match self.stats_tab {
                    StatsTab::Summary => crate::ui::ui_settings::StatsTab::Summary,
                    StatsTab::History => crate::ui::ui_settings::StatsTab::History,
                };
                let mut new_tab = tab;
                let mut filter = match self.hist_filter {
                    HistoryFilter::All => crate::ui::ui_settings::HistFilter::All,
                    HistoryFilter::Traditional => crate::ui::ui_settings::HistFilter::Traditional,
                    HistoryFilter::NoGuess => crate::ui::ui_settings::HistFilter::NoGuess,
                };
                let r = crate::ui::ui_settings::draw_stats(
                    ctx,
                    pal,
                    &self.meta,
                    &mut new_tab,
                    &mut filter,
                );
                self.stats_tab = match new_tab {
                    crate::ui::ui_settings::StatsTab::Summary => StatsTab::Summary,
                    crate::ui::ui_settings::StatsTab::History => StatsTab::History,
                };
                self.hist_filter = match filter {
                    crate::ui::ui_settings::HistFilter::All => HistoryFilter::All,
                    crate::ui::ui_settings::HistFilter::Traditional => HistoryFilter::Traditional,
                    crate::ui::ui_settings::HistFilter::NoGuess => HistoryFilter::NoGuess,
                };
                if let Some(idx) = r.open_replay {
                    let mut opened = false;
                    if let Some(e) = self.meta.hist.get(idx) {
                        if let Some(rp) = e.rp.clone() {
                            let (rows, cols) = (e.r, e.c);
                            if self.replay.open(rows, cols, &rp) {
                                self.meta.replays_watched = self.meta.replays_watched.saturating_add(1);
                                storage::save_meta(&self.meta);
                                self.overlay = ActiveOverlay::Replay;
                                opened = true;
                            }
                        }
                    }
                    if !opened {
                        self.game.show_toast("该局无回放", 1800);
                    }
                }
                if r.clear_history {
                    let now = Instant::now();
                    let armed = self
                        .confirm_clear_hist_at
                        .map_or(false, |t| now.duration_since(t) < Duration::from_millis(2500));
                    if armed {
                        self.confirm_clear_hist_at = None;
                        self.meta.hist.clear();
                        storage::save_meta(&self.meta);
                        self.game.show_toast("已清空历史", 1500);
                    } else {
                        self.confirm_clear_hist_at = Some(now);
                        self.game.show_toast("再点一次确认清空", 2500);
                    }
                }
                if r.back {
                    self.overlay = ActiveOverlay::Home;
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ 设置面板

    fn page_home_backdrop(&mut self, ctx: &egui::Context, pal: &Palette) {
        let hint = self.home_hint_text();
        let _ = crate::ui::ui_pages::draw_home_with_campaign(
            ctx,
            pal,
            self.can_continue_matching_settings(),
            self.settings.difficulty,
            &hint,
            Some(self.meta.camp),
            Some(self.meta.total_campaign_stars()),
            &mut self.home_scroll,
        );
    }

    fn page_settings(&mut self, ctx: &egui::Context, pal: &Palette) {
        let prev_sfx_pack = self.settings.sfx_pack.clone();
        let act = crate::ui::ui_settings::draw_settings(
            ctx,
            pal,
            &mut self.settings,
            &mut self.theme_state,
            !self.settings_from_home,
        );
        if act.changed {
            self.audio.set_sfx_pack(&self.settings.sfx_pack);
            self.audio.set_bgm(&self.settings.bgm_track, self.settings.bgm_volume, self.settings.sound_enabled);
            if self.settings.sfx_pack != prev_sfx_pack {
                self.audio.play(SoundEvent::Tap, self.settings.sound_enabled);
            }
            if self.meta.sfx_seen.insert(self.settings.sfx_pack.clone()) {
                self.meta.sfx_used = self.meta.sfx_used.max(self.meta.sfx_seen.len() as u32);
                storage::save_meta(&self.meta);
            }
            self.schedule_settings_save(Instant::now());
        }
        if act.export_data {
            let json = storage::export_all_compat(
                &self.settings,
                &self.meta,
                &self.theme_state,
                act.export_include_replays,
            );
            if !crate::platform::android_input::copy_clipboard_android(&json) {
                ctx.copy_text(json);
            }
            self.game.show_toast("已复制到剪贴板", 2200);
        }
        if act.export_file {
            let json = storage::export_all_compat(
                &self.settings,
                &self.meta,
                &self.theme_state,
                act.export_include_replays,
            );
            if crate::platform::android_input::export_json_file_android("minesweeper-backup.json", &json) {
                self.game.show_toast("选择保存位置", 2200);
            } else {
                match storage::export_backup_file(&json) {
                    Ok(path) => self.game.show_toast(&format!("已导出至 {}", path.display()), 2800),
                    Err(e) => self.game.show_toast(&e, 2400),
                }
            }
        }
        if act.import_file {
            if !crate::platform::android_input::import_json_file_android() {
                crate::ui::ui_settings::set_data_import_error(
                    ctx,
                    "请按 Ctrl+V 粘贴".to_string(),
                );
            }
        }
        if act.export_crash_log {
            if let Some(log) = storage::read_crash_log() {
                if crate::platform::android_input::export_json_file_android("crash.log", &log) {
                    self.game.show_toast("选择日志保存位置", 2200);
                } else {
                    if !crate::platform::android_input::copy_clipboard_android(&log) {
                        ctx.copy_text(log);
                    }
                    self.game.show_toast("已复制崩溃日志到剪贴板", 2200);
                }
            }
        }
        if let Some(json) = act.import_json {
            match storage::import_all_compat(&json) {
                Ok((s_opt, m_opt, t_opt)) => {
                    crate::ui::ui_settings::open_data_import_confirm(ctx, s_opt, m_opt, t_opt);
                }
                Err(e) => {
                    crate::ui::ui_settings::set_data_import_error(ctx, e);
                }
            }
        }
        if let Some(payload) = act.apply_import {
            storage::backup_before_import();
            if let Some(s) = payload.settings {
                self.settings = s;
                self.audio.set_sfx_pack(&self.settings.sfx_pack);
                self.audio.set_bgm(&self.settings.bgm_track, self.settings.bgm_volume, self.settings.sound_enabled);
                storage::save_settings(&self.settings);
            }
            if let Some(m) = payload.meta {
                self.meta = match payload.mode {
                    crate::ui::ui_settings::ImportApplyMode::Merge => storage::merge_meta(&self.meta, &m),
                    crate::ui::ui_settings::ImportApplyMode::Overwrite => m,
                };
                storage::save_meta(&self.meta);
            }
            if let Some(t) = payload.theme {
                self.theme_state = t;
                self.custom_hex_input = active_hex(&self.theme_state).to_string();
                self.palette_cache = None;
                storage::save_theme(&self.theme_state);
            }
            self.game.show_toast(
                match payload.mode {
                    crate::ui::ui_settings::ImportApplyMode::Merge => "已合并导入",
                    crate::ui::ui_settings::ImportApplyMode::Overwrite => "已覆盖导入",
                },
                2400,
            );
        }
        if act.open_theme {
            self.flush_pending_saves(None, None);
            self.overlay = ActiveOverlay::Theme;
            return;
        }
        if act.go_home {
            self.flush_pending_saves(None, None);
            self.game.stop_timer();
            self.overlay = ActiveOverlay::Home;
            return;
        }
        if act.apply_custom {
            self.flush_pending_saves(None, None);
            let cfg = BoardConfig::sanitize(
                self.settings.custom_rows,
                self.settings.custom_cols,
                self.settings.custom_mines,
            );
            self.settings.custom_rows = cfg.rows;
            self.settings.custom_cols = cfg.cols;
            self.settings.custom_mines = cfg.mines;
            self.settings.difficulty = Difficulty::Custom;
            storage::save_settings(&self.settings);
            self.settings_from_home = false;
            self.settings_snap = None;
            self.close_confirm_at = None;
            self.overlay = ActiveOverlay::None;
            self.start_new_game(Difficulty::Custom, self.settings.mode, None);
            return;
        }
        if act.reset_all {
            let now = Instant::now();
            let armed = self
                .confirm_reset_at
                .map_or(false, |t| now.duration_since(t) < Duration::from_secs(3));
            if armed {
                self.confirm_reset_at = None;
                self.pending_settings_save_at = None;
                self.pending_theme_save_at = None;
                storage::remove_settings_and_theme();
                self.settings = Settings::default();
                self.theme_state = ThemeState::default();
                self.custom_hex_input = active_hex(&self.theme_state).to_string();
                self.game.show_toast("已重置所有设置", 1800);
            } else {
                self.confirm_reset_at = Some(now);
                self.game.show_toast("再点一次确认重置", 3000);
            }
        }
        if act.close {
            self.step_back();
        }
    }

    // ------------------------------------------------------------ 结算弹窗

    fn page_end_modal(&mut self, ctx: &egui::Context, pal: &Palette) {
        let Some(s) = self.game.settlement.clone() else {
            self.overlay = ActiveOverlay::None;
            return;
        };
        let data = crate::ui::ui_pages::EndModalData {
            win: s.win,
            cheated: s.cheated,
            new_record: s.new_record,
            ms: self.game.time_ms,
            flag_count: self.game.flag_count,
            useful_clicks: self.game.useful_clicks,
            bv3: self.game.bv3,
            hints_used: self.game.hints_used,
            can_undo: self.game.can_undo(),
            rows: self.game.rows,
            cols: self.game.cols,
            mines: self.game.mines,
            difficulty_name: self.game.difficulty.display_name(),
        };
        let r = crate::ui::ui_pages::draw_end_modal(ctx, pal, &data);
        if r.replay_again {
            self.audio.play(SoundEvent::Tap, self.settings.sound_enabled);
            self.overlay = ActiveOverlay::None;
            self.start_new_game(self.game.difficulty, self.game.mode, None);
        }
        if r.undo {
            self.game
                .perform_undo(&mut self.audio, self.settings.sound_enabled);
            if !self.game.game_over {
                self.overlay = ActiveOverlay::None;
            }
        }
        if r.home {
            self.overlay = ActiveOverlay::Home;
        }
        if r.close {
            self.overlay = ActiveOverlay::None;
        }
    }

    // ------------------------------------------------------------ 回放页

    fn page_replay(&mut self, ctx: &egui::Context, pal: &Palette) {
        self.replay.tick();
        let r = crate::ui::ui_settings::draw_replay(ctx, pal, &mut self.replay);
        if r.back {
            self.replay.close();
            self.stats_tab = StatsTab::History;
            self.overlay = ActiveOverlay::Stats;
            return;
        }
        if r.reset_view {
            self.replay.scale = 1.0;
            self.replay.offset = Vec2::ZERO;
        }
        if let Some(step) = r.seek {
            self.replay.seek(step);
        }
        if let Some(step) = r.scrub {
            self.replay.seek_ex(step, false);
        }
        if r.play_toggle {
            self.replay.toggle_play();
        }
        if r.speed_cycle {
            let speeds = [1.0_f32, 2.0, 4.0, 0.5];
            let idx = speeds
                .iter()
                .position(|&s| (s - self.replay.speed).abs() < 0.01)
                .unwrap_or(0);
            self.replay.speed = speeds[(idx + 1) % speeds.len()];
        }
        if self.replay.playing {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }

    // ------------------------------------------------------- 返回主页确认
    //
    // 网页版 `#back-confirm` 是最小化的确认框：
    // `border-radius:24px; padding:24px; width:min(320px,86vw);
    //  box-shadow:0 8px 32px #0005; gap:16px`

    fn page_back_confirm(&mut self, ctx: &egui::Context, pal: &Palette) {
        let screen = md3::safe_content_rect(ctx);
        crate::ui::ui_pages::backdrop(
            ctx,
            "back_confirm_backdrop",
            Color32::from_rgba_unmultiplied(0, 0, 0, 128),
        );

        let w = (screen.width() * 0.86).min(320.0);
        let h = 24.0 + 26.0 + 16.0 + 20.0 + 16.0 + 35.0 + 24.0;
        let rect = Rect::from_center_size(screen.center(), Vec2::new(w, h));
        let painter = crate::ui::ui_pages::ordered_painter(ctx, "back_confirm_panel");
        // `box-shadow:0 8px 32px #0005`
        for i in (1..=8).rev() {
            let grow = i as f32 * 2.0;
            painter.rect_filled(
                rect.expand(grow),
                Rounding::same(24.0 + grow),
                Color32::from_black_alpha(6),
            );
        }
        painter.rect_filled(rect, Rounding::same(24.0), pal.surface3);

        let ui = crate::ui::ui_pages::layer_ui(ctx, "back_confirm_ui", rect);

        let pad = 24.0;
        let mut y = rect.top() + pad;
        // `font-size:18px; font-weight:600`
        painter.text_w(
            Pos2::new(rect.left() + pad, y + 13.0),
            egui::Align2::LEFT_CENTER,
            "返回主页吗？",
            egui::FontId::new(18.0, crate::ui::md3::wf(600)),
            pal.on_bg,
        );
        y += 26.0 + 16.0;
        // `font-size:14px; opacity:.75`
        painter.text_w(
            Pos2::new(rect.left() + pad, y + 9.0),
            egui::Align2::LEFT_CENTER,
            "当前对局会保留",
            egui::FontId::new(14.0, crate::ui::md3::wf(400)),
            crate::ui::theme::mix_opaque(pal.on_bg, pal.surface3, 0.75),
        );
        y += 20.0 + 16.0;

        // `display:flex; gap:10px; justify-content:flex-end`
        let btn_h = 35.0;
        let btn_w = 42.0;
        let yes_r = Rect::from_min_size(
            Pos2::new(rect.right() - pad - btn_w, y),
            Vec2::new(btn_w, btn_h),
        );
        let no_r = Rect::from_min_size(
            Pos2::new(yes_r.left() - 10.0 - btn_w, y),
            Vec2::new(btn_w, btn_h),
        );

        let no_resp = ui.interact(no_r, ui.id().with("back_no"), Sense::click());
        painter.rect_stroke(no_r, Rounding::same(999.0), Stroke::new(1.0_f32, pal.outline));
        painter.text_w(
            no_r.center(),
            egui::Align2::CENTER_CENTER,
            "否",
            egui::FontId::new(13.0, crate::ui::md3::wf(600)),
            pal.primary,
        );
        if no_resp.clicked() {
            self.overlay = ActiveOverlay::None;
            self.game.start_timer();
        }

        let yes_resp = ui.interact(yes_r, ui.id().with("back_yes"), Sense::click());
        painter.rect_filled(yes_r, Rounding::same(999.0), pal.primary);
        painter.text_w(
            yes_r.center(),
            egui::Align2::CENTER_CENTER,
            "是",
            egui::FontId::new(13.0, crate::ui::md3::wf(600)),
            pal.on_primary,
        );
        if yes_resp.clicked() {
            self.overlay = ActiveOverlay::Home;
        }
    }
}



impl eframe::App for MinesweeperApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        let platform = crate::platform::android_input::platform_state(ctx);
        self.audio.set_haptics_enabled(self.settings.haptics_enabled);
        md3::set_reduce_motion(ctx, self.settings.reduce_motion || platform.reduce_motion);
        self.view.reduce_motion = md3::reduce_motion(ctx);
        let visible = platform.visible && ctx.input(|i| !i.viewport().minimized.unwrap_or(false));
        let active = platform.active && ctx.input(|i| i.raw.focused && !i.viewport().minimized.unwrap_or(false));
        let inactive_delta = platform.accumulated_inactive.saturating_sub(self.inactive_total);
        self.inactive_total = platform.accumulated_inactive;
        // Android may suspend rendering before we receive a frame. Remove the exact
        // native inactive interval even when pause and resume happened between frames.
        let clear = self.lifecycle.apply(active, platform.lifecycle_generation, inactive_delta, self.overlay, &mut self.game, &mut self.replay, now);
        if clear {
            self.view.cancel_input();
            crate::ui::ui_settings::cancel_replay_gestures(ctx);
        }
        if let Some(file_json) = crate::platform::android_input::take_pending_file_import() {
            match storage::import_all_compat(&file_json) {
                Ok((s_opt, m_opt, t_opt)) => {
                    crate::ui::ui_settings::open_data_import_confirm(ctx, s_opt, m_opt, t_opt);
                }
                Err(e) => {
                    self.game.show_toast(&e, 2600);
                }
            }
        }
        if !active {
            self.flush_pending_saves(None, None);
        }
        if !visible {
            return;
        }
        self.flush_pending_saves(Some(now), Some(ctx));
        // 系统深浅色必须读 winit 上报的 system_theme。旧代码读的是
        // `ctx.style().visuals.dark_mode`，而那是 apply_egui_visuals 上一帧自己设的，
        // “跟随系统”因此永远停在初始值、不会随系统切换。
        // system_theme 只在变化时上报，所以缓存最近一次的值。
        let sys_key = egui::Id::new("system_dark_cache");
        let system_dark = {
            let reported = ctx.input(|i| i.raw.system_theme);
            match reported {
                Some(t) => {
                    let d = t == egui::Theme::Dark;
                    ctx.data_mut(|m| m.insert_temp(sys_key, d));
                    d
                }
                None => ctx.data(|m| m.get_temp::<bool>(sys_key)).unwrap_or(true),
            }
        };
        let palette_key = format!("{:?}/{system_dark}", self.theme_state);
        if self.palette_cache.as_ref().map(|(key, _)| key) != Some(&palette_key) {
            let pal = build_palette(&self.theme_state, system_dark);
            self.apply_egui_visuals(ctx, &pal);
            self.palette_cache = Some((palette_key, pal));
        }
        let pal = self.palette_cache.as_ref().unwrap().1.clone();

        self.game
            .poll_pending_gen(&self.settings, &mut self.audio, &mut self.meta);
        self.game
            .poll_pending_hint(&self.settings, &mut self.audio, &mut self.meta);
        if self.game.pending_hint.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
        if self.overlay != ActiveOverlay::None {
            // A worker can finish while Settings/Home is open; its first reveal must
            // not silently resume a paused game behind that page.
            self.game.stop_timer();
        }
        if let Some(at) = self.game.pending_modal_at {
            if self.overlay != ActiveOverlay::None {
                self.game.pending_modal_at = None;
            } else if self.view.reduce_motion || now >= at {
                self.game.pending_modal_at = None;
                self.overlay = ActiveOverlay::EndModal;
            } else {
                ctx.request_repaint_after(at.saturating_duration_since(now));
            }
        }
        if let Some((_, Some(exp))) = self.game.toast_msg {
            if now >= exp {
                self.game.toast_msg = None;
            }
        }

        if crate::platform::android_input::take_back_pressed() {
            if self.overlay == ActiveOverlay::Settings && crate::ui::ui_settings::is_number_keypad_open(ctx) {
                crate::ui::ui_settings::close_number_keypad(ctx);
            } else if self.overlay == ActiveOverlay::Settings && crate::ui::ui_settings::is_data_import_modal_open(ctx) {
                crate::ui::ui_settings::close_data_import_modal(ctx);
            } else if self.overlay == ActiveOverlay::Theme && crate::ui::ui_settings::is_color_picker_open(ctx) {
                crate::ui::ui_settings::close_color_picker(ctx);
            } else {
                self.step_back();
            }
        }
        if active {
            self.handle_keyboard(ctx);
        }
        crate::platform::android_input::set_can_handle_back(
            self.overlay != ActiveOverlay::Home
                || crate::ui::ui_settings::is_number_keypad_open(ctx)
                || crate::ui::ui_settings::is_data_import_modal_open(ctx)
                || crate::ui::ui_settings::is_color_picker_open(ctx),
        );

        let insets = platform.safe_insets_px;
        let ppp = ctx.pixels_per_point();
        egui::TopBottomPanel::top("top_bar")
            .frame(egui::Frame::none().inner_margin(egui::Margin {
                left: insets.left / ppp,
                right: insets.right / ppp,
                top: insets.top / ppp,
                bottom: 0.0,
            }))
            .show(ctx, |ui| {
                // Overlay pages own all input, including their dimmed backdrop.
                if self.overlay != ActiveOverlay::None {
                    ui.disable();
                }
                self.draw_top_bar(ui, &pal);
                // 网页版 `#warning-bar`：
                //   `padding:6px 12px; border-bottom:1px solid color-mix(var(--warn) 45%);
                //    background:var(--warn-soft); color:color-mix(var(--warn) 45%, var(--fg));
                //    font-size:12px; font-weight:600; display:flex; justify-content:space-between`
                if let Some(warn) = self.game.warning_msg.clone() {
                    let bar_h = 32.0;
                    let w = ui.available_width();
                    let (r, _) = ui.allocate_exact_size(Vec2::new(w, bar_h), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(r, Rounding::ZERO, pal.warn_soft);
                    p.hline(
                        r.x_range(),
                        r.bottom() - 0.5,
                        Stroke::new(1.0_f32, crate::ui::theme::mix_color(pal.warn, Color32::TRANSPARENT, 0.45)),
                    );
                    p.text_w(
                        Pos2::new(r.left() + 12.0, r.center().y),
                        egui::Align2::LEFT_CENTER,
                        warn,
                        egui::FontId::new(12.0, crate::ui::md3::wf(600)),
                        crate::ui::theme::mix_color(pal.warn, pal.on_bg, 0.45),
                    );
                    // `#btn-close-warning{border:0;background:none;border-radius:var(--r-f)}`
                    let close_r =
                        Rect::from_min_size(Pos2::new(r.right() - 12.0 - 24.0, r.center().y - 12.0), Vec2::splat(24.0));
                    let resp = ui.interact(close_r, ui.id().with("warn_close"), Sense::click());
                    if resp.hovered() {
                        p.rect_filled(
                            close_r,
                            Rounding::same(999.0),
                            crate::ui::theme::mix_opaque(pal.warn, Color32::TRANSPARENT, 0.18),
                        );
                    }
                    crate::ui::md3::draw_x(
                        &p,
                        close_r.center(),
                        4.0,
                        1.5,
                        crate::ui::theme::mix_color(pal.warn, pal.on_bg, 0.45),
                    );
                    if resp.clicked() {
                        self.game.warning_msg = None;
                    }
                }
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal.bg).inner_margin(egui::Margin {
                left: insets.left / ppp,
                right: insets.right / ppp,
                top: 0.0,
                bottom: insets.bottom / ppp,
            }))
            .show(ctx, |ui| {
                let area = ui.available_rect_before_wrap();
                self.last_area_size = area.size();
                self.last_board_area = area;
                let resp = ui.allocate_rect(area, Sense::click_and_drag());

                if active {
                    self.handle_board_input(ui, &resp);
                }
                let hover_idx = if self.overlay == ActiveOverlay::None {
                    resp.hover_pos().and_then(|pos| {
                        let (cs, step, board) = compute_board_geometry(area, self.game.rows, self.game.cols, self.view.scale, self.view.offset);
                        crate::ui::renderer::hit_board_cell(pos, area, board, cs, step, self.game.rows, self.game.cols).map(|(r, c)| r * self.game.cols + c)
                    })
                } else { None };
                let (_, _, _, anim_repaint) = render_game_board(ui, area, &self.game, &self.view, &pal, hover_idx, now);
                let board_visible = matches!(self.overlay, ActiveOverlay::None | ActiveOverlay::EndModal | ActiveOverlay::BackConfirm);
                if let Some(delay) = board_repaint_delay(board_visible && anim_repaint, self.game.placing, board_visible && self.game.timer_running) {
                    ctx.request_repaint_after(delay);
                }
            });

        if self.overlay != self.prev_overlay {
            self.view.cancel_input();
            if self.prev_overlay == ActiveOverlay::Replay {
                crate::ui::ui_settings::cancel_replay_gestures(ctx);
            }
            if self.prev_overlay == ActiveOverlay::Settings {
                crate::ui::ui_settings::close_number_keypad(ctx);
                crate::ui::ui_settings::close_data_import_modal(ctx);
            }
            if self.prev_overlay == ActiveOverlay::Theme {
                crate::ui::ui_settings::close_color_picker(ctx);
            }
            for key in ["modal_enter", "modal_icon_pop", "settings_enter", "sub_enter"] {
                crate::ui::md3::reset_enter_anim(ctx, key);
            }
            self.prev_overlay = self.overlay;
        }
        if self.overlay != ActiveOverlay::None {
            self.draw_overlay(ctx, &pal);
        }

        let toast_anim = md3::animate_bool(
            ctx,
            egui::Id::new("toast_vis_anim"),
            self.game.toast_msg.is_some(),
            0.20,
        );
        if toast_anim > 0.0 && toast_anim < 1.0 {
            ctx.request_repaint();
        }
        if let Some((ref msg, exp)) = self.game.toast_msg {
            if let Some(exp) = exp {
                ctx.request_repaint_after(exp.saturating_duration_since(now));
            }
            let screen = ctx.screen_rect();
            let bottom_inset = (screen.bottom() - md3::safe_content_rect(ctx).bottom()).max(0.0);
            let ease = crate::ui::md3::ease_out_cubic(toast_anim);
            let y_off = -bottom_inset - 14.0 - 14.0 * ease;
            egui::Area::new(egui::Id::new("toast"))
                .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, y_off))
                .order(egui::Order::Debug)
                .show(ctx, |ui| {
                    let max_w = (screen.width() - 32.0).max(160.0);
                    let a = (255.0 * ease) as u8;
                    egui::Frame::none()
                        .fill(Color32::from_rgba_unmultiplied(
                            pal.surface3.r(),
                            pal.surface3.g(),
                            pal.surface3.b(),
                            a,
                        ))
                        .rounding(Rounding::same(16.0))
                        .inner_margin(egui::Margin::symmetric(16.0, 10.0))
                        .stroke(Stroke::new(
                            1.0_f32,
                            Color32::from_rgba_unmultiplied(
                                pal.outline_variant.r(),
                                pal.outline_variant.g(),
                                pal.outline_variant.b(),
                                a,
                            ),
                        ))
                        .show(ui, |ui| {
                            ui.set_max_width(max_w);
                            ui.label(
                                RichText::new(msg).size(13.5).color(Color32::from_rgba_unmultiplied(
                                    pal.on_bg.r(),
                                    pal.on_bg.g(),
                                    pal.on_bg.b(),
                                    a,
                                )),
                            );
                        });
                });
        }
    }
}

fn replay_pointer_positions(events: &[egui::Event], touch_frame: bool) -> Vec<Pos2> {
    events.iter().filter_map(|event| match event {
        egui::Event::Touch { phase: egui::TouchPhase::Start | egui::TouchPhase::Move, pos, .. } => Some(*pos),
        egui::Event::PointerMoved(pos) if !touch_frame => Some(*pos),
        egui::Event::PointerButton { button: egui::PointerButton::Primary, pressed: true, pos, .. } if !touch_frame => Some(*pos),
        _ => None,
    }).collect()
}

fn board_repaint_delay(animating: bool, placing: bool, timer_running: bool) -> Option<Duration> {
    if animating {
        Some(Duration::from_millis(16))
    } else if placing {
        Some(Duration::from_millis(100))
    } else if timer_running {
        Some(Duration::from_millis(500))
    } else {
        None
    }
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;

    #[test]
    fn pause_restores_only_previously_running_work() {
        let mut state = LifecycleState::default();
        assert_eq!(state.transition(false, 1, true, false), (true, false, false));
        assert_eq!(state.transition(false, 1, false, false), (true, false, false));
        assert_eq!(state.transition(true, 2, false, false), (true, true, false));
        assert_eq!(state.transition(true, 2, true, false), (false, false, false));
    }

    #[test]
    fn background_round_trip_between_frames_clears_gestures() {
        let mut state = LifecycleState::default();
        assert_eq!(state.transition(true, 2, false, true), (true, false, true));
        assert_eq!(state.transition(true, 2, false, true), (false, false, false));
    }

    #[test]
    fn paused_game_does_not_start_on_focus_return() {
        let mut state = LifecycleState::default();
        state.transition(false, 0, false, false);
        assert_eq!(state.transition(true, 0, false, false), (true, false, false));
    }

    #[test]
    fn real_timer_excludes_native_background_and_resumes_without_double_subtraction() {
        let mut state = LifecycleState::default();
        let mut game = GameState::new(&Settings::default());
        let mut replay = ReplayPlayer::new();
        game.first_click = false;
        game.timer_running = true;
        game.timer_anchor = Some(Instant::now() - Duration::from_secs(12));
        assert!(state.apply(false, 1, Duration::from_secs(7), ActiveOverlay::None, &mut game, &mut replay, Instant::now()));
        assert!(!game.timer_running);
        assert!((5_000..5_100).contains(&game.time_ms));
        let paused = game.time_ms;
        state.apply(false, 1, Duration::from_secs(3), ActiveOverlay::None, &mut game, &mut replay, Instant::now());
        assert_eq!(game.current_time_ms(), paused);
        state.apply(true, 2, Duration::from_secs(2), ActiveOverlay::None, &mut game, &mut replay, Instant::now());
        assert!(game.timer_running);
        assert!(game.current_time_ms() >= paused && game.current_time_ms() < paused + 100);
    }

    #[test]
    fn real_timer_round_trip_and_settings_pause_remain_correct() {
        let mut state = LifecycleState::default();
        let mut game = GameState::new(&Settings::default());
        let mut replay = ReplayPlayer::new();
        game.first_click = false;
        game.timer_running = true;
        game.timer_anchor = Some(Instant::now() - Duration::from_secs(20));
        state.apply(true, 2, Duration::from_secs(15), ActiveOverlay::None, &mut game, &mut replay, Instant::now());
        assert!(game.timer_running);
        assert!((5_000..5_100).contains(&game.current_time_ms()));
        state.apply(false, 3, Duration::ZERO, ActiveOverlay::None, &mut game, &mut replay, Instant::now());
        let paused = game.time_ms;
        state.apply(true, 4, Duration::from_secs(30), ActiveOverlay::Settings, &mut game, &mut replay, Instant::now());
        assert!(!game.timer_running);
        assert_eq!(game.current_time_ms(), paused);
    }

    #[test]
    fn free_pointer_path_is_recorded_for_mouse_and_touch_only() {
        let a = Pos2::new(10.0, 20.0);
        let b = Pos2::new(30.0, 40.0);
        let touch = egui::Event::Touch {
            device_id: egui::TouchDeviceId(0), id: egui::TouchId(1),
            phase: egui::TouchPhase::Move, pos: b, force: None,
        };
        let synthetic_mouse = egui::Event::PointerMoved(a);
        assert_eq!(replay_pointer_positions(&[touch.clone(), synthetic_mouse.clone()], true), vec![b]);
        assert_eq!(replay_pointer_positions(&[synthetic_mouse], false), vec![a]);
        assert!(replay_pointer_positions(&[touch], false).len() == 1);
    }

    #[test]
    fn stationary_timer_requests_at_most_two_frames_per_second() {
        assert_eq!(board_repaint_delay(false, false, true), Some(Duration::from_millis(500)));
        assert_eq!(board_repaint_delay(false, false, false), None);
        assert_eq!(board_repaint_delay(true, false, true), Some(Duration::from_millis(16)));
    }
}

/// 在系统字体里找一份能显示简体中文的字体（Android / 桌面）。
///
/// 返回 (字节, ttc 内的字体序号)。`NotoSansCJK-Regular.ttc` 里的顺序是
/// JP, KR, SC, TC, HK —— 序号 0 是日文字形，会让简体字的部分字形变成日式写法，
/// 所以 `.ttc` 要选 SC（序号 2）。
fn find_cjk_bold_font() -> Option<(Vec<u8>, u32)> {
    let known: &[(&str, u32)] = &[
        ("/system/fonts/NotoSansSC-Bold.ttf", 0),
        ("/system/fonts/NotoSansCJKsc-Bold.otf", 0),
        ("/system/fonts/SysSans-Hans-Bold.ttf", 0),
        ("/system/fonts/HarmonyOS_Sans_SC_Bold.ttf", 0),
        ("/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc", 2),
        ("/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc", 2),
        ("C:\\Windows\\Fonts\\msyhbd.ttc", 0),
    ];
    for (path, idx) in known {
        if let Ok(bytes) = std::fs::read(path) {
            return Some((bytes, *idx));
        }
    }
    if let Ok(rd) = std::fs::read_dir("/system/fonts") {
        let mut names: Vec<String> = rd
            .filter_map(|e| e.ok())
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| {
                let l = n.to_lowercase();
                (l.ends_with(".ttf") || l.ends_with(".otf") || l.ends_with(".ttc"))
                    && (l.contains("cjk") || l.contains("-sc") || l.contains("hans") || l.contains("sc-"))
                    && !l.contains("serif")
                    && l.contains("bold")
            })
            .collect();
        names.sort();
        for n in names {
            if let Ok(bytes) = std::fs::read(format!("/system/fonts/{n}")) {
                let idx = if n.to_lowercase().ends_with(".ttc") { 2 } else { 0 };
                return Some((bytes, idx));
            }
        }
    }
    None
}

fn find_cjk_font() -> Option<(Vec<u8>, u32)> {
    // (路径, ttc 序号)
    let known: [(&str, u32); 14] = [
        ("/system/fonts/NotoSansCJK-Regular.ttc", 2),
        ("/system/fonts/NotoSansSC-Regular.otf", 0),
        ("/system/fonts/NotoSansSC-Regular.ttf", 0),
        ("/system/fonts/NotoSansCJKsc-Regular.otf", 0),
        ("/system/fonts/SysSans-Hans-Regular.ttf", 0),
        ("/system/fonts/MiSansVF.ttf", 0),
        ("/system/fonts/HarmonyOS_Sans_SC_Regular.ttf", 0),
        ("/system/fonts/DroidSansFallbackFull.ttf", 0),
        ("/system/fonts/DroidSansFallback.ttf", 0),
        ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 2),
        ("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", 2),
        ("C:\\Windows\\Fonts\\msyh.ttc", 0),
        ("C:\\Windows\\Fonts\\simhei.ttf", 0),
        ("/System/Library/Fonts/PingFang.ttc", 0),
    ];
    for (path, idx) in known {
        if let Ok(bytes) = std::fs::read(path) {
            return Some((bytes, idx));
        }
    }
    // 厂商 ROM 的字体文件名五花八门：扫描 /system/fonts，挑名字里带 CJK / SC / Hans 的。
    if let Ok(rd) = std::fs::read_dir("/system/fonts") {
        let mut names: Vec<String> = rd
            .filter_map(|e| e.ok())
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|n| {
                let l = n.to_lowercase();
                (l.ends_with(".ttf") || l.ends_with(".otf") || l.ends_with(".ttc"))
                    && (l.contains("cjk") || l.contains("-sc") || l.contains("hans") || l.contains("sc-"))
                    && !l.contains("serif")
                    && !l.contains("bold")
            })
            .collect();
        names.sort();
        for n in names {
            if let Ok(bytes) = std::fs::read(format!("/system/fonts/{n}")) {
                let idx = if n.to_lowercase().ends_with(".ttc") { 2 } else { 0 };
                return Some((bytes, idx));
            }
        }
    }
    None
}

/// 在系统字体里找一份拉丁字体（网页版 `system-ui` 在 Android 上就是 Roboto）。
fn find_latin_font() -> Option<Vec<u8>> {
    for path in [
        "/system/fonts/Roboto-Regular.ttf",
        "/system/fonts/Roboto[wdth,wght].ttf",
        "/system/fonts/RobotoStatic-Regular.ttf",
        "/usr/share/fonts/truetype/roboto/Roboto-Regular.ttf",
        "C:\\Windows\\Fonts\\segoeui.ttf",
    ] {
        if let Ok(b) = std::fs::read(path) {
            return Some(b);
        }
    }
    None
}

fn load_cjk_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    // 3.0 字体策略：内置 assets/fonts/ 子集优先，系统 /system/fonts/ 作兜底。
    let latin_bytes = crate::platform::jni_bridge::read_asset_bytes("fonts/num_mono_bold.ttf")
        .or_else(find_latin_font);
    if let Some(bytes) = latin_bytes {
        fonts
            .font_data
            .insert("latin".to_owned(), FontData::from_owned(bytes).into());
        for fam in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.entry(fam).or_default().insert(0, "latin".to_owned());
        }
    }
    let cjk_regular = crate::platform::jni_bridge::read_asset_bytes("fonts/noto_sc_regular.ttf")
        .map(|b| (b, 0u32))
        .or_else(find_cjk_font);
    if let Some((bytes, index)) = cjk_regular {
        let mut data = FontData::from_owned(bytes);
        data.index = index;
        fonts.font_data.insert("cjk".to_owned(), data.into());
        for fam in [FontFamily::Proportional, FontFamily::Monospace] {
            fonts.families.entry(fam).or_default().push("cjk".to_owned());
        }
    }
    // 字重家族（见 md3::wf）：字形与 Proportional 相同，加粗由 text_w 叠画实现。
    let base = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let cjk_bold = crate::platform::jni_bridge::read_asset_bytes("fonts/noto_sc_bold.ttf")
        .map(|b| (b, 0u32))
        .or_else(find_cjk_bold_font);
    if let Some((bytes, index)) = cjk_bold {
        let mut data = FontData::from_owned(bytes);
        data.index = index;
        fonts.font_data.insert("cjk_bold".to_owned(), data.into());
        let mut bold_chain = base.clone();
        bold_chain.retain(|n| n != "cjk");
        // 将 cjk_bold 置于链首，避免棋盘数字(1-8)与“16×16 / 350 ms”被前面的常规拉丁字体截胡而变细
        bold_chain.insert(0, "cjk_bold".to_owned());
        fonts.families.insert(FontFamily::Name("cjk_bold".into()), bold_chain);
        ctx.data_mut(|d| d.insert_temp(egui::Id::new("has_cjk_bold"), true));
    }
    for w in [400u16, 500, 600, 650, 700, 800] {
        fonts.families.insert(crate::ui::md3::wf(w), base.clone());
    }
    ctx.set_fonts(fonts);
}


#[cfg(test)]
mod ui_behavior_tests {
    use super::*;

    #[test]
    fn compute_kb_scroll_delta_pans_when_cell_leaves_safe_viewport() {
        let area = Rect::from_min_size(Pos2::ZERO, Vec2::new(360.0, 500.0));
        // Zoomed-in 30x30 board so edge cells extend outside viewport.
        let delta_right_bottom = compute_kb_scroll_delta(area, 30, 30, 2.0, Vec2::ZERO, 29, 29);
        assert!(delta_right_bottom.x < 0.0, "expected negative x pan, got {delta_right_bottom:?}");
        assert!(delta_right_bottom.y < 0.0, "expected negative y pan, got {delta_right_bottom:?}");

        let delta_left_top = compute_kb_scroll_delta(area, 30, 30, 2.0, Vec2::ZERO, 0, 0);
        assert!(delta_left_top.x > 0.0, "expected positive x pan, got {delta_left_top:?}");
        assert!(delta_left_top.y > 0.0, "expected positive y pan, got {delta_left_top:?}");

        // Center cell on default 9x9 board stays inside safe viewport.
        let delta_center = compute_kb_scroll_delta(area, 9, 9, 1.0, Vec2::ZERO, 4, 4);
        assert_eq!(delta_center, Vec2::ZERO);
    }
}
