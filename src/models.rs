use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
    Custom,
    Screen,
    Camp,
    Daily,
}

impl Difficulty {
    pub fn as_str(self) -> &'static str {
        match self {
            Difficulty::Easy => "easy",
            Difficulty::Medium => "medium",
            Difficulty::Hard => "hard",
            Difficulty::Custom => "custom",
            Difficulty::Screen => "screen",
            Difficulty::Camp => "camp",
            Difficulty::Daily => "daily",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Difficulty::Easy => "简单",
            Difficulty::Medium => "中等",
            Difficulty::Hard => "困难",
            Difficulty::Custom => "自定义",
            Difficulty::Screen => "适应屏幕",
            Difficulty::Camp => "战役",
            Difficulty::Daily => "每日挑战",
        }
    }

    pub fn preset_cfg(self) -> Option<BoardConfig> {
        match self {
            Difficulty::Easy => Some(BoardConfig { rows: 9, cols: 9, mines: 10 }),
            Difficulty::Medium => Some(BoardConfig { rows: 16, cols: 16, mines: 40 }),
            Difficulty::Hard => Some(BoardConfig { rows: 16, cols: 30, mines: 99 }),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GameMode {
    Traditional,
    NoGuess,
}

impl GameMode {
    pub fn short_code(self) -> &'static str {
        match self {
            GameMode::Traditional => "t",
            GameMode::NoGuess => "n",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            GameMode::Traditional => "传统",
            GameMode::NoGuess => "无猜",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActionMode {
    Normal,
    Swap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardConfig {
    pub rows: usize,
    pub cols: usize,
    pub mines: usize,
}

impl Default for BoardConfig {
    fn default() -> Self {
        Self { rows: 16, cols: 16, mines: 40 }
    }
}

impl BoardConfig {
    pub fn sanitize(rows: usize, cols: usize, mines: usize) -> Self {
        let r = rows.clamp(5, 100);
        let c = cols.clamp(5, 100);
        let max_m = (r * c).saturating_sub(9).max(1);
        let m = mines.clamp(1, max_m);
        Self { rows: r, cols: c, mines: m }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppearanceMode {
    Auto,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NumberPaletteKind {
    Classic,
    Colorblind,
    HighContrast,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeState {
    pub preset: String,
    pub custom_hex: Option<String>,
    pub amoled: bool,
    pub nums: NumberPaletteKind,
    pub appearance: AppearanceMode,
}

impl Default for ThemeState {
    fn default() -> Self {
        Self {
            preset: "default".to_string(),
            custom_hex: None,
            amoled: false,
            nums: NumberPaletteKind::Classic,
            appearance: AppearanceMode::Auto,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub difficulty: Difficulty,
    pub mode: GameMode,
    pub action_mode: ActionMode,
    pub sound_enabled: bool,
    pub question_mark_enabled: bool,
    pub custom_rows: usize,
    pub custom_cols: usize,
    pub custom_mines: usize,
    pub noguess_time_seconds: f32,
    pub long_press_delay_ms: u64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            difficulty: Difficulty::Medium,
            mode: GameMode::Traditional,
            action_mode: ActionMode::Normal,
            sound_enabled: true,
            question_mark_enabled: false,
            custom_rows: 12,
            custom_cols: 16,
            custom_mines: 20,
            noguess_time_seconds: 6.0,
            long_press_delay_ms: 350,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayStep {
    pub t: u64,
    pub a: String,
    pub c: String,
    pub p: isize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplayData {
    pub v: u8,
    pub b: String,
    pub track: Vec<[f64; 3]>,
    pub steps: Vec<ReplayStep>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub t: i64,
    pub d: Difficulty,
    pub m: String,
    pub w: bool,
    pub ms: u64,
    pub r: usize,
    pub c: usize,
    pub n: usize,
    pub x: bool,
    pub f: bool,
    pub rp: Option<ReplayData>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ModePair {
    pub played: u32,
    pub wins: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetaData {
    pub played: u32,
    pub wins: u32,
    pub ng: u32,
    pub clean: u32,
    pub best: HashMap<String, u64>,
    pub best_ng: HashMap<String, u64>,
    pub mp_t: ModePair,
    pub mp_n: ModePair,
    pub hist: Vec<HistoryEntry>,
    pub daily: HashMap<String, u64>,
    pub camp: usize,
    pub ach: HashMap<String, i64>,
}

impl Default for MetaData {
    fn default() -> Self {
        Self {
            played: 0,
            wins: 0,
            ng: 0,
            clean: 0,
            best: HashMap::new(),
            best_ng: HashMap::new(),
            mp_t: ModePair::default(),
            mp_n: ModePair::default(),
            hist: Vec::new(),
            daily: HashMap::new(),
            camp: 0,
            ach: HashMap::new(),
        }
    }
}

pub const CAMPAIGN_LEVELS: [(usize, usize, usize, bool); 8] = [
    (8, 8, 8, false),
    (9, 9, 12, false),
    (12, 12, 22, false),
    (14, 14, 34, true),
    (16, 16, 45, false),
    (16, 20, 58, true),
    (16, 30, 85, false),
    (20, 30, 115, true),
];

pub struct AchievementDef {
    pub name: &'static str,
    pub desc: &'static str,
    pub target: Option<u32>,
}

pub const ACHIEVEMENTS: [AchievementDef; 10] = [
    AchievementDef { name: "首胜", desc: "赢得第一局", target: None },
    AchievementDef { name: "十胜", desc: "累计获胜 10 局", target: Some(10) },
    AchievementDef { name: "五十局", desc: "累计对局 50 局", target: Some(50) },
    AchievementDef { name: "快手", desc: "简单难度 30 秒内通关", target: None },
    AchievementDef { name: "困难通关", desc: "通关一次困难难度", target: None },
    AchievementDef { name: "无猜通关", desc: "赢得一局无猜模式", target: None },
    AchievementDef { name: "不求助", desc: "不用撤销和提示通关中等", target: None },
    AchievementDef { name: "连续三天", desc: "每日挑战连续完成 3 天", target: Some(3) },
    AchievementDef { name: "战役过半", desc: "通过战役前 4 关", target: Some(4) },
    AchievementDef { name: "战役通关", desc: "通过战役全部 8 关", target: Some(8) },
];

pub fn max_daily_streak(daily: &HashMap<String, u64>) -> u32 {
    let mut days: Vec<i64> = daily
        .keys()
        .filter_map(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .map(|d| d.num_days_from_ce() as i64)
        .collect();
    days.sort_unstable();
    days.dedup();
    let mut best = 0u32;
    let mut cur = 0u32;
    for i in 0..days.len() {
        if i > 0 && days[i] - days[i - 1] == 1 {
            cur += 1;
        } else {
            cur = 1;
        }
        best = best.max(cur);
    }
    best
}

use chrono::Datelike;

pub fn achievement_progress(idx: usize, meta: &MetaData) -> (bool, u32) {
    match idx {
        0 => (meta.wins >= 1, meta.wins),
        1 => (meta.wins >= 10, meta.wins),
        2 => (meta.played >= 50, meta.played),
        3 => {
            let best_t = meta.best.get("easy").copied().unwrap_or(u64::MAX);
            let best_n = meta.best_ng.get("easy").copied().unwrap_or(u64::MAX);
            (best_t.min(best_n) <= 30_000, 0)
        }
        4 => (meta.best.contains_key("hard") || meta.best_ng.contains_key("hard"), 0),
        5 => (meta.ng >= 1, meta.ng),
        6 => (meta.clean >= 1, meta.clean),
        7 => {
            let s = max_daily_streak(&meta.daily);
            (s >= 3, s)
        }
        8 => (meta.camp >= 4, meta.camp as u32),
        9 => (meta.camp >= 8, meta.camp as u32),
        _ => (false, 0),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveOverlay {
    None,
    Home,
    Settings,
    EndModal,
    Stats,
    Achievements,
    Campaign,
    Theme,
    Replay,
    BackConfirm,
}

pub fn fmt_sec(s: u64) -> String {
    if s < 60 {
        format!("{}", s)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

pub fn fmt_ms(ms: u64) -> String {
    let s = ms as f64 / 1000.0;
    if s >= 60.0 {
        let mins = (s / 60.0).floor() as u64;
        let rem = s - (mins as f64) * 60.0;
        format!("{}:{:04.1}", mins, rem)
    } else {
        format!("{:.1} 秒", s)
    }
}
