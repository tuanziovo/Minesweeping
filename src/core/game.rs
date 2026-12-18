use crate::core::solver::calc_3bv;
use crate::platform::audio::{AudioEngine, SoundEvent};
use crate::core::models::{
    eval_achievement_progress, BoardConfig, Difficulty, GameMode, HistoryEntry, MetaData,
    ReplayData, ReplayStep, Settings, CAMPAIGN_LEVELS,
};
use crate::core::solver::{
    analyze, daily_seed_legacy, gen_board, neighbors, pick_lowest_prob, spawn_noguess_generator,
    GeneratedBoard, Mulberry32, SOLVER_MAX_SOLUTIONS,
};
use crate::platform::storage;
use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Clone)]
pub struct UndoSnapshot {
    pub revealed: Vec<bool>,
    pub flagged: Vec<bool>,
    pub questioned: Vec<bool>,
    pub flag_count: usize,
    pub revealed_count: usize,
    pub mines: usize,
    pub useful_clicks: usize,
    pub time_ms: u64,
    pub game_over: bool,
}

#[derive(Clone)]
pub struct SettlementInfo {
    pub win: bool,
    pub cheated: bool,
    pub undo_used: bool,
    pub recorded: bool,
    pub new_record: bool,
}

pub struct ActiveRun {
    pub is_daily: bool,
    pub is_campaign: bool,
    pub is_endgame: bool,
    pub daily_date: String,
    pub campaign_level: usize,
    pub seed: Option<u32>,
}

/// 未完成对局自动存档结构（轻量快照，损坏或越界时安全丢弃）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedActiveRun {
    pub is_daily: bool,
    pub is_campaign: bool,
    #[serde(default)]
    pub is_endgame: bool,
    pub daily_date: String,
    pub campaign_level: usize,
    pub seed: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedGame {
    pub v: u32,
    pub difficulty: Difficulty,
    pub mode: GameMode,
    pub base_difficulty: Difficulty,
    pub base_mode: GameMode,
    pub rows: usize,
    pub cols: usize,
    pub mines: usize,
    pub board: Vec<i8>,
    pub revealed: Vec<bool>,
    pub flagged: Vec<bool>,
    pub questioned: Vec<bool>,
    pub time_ms: u64,
    pub cheated: bool,
    pub undo_used: bool,
    pub noguess_fallback: bool,
    pub hints_used: usize,
    pub bv3: usize,
    pub useful_clicks: usize,
    pub active_run: Option<SavedActiveRun>,
}

pub struct WaveItem {
    pub idx: usize,
    pub delay_ms: f32,
    pub anim_kind: WaveAnimKind,
}

#[derive(Clone, Copy)]
pub enum WaveAnimKind {
    Reveal,
    MineReveal,
    FlagReveal,
}

pub struct PendingGenerator {
    pub rx: mpsc::Receiver<Option<GeneratedBoard>>,
    pub cancel: Arc<AtomicBool>,
    pub start_row: usize,
    pub start_col: usize,
    pub started_at: Instant,
    pub timeout_secs: f32,
    pub game_id: u64,
}

pub struct PendingHint {
    pub rx: mpsc::Receiver<crate::core::solver::AnalyzeResult>,
    pub game_id: u64,
    pub snapshot_clicks: usize,
}

pub struct GameState {
    pub difficulty: Difficulty,
    pub mode: GameMode,
    pub rows: usize,
    pub cols: usize,
    pub mines: usize,
    pub board: Vec<i8>,
    pub revealed: Vec<bool>,
    pub flagged: Vec<bool>,
    pub questioned: Vec<bool>,
    pub flag_count: usize,
    pub revealed_count: usize,
    pub non_mine_count: usize,
    pub first_click: bool,
    pub placing: bool,
    pub game_over: bool,
    pub timer_running: bool,
    pub time_ms: u64,
    pub timer_anchor: Option<Instant>,
    pub game_id: u64,
    pub undo: Vec<UndoSnapshot>,
    pub settlement: Option<SettlementInfo>,
    pub cheated: bool,
    pub undo_used: bool,
    pub noguess_fallback: bool,
    pub hints_used: usize,
    pub bv3: usize,
    pub useful_clicks: usize,
    pub kb_row: isize,
    pub kb_col: isize,
    pub exploded_idx: Option<usize>,
    /// 失败结算后插错的旗 —— 对应网页版 `MASK["wrong-flag"]`（gameOver && 值非雷）。
    pub wrong_flags: Vec<bool>,
    /// 爆炸冲击波动画起点 —— 对应网页版 `anim-explode`（0.6s 扩散环，重复播放）。
    pub explode_anim_start: Option<(usize, Instant)>,
    pub hint_flash: Option<(usize, Instant)>,
    pub cell_anim_start: Vec<Option<(Instant, WaveAnimKind)>>,
    pub flag_anim_start: Vec<Option<(Instant, bool)>>,
    pub wave_queue: VecDeque<WaveItem>,
    pub wave_origin_time: Option<Instant>,
    pub pending_modal_at: Option<Instant>,
    pub warning_msg: Option<String>,
    pub toast_msg: Option<(String, Option<Instant>)>,
    pub undo_confirm_at: Option<Instant>,
    pub replay_steps: Vec<ReplayStep>,
    pub replay_track: Vec<[f64; 3]>,
    pub replay_last_state: Vec<u8>,
    pub active_run: Option<ActiveRun>,
    pub base_difficulty: Difficulty,
    pub base_mode: GameMode,
    pub pending_gen: Option<PendingGenerator>,
    pub pending_hint: Option<PendingHint>,
    pub counted_game_id: u64,
}

impl GameState {
    pub fn new(settings: &Settings) -> Self {
        let cfg = Self::config_for(settings.difficulty, settings, (16, 16));
        let n = cfg.rows * cfg.cols;
        Self {
            difficulty: settings.difficulty,
            mode: settings.mode,
            rows: cfg.rows,
            cols: cfg.cols,
            mines: cfg.mines,
            board: vec![0; n],
            revealed: vec![false; n],
            flagged: vec![false; n],
            questioned: vec![false; n],
            flag_count: 0,
            revealed_count: 0,
            non_mine_count: n.saturating_sub(cfg.mines),
            first_click: true,
            placing: false,
            game_over: false,
            timer_running: false,
            time_ms: 0,
            timer_anchor: None,
            game_id: 1,
            undo: Vec::new(),
            settlement: None,
            cheated: false,
            undo_used: false,
            noguess_fallback: false,
            hints_used: 0,
            bv3: 0,
            useful_clicks: 0,
            kb_row: -1,
            kb_col: -1,
            exploded_idx: None,
            wrong_flags: vec![false; n],
            explode_anim_start: None,
            hint_flash: None,
            cell_anim_start: vec![None; n],
            flag_anim_start: vec![None; n],
            wave_queue: VecDeque::new(),
            wave_origin_time: None,
            pending_modal_at: None,
            warning_msg: None,
            toast_msg: None,
            undo_confirm_at: None,
            replay_steps: Vec::new(),
            replay_track: Vec::new(),
            replay_last_state: vec![0; n],
            active_run: None,
            base_difficulty: settings.difficulty,
            base_mode: settings.mode,
            pending_gen: None,
            pending_hint: None,
            counted_game_id: 0,
        }
    }

    pub fn config_for(diff: Difficulty, settings: &Settings, screen_dims: (usize, usize)) -> BoardConfig {
        match diff {
            Difficulty::Easy | Difficulty::Medium | Difficulty::Hard => {
                diff.preset_cfg().unwrap()
            }
            Difficulty::Custom => BoardConfig::sanitize(
                settings.custom_rows,
                settings.custom_cols,
                settings.custom_mines,
            ),
            Difficulty::Screen => {
                let (r, c) = screen_dims;
                let r = r.clamp(5, 100);
                let c = c.clamp(5, 100);
                let cells = r * c;
                let ratio = 0.12 + 0.086 * (((cells as f32) - 81.0) / 399.0).clamp(0.0, 1.0);
                let mines = ((cells as f32) * ratio).round() as usize;
                BoardConfig::sanitize(r, c, mines)
            }
            Difficulty::Camp | Difficulty::Daily => BoardConfig::default(),
        }
    }

    pub fn show_toast(&mut self, msg: impl Into<String>, ms: u64) {
        let exp = if ms > 0 {
            Some(Instant::now() + Duration::from_millis(ms))
        } else {
            None
        };
        self.toast_msg = Some((msg.into(), exp));
    }

    pub fn clear_toast(&mut self) {
        self.toast_msg = None;
    }

    pub fn current_time_ms(&self) -> u64 {
        if self.timer_running {
            if let Some(anchor) = self.timer_anchor {
                return anchor.elapsed().as_millis().min(9_999_000) as u64;
            }
        }
        self.time_ms.min(9_999_000)
    }

    pub fn start_timer(&mut self) {
        if self.timer_running {
            return;
        }
        self.timer_anchor = Some(Instant::now() - Duration::from_millis(self.time_ms));
        self.timer_running = true;
    }

    pub fn stop_timer(&mut self) {
        if self.timer_running {
            self.time_ms = self.current_time_ms();
            self.timer_running = false;
            self.timer_anchor = None;
        }
    }

    pub fn cancel_pending_gen(&mut self) {
        if let Some(pg) = self.pending_gen.take() {
            pg.cancel.store(true, Ordering::SeqCst);
        }
        self.pending_hint = None;
        self.placing = false;
    }

    pub fn new_game(
        &mut self,
        cfg: BoardConfig,
        diff: Difficulty,
        mode: GameMode,
        run: Option<ActiveRun>,
        audio: &mut AudioEngine,
        sound_enabled: bool,
    ) {
        self.cancel_pending_gen();
        audio.play(SoundEvent::NewGame, sound_enabled);
        self.clear_toast();
        self.warning_msg = None;
        self.pending_modal_at = None;
        self.difficulty = diff;
        self.mode = mode;
        self.rows = cfg.rows;
        self.cols = cfg.cols;
        self.mines = cfg.mines;
        let n = cfg.rows * cfg.cols;
        self.board = vec![0; n];
        self.revealed = vec![false; n];
        self.flagged = vec![false; n];
        self.questioned = vec![false; n];
        self.flag_count = 0;
        self.revealed_count = 0;
        self.non_mine_count = n.saturating_sub(cfg.mines);
        self.first_click = true;
        self.placing = false;
        self.game_over = false;
        self.stop_timer();
        self.time_ms = 0;
        self.game_id += 1;
        self.undo.clear();
        self.settlement = None;
        self.cheated = false;
        self.undo_used = false;
        self.noguess_fallback = false;
        self.hints_used = 0;
        self.bv3 = 0;
        self.useful_clicks = 0;
        self.kb_row = -1;
        self.kb_col = -1;
        self.exploded_idx = None;
        self.wrong_flags = vec![false; n];
        self.explode_anim_start = None;
        self.hint_flash = None;
        self.cell_anim_start = vec![None; n];
        self.flag_anim_start = vec![None; n];
        self.wave_queue.clear();
        self.wave_origin_time = None;
        self.replay_steps.clear();
        self.replay_track.clear();
        self.replay_last_state = vec![0; n];
        self.active_run = run;
    }

    pub fn start_daily(&mut self, settings: &Settings, meta: &MetaData, audio: &mut AudioEngine) {
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        // 1:1 对齐网页版 `daily()`：纯日期 FNV-1a 哈希，保证同一天网页版与原生版棋盘一致。
        let seed = daily_seed_legacy(&today);
        if self.difficulty != Difficulty::Camp && self.difficulty != Difficulty::Daily {
            self.base_difficulty = self.difficulty;
            self.base_mode = self.mode;
        }
        let best = meta.daily.get(&today).copied();
        let run = ActiveRun {
            is_daily: true,
            is_campaign: false,
            is_endgame: false,
            daily_date: today,
            campaign_level: 0,
            seed: Some(seed),
        };
        self.new_game(
            BoardConfig { rows: 16, cols: 16, mines: 40 },
            Difficulty::Daily,
            GameMode::Traditional,
            Some(run),
            audio,
            settings.sound_enabled,
        );
        if let Some(ms) = best {
            self.show_toast(format!("今日最佳 {:.1} 秒", ms as f64 / 1000.0), 2200);
        } else {
            self.show_toast("今日棋盘", 2200);
        }
    }

    fn campaign_level_spec(lv: usize) -> Option<(usize, usize, usize, bool, u64)> {
        if let Some(def) = crate::core::content::campaign_pack().levels.get(lv) {
            return Some((def.rows, def.cols, def.mines, def.no_guess, def.par_ms));
        }
        CAMPAIGN_LEVELS
            .get(lv)
            .map(|&(r, c, m, ng)| (r, c, m, ng, (r * c * 450 + m * 1200) as u64))
    }

    pub fn active_campaign_def(&self) -> Option<&'static crate::core::content::CampaignLevelDef> {
        let run = self.active_run.as_ref()?;
        if !run.is_campaign {
            return None;
        }
        crate::core::content::campaign_pack()
            .levels
            .get(run.campaign_level)
    }

    fn campaign_total_levels() -> usize {
        crate::core::content::campaign_pack()
            .levels
            .len()
            .max(CAMPAIGN_LEVELS.len())
    }

    pub fn start_campaign_level(&mut self, lv: usize, settings: &Settings, audio: &mut AudioEngine) {
        let Some((r, c, m, ng, _par_ms)) = Self::campaign_level_spec(lv) else {
            self.show_toast("关卡不存在", 1500);
            return;
        };
        if self.difficulty != Difficulty::Camp && self.difficulty != Difficulty::Daily {
            self.base_difficulty = self.difficulty;
            self.base_mode = self.mode;
        }
        let run = ActiveRun {
            is_daily: false,
            is_campaign: true,
            is_endgame: false,
            daily_date: String::new(),
            campaign_level: lv,
            seed: None,
        };
        self.new_game(
            BoardConfig { rows: r, cols: c, mines: m },
            Difficulty::Camp,
            if ng { GameMode::NoGuess } else { GameMode::Traditional },
            Some(run),
            audio,
            settings.sound_enabled,
        );
        self.show_toast(format!("第 {} 关", lv + 1), 1500);
    }

    /// 直接载入 `endgames_1000.json` 中的无猜残局（使用 `content::unpack_mines` 位解压并立即翻开安全开局）。
    pub fn start_endgame(
        &mut self,
        entry: &crate::core::content::EndgameEntryDef,
        settings: &Settings,
        audio: &mut AudioEngine,
        meta: &mut MetaData,
    ) {
        let Some(mine_bits) = crate::core::content::unpack_mines(entry) else {
            self.show_toast("残局数据异常", 1500);
            return;
        };
        let total = entry.rows * entry.cols;
        let mut board = vec![0i8; total];
        for i in 0..total {
            if mine_bits[i] {
                board[i] = -1;
            }
        }
        for r in 0..entry.rows {
            for c in 0..entry.cols {
                let idx = r * entry.cols + c;
                if board[idx] == -1 {
                    continue;
                }
                let mut cnt = 0i8;
                neighbors(r, c, entry.rows, entry.cols, |nr, nc| {
                    if board[nr * entry.cols + nc] == -1 {
                        cnt += 1;
                    }
                });
                board[idx] = cnt;
            }
        }
        let run = ActiveRun {
            is_daily: false,
            is_campaign: false,
            is_endgame: true,
            daily_date: String::new(),
            campaign_level: 0,
            seed: Some(entry.id as u32),
        };
        self.new_game(
            BoardConfig { rows: entry.rows, cols: entry.cols, mines: entry.mines },
            Difficulty::Custom,
            GameMode::NoGuess,
            Some(run),
            audio,
            settings.sound_enabled,
        );
        self.first_click = false;
        self.placing = false;
        self.board = board;
        self.mines = entry.mines;
        self.non_mine_count = total.saturating_sub(entry.mines);
        self.bv3 = entry.bv3;
        self.start_replay();
        self.start_timer();
        self.useful_clicks += 1;
        let sr = entry.sr.min(entry.rows.saturating_sub(1));
        let sc = entry.sc.min(entry.cols.saturating_sub(1));
        self.open_cells(&[(sr, sc)], sr, sc, settings, audio, meta);
        self.show_toast(format!("残局 #{} · {} 星", entry.id, entry.stars), 1800);
    }

    pub fn can_continue(&self) -> bool {
        !self.first_click && !self.game_over && !self.placing
    }

    pub fn save_fingerprint(&self) -> u64 {
        let mut h: u64 = 0xcbf29ce484222325;
        let mut mix = |v: u64| {
            h ^= v;
            h = h.wrapping_mul(0x100000001b3);
        };
        mix(self.game_id);
        mix(self.rows as u64);
        mix(self.cols as u64);
        mix(self.mines as u64);
        mix(self.hints_used as u64);
        mix(self.useful_clicks as u64);
        mix(self.cheated as u64);
        mix(self.undo_used as u64);
        mix(self.noguess_fallback as u64);
        mix(self.game_over as u64);
        for (&r, (&f, &q)) in self
            .revealed
            .iter()
            .zip(self.flagged.iter().zip(self.questioned.iter()))
        {
            let byte = (r as u64) | ((f as u64) << 1) | ((q as u64) << 2);
            mix(byte);
        }
        h
    }

    pub fn to_saved_game(&self) -> Option<SavedGame> {
        if !self.can_continue() {
            return None;
        }
        let n = self.rows.checked_mul(self.cols)?;
        if self.board.len() != n
            || self.revealed.len() != n
            || self.flagged.len() != n
            || self.questioned.len() != n
        {
            return None;
        }
        Some(SavedGame {
            v: 1,
            difficulty: self.difficulty,
            mode: self.mode,
            base_difficulty: self.base_difficulty,
            base_mode: self.base_mode,
            rows: self.rows,
            cols: self.cols,
            mines: self.mines,
            board: self.board.clone(),
            revealed: self.revealed.clone(),
            flagged: self.flagged.clone(),
            questioned: self.questioned.clone(),
            time_ms: self.current_time_ms(),
            cheated: self.cheated,
            undo_used: self.undo_used,
            noguess_fallback: self.noguess_fallback,
            hints_used: self.hints_used,
            bv3: self.bv3,
            useful_clicks: self.useful_clicks,
            active_run: self.active_run.as_ref().map(|r| SavedActiveRun {
                is_daily: r.is_daily,
                is_campaign: r.is_campaign,
                is_endgame: r.is_endgame,
                daily_date: r.daily_date.clone(),
                campaign_level: r.campaign_level,
                seed: r.seed,
            }),
        })
    }

    pub fn from_saved_game(saved: SavedGame) -> Option<Self> {
        if saved.v != 1 || !(5..=100).contains(&saved.rows) || !(5..=100).contains(&saved.cols) {
            return None;
        }
        let n = saved.rows.checked_mul(saved.cols)?;
        if saved.board.len() != n
            || saved.revealed.len() != n
            || saved.flagged.len() != n
            || saved.questioned.len() != n
        {
            return None;
        }
        let actual_mines = saved.board.iter().filter(|&&v| v == -1).count();
        if actual_mines == 0 || actual_mines >= n || actual_mines != saved.mines {
            return None;
        }
        if saved.board.iter().any(|&v| !(-1..=8).contains(&v)) {
            return None;
        }
        let mut revealed = saved.revealed;
        let mut flagged = saved.flagged;
        let mut questioned = saved.questioned;
        for i in 0..n {
            if revealed[i] {
                if saved.board[i] == -1 {
                    return None;
                }
                flagged[i] = false;
                questioned[i] = false;
            } else if flagged[i] {
                questioned[i] = false;
            }
        }
        if let Some(ref r) = saved.active_run {
            if r.is_campaign && r.campaign_level >= Self::campaign_total_levels() {
                return None;
            }
        }
        let revealed_count = revealed.iter().filter(|&&x| x).count();
        let flag_count = flagged.iter().filter(|&&x| x).count();
        let non_mine_count = n.saturating_sub(actual_mines);
        if revealed_count == 0 || revealed_count >= non_mine_count {
            return None;
        }
        Some(Self {
            difficulty: saved.difficulty,
            mode: saved.mode,
            rows: saved.rows,
            cols: saved.cols,
            mines: actual_mines,
            board: saved.board,
            revealed,
            flagged,
            questioned,
            flag_count,
            revealed_count,
            non_mine_count,
            first_click: false,
            placing: false,
            game_over: false,
            timer_running: false,
            time_ms: saved.time_ms.min(9_999_000),
            timer_anchor: None,
            game_id: 1,
            undo: Vec::new(),
            settlement: None,
            cheated: saved.cheated,
            undo_used: saved.undo_used,
            noguess_fallback: saved.noguess_fallback,
            hints_used: saved.hints_used,
            bv3: saved.bv3,
            useful_clicks: saved.useful_clicks,
            kb_row: -1,
            kb_col: -1,
            exploded_idx: None,
            wrong_flags: vec![false; n],
            explode_anim_start: None,
            hint_flash: None,
            cell_anim_start: vec![None; n],
            flag_anim_start: vec![None; n],
            wave_queue: VecDeque::new(),
            wave_origin_time: None,
            pending_modal_at: None,
            warning_msg: None,
            toast_msg: None,
            undo_confirm_at: None,
            replay_steps: Vec::new(),
            replay_track: Vec::new(),
            replay_last_state: vec![0; n],
            active_run: saved.active_run.map(|r| ActiveRun {
                is_daily: r.is_daily,
                is_campaign: r.is_campaign,
                is_endgame: r.is_endgame,
                daily_date: r.daily_date,
                campaign_level: r.campaign_level,
                seed: r.seed,
            }),
            base_difficulty: saved.base_difficulty,
            base_mode: saved.base_mode,
            pending_gen: None,
            pending_hint: None,
            counted_game_id: 0,
        })
    }

    pub fn can_undo(&self) -> bool {
        !self.first_click && !self.placing && !self.undo.is_empty()
    }

    /// 测试专用：暴露撤销快照入栈，用于验证 50 步上限等不变量。
    #[cfg(test)]
    #[cfg(test)]
    pub fn push_undo_for_test(&mut self) {
        self.push_undo();
    }

    fn push_undo(&mut self) {
        if self.first_click {
            return;
        }
        let snap = UndoSnapshot {
            revealed: self.revealed.clone(),
            flagged: self.flagged.clone(),
            questioned: self.questioned.clone(),
            flag_count: self.flag_count,
            revealed_count: self.revealed_count,
            mines: self.mines,
            useful_clicks: self.useful_clicks,
            time_ms: self.current_time_ms(),
            game_over: self.game_over,
        };
        self.undo.push(snap);
        if self.undo.len() > 50 {
            self.undo.remove(0);
        }
    }

    pub fn perform_undo(&mut self, audio: &mut AudioEngine, sound_enabled: bool) {
        if !self.can_undo() {
            return;
        }
        if self.active_campaign_def().map_or(false, |d| d.no_undo) {
            self.show_toast("本关禁止撤销", 1800);
            return;
        }
        if !self.undo_used
            && self
                .undo_confirm_at
                .map_or(true, |t| t.elapsed() > Duration::from_secs(3))
        {
            self.undo_confirm_at = Some(Instant::now());
            self.show_toast("撤销后不计成绩，再点一次确认", 2500);
            return;
        }
        self.undo_confirm_at = None;
        self.flush_wave();
        self.pending_modal_at = None;
        let Some(u) = self.undo.pop() else { return };
        let was_over = self.game_over;
        if was_over && !u.game_over {
            self.settlement = None;
            self.exploded_idx = None;
            self.wrong_flags = vec![false; self.wrong_flags.len()];
            self.explode_anim_start = None;
        }
        self.cheated = true;
        self.undo_used = true;
        self.revealed = u.revealed;
        self.flagged = u.flagged;
        self.questioned = u.questioned;
        self.flag_count = u.flag_count;
        self.revealed_count = u.revealed_count;
        self.mines = u.mines;
        self.useful_clicks = u.useful_clicks;
        self.time_ms = u.time_ms;
        self.game_over = u.game_over;
        if was_over && !u.game_over {
            self.stop_timer();
            self.start_timer();
        } else if self.timer_running {
            self.timer_anchor = Some(Instant::now() - Duration::from_millis(self.time_ms));
        }
        audio.play(SoundEvent::Undo, sound_enabled);
        let pos = if self.kb_row >= 0 && self.kb_col >= 0 {
            Some((self.kb_row as usize, self.kb_col as usize))
        } else {
            None
        };
        self.capture_replay_step("撤销", false, pos);
    }

    fn start_replay(&mut self) {
        let n = self.rows * self.cols;
        self.replay_steps = vec![ReplayStep {
            t: 0,
            a: "开始".to_string(),
            c: String::new(),
            p: -1,
        }];
        self.replay_track.clear();
        self.replay_last_state = vec![0; n];
    }

    pub fn push_replay_pos(&mut self, x: f64, y: f64, snap: bool) -> u64 {
        if self.replay_steps.is_empty() || (self.replay_track.len() >= 8000 && !snap) {
            return self.current_time_ms();
        }
        let x = (x * 1000.0).round() / 1000.0;
        let y = (y * 1000.0).round() / 1000.0;
        let stamp = self.current_time_ms();
        if let Some(last) = self.replay_track.last_mut() {
            if ((x - last[1]).hypot(y - last[2])) < 0.025 {
                if snap {
                    last[0] = last[0].max(stamp as f64);
                    last[1] = x;
                    last[2] = y;
                }
                return last[0] as u64;
            }
        }
        let t = self
            .replay_track
            .last()
            .map_or(0, |l| (l[0] as u64) + 1)
            .max(stamp);
        self.replay_track.push([t as f64, x, y]);
        t
    }

    fn capture_replay_step(&mut self, action: &str, force: bool, pos: Option<(usize, usize)>) {
        if self.replay_steps.is_empty() || self.first_click {
            return;
        }
        let n = self.rows * self.cols;
        let mut st = vec![0u8; n];
        let mut diff = Vec::new();
        for i in 0..n {
            st[i] = if self.flagged[i] {
                2
            } else if self.questioned[i] {
                3
            } else if self.revealed[i] {
                1
            } else {
                0
            };
            if st[i] != self.replay_last_state[i] {
                diff.push(format!("{}:{}", to_base36(i), st[i]));
            }
        }
        if diff.is_empty() && !force {
            return;
        }
        let mut step_time = self.current_time_ms();
        let mut cell_pos: isize = -1;
        if let Some((r, c)) = pos {
            if r < self.rows && c < self.cols {
                cell_pos = (r * self.cols + c) as isize;
                let ct = self.push_replay_pos(c as f64 + 0.5, r as f64 + 0.5, true);
                step_time = step_time.max(ct);
            }
        }
        self.replay_steps.push(ReplayStep {
            t: step_time,
            a: action.to_string(),
            c: diff.join(","),
            p: cell_pos,
        });
        self.replay_last_state = st;
        if self.replay_steps.len() > 3000 {
            self.replay_steps.truncate(3000);
        }
    }

    pub fn build_replay_data(&self) -> Option<ReplayData> {
        if self.board.is_empty() || self.replay_steps.is_empty() {
            return None;
        }
        let b: String = self
            .board
            .iter()
            .map(|&v| if v == -1 { 'm' } else { (b'0' + (v as u8)) as char })
            .collect();
        Some(ReplayData {
            v: 1,
            b,
            track: self.replay_track.clone(),
            steps: self.replay_steps.clone(),
        })
    }

    pub fn toggle_flag(
        &mut self,
        r: usize,
        c: usize,
        settings: &Settings,
        audio: &mut AudioEngine,
    ) {
        let idx = r * self.cols + c;
        if self.first_click || self.revealed[idx] || self.placing || self.game_over {
            return;
        }
        self.push_undo();
        if self.flagged[idx] || self.questioned[idx] {
            if self.flagged[idx] {
                self.flagged[idx] = false;
                self.flag_count = self.flag_count.saturating_sub(1);
                if settings.question_mark_enabled {
                    self.questioned[idx] = true;
                    audio.play(SoundEvent::Question, settings.sound_enabled);
                } else {
                    audio.play(SoundEvent::Unflag, settings.sound_enabled);
                }
                self.flag_anim_start[idx] = Some((Instant::now(), false));
            } else {
                self.questioned[idx] = false;
                audio.play(SoundEvent::Unflag, settings.sound_enabled);
            }
        } else {
            self.flagged[idx] = true;
            self.flag_count += 1;
            audio.play(SoundEvent::Flag, settings.sound_enabled);
            self.flag_anim_start[idx] = Some((Instant::now(), true));
        }
        self.capture_replay_step("标记", true, Some((r, c)));
    }

    pub fn reveal_cell(
        &mut self,
        r: usize,
        c: usize,
        settings: &Settings,
        audio: &mut AudioEngine,
        meta: &mut MetaData,
    ) {
        let idx = r * self.cols + c;
        if self.flagged[idx] || self.revealed[idx] || self.placing || self.game_over {
            return;
        }
        if self.first_click {
            self.first_click = false;
            if self.mode == GameMode::NoGuess {
                let min_sec = if self.active_run.as_ref().map_or(false, |x| x.is_campaign) {
                    20.0
                } else {
                    0.0
                };
                let timeout_secs = settings.noguess_time_seconds.clamp(0.1, 30.0).max(min_sec);
                let cancel = Arc::new(AtomicBool::new(false));
                let rx = spawn_noguess_generator(
                    self.rows,
                    self.cols,
                    self.mines,
                    r,
                    c,
                    timeout_secs,
                    cancel.clone(),
                );
                self.placing = true;
                self.pending_gen = Some(PendingGenerator {
                    rx,
                    cancel,
                    start_row: r,
                    start_col: c,
                    started_at: Instant::now(),
                    timeout_secs,
                    game_id: self.game_id,
                });
                self.show_toast(format!("生成无猜棋盘 · {} 秒", timeout_secs.ceil() as u64), 0);
                return;
            } else {
                self.place_traditional_board(r, c);
                self.start_replay();
                self.start_timer();
            }
        } else {
            self.push_undo();
        }
        self.useful_clicks += 1;
        self.open_cells(&[(r, c)], r, c, settings, audio, meta);
    }

    pub fn poll_pending_gen(
        &mut self,
        settings: &Settings,
        audio: &mut AudioEngine,
        meta: &mut MetaData,
    ) {
        let Some(pg) = self.pending_gen.take() else { return };
        if pg.game_id != self.game_id {
            pg.cancel.store(true, Ordering::SeqCst);
            return;
        }
        match pg.rx.try_recv() {
            Ok(Some(gen)) => {
                self.placing = false;
                self.board = gen.board;
                self.mines = self.board.iter().filter(|&&v| v == -1).count();
                self.non_mine_count = (self.rows * self.cols).saturating_sub(self.mines);
                self.bv3 = gen.bv3;
                self.show_toast("无猜棋盘已生成", 2000);
                self.start_replay();
                self.start_timer();
                self.useful_clicks += 1;
                self.open_cells(&[(pg.start_row, pg.start_col)], pg.start_row, pg.start_col, settings, audio, meta);
            }
            Ok(None) => {
                self.placing = false;
                self.clear_toast();
                self.warning_msg = Some("无猜生成超时，已改为传统模式".to_string());
                self.noguess_fallback = true;
                self.place_traditional_board(pg.start_row, pg.start_col);
                self.start_replay();
                self.start_timer();
                self.useful_clicks += 1;
                self.open_cells(&[(pg.start_row, pg.start_col)], pg.start_row, pg.start_col, settings, audio, meta);
            }
            Err(mpsc::TryRecvError::Empty) => {
                let left = (pg.timeout_secs - pg.started_at.elapsed().as_secs_f32()).max(0.0);
                self.show_toast(format!("生成无猜棋盘 · {} 秒", left.ceil() as u64), 0);
                self.pending_gen = Some(pg);
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.placing = false;
                self.warning_msg = Some("无猜生成超时，已改为传统模式".to_string());
                self.noguess_fallback = true;
                self.place_traditional_board(pg.start_row, pg.start_col);
                self.start_replay();
                self.start_timer();
                self.useful_clicks += 1;
                self.open_cells(&[(pg.start_row, pg.start_col)], pg.start_row, pg.start_col, settings, audio, meta);
            }
        }
    }

    fn place_traditional_board(&mut self, sr: usize, sc: usize) {
        let mut seeded = self
            .active_run
            .as_ref()
            .and_then(|r| r.seed)
            .map(Mulberry32::new);
        self.board = gen_board(self.rows, self.cols, self.mines, sr, sc, seeded.as_mut());
        self.mines = self.board.iter().filter(|&&v| v == -1).count();
        self.non_mine_count = (self.rows * self.cols).saturating_sub(self.mines);
        self.bv3 = calc_3bv(&self.board, self.rows, self.cols);
    }

    pub fn chord_reveal(
        &mut self,
        r: usize,
        c: usize,
        settings: &Settings,
        audio: &mut AudioEngine,
        meta: &mut MetaData,
    ) {
        let idx = r * self.cols + c;
        if !self.revealed[idx] || self.board[idx] <= 0 || self.game_over || self.placing {
            return;
        }
        let mut flg_cnt = 0i8;
        let mut todo = Vec::new();
        neighbors(r, c, self.rows, self.cols, |nr, nc| {
            let ni = nr * self.cols + nc;
            if self.flagged[ni] {
                flg_cnt += 1;
            } else if !self.revealed[ni] {
                todo.push((nr, nc));
            }
        });
        if flg_cnt != self.board[idx] {
            audio.play(SoundEvent::Deny, settings.sound_enabled);
            return;
        }
        if !todo.is_empty() {
            self.push_undo();
            self.useful_clicks += 1;
            self.open_cells(&todo, r, c, settings, audio, meta);
        }
    }

    fn open_cells(
        &mut self,
        seeds: &[(usize, usize)],
        ox: usize,
        oy: usize,
        settings: &Settings,
        audio: &mut AudioEngine,
        meta: &mut MetaData,
    ) {
        let mut q = Vec::new();
        let mut seen = HashSet::new();
        for &(r, c) in seeds {
            if r < self.rows && c < self.cols {
                let idx = r * self.cols + c;
                if !self.revealed[idx] && !self.flagged[idx] && seen.insert(idx) {
                    self.revealed[idx] = true;
                    self.questioned[idx] = false;
                    q.push((r, c, 0usize));
                }
            }
        }
        let mut i = 0;
        while i < q.len() {
            let (r, c, d) = q[i];
            let idx = r * self.cols + c;
            if self.board[idx] == -1 {
                for j in (i + 1)..q.len() {
                    let ji = q[j].0 * self.cols + q[j].1;
                    if self.board[ji] == -1 {
                        // 连开同时踩中多颗雷时，恢复其余未爆雷的未翻开状态，确保 end_game 能统一播放显雷波浪。
                        self.revealed[ji] = false;
                    } else {
                        self.revealed_count += 1;
                    }
                }
                self.end_game(false, Some((r, c)), settings, audio, meta);
                return;
            }
            self.revealed_count += 1;
            if self.board[idx] == 0 {
                neighbors(r, c, self.rows, self.cols, |nr, nc| {
                    let ni = nr * self.cols + nc;
                    if !self.revealed[ni] && !self.flagged[ni] && seen.insert(ni) {
                        self.revealed[ni] = true;
                        self.questioned[ni] = false;
                        q.push((nr, nc, d + 1));
                    }
                });
            }
            i += 1;
        }
        if !q.is_empty() {
            let first_val = self.board[q[0].0 * self.cols + q[0].1];
            audio.play(
                SoundEvent::Reveal {
                    count: q.len(),
                    value: first_val,
                },
                settings.sound_enabled,
            );
            self.enqueue_wave(&q, ox, oy, WaveAnimKind::Reveal);
            self.capture_replay_step("翻开", true, Some((ox, oy)));
        }
        if !self.game_over && self.revealed_count >= self.non_mine_count {
            self.end_game(true, None, settings, audio, meta);
        }
    }

    fn enqueue_wave(&mut self, coords: &[(usize, usize, usize)], ox: usize, oy: usize, kind: WaveAnimKind) -> f32 {
        if coords.is_empty() {
            return 0.0;
        }
        // 对应网页版 runWave（index.html:1362-1376）：
        //   item.depth = d ?? hypot(r-ox, c-oy)   —— 调用方已带 BFS depth 时用之，
        //                                              终局扫描项 depth=0 时按距离算
        //   排序键：depth → angle → order 三键
        //   非终局：visible 项 >450 截断（防大棋盘动画项爆量）
        //   waveDur(len, maxD, isEnd)：
        //     终局   = max(150, ceil(len/40) * 1000/60)
        //     非终局 = min(1600, max(280, 240+16*maxD, 240+0.11*len))
        let is_end = !matches!(kind, WaveAnimKind::Reveal);
        let oxf = ox as f32;
        let oyf = oy as f32;

        #[derive(Clone, Copy)]
        struct Item {
            idx: usize,
            depth: f32,
            angle: f32,
            order: usize,
        }
        let mut items: Vec<Item> = coords
            .iter()
            .enumerate()
            .map(|(order, &(r, c, d))| {
                let (rf, cf) = (r as f32, c as f32);
                // 网页版 `d ?? hypot(...)`：终局扫描传入的 d=0 且格子不是原点时按距离
                let depth = if d > 0 {
                    d as f32
                } else if r == ox && c == oy {
                    0.0
                } else {
                    ((rf - oxf).hypot(cf - oyf)).min(60.0)
                };
                Item {
                    idx: r * self.cols + c,
                    depth,
                    angle: (rf - oxf).atan2(cf - oyf),
                    order,
                }
            })
            .collect();

        // 排序：depth → angle → order 三键（index.html:1365）
        items.sort_by(|a, b| {
            a.depth
                .partial_cmp(&b.depth)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.angle.partial_cmp(&b.angle).unwrap_or(std::cmp::Ordering::Equal))
                .then(a.order.cmp(&b.order))
        });

        let len = items.len();
        let max_d = items.last().map_or(0.0, |x| x.depth);

        // 非终局：可见项 >450 截断（index.html:1376）
        // 终局波不截断（isEnd 跳过）。这里简化为按排序后的顺序截断前 450 个：
        // 网页版按「屏幕可见性」截断，Rust 无视口测试可用，退化为前 450 个。
        let visible_limit = if is_end { usize::MAX } else { 450 };
        let animated = len.min(visible_limit);

        let dur_ms: f32 = if is_end {
            // max(150, ceil(len/40) * (1000/60))
            ((len as f32 / 40.0).ceil() * (1000.0 / 60.0)).max(150.0)
        } else {
            // min(1600, max(280, 240+16*maxD, 240+0.11*len))
            (240.0 + 16.0 * max_d)
                .max(240.0 + 0.11 * len as f32)
                .max(280.0)
                .min(1600.0)
        };

        let now = Instant::now();
        self.wave_origin_time = Some(now);
        for (i, it) in items.iter().enumerate() {
            // 延迟按深度比例分布；被截断的格子立即生效（无动画）
            let delay = if i < animated && max_d > 0.0 {
                (it.depth / max_d) * dur_ms
            } else {
                0.0
            };
            self.cell_anim_start[it.idx] = Some((now + Duration::from_secs_f32(delay / 1000.0), kind));
        }
        dur_ms
    }

    pub fn flush_wave(&mut self) {
        self.wave_queue.clear();
        self.wave_origin_time = None;
    }

    pub fn end_game(
        &mut self,
        win: bool,
        boom: Option<(usize, usize)>,
        settings: &Settings,
        audio: &mut AudioEngine,
        meta: &mut MetaData,
    ) {
        self.game_over = true;
        self.stop_timer();
        audio.play(if win { SoundEvent::Win } else { SoundEvent::Explode }, settings.sound_enabled);

        if win {
            let mut flags = Vec::new();
            for r in 0..self.rows {
                for c in 0..self.cols {
                    let i = r * self.cols + c;
                    if self.board[i] == -1 && !self.flagged[i] {
                        self.flagged[i] = true;
                        self.flag_count += 1;
                        self.questioned[i] = false;
                        flags.push((r, c, 0));
                    }
                }
            }
            self.capture_replay_step("胜利结算", true, None);
            let dur_ms = self.enqueue_wave(&flags, self.rows / 2, self.cols / 2, WaveAnimKind::FlagReveal);
            let wait_ms = if settings.reduce_motion { 0 } else { (dur_ms + 180.0 + 250.0).round() as u64 };
            self.pending_modal_at = Some(Instant::now() + Duration::from_millis(wait_ms));
        } else {
            let mut mines = Vec::new();
            for r in 0..self.rows {
                for c in 0..self.cols {
                    let i = r * self.cols + c;
                    if self.board[i] == -1 && !self.flagged[i] {
                        self.questioned[i] = false;
                        self.revealed[i] = true;
                        if boom != Some((r, c)) {
                            mines.push((r, c, 0));
                        }
                    } else if self.board[i] != -1 && self.flagged[i] {
                        // 对应网页版 syncCell：gameOver 时插错的旗加 wrong-flag
                        self.wrong_flags[i] = true;
                    }
                }
            }
            if let Some((br, bc)) = boom {
                self.exploded_idx = Some(br * self.cols + bc);
                // 对应网页版 anim-explode 冲击波：0.6s 扩散环
                self.explode_anim_start = Some((br * self.cols + bc, Instant::now()));
                self.capture_replay_step("失败结算", true, Some((br, bc)));
                let dur_ms = self.enqueue_wave(&mines, br, bc, WaveAnimKind::MineReveal);
                let wait_ms = if settings.reduce_motion { 0 } else { (dur_ms + 120.0).round() as u64 };
                self.pending_modal_at = Some(Instant::now() + Duration::from_millis(wait_ms));
            } else {
                self.capture_replay_step("失败结算", true, None);
                self.pending_modal_at = Some(Instant::now() + Duration::from_millis(if settings.reduce_motion { 0 } else { 240 }));
            }
        }

        let new_rec = self.record_settlement(win, meta, audio, settings.sound_enabled);
        self.settlement = Some(SettlementInfo {
            win,
            cheated: self.cheated,
            undo_used: self.undo_used,
            recorded: true,
            new_record: new_rec,
        });
    }

    fn record_settlement(
        &mut self,
        win: bool,
        meta: &mut MetaData,
        audio: &mut AudioEngine,
        sound_enabled: bool,
    ) -> bool {
        let mut is_new_record = false;
        let m_code = if self.mode == GameMode::NoGuess && !self.noguess_fallback {
            "n"
        } else {
            "t"
        };

        if self.counted_game_id != self.game_id {
            self.counted_game_id = self.game_id;
            meta.played += 1;
            let mp = if m_code == "n" { &mut meta.mp_n } else { &mut meta.mp_t };
            mp.played += 1;
            if win && !self.cheated && !self.noguess_fallback {
                mp.wins += 1;
            }
            let entry = HistoryEntry {
                t: chrono::Utc::now().timestamp_millis(),
                d: self.difficulty,
                m: m_code.to_string(),
                w: win,
                ms: self.time_ms,
                r: self.rows,
                c: self.cols,
                n: self.mines,
                x: self.cheated,
                f: self.noguess_fallback,
                rp: self.build_replay_data(),
            };
            meta.hist.insert(0, entry);
            if meta.hist.len() > 200 {
                meta.hist.truncate(200);
            }
            let mut kept = 0usize;
            for it in &mut meta.hist {
                if it.rp.is_some() {
                    kept += 1;
                    if kept > 20 {
                        it.rp = None;
                    }
                }
            }
        } else if win {
            if let Some(e) = meta.hist.first_mut() {
                if !e.w && e.r == self.rows && e.c == self.cols && e.n == self.mines {
                    e.w = true;
                    e.x = true;
                    e.ms = self.time_ms;
                    e.rp = self.build_replay_data();
                }
            }
        }

        if win && !self.cheated {
            let ms = self.time_ms;
            if !self.noguess_fallback {
                meta.wins += 1;
            }
            if self.mode == GameMode::NoGuess && !self.noguess_fallback {
                meta.ng += 1;
            }
            if matches!(self.difficulty, Difficulty::Easy | Difficulty::Medium | Difficulty::Hard)
                && !self.noguess_fallback
            {
                let key = self.difficulty.as_str().to_string();
                let bs = if self.mode == GameMode::NoGuess {
                    &mut meta.best_ng
                } else {
                    &mut meta.best
                };
                let prev = bs.get(&key).copied().unwrap_or(u64::MAX);
                if ms < prev {
                    is_new_record = true;
                    bs.insert(key, ms);
                }
            }
            if self.difficulty == Difficulty::Medium && !self.undo_used && self.hints_used == 0 {
                meta.clean += 1;
            }
            if ms > 0 && self.bv3 > 0 {
                let bvs = self.bv3 as f64 / (ms as f64 / 1000.0);
                if bvs > meta.best_3bvs {
                    meta.best_3bvs = bvs;
                }
                if self.useful_clicks > 0 {
                    let ioe = (self.bv3 as f64 / self.useful_clicks as f64).min(1.0);
                    if ioe > meta.best_ioe {
                        meta.best_ioe = ioe;
                    }
                }
            }
            if let Some(ref run) = self.active_run {
                if run.is_endgame {
                    if let Some(eid) = run.seed {
                        if meta.endgames_cleared.insert(eid) {
                            meta.endgames_done =
                                meta.endgames_done.max(meta.endgames_cleared.len() as u32);
                        }
                    } else {
                        meta.endgames_done = meta.endgames_done.saturating_add(1);
                    }
                }
            }
            if let Some(ref run) = self.active_run {
                if run.is_daily && !self.noguess_fallback {
                    let prev = meta.daily.get(&run.daily_date).copied().unwrap_or(u64::MAX);
                    meta.daily.insert(run.daily_date.clone(), prev.min(ms));
                } else if run.is_campaign {
                    let campaign_level = run.campaign_level;
                    if let Some((_r, _c, _m, need_ng, par_ms)) = Self::campaign_level_spec(campaign_level) {
                        let cdef = crate::core::content::campaign_pack()
                            .levels
                            .get(campaign_level);
                        let over_time = cdef
                            .and_then(|d| d.time_limit_sec)
                            .map_or(false, |tl| ms > tl.saturating_mul(1000));
                        let violated_no_mistake = cdef
                            .map_or(false, |d| d.no_mistake && self.undo_used);
                        let ok = if need_ng {
                            self.mode == GameMode::NoGuess && !self.noguess_fallback
                        } else {
                            true
                        } && !over_time && !violated_no_mistake;
                        if over_time {
                            self.show_toast("超过限时，未通过本关", 2200);
                        } else if violated_no_mistake {
                            self.show_toast("本关要求无失误通关", 2200);
                        }
                        if ok {
                            let mut earned_stars: u8 = 1;
                            if self.hints_used == 0 && ms <= par_ms {
                                earned_stars = 2;
                            }
                            if !self.undo_used && self.hints_used == 0 && ms <= par_ms {
                                earned_stars = 3;
                            }
                            let key = (campaign_level + 1).to_string();
                            let prev_stars = meta.camp_stars.get(&key).copied().unwrap_or(0);
                            if earned_stars > prev_stars {
                                meta.camp_stars.insert(key, earned_stars);
                            }
                            let total_lvs = Self::campaign_total_levels();
                            if campaign_level == meta.camp && meta.camp < total_lvs {
                                meta.camp += 1;
                            }
                            let msg = if campaign_level + 1 < total_lvs {
                                format!("第 {} 关通过 · {} 星", campaign_level + 1, earned_stars)
                            } else {
                                "战役已全部通过".to_string()
                            };
                            self.show_toast(msg, 2200);
                        }
                    }
                }
            }
        }
        let campaign_toast = self.toast_msg.as_ref().map(|(m, _)| m.clone());

        let mut unlocked_names: Vec<String> = Vec::new();
        let now_ts = chrono::Utc::now().timestamp_millis();
        let ach_pack = crate::core::content::achievement_pack();
        for def in &ach_pack.achievements {
            let already =
                meta.ach.contains_key(&def.id) || meta.ach.contains_key(&def.title);
            if !already && eval_achievement_progress(&def.condition, meta) >= def.target {
                meta.ach.insert(def.id.clone(), now_ts);
                unlocked_names.push(def.title.clone());
            }
        }
        storage::save_meta(meta);
        if !unlocked_names.is_empty() {
            audio.play(SoundEvent::Unlock, sound_enabled);
            let ach_msg = format!("解锁成就：{}", unlocked_names.join("、"));
            let combined = match campaign_toast {
                Some(c) => format!("{c} · {ach_msg}"),
                None => ach_msg,
            };
            self.show_toast(combined, 2800);
        }
        is_new_record
    }

    pub fn request_hint(&mut self, _settings: &Settings, _audio: &mut AudioEngine, _meta: &mut MetaData) {
        if self.active_campaign_def().map_or(false, |d| d.no_hint) {
            self.show_toast("本关禁止提示", 1800);
            return;
        }
        if self.first_click {
            self.show_toast("先翻开一格再用提示", 1800);
            return;
        }
        if self.placing {
            self.show_toast("棋盘生成中", 1500);
            return;
        }
        if self.game_over {
            self.show_toast("本局已结束", 1500);
            return;
        }
        if self.pending_hint.is_some() {
            return;
        }
        for i in 0..(self.rows * self.cols) {
            if self.flagged[i] && self.board[i] != -1 {
                self.cheated = true;
                self.hints_used += 1;
                self.show_toast("有旗子插错了，提示不可靠，已计为使用提示", 2400);
                return;
            }
        }
        let board = self.board.clone();
        let revealed = self.revealed.clone();
        let flagged = self.flagged.clone();
        let rows = self.rows;
        let cols = self.cols;
        let game_id = self.game_id;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_millis(2500);
            let res = analyze(
                &board,
                &revealed,
                &flagged,
                rows,
                cols,
                40,
                SOLVER_MAX_SOLUTIONS,
                true,
                true,
                deadline,
            );
            let _ = tx.send(res);
        });
        self.pending_hint = Some(PendingHint {
            rx,
            game_id,
            snapshot_clicks: self.useful_clicks,
        });
        self.show_toast("正在分析提示...", 1500);
    }

    pub fn poll_pending_hint(
        &mut self,
        settings: &Settings,
        audio: &mut AudioEngine,
        meta: &mut MetaData,
    ) {
        let Some(ph) = self.pending_hint.take() else {
            return;
        };
        if ph.game_id != self.game_id || self.game_over || ph.snapshot_clicks != self.useful_clicks {
            return;
        }
        let res = match ph.rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => {
                self.pending_hint = Some(ph);
                return;
            }
            Err(mpsc::TryRecvError::Disconnected) => return,
        };
        if res.invalid {
            self.show_toast("标记自相矛盾", 2400);
            return;
        }
        let valid_safe: Vec<(usize, usize)> = res
            .safe
            .iter()
            .copied()
            .filter(|&(r, c)| {
                let idx = r * self.cols + c;
                !self.revealed[idx] && !self.flagged[idx]
            })
            .collect();
        if !valid_safe.is_empty() {
            let pick = valid_safe[rand::random::<usize>() % valid_safe.len()];
            self.cheated = true;
            self.hints_used += 1;
            self.push_undo();
            self.useful_clicks += 1;
            self.open_cells(&[pick], pick.0, pick.1, settings, audio, meta);
            self.hint_flash = Some((pick.0 * self.cols + pick.1, Instant::now()));
            audio.play(SoundEvent::Hint, settings.sound_enabled);
            self.show_toast("已翻开一个安全格", 2200);
            return;
        }
        let valid_mines: Vec<(usize, usize)> = res
            .mines
            .iter()
            .copied()
            .filter(|&(r, c)| {
                let idx = r * self.cols + c;
                !self.revealed[idx] && !self.flagged[idx]
            })
            .collect();
        if !valid_mines.is_empty() {
            let pick = valid_mines[rand::random::<usize>() % valid_mines.len()];
            let idx = pick.0 * self.cols + pick.1;
            self.cheated = true;
            self.hints_used += 1;
            self.push_undo();
            self.flagged[idx] = true;
            self.flag_count += 1;
            self.questioned[idx] = false;
            self.flag_anim_start[idx] = Some((Instant::now(), true));
            audio.play(SoundEvent::Flag, settings.sound_enabled);
            self.capture_replay_step("提示标记", false, Some(pick));
            self.hint_flash = Some((idx, Instant::now()));
            self.show_toast("已标出一颗确定雷", 2400);
            return;
        }
        if let Some((r, c, prob)) = pick_lowest_prob(
            &res,
            &self.revealed,
            &self.flagged,
            self.rows,
            self.cols,
            self.mines,
            self.flag_count,
        ) {
            self.cheated = true;
            self.hints_used += 1;
            self.hint_flash = Some((r * self.cols + c, Instant::now()));
            audio.play(SoundEvent::Hint, settings.sound_enabled);
            self.show_toast(
                format!("已标出最低风险格（约 {}%）", (prob * 100.0).round() as u32),
                2800,
            );
        } else {
            self.show_toast("当前推不出确定的格子", 1800);
        }
    }
}

fn to_base36(mut n: usize) -> String {
    if n == 0 {
        return "0".to_string();
    }
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut buf = Vec::new();
    while n > 0 {
        buf.push(DIGITS[n % 36]);
        n /= 36;
    }
    buf.reverse();
    String::from_utf8(buf).unwrap_or_else(|_| "0".to_string())
}
