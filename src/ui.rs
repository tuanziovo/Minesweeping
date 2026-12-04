use crate::audio::{AudioEngine, SoundEvent};
use crate::game::{ActiveRun, GameState};
use crate::models::{
    achievement_progress, fmt_ms, fmt_sec, ActionMode, ActiveOverlay, AppearanceMode,
    BoardConfig, Difficulty, GameMode, MetaData, NumberPaletteKind, Settings, ThemeState,
    ACHIEVEMENTS, CAMPAIGN_LEVELS,
};
use crate::renderer::{
    compute_board_geometry, draw_flag, render_game_board, render_replay_board,
    BoardViewState,
};
use crate::replay::ReplayPlayer;
use crate::storage;
use crate::theme::{active_hex, build_palette, hsl_to_color32, parse_hex, rgb_to_hex, Palette, THEME_PRESETS};
use egui::{
    Align, Color32, Rounding, FontData, FontDefinitions, FontFamily, Key, Layout, Pos2, Rect,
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

pub struct MinesweeperApp {
    pub settings: Settings,
    pub theme_state: ThemeState,
    pub meta: MetaData,
    pub game: GameState,
    pub view: BoardViewState,
    pub replay: ReplayPlayer,
    pub audio: AudioEngine,
    pub overlay: ActiveOverlay,
    pub stats_tab: StatsTab,
    pub hist_filter: HistoryFilter,
    pub confirm_reset_at: Option<Instant>,
    pub confirm_clear_hist_at: Option<Instant>,
    pub confirm_restart_at: Option<Instant>,
    pub last_area_size: Vec2,
    pub custom_hex_input: String,
    pub fonts_loaded: bool,
}

impl MinesweeperApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        load_cjk_fonts(&cc.egui_ctx);
        let settings = storage::load_settings();
        let theme_state = storage::load_theme();
        let meta = storage::load_meta();
        let game = GameState::new(&settings);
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
            audio: AudioEngine::new(),
            overlay: ActiveOverlay::Home,
            stats_tab: StatsTab::Summary,
            hist_filter: HistoryFilter::All,
            confirm_reset_at: None,
            confirm_clear_hist_at: None,
            confirm_restart_at: None,
            last_area_size: Vec2::new(360.0, 560.0),
            custom_hex_input,
            fonts_loaded: true,
        }
    }

    fn screen_dims(&self) -> (usize, usize) {
        let gap = 2.0_f32;
        let min_cell = if self.last_area_size.x < 640.0 { 32.0 } else { 36.0 };
        let cols = (((self.last_area_size.x - 16.0).max(160.0) + gap) / (min_cell + gap))
            .floor()
            .clamp(5.0, 100.0) as usize;
        let rows = (((self.last_area_size.y - 16.0).max(160.0) + gap) / (min_cell + gap))
            .floor()
            .clamp(5.0, 100.0) as usize;
        (rows, cols)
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
            | ActiveOverlay::Theme => {
                self.overlay = ActiveOverlay::Home;
            }
            ActiveOverlay::Settings => {
                storage::save_settings(&self.settings);
                self.overlay = ActiveOverlay::None;
                if !self.game.game_over && !self.game.first_click && !self.game.placing {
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
        visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.on_bg);
        visuals.widgets.hovered.bg_fill = pal.surface2;
        visuals.widgets.active.bg_fill = pal.primary_container;
        visuals.selection.bg_fill = pal.primary;
        visuals.selection.stroke = Stroke::new(1.0, pal.on_primary);
        visuals.override_text_color = Some(pal.on_bg);
        ctx.set_visuals(visuals);
    }

    fn draw_top_bar(&mut self, ui: &mut egui::Ui, pal: &Palette) {
        egui::Frame::none()
            .fill(pal.surface1)
            .inner_margin(egui::Margin::symmetric(12.0, 8.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let rem_mines = self.game.mines.saturating_sub(self.game.flag_count);
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(format!("💣 {}", rem_mines))
                                .strong()
                                .size(16.0)
                                .color(pal.boom),
                        );
                        ui.label(RichText::new("雷").size(10.0).color(pal.outline));
                    });

                    let ms = self.game.current_time_ms();
                    let sec = ms / 1000;
                    let cs = (ms % 1000) / 10;
                    let time_str = if self.game.first_click {
                        fmt_sec(sec)
                    } else {
                        format!("{}.{:02}", fmt_sec(sec), cs)
                    };
                    ui.vertical(|ui| {
                        ui.label(RichText::new(format!("⏱ {}", time_str)).strong().size(16.0));
                        ui.label(RichText::new("用时").size(10.0).color(pal.outline));
                    });

                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(format!("🚩 {}", self.game.flag_count))
                                .strong()
                                .size(16.0)
                                .color(pal.flag),
                        );
                        ui.label(RichText::new("旗").size(10.0).color(pal.outline));
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(RichText::new("⚙ 设置").size(14.0)).clicked() {
                            self.audio.play(SoundEvent::Tap, self.settings.sound_enabled);
                            if self.game.timer_running && !self.game.game_over {
                                self.game.stop_timer();
                            }
                            self.overlay = ActiveOverlay::Settings;
                        }
                        let restart_btn = egui::Button::new(
                            RichText::new("重开").color(pal.on_primary).strong().size(14.0),
                        )
                        .fill(pal.primary)
                        .rounding(Rounding::same(10.0));
                        if ui.add(restart_btn).clicked() {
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
                        if ui
                            .add_enabled(!self.game.placing, egui::Button::new("💡"))
                            .on_hover_text("提示 (H)")
                            .clicked()
                        {
                            self.game
                                .request_hint(&self.settings, &mut self.audio, &mut self.meta);
                        }
                        if ui
                            .add_enabled(self.game.can_undo(), egui::Button::new("↩"))
                            .on_hover_text("撤销 (Ctrl+Z)")
                            .clicked()
                        {
                            self.game
                                .perform_undo(&mut self.audio, self.settings.sound_enabled);
                        }
                    });
                });
            });
    }

    fn handle_board_input(
        &mut self,
        ui: &mut egui::Ui,
        resp: &egui::Response,
        step: f32,
        cs: f32,
        board_rect: Rect,
        now: Instant,
    ) {
        if self.overlay != ActiveOverlay::None || self.game.game_over || self.game.placing {
            return;
        }

        let (g_rows, g_cols) = (self.game.rows, self.game.cols);
        let hit_cell = |pos: Pos2| -> Option<(usize, usize)> {
            let lx = pos.x - board_rect.left();
            let ly = pos.y - board_rect.top();
            if lx < 0.0 || ly < 0.0 || lx >= board_rect.width() || ly >= board_rect.height() {
                return None;
            }
            let c = (lx / step).floor() as usize;
            let r = (ly / step).floor() as usize;
            if r >= g_rows || c >= g_cols {
                return None;
            }
            if lx - (c as f32) * step >= cs || ly - (r as f32) * step >= cs {
                return None;
            }
            Some((r, c))
        };

        // Wheel / pinch zoom
        let scroll_delta = ui.input(|i| i.raw_scroll_delta.y);
        let zoom_delta = ui.input(|i| i.zoom_delta());
        if zoom_delta != 1.0 && resp.hovered() {
            let ns = (self.view.scale * zoom_delta).clamp(0.5, 4.0);
            self.view.scale = ns;
        } else if scroll_delta.abs() > 0.1 && resp.hovered() {
            let factor = if scroll_delta > 0.0 { 1.12 } else { 0.9 };
            let ns = (self.view.scale * factor).clamp(0.5, 4.0);
            if let Some(pointer) = resp.hover_pos() {
                let ctr = resp.rect.center() + self.view.offset;
                let k = 1.0 - ns / self.view.scale;
                self.view.offset += (pointer - ctr) * k;
            }
            self.view.scale = ns;
        }

        if resp.double_clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                if hit_cell(pos).is_none() {
                    self.view.reset_view();
                }
            }
        }

        if resp.secondary_clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                if let Some((r, c)) = hit_cell(pos) {
                    let lx = (pos.x - board_rect.left()) / step;
                    let ly = (pos.y - board_rect.top()) / step;
                    self.game.push_replay_pos(lx as f64, ly as f64, false);
                    self.secondary_action(r, c);
                }
            }
        }

        if resp.middle_clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                if let Some((r, c)) = hit_cell(pos) {
                    self.game
                        .chord_reveal(r, c, &self.settings, &mut self.audio, &mut self.meta);
                }
            }
        }

        if resp.drag_started_by(egui::PointerButton::Primary) {
            self.view.press_pos = resp.interact_pointer_pos();
            self.view.press_started = Some(now);
            self.view.long_press_fired = false;
            self.view.dragging = false;
            if let Some(pos) = self.view.press_pos {
                if let Some((r, c)) = hit_cell(pos) {
                    let idx = r * self.game.cols + c;
                    if self.game.revealed[idx] && self.game.board[idx] > 0 {
                        self.view.chord_cell = Some((r, c));
                    } else {
                        self.view.press_cell = Some(idx);
                    }
                }
            }
        }

        if resp.dragged_by(egui::PointerButton::Primary) {
            let delta = resp.drag_delta();
            if delta.length() > 0.0 {
                if let (Some(p0), Some(cur)) = (self.view.press_pos, resp.interact_pointer_pos()) {
                    if (cur - p0).length() > 10.0 {
                        self.view.dragging = true;
                        self.view.press_cell = None;
                        self.view.chord_cell = None;
                    }
                }
                if self.view.dragging || self.view.press_cell.is_none() {
                    self.view.offset += delta;
                }
            }
        }

        // Long press detection
        if let (Some(idx), Some(t0)) = (self.view.press_cell, self.view.press_started) {
            if !self.view.long_press_fired
                && !self.view.dragging
                && now.duration_since(t0).as_millis() as u64 >= self.settings.long_press_delay_ms
            {
                self.view.long_press_fired = true;
                self.view.press_cell = None;
                let r = idx / self.game.cols;
                let c = idx % self.game.cols;
                if self.game.first_click {
                    self.game
                        .reveal_cell(r, c, &self.settings, &mut self.audio, &mut self.meta);
                } else {
                    self.secondary_action(r, c);
                }
            }
        }

        if resp.drag_stopped_by(egui::PointerButton::Primary) || resp.clicked_by(egui::PointerButton::Primary) {
            let was_dragging = self.view.dragging;
            let long_fired = self.view.long_press_fired;
            let chord = self.view.chord_cell.take();
            self.view.press_cell = None;
            self.view.press_started = None;
            self.view.dragging = false;
            self.view.long_press_fired = false;

            if !was_dragging && !long_fired {
                if let Some(pos) = resp.interact_pointer_pos() {
                    if let Some((r, c)) = hit_cell(pos) {
                        let lx = (pos.x - board_rect.left()) / step;
                        let ly = (pos.y - board_rect.top()) / step;
                        self.game.push_replay_pos(lx as f64, ly as f64, false);
                        self.game.kb_row = r as isize;
                        self.game.kb_col = c as isize;
                        if let Some((cr, cc)) = chord {
                            if (cr, cc) == (r, c) {
                                self.game.chord_reveal(
                                    r,
                                    c,
                                    &self.settings,
                                    &mut self.audio,
                                    &mut self.meta,
                                );
                            }
                        } else if self.game.first_click {
                            self.game
                                .reveal_cell(r, c, &self.settings, &mut self.audio, &mut self.meta);
                        } else {
                            let idx = r * self.game.cols + c;
                            if self.game.revealed[idx] && self.game.board[idx] > 0 {
                                self.game.chord_reveal(
                                    r,
                                    c,
                                    &self.settings,
                                    &mut self.audio,
                                    &mut self.meta,
                                );
                            } else {
                                self.primary_action(r, c);
                            }
                        }
                    }
                }
            }
        }
    }

    fn draw_overlay(&mut self, ctx: &egui::Context, pal: &Palette) {
        let screen = ctx.screen_rect();
        egui::Area::new(egui::Id::new("modal_backdrop"))
            .fixed_pos(screen.min)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                ui.painter().rect_filled(
                    screen,
                    Rounding::ZERO,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 145),
                );
            });

        match self.overlay {
            ActiveOverlay::Home => self.draw_home(ctx, pal),
            ActiveOverlay::Settings => self.draw_settings(ctx, pal),
            ActiveOverlay::EndModal => self.draw_end_modal(ctx, pal),
            ActiveOverlay::Stats => self.draw_stats(ctx, pal),
            ActiveOverlay::Achievements => self.draw_achievements(ctx, pal),
            ActiveOverlay::Campaign => self.draw_campaign(ctx, pal),
            ActiveOverlay::Theme => self.draw_theme_page(ctx, pal),
            ActiveOverlay::Replay => self.draw_replay_page(ctx, pal),
            ActiveOverlay::BackConfirm => self.draw_back_confirm(ctx, pal),
            ActiveOverlay::None => {}
        }
    }

    fn draw_home(&mut self, ctx: &egui::Context, pal: &Palette) {
        egui::Window::new("扫雷主页")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(ctx.screen_rect().width().min(420.0) - 24.0, ctx.screen_rect().height().min(640.0) - 32.0))
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(pal.surface1)
                    .rounding(Rounding::same(24.0))
                    .inner_margin(egui::Margin::same(20.0)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.add_space(4.0);
                        ui.label(RichText::new("扫雷").size(30.0).strong().color(pal.primary));
                        ui.label(RichText::new("Rust 原生引擎 · 零 HTML").size(12.0).color(pal.outline));
                        ui.add_space(12.0);
                    });

                    if self.game.can_continue() {
                        let btn = egui::Button::new(
                            RichText::new("▶ 继续当前游戏").size(16.0).strong().color(pal.on_primary),
                        )
                        .fill(pal.primary)
                        .min_size(Vec2::new(ui.available_width(), 44.0))
                        .rounding(Rounding::same(14.0));
                        if ui.add(btn).clicked() {
                            self.audio.play(SoundEvent::Tap, self.settings.sound_enabled);
                            self.overlay = ActiveOverlay::None;
                            self.game.start_timer();
                        }
                        ui.add_space(10.0);
                    }

                    ui.label(RichText::new("难度").size(13.0).color(pal.outline));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 16.0) / 3.0;
                        for (d, lbl) in [
                            (Difficulty::Easy, "简单"),
                            (Difficulty::Medium, "中等"),
                            (Difficulty::Hard, "困难"),
                        ] {
                            let active = self.settings.difficulty == d;
                            let btn = egui::Button::new(
                                RichText::new(lbl).color(if active { pal.on_primary } else { pal.on_bg }),
                            )
                            .fill(if active { pal.primary } else { pal.surface2 })
                            .min_size(Vec2::new(w, 36.0))
                            .rounding(Rounding::same(10.0));
                            if ui.add(btn).clicked() {
                                self.audio.play(SoundEvent::Select, self.settings.sound_enabled);
                                self.settings.difficulty = d;
                                storage::save_settings(&self.settings);
                            }
                        }
                    });
                    let cfg = GameState::config_for(self.settings.difficulty, &self.settings, self.screen_dims());
                    let hint_txt = if self.settings.difficulty == Difficulty::Screen {
                        "按屏幕尺寸自适应".to_string()
                    } else {
                        format!("{}×{} · {} 雷", cfg.rows, cfg.cols, cfg.mines)
                    };
                    ui.label(RichText::new(hint_txt).size(12.0).color(pal.outline));

                    ui.add_space(12.0);
                    ui.label(RichText::new("玩法").size(13.0).color(pal.outline));
                    ui.add_space(6.0);

                    let modes = [
                        ("经典模式", "传统随机布雷", 0),
                        ("无猜模式", "纯逻辑可解棋盘", 1),
                        ("自定义棋盘", "自由设置行列与雷数", 2),
                        ("每日挑战", "每日固定种子 16×16", 3),
                        ("战役闯关", "8 关渐进挑战", 4),
                    ];
                    for (title, sub, kind) in modes {
                        let card = egui::Button::new(
                            RichText::new(format!("{}  —  {}", title, sub)).size(15.0),
                        )
                        .fill(pal.surface2)
                        .min_size(Vec2::new(ui.available_width(), 44.0))
                        .rounding(Rounding::same(12.0));
                        if ui.add(card).clicked() {
                            self.audio.play(SoundEvent::Tap, self.settings.sound_enabled);
                            match kind {
                                0 => {
                                    self.settings.mode = GameMode::Traditional;
                                    storage::save_settings(&self.settings);
                                    self.overlay = ActiveOverlay::None;
                                    self.start_new_game(self.settings.difficulty, GameMode::Traditional, None);
                                }
                                1 => {
                                    self.settings.mode = GameMode::NoGuess;
                                    storage::save_settings(&self.settings);
                                    self.overlay = ActiveOverlay::None;
                                    self.start_new_game(self.settings.difficulty, GameMode::NoGuess, None);
                                }
                                2 => {
                                    self.settings.difficulty = Difficulty::Custom;
                                    self.overlay = ActiveOverlay::Settings;
                                }
                                3 => {
                                    self.overlay = ActiveOverlay::None;
                                    self.game.start_daily(&self.settings, &self.meta, &mut self.audio);
                                    self.view.reset_view();
                                }
                                _ => {
                                    self.overlay = ActiveOverlay::Campaign;
                                }
                            }
                        }
                        ui.add_space(4.0);
                    }

                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        let w = (ui.available_width() - 24.0) / 4.0;
                        for (lbl, target) in [
                            ("📊 战绩", ActiveOverlay::Stats),
                            ("🏆 成就", ActiveOverlay::Achievements),
                            ("🎨 主题", ActiveOverlay::Theme),
                            ("⚙ 设置", ActiveOverlay::Settings),
                        ] {
                            let btn = egui::Button::new(RichText::new(lbl).size(13.0))
                                .fill(pal.surface2)
                                .min_size(Vec2::new(w, 40.0))
                                .rounding(Rounding::same(10.0));
                            if ui.add(btn).clicked() {
                                self.audio.play(SoundEvent::Tap, self.settings.sound_enabled);
                                self.overlay = target;
                            }
                        }
                    });
                });
            });
    }

    fn draw_settings(&mut self, ctx: &egui::Context, pal: &Palette) {
        egui::Window::new("设置")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(ctx.screen_rect().width().min(420.0) - 24.0, ctx.screen_rect().height().min(640.0) - 32.0))
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(pal.surface1)
                    .rounding(Rounding::same(24.0))
                    .inner_margin(egui::Margin::same(18.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("设置").size(20.0).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("✕").clicked() {
                            self.step_back();
                        }
                    });
                });
                ui.add_space(8.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if ui
                        .add(
                            egui::Button::new("🏠 返回主页")
                                .min_size(Vec2::new(ui.available_width(), 36.0)),
                        )
                        .clicked()
                    {
                        self.game.stop_timer();
                        self.overlay = ActiveOverlay::Home;
                    }
                    ui.add_space(10.0);

                    ui.label(RichText::new("难度").strong().color(pal.primary));
                    for (d, desc) in [
                        (Difficulty::Easy, "简单  9×9 · 10 雷"),
                        (Difficulty::Medium, "中等  16×16 · 40 雷"),
                        (Difficulty::Hard, "困难  16×30 · 99 雷"),
                        (Difficulty::Custom, "自定义  手动设置"),
                        (Difficulty::Screen, "屏幕  按屏幕自适应"),
                    ] {
                        let active = self.settings.difficulty == d;
                        if ui
                            .selectable_label(active, desc)
                            .clicked()
                        {
                            self.settings.difficulty = d;
                            storage::save_settings(&self.settings);
                        }
                    }

                    if self.settings.difficulty == Difficulty::Custom {
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label("行:");
                            ui.add(egui::DragValue::new(&mut self.settings.custom_rows).range(5..=100));
                            ui.label("列:");
                            ui.add(egui::DragValue::new(&mut self.settings.custom_cols).range(5..=100));
                            let max_m = (self.settings.custom_rows * self.settings.custom_cols).saturating_sub(9).max(1);
                            ui.label("雷:");
                            ui.add(egui::DragValue::new(&mut self.settings.custom_mines).range(1..=max_m));
                        });
                        if ui.button("应用并重开").clicked() {
                            let cfg = BoardConfig::sanitize(
                                self.settings.custom_rows,
                                self.settings.custom_cols,
                                self.settings.custom_mines,
                            );
                            self.settings.custom_rows = cfg.rows;
                            self.settings.custom_cols = cfg.cols;
                            self.settings.custom_mines = cfg.mines;
                            storage::save_settings(&self.settings);
                            self.overlay = ActiveOverlay::None;
                            self.start_new_game(Difficulty::Custom, self.settings.mode, None);
                        }
                    }

                    ui.add_space(10.0);
                    ui.label(RichText::new("规则").strong().color(pal.primary));
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(self.settings.mode == GameMode::Traditional, "传统")
                            .clicked()
                        {
                            self.settings.mode = GameMode::Traditional;
                            storage::save_settings(&self.settings);
                        }
                        if ui
                            .selectable_label(self.settings.mode == GameMode::NoGuess, "无猜")
                            .clicked()
                        {
                            self.settings.mode = GameMode::NoGuess;
                            storage::save_settings(&self.settings);
                        }
                    });
                    ui.add(
                        egui::Slider::new(&mut self.settings.long_press_delay_ms, 100..=1000)
                            .step_by(50.0)
                            .text("长按触发时间 (ms)"),
                    );
                    if self.settings.mode == GameMode::NoGuess {
                        ui.add(
                            egui::Slider::new(&mut self.settings.noguess_time_seconds, 0.5..=30.0)
                                .step_by(0.5)
                                .text("生成时限 (秒)"),
                        );
                    }

                    ui.add_space(10.0);
                    ui.label(RichText::new("偏好").strong().color(pal.primary));
                    if ui.button("🎨 打开主题与配色").clicked() {
                        self.overlay = ActiveOverlay::Theme;
                    }
                    let mut dark_on = self.theme_state.appearance == AppearanceMode::Dark;
                    if ui.checkbox(&mut dark_on, "深色模式").changed() {
                        self.theme_state.appearance = if dark_on {
                            AppearanceMode::Dark
                        } else {
                            AppearanceMode::Light
                        };
                        storage::save_theme(&self.theme_state);
                    }
                    if ui
                        .checkbox(&mut self.settings.sound_enabled, "音效与震动反馈")
                        .changed()
                    {
                        storage::save_settings(&self.settings);
                    }
                    if ui
                        .checkbox(&mut self.settings.question_mark_enabled, "问号标记")
                        .changed()
                    {
                        storage::save_settings(&self.settings);
                    }

                    ui.add_space(10.0);
                    ui.label(RichText::new("操作").strong().color(pal.primary));
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_label(self.settings.action_mode == ActionMode::Normal, "左开右标")
                            .clicked()
                        {
                            self.settings.action_mode = ActionMode::Normal;
                            storage::save_settings(&self.settings);
                        }
                        if ui
                            .selectable_label(self.settings.action_mode == ActionMode::Swap, "右开左标")
                            .clicked()
                        {
                            self.settings.action_mode = ActionMode::Swap;
                            storage::save_settings(&self.settings);
                        }
                    });

                    ui.add_space(14.0);
                    let reset_lbl = if self
                        .confirm_reset_at
                        .map_or(false, |t| t.elapsed() < Duration::from_secs(3))
                    {
                        "再点一次确认重置"
                    } else {
                        "重置所有设置"
                    };
                    if ui
                        .add(
                            egui::Button::new(RichText::new(reset_lbl).color(pal.error))
                                .min_size(Vec2::new(ui.available_width(), 36.0)),
                        )
                        .clicked()
                    {
                        if self
                            .confirm_reset_at
                            .map_or(false, |t| t.elapsed() < Duration::from_secs(3))
                        {
                            self.confirm_reset_at = None;
                            storage::remove_settings_and_theme();
                            self.settings = Settings::default();
                            self.theme_state = ThemeState::default();
                            self.overlay = ActiveOverlay::None;
                            self.game.show_toast("已重置所有设置", 1800);
                        } else {
                            self.confirm_reset_at = Some(Instant::now());
                        }
                    }
                });
            });
    }

    fn draw_end_modal(&mut self, ctx: &egui::Context, pal: &Palette) {
        let Some(s) = self.game.settlement.clone() else {
            self.overlay = ActiveOverlay::None;
            return;
        };
        egui::Window::new("结算")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(ctx.screen_rect().width().min(360.0) - 24.0, 380.0))
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(pal.surface2)
                    .rounding(Rounding::same(24.0))
                    .inner_margin(egui::Margin::same(20.0)),
            )
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    let icon = if s.win { "✓ 通关" } else { "💣 踩雷" };
                    let col = if s.win { pal.primary } else { pal.error };
                    ui.label(RichText::new(icon).size(26.0).strong().color(col));
                    if s.cheated {
                        ui.label(RichText::new("本局使用了辅助，不计成绩").size(13.0).color(pal.warn));
                    } else if s.win && s.new_record {
                        ui.label(RichText::new("★ 新纪录！").size(14.0).strong().color(pal.primary));
                    }
                    ui.add_space(10.0);

                    let ms = self.game.time_ms;
                    let bv3s = if ms > 0 {
                        format!("{:.2}", self.game.bv3 as f64 / (ms as f64 / 1000.0))
                    } else {
                        "0.00".to_string()
                    };
                    let ioe = if self.game.useful_clicks > 0 {
                        format!("{:.2}", self.game.bv3 as f64 / self.game.useful_clicks as f64)
                    } else {
                        "0.00".to_string()
                    };
                    ui.label(format!("用时: {}   |   插旗: {}   |   有效点击: {}", fmt_ms(ms), self.game.flag_count, self.game.useful_clicks));
                    ui.label(
                        RichText::new(format!(
                            "3BV: {}   |   3BV/s: {}   |   IOE: {}   |   提示: {}次",
                            self.game.bv3, bv3s, ioe, self.game.hints_used
                        ))
                        .size(12.0)
                        .color(pal.outline),
                    );
                    ui.add_space(16.0);

                    let btn = egui::Button::new(RichText::new("再来一局").color(pal.on_primary).strong())
                        .fill(pal.primary)
                        .min_size(Vec2::new(ui.available_width(), 40.0))
                        .rounding(Rounding::same(12.0));
                    if ui.add(btn).clicked() {
                        self.overlay = ActiveOverlay::None;
                        self.start_new_game(self.game.difficulty, self.game.mode, None);
                    }
                    ui.add_space(6.0);
                    if ui
                        .add_enabled(
                            self.game.can_undo(),
                            egui::Button::new("撤销最后一步").min_size(Vec2::new(ui.available_width(), 36.0)),
                        )
                        .clicked()
                    {
                        self.game
                            .perform_undo(&mut self.audio, self.settings.sound_enabled);
                        if !self.game.game_over {
                            self.overlay = ActiveOverlay::None;
                        }
                    }
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        let hw = (ui.available_width() - 8.0) / 2.0;
                        if ui
                            .add(egui::Button::new("主页").min_size(Vec2::new(hw, 34.0)))
                            .clicked()
                        {
                            self.overlay = ActiveOverlay::Home;
                        }
                        if ui
                            .add(egui::Button::new("关闭").min_size(Vec2::new(hw, 34.0)))
                            .clicked()
                        {
                            self.overlay = ActiveOverlay::None;
                        }
                    });
                });
            });
    }

    fn draw_stats(&mut self, ctx: &egui::Context, pal: &Palette) {
        egui::Window::new("战绩")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(ctx.screen_rect().width().min(420.0) - 24.0, ctx.screen_rect().height().min(640.0) - 32.0))
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(pal.surface1)
                    .rounding(Rounding::same(24.0))
                    .inner_margin(egui::Margin::same(18.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("←").clicked() {
                        self.overlay = ActiveOverlay::Home;
                    }
                    ui.label(RichText::new("战绩").size(20.0).strong());
                });
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.stats_tab, StatsTab::Summary, "统计");
                    ui.selectable_value(&mut self.stats_tab, StatsTab::History, "历史");
                });
                ui.add_space(8.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    if self.stats_tab == StatsTab::Summary {
                        for (title, mp, bs) in [
                            ("传统模式", &self.meta.mp_t, &self.meta.best),
                            ("无猜模式", &self.meta.mp_n, &self.meta.best_ng),
                        ] {
                            egui::Frame::none()
                                .fill(pal.surface2)
                                .rounding(Rounding::same(14.0))
                                .inner_margin(egui::Margin::same(12.0))
                                .show(ui, |ui| {
                                    ui.label(RichText::new(title).strong().size(16.0));
                                    let rate = if mp.played > 0 {
                                        (100 * mp.wins) / mp.played
                                    } else {
                                        0
                                    };
                                    ui.label(format!("{} 局 · 赢 {} 局 · 胜率 {}%", mp.played, mp.wins, rate));
                                    ui.add_space(6.0);
                                    for (k, lbl) in [("easy", "简单最佳"), ("medium", "中等最佳"), ("hard", "困难最佳")] {
                                        let val = bs.get(k).map_or("—".to_string(), |&v| fmt_ms(v));
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(lbl).color(pal.outline));
                                            ui.label(RichText::new(val).strong());
                                        });
                                    }
                                });
                            ui.add_space(8.0);
                        }
                    } else {
                        ui.horizontal(|ui| {
                            ui.selectable_value(&mut self.hist_filter, HistoryFilter::All, "全部");
                            ui.selectable_value(&mut self.hist_filter, HistoryFilter::Traditional, "传统");
                            ui.selectable_value(&mut self.hist_filter, HistoryFilter::NoGuess, "无猜");
                        });
                        ui.add_space(6.0);
                        let mut open_replay: Option<(usize, usize, crate::models::ReplayData)> = None;
                        for e in self.meta.hist.iter().take(100) {
                            match self.hist_filter {
                                HistoryFilter::Traditional if e.m != "t" => continue,
                                HistoryFilter::NoGuess if e.m != "n" => continue,
                                _ => {}
                            }
                            egui::Frame::none()
                                .fill(pal.surface2)
                                .rounding(Rounding::same(10.0))
                                .inner_margin(egui::Margin::same(8.0))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let badge = if e.w { "胜" } else { "负" };
                                        let col = if e.w { pal.primary } else { pal.error };
                                        ui.label(RichText::new(badge).strong().color(col));
                                        let mode_str = if e.m == "n" { "无猜" } else { "传统" };
                                        ui.label(format!("{} {}×{} · {}", e.d.display_name(), e.r, e.c, mode_str));
                                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                            if let Some(ref rp) = e.rp {
                                                if ui.button("▶ 回放").clicked() {
                                                    open_replay = Some((e.r, e.c, rp.clone()));
                                                }
                                            }
                                            ui.label(fmt_ms(e.ms));
                                        });
                                    });
                                });
                            ui.add_space(4.0);
                        }
                        if let Some((r, c, rp)) = open_replay {
                            if self.replay.open(r, c, &rp) {
                                self.overlay = ActiveOverlay::Replay;
                            }
                        }
                        if !self.meta.hist.is_empty() {
                            let lbl = if self
                                .confirm_clear_hist_at
                                .map_or(false, |t| t.elapsed() < Duration::from_millis(2500))
                            {
                                "再点一次确认清空"
                            } else {
                                "清空历史"
                            };
                            if ui.button(lbl).clicked() {
                                if self
                                    .confirm_clear_hist_at
                                    .map_or(false, |t| t.elapsed() < Duration::from_millis(2500))
                                {
                                    self.confirm_clear_hist_at = None;
                                    self.meta.hist.clear();
                                    storage::save_meta(&self.meta);
                                } else {
                                    self.confirm_clear_hist_at = Some(Instant::now());
                                }
                            }
                        }
                    }
                });
            });
    }

    fn draw_achievements(&mut self, ctx: &egui::Context, pal: &Palette) {
        egui::Window::new("成就")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(ctx.screen_rect().width().min(420.0) - 24.0, ctx.screen_rect().height().min(640.0) - 32.0))
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(pal.surface1)
                    .rounding(Rounding::same(24.0))
                    .inner_margin(egui::Margin::same(18.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("←").clicked() {
                        self.overlay = ActiveOverlay::Home;
                    }
                    ui.label(RichText::new("成就").size(20.0).strong());
                });
                let unlocked = ACHIEVEMENTS
                    .iter()
                    .filter(|a| self.meta.ach.contains_key(a.name))
                    .count();
                ui.label(
                    RichText::new(format!(
                        "已解锁 {} / {}，共 {} 局，赢 {} 局",
                        unlocked,
                        ACHIEVEMENTS.len(),
                        self.meta.played,
                        self.meta.wins
                    ))
                    .size(13.0)
                    .color(pal.outline),
                );
                ui.add_space(8.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (i, def) in ACHIEVEMENTS.iter().enumerate() {
                        let ok = self.meta.ach.contains_key(def.name);
                        let (_, cur) = achievement_progress(i, &self.meta);
                        egui::Frame::none()
                            .fill(pal.surface2)
                            .rounding(Rounding::same(12.0))
                            .inner_margin(egui::Margin::same(10.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(if ok { "🏆" } else { "🔒" }).size(20.0));
                                    ui.vertical(|ui| {
                                        ui.label(RichText::new(def.name).strong());
                                        ui.label(RichText::new(def.desc).size(12.0).color(pal.outline));
                                        if !ok {
                                            if let Some(target) = def.target {
                                                let prog = (cur as f32 / target as f32).clamp(0.0, 1.0);
                                                ui.add(egui::ProgressBar::new(prog).text(format!("{}/{}", cur.min(target), target)));
                                            }
                                        }
                                    });
                                });
                            });
                        ui.add_space(6.0);
                    }
                });
            });
    }

    fn draw_campaign(&mut self, ctx: &egui::Context, pal: &Palette) {
        egui::Window::new("战役闯关")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(ctx.screen_rect().width().min(420.0) - 24.0, 480.0))
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(pal.surface1)
                    .rounding(Rounding::same(24.0))
                    .inner_margin(egui::Margin::same(18.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("←").clicked() {
                        self.overlay = ActiveOverlay::Home;
                    }
                    ui.label(RichText::new("战役闯关").size(20.0).strong());
                });
                ui.label(
                    RichText::new(format!(
                        "已通过 {} / {} 关，用了提示的对局不计入",
                        self.meta.camp,
                        CAMPAIGN_LEVELS.len()
                    ))
                    .size(13.0)
                    .color(pal.outline),
                );
                ui.add_space(10.0);
                for (i, &(r, c, _, ng)) in CAMPAIGN_LEVELS.iter().enumerate() {
                    let locked = i > self.meta.camp;
                    let done = i < self.meta.camp;
                    let tag = if done {
                        "✓ 已通关"
                    } else if i == self.meta.camp {
                        "▶ 当前关卡"
                    } else {
                        "🔒 未解锁"
                    };
                    let lbl = format!(
                        "第 {} 关   {}×{}{}   {}",
                        i + 1,
                        r,
                        c,
                        if ng { " 无猜" } else { "" },
                        tag
                    );
                    if ui
                        .add_enabled(
                            !locked,
                            egui::Button::new(lbl)
                                .min_size(Vec2::new(ui.available_width(), 40.0))
                                .fill(if i == self.meta.camp {
                                    pal.primary_container
                                } else {
                                    pal.surface2
                                }),
                        )
                        .clicked()
                    {
                        self.overlay = ActiveOverlay::None;
                        self.game
                            .start_campaign_level(i, &self.settings, &mut self.audio);
                        self.view.reset_view();
                    }
                    ui.add_space(4.0);
                }
            });
    }

    fn draw_theme_page(&mut self, ctx: &egui::Context, pal: &Palette) {
        egui::Window::new("主题")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(ctx.screen_rect().width().min(420.0) - 24.0, ctx.screen_rect().height().min(640.0) - 32.0))
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(pal.surface1)
                    .rounding(Rounding::same(24.0))
                    .inner_margin(egui::Margin::same(18.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("←").clicked() {
                        self.overlay = ActiveOverlay::Home;
                    }
                    ui.label(RichText::new("主题与配色").size(20.0).strong());
                });
                ui.add_space(8.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    // 3x3 Live Preview
                    egui::Frame::none()
                        .fill(pal.surface0)
                        .rounding(Rounding::same(12.0))
                        .inner_margin(egui::Margin::same(10.0))
                        .show(ui, |ui| {
                            let (rect, _) = ui.allocate_exact_size(Vec2::new(112.0, 112.0), Sense::hover());
                            let painter = ui.painter_at(rect);
                            let cells = ["1", "2", "F", "?", "3", "?", "?", "?", "?"];
                            for (idx, val) in cells.iter().enumerate() {
                                let r = idx / 3;
                                let c = idx % 3;
                                let cr = Rect::from_min_size(
                                    Pos2::new(rect.left() + c as f32 * 38.0, rect.top() + r as f32 * 38.0),
                                    Vec2::splat(34.0),
                                );
                                match *val {
                                    "?" => {
                                        painter.rect_filled(cr, Rounding::same(6.0), pal.hidden);
                                    }
                                    "F" => {
                                        painter.rect_filled(cr, Rounding::same(6.0), pal.flagged_bg);
                                        draw_flag(&painter, cr.center(), 20.0, pal.flag, 1.0, 0.0, 1.0);
                                    }
                                    n => {
                                        let num: usize = n.parse().unwrap_or(1);
                                        painter.rect_filled(cr, Rounding::same(6.0), pal.open);
                                        painter.text(
                                            cr.center(),
                                            egui::Align2::CENTER_CENTER,
                                            n,
                                            egui::FontId::proportional(18.0),
                                            pal.numbers[num],
                                        );
                                    }
                                }
                            }
                        });

                    ui.add_space(8.0);
                    ui.label(RichText::new("外观").strong());
                    ui.horizontal(|ui| {
                        for (m, lbl) in [
                            (AppearanceMode::Auto, "跟随系统"),
                            (AppearanceMode::Light, "浅色"),
                            (AppearanceMode::Dark, "深色"),
                        ] {
                            if ui
                                .selectable_label(self.theme_state.appearance == m, lbl)
                                .clicked()
                            {
                                self.theme_state.appearance = m;
                                storage::save_theme(&self.theme_state);
                            }
                        }
                    });

                    ui.add_space(8.0);
                    ui.label(RichText::new("配色预设").strong());
                    ui.horizontal_wrapped(|ui| {
                        for &(id, name, hex) in &THEME_PRESETS {
                            let active = self.theme_state.custom_hex.is_none() && self.theme_state.preset == id;
                            let [r, g, b] = parse_hex(hex).unwrap_or([103, 80, 164]);
                            let swatch = Color32::from_rgb(r, g, b);
                            let btn = egui::Button::new(RichText::new(name).color(Color32::WHITE))
                                .fill(swatch)
                                .stroke(if active {
                                    Stroke::new(2.5, pal.on_bg)
                                } else {
                                    Stroke::NONE
                                });
                            if ui.add(btn).clicked() {
                                self.theme_state.preset = id.to_string();
                                self.theme_state.custom_hex = None;
                                storage::save_theme(&self.theme_state);
                            }
                        }
                    });

                    ui.add_space(8.0);
                    ui.label(RichText::new("自定义主色").strong());
                    ui.horizontal(|ui| {
                        let resp = ui.text_edit_singleline(&mut self.custom_hex_input);
                        if resp.changed() {
                            if let Some(rgb) = parse_hex(&self.custom_hex_input) {
                                self.theme_state.custom_hex = Some(rgb_to_hex(rgb));
                                storage::save_theme(&self.theme_state);
                            }
                        }
                        if ui.button("随机一个").clicked() {
                            let h = rand::random::<f32>() * 360.0;
                            let s = 55.0 + rand::random::<f32>() * 30.0;
                            let c = hsl_to_color32(h, s, 45.0);
                            let hex = rgb_to_hex([c.r(), c.g(), c.b()]);
                            self.custom_hex_input = hex.clone();
                            self.theme_state.custom_hex = Some(hex);
                            storage::save_theme(&self.theme_state);
                        }
                    });

                    if ui
                        .checkbox(&mut self.theme_state.amoled, "纯黑背景（OLED 更省电）")
                        .changed()
                    {
                        storage::save_theme(&self.theme_state);
                    }

                    ui.add_space(6.0);
                    ui.label(RichText::new("数字配色").strong());
                    ui.horizontal(|ui| {
                        for (k, lbl) in [
                            (NumberPaletteKind::Classic, "经典"),
                            (NumberPaletteKind::Colorblind, "色盲友好"),
                            (NumberPaletteKind::HighContrast, "高对比"),
                        ] {
                            if ui.selectable_label(self.theme_state.nums == k, lbl).clicked() {
                                self.theme_state.nums = k;
                                storage::save_theme(&self.theme_state);
                            }
                        }
                    });

                    ui.add_space(12.0);
                    if ui
                        .add(
                            egui::Button::new("恢复默认主题")
                                .min_size(Vec2::new(ui.available_width(), 36.0)),
                        )
                        .clicked()
                    {
                        self.theme_state = ThemeState::default();
                        self.custom_hex_input = active_hex(&self.theme_state).to_string();
                        storage::save_theme(&self.theme_state);
                    }
                });
            });
    }

    fn draw_replay_page(&mut self, ctx: &egui::Context, pal: &Palette) {
        self.replay.tick();
        egui::Window::new("对局回放")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(ctx.screen_rect().width().min(480.0) - 16.0, ctx.screen_rect().height().min(680.0) - 24.0))
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(pal.surface1)
                    .rounding(Rounding::same(20.0))
                    .inner_margin(egui::Margin::same(14.0)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("← 返回").clicked() {
                        self.step_back();
                    }
                    let fl = self.replay.flag_count();
                    let rem = self.replay.mine_total.saturating_sub(fl);
                    ui.label(format!("💣 {}  |  🚩 {}  |  ⏱ {}", rem, fl, fmt_ms(self.replay.playhead_ms as u64)));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("重置视角").clicked() {
                            self.replay.scale = 1.0;
                            self.replay.offset = Vec2::ZERO;
                        }
                    });
                });

                let avail = Vec2::new(ui.available_width(), (ui.available_height() - 105.0).max(160.0));
                let (rect, resp) = ui.allocate_exact_size(avail, Sense::click_and_drag());
                if resp.dragged() {
                    self.replay.offset += resp.drag_delta();
                }
                let scroll = ui.input(|i| i.raw_scroll_delta.y);
                if scroll.abs() > 0.1 && resp.hovered() {
                    let f = if scroll > 0.0 { 1.14 } else { 0.88 };
                    self.replay.scale = (self.replay.scale * f).clamp(0.5, 5.0);
                }
                if resp.double_clicked() {
                    self.replay.scale = 1.0;
                    self.replay.offset = Vec2::ZERO;
                }
                let (_, repaint) = render_replay_board(ui, rect, &self.replay, pal, Instant::now());
                if repaint {
                    ctx.request_repaint();
                }

                let max_step = self.replay.steps_actions.len().saturating_sub(1);
                let cur_step = (self.replay.shown.max(0) as usize).min(max_step);
                let act_name = self
                    .replay
                    .steps_actions
                    .get(cur_step)
                    .map_or("操作", |s| s.as_str());
                ui.label(format!("{} / {} 步 · {}", cur_step, max_step, act_name));
                let mut slider_val = cur_step;
                if ui
                    .add(egui::Slider::new(&mut slider_val, 0..=max_step).show_value(false))
                    .changed()
                {
                    self.replay.seek(slider_val);
                }
                ui.horizontal(|ui| {
                    if ui.add_enabled(cur_step > 0, egui::Button::new("⏮")).clicked() {
                        self.replay.seek(cur_step.saturating_sub(1));
                    }
                    let play_lbl = if self.replay.playing { "⏸ 暂停" } else { "▶ 播放" };
                    if ui.button(play_lbl).clicked() {
                        self.replay.toggle_play();
                    }
                    if ui
                        .add_enabled(cur_step < max_step, egui::Button::new("⏭"))
                        .clicked()
                    {
                        self.replay.seek(cur_step + 1);
                    }
                    if ui.button(format!("{}×", self.replay.speed)).clicked() {
                        let speeds = [1.0, 2.0, 4.0, 0.5];
                        let idx = speeds
                            .iter()
                            .position(|&s| (s - self.replay.speed).abs() < 0.01)
                            .unwrap_or(0);
                        self.replay.speed = speeds[(idx + 1) % speeds.len()];
                    }
                });
            });
    }

    fn draw_back_confirm(&mut self, ctx: &egui::Context, pal: &Palette) {
        egui::Window::new("返回主页确认")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size(Vec2::new(280.0, 140.0))
            .frame(
                egui::Frame::window(&ctx.style())
                    .fill(pal.surface3)
                    .rounding(Rounding::same(20.0))
                    .inner_margin(egui::Margin::same(18.0)),
            )
            .show(ctx, |ui| {
                ui.label(RichText::new("返回主页吗？").size(18.0).strong());
                ui.label(RichText::new("当前对局会保留。").size(13.0).color(pal.outline));
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("是").color(pal.on_primary))
                                    .fill(pal.primary),
                            )
                            .clicked()
                        {
                            self.overlay = ActiveOverlay::Home;
                        }
                        if ui.button("否").clicked() {
                            self.overlay = ActiveOverlay::None;
                            self.game.start_timer();
                        }
                    });
                });
            });
    }
}

impl eframe::App for MinesweeperApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        let system_dark = ctx.style().visuals.dark_mode;
        let pal = build_palette(&self.theme_state, system_dark);
        self.apply_egui_visuals(ctx, &pal);

        self.game
            .poll_pending_gen(&self.settings, &mut self.audio, &mut self.meta);
        if let Some(at) = self.game.pending_modal_at {
            if now >= at {
                self.game.pending_modal_at = None;
                self.overlay = ActiveOverlay::EndModal;
            } else {
                ctx.request_repaint_after(Duration::from_millis(16));
            }
        }
        if let Some((_, Some(exp))) = self.game.toast_msg {
            if now >= exp {
                self.game.toast_msg = None;
            }
        }

        self.handle_keyboard(ctx);

        egui::TopBottomPanel::top("top_bar")
            .frame(egui::Frame::none())
            .show(ctx, |ui| {
                self.draw_top_bar(ui, &pal);
                if let Some(ref warn) = self.game.warning_msg.clone() {
                    egui::Frame::none()
                        .fill(pal.warn_soft)
                        .inner_margin(egui::Margin::symmetric(12.0, 6.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(warn).size(12.0));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.button("✕").clicked() {
                                        self.game.warning_msg = None;
                                    }
                                });
                            });
                        });
                }
            });

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal.bg))
            .show(ctx, |ui| {
                let area = ui.available_rect_before_wrap();
                self.last_area_size = area.size();
                let resp = ui.allocate_rect(area, Sense::click_and_drag());

                let hover_idx = if self.overlay == ActiveOverlay::None {
                    resp.hover_pos().and_then(|pos| {
                        let (cs, step, br) = compute_board_geometry(
                            area,
                            self.game.rows,
                            self.game.cols,
                            self.view.scale,
                            self.view.offset,
                        );
                        let lx = pos.x - br.left();
                        let ly = pos.y - br.top();
                        if lx < 0.0 || ly < 0.0 || lx >= br.width() || ly >= br.height() {
                            return None;
                        }
                        let c = (lx / step).floor() as usize;
                        let r = (ly / step).floor() as usize;
                        if r < self.game.rows
                            && c < self.game.cols
                            && lx - (c as f32) * step < cs
                            && ly - (r as f32) * step < cs
                        {
                            Some(r * self.game.cols + c)
                        } else {
                            None
                        }
                    })
                } else {
                    None
                };

                let (cs, step, board_rect, anim_repaint) =
                    render_game_board(ui, area, &self.game, &self.view, &pal, hover_idx, now);

                self.handle_board_input(ui, &resp, step, cs, board_rect, now);

                if anim_repaint || self.game.timer_running || self.game.placing {
                    ctx.request_repaint_after(Duration::from_millis(16));
                }
            });

        if self.overlay != ActiveOverlay::None {
            self.draw_overlay(ctx, &pal);
        }

        if let Some((ref msg, _)) = self.game.toast_msg {
            let screen = ctx.screen_rect();
            egui::Area::new(egui::Id::new("toast"))
                .anchor(egui::Align2::CENTER_BOTTOM, Vec2::new(0.0, -28.0))
                .order(egui::Order::Tooltip)
                .show(ctx, |ui| {
                    let max_w = (screen.width() - 32.0).max(160.0);
                    egui::Frame::none()
                        .fill(pal.surface3)
                        .rounding(Rounding::same(16.0))
                        .inner_margin(egui::Margin::symmetric(16.0, 10.0))
                        .stroke(Stroke::new(1.0, pal.outline_variant))
                        .show(ui, |ui| {
                            ui.set_max_width(max_w);
                            ui.label(RichText::new(msg).size(13.5));
                        });
                });
        }
    }
}

fn load_cjk_fonts(ctx: &egui::Context) {
    let candidates = [
        "/system/fonts/NotoSansCJK-Regular.ttc",
        "/system/fonts/NotoSansSC-Regular.otf",
        "/system/fonts/DroidSansFallback.ttf",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "C:\\Windows\\Fonts\\msyh.ttc",
        "C:\\Windows\\Fonts\\simhei.ttf",
        "/System/Library/Fonts/PingFang.ttc",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = FontDefinitions::default();
            fonts
                .font_data
                .insert("cjk".to_owned(), FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .push("cjk".to_owned());
            fonts
                .families
                .entry(FontFamily::Monospace)
                .or_default()
                .push("cjk".to_owned());
            ctx.set_fonts(fonts);
            return;
        }
    }
}