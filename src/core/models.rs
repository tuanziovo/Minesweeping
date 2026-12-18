use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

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
#[serde(default)]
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
#[serde(from = "SettingsWire")]
pub struct Settings {
    pub difficulty: Difficulty,
    pub mode: GameMode,
    pub action_mode: ActionMode,
    pub sound_enabled: bool,
    pub haptics_enabled: bool,
    /// User override; a system request to reduce motion also takes precedence.
    pub reduce_motion: bool,
    pub question_mark_enabled: bool,
    pub custom_rows: usize,
    pub custom_cols: usize,
    pub custom_mines: usize,
    pub noguess_time_seconds: f32,
    pub long_press_delay_ms: u64,
    #[serde(default)]
    pub sfx_pack: String,
    #[serde(default)]
    pub bgm_track: String,
    #[serde(default = "default_bgm_volume")]
    pub bgm_volume: f32,
}

fn default_bgm_volume() -> f32 {
    0.35
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            difficulty: Difficulty::Medium,
            mode: GameMode::Traditional,
            action_mode: ActionMode::Normal,
            sound_enabled: true,
            haptics_enabled: true,
            reduce_motion: false,
            question_mark_enabled: false,
            custom_rows: 12,
            custom_cols: 16,
            custom_mines: 20,
            noguess_time_seconds: 6.0,
            long_press_delay_ms: 350,
            sfx_pack: "mechanical".to_string(),
            bgm_track: "off".to_string(),
            bgm_volume: default_bgm_volume(),
        }
    }
}

// Keep migration in Deserialize so file loads, backups and future imports agree.
// Option distinguishes an absent legacy haptic preference from an explicit false.
#[derive(Deserialize)]
#[serde(default)]
struct SettingsWire {
    difficulty: Difficulty,
    mode: GameMode,
    action_mode: ActionMode,
    sound_enabled: bool,
    haptics_enabled: Option<bool>,
    reduce_motion: bool,
    question_mark_enabled: bool,
    custom_rows: usize,
    custom_cols: usize,
    custom_mines: usize,
    noguess_time_seconds: f32,
    long_press_delay_ms: u64,
    sfx_pack: String,
    bgm_track: String,
    bgm_volume: f32,
}

impl Default for SettingsWire {
    fn default() -> Self {
        let defaults = Settings::default();
        Self {
            difficulty: defaults.difficulty,
            mode: defaults.mode,
            action_mode: defaults.action_mode,
            sound_enabled: defaults.sound_enabled,
            haptics_enabled: None,
            reduce_motion: defaults.reduce_motion,
            question_mark_enabled: defaults.question_mark_enabled,
            custom_rows: defaults.custom_rows,
            custom_cols: defaults.custom_cols,
            custom_mines: defaults.custom_mines,
            noguess_time_seconds: defaults.noguess_time_seconds,
            long_press_delay_ms: defaults.long_press_delay_ms,
            sfx_pack: defaults.sfx_pack,
            bgm_track: defaults.bgm_track,
            bgm_volume: defaults.bgm_volume,
        }
    }
}

impl Settings {
    pub fn sanitize(&mut self) {
        self.custom_rows = self.custom_rows.clamp(5, 100);
        self.custom_cols = self.custom_cols.clamp(5, 100);
        let max_mines = (self.custom_rows * self.custom_cols).saturating_sub(9).max(1);
        self.custom_mines = self.custom_mines.clamp(1, max_mines);
        self.long_press_delay_ms = self.long_press_delay_ms.clamp(100, 1000);
        if !self.noguess_time_seconds.is_finite() {
            self.noguess_time_seconds = Settings::default().noguess_time_seconds;
        }
        self.noguess_time_seconds = ((self.noguess_time_seconds.clamp(0.1, 30.0)) * 10.0).round() / 10.0;
        if !matches!(
            self.sfx_pack.as_str(),
            "mechanical" | "electronic" | "soft" | "wooden"
        ) {
            self.sfx_pack = "mechanical".to_string();
        }
        if !matches!(self.bgm_track.as_str(), "off" | "minimal_piano" | "rain_loop") {
            self.bgm_track = "off".to_string();
        }
        if !self.bgm_volume.is_finite() {
            self.bgm_volume = default_bgm_volume();
        }
        self.bgm_volume = (self.bgm_volume.clamp(0.0, 1.0) * 100.0).round() / 100.0;
    }
}

impl From<SettingsWire> for Settings {
    fn from(wire: SettingsWire) -> Self {
        let mut s = Self {
            difficulty: wire.difficulty,
            mode: wire.mode,
            action_mode: wire.action_mode,
            sound_enabled: wire.sound_enabled,
            haptics_enabled: wire.haptics_enabled.unwrap_or(wire.sound_enabled),
            reduce_motion: wire.reduce_motion,
            question_mark_enabled: wire.question_mark_enabled,
            custom_rows: wire.custom_rows,
            custom_cols: wire.custom_cols,
            custom_mines: wire.custom_mines,
            noguess_time_seconds: wire.noguess_time_seconds,
            long_press_delay_ms: wire.long_press_delay_ms,
            sfx_pack: wire.sfx_pack,
            bgm_track: wire.bgm_track,
            bgm_volume: wire.bgm_volume,
        };
        s.sanitize();
        s
    }
}

#[cfg(test)]
mod settings_migration_tests {
    use super::*;

    #[test]
    fn legacy_haptics_inherit_sound_without_resetting_settings() {
        for sound_enabled in [false, true] {
            let json = serde_json::json!({
                "difficulty": "custom", "mode": "noguess", "action_mode": "swap",
                "sound_enabled": sound_enabled, "question_mark_enabled": true,
                "custom_rows": 23, "custom_cols": 31, "custom_mines": 99,
                "noguess_time_seconds": 9.5, "long_press_delay_ms": 675
            });
            let settings: Settings = serde_json::from_value(json).unwrap();
            assert_eq!(settings.sound_enabled, sound_enabled);
            assert_eq!(settings.haptics_enabled, sound_enabled);
            assert!(!settings.reduce_motion);
            assert_eq!(settings.difficulty, Difficulty::Custom);
            assert_eq!(settings.mode, GameMode::NoGuess);
            assert_eq!(settings.action_mode, ActionMode::Swap);
            assert!(settings.question_mark_enabled);
            assert_eq!((settings.custom_rows, settings.custom_cols, settings.custom_mines), (23, 31, 99));
            assert_eq!(settings.noguess_time_seconds, 9.5);
            assert_eq!(settings.long_press_delay_ms, 675);
        }
    }

    #[test]
    fn independent_preferences_survive_round_trip() {
        for sound in [false, true] {
            for haptics in [false, true] {
                for reduce_motion in [false, true] {
                    let json = serde_json::json!({
                        "sound_enabled": sound, "haptics_enabled": haptics,
                        "reduce_motion": reduce_motion, "custom_rows": 27
                    });
                    let settings: Settings = serde_json::from_value(json).unwrap();
                    let encoded = serde_json::to_string(&settings).unwrap();
                    let loaded: Settings = serde_json::from_str(&encoded).unwrap();
                    assert_eq!(loaded.sound_enabled, sound);
                    assert_eq!(loaded.haptics_enabled, haptics);
                    assert_eq!(loaded.reduce_motion, reduce_motion);
                    assert_eq!(loaded.custom_rows, 27);
                }
            }
        }
    }

    #[test]
    fn loaded_settings_are_sanitized_within_valid_bounds() {
        let json = serde_json::json!({
            "custom_rows": 1,
            "custom_cols": 999,
            "custom_mines": 99999,
            "long_press_delay_ms": 10,
            "noguess_time_seconds": 99.9
        });
        let settings: Settings = serde_json::from_value(json).unwrap();
        assert_eq!(settings.custom_rows, 5);
        assert_eq!(settings.custom_cols, 100);
        assert_eq!(settings.custom_mines, 5 * 100 - 9);
        assert_eq!(settings.long_press_delay_ms, 100);
        assert!((settings.noguess_time_seconds - 30.0).abs() < 1e-4);
    }

    #[test]
    fn empty_settings_use_defaults_and_invalid_types_are_rejected() {
        let settings: Settings = serde_json::from_str("{}").unwrap();
        assert!(settings.sound_enabled && settings.haptics_enabled);
        assert!(!settings.reduce_motion);
        assert_eq!(settings.custom_rows, Settings::default().custom_rows);
        assert!(serde_json::from_str::<Settings>(r#"{"haptics_enabled":"false"}"#).is_err());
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

fn deserialize_bool_or_int<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct BoolOrInt;
    impl<'de> serde::de::Visitor<'de> for BoolOrInt {
        type Value = bool;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a boolean or 0/1 integer")
        }
        fn visit_bool<E: serde::de::Error>(self, v: bool) -> Result<bool, E> {
            Ok(v)
        }
        fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<bool, E> {
            Ok(v != 0)
        }
        fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<bool, E> {
            Ok(v != 0)
        }
    }
    deserializer.deserialize_any(BoolOrInt)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub t: i64,
    pub d: Difficulty,
    pub m: String,
    #[serde(deserialize_with = "deserialize_bool_or_int")]
    pub w: bool,
    pub ms: u64,
    pub r: usize,
    pub c: usize,
    pub n: usize,
    #[serde(default, deserialize_with = "deserialize_bool_or_int")]
    pub x: bool,
    #[serde(default, deserialize_with = "deserialize_bool_or_int")]
    pub f: bool,
    #[serde(default)]
    pub rp: Option<ReplayData>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ModePair {
    pub played: u32,
    pub wins: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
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
    // 3.0 增量字段（全部 #[serde(default)] 保持旧存档无缝兼容）
    #[serde(default)]
    pub camp_stars: HashMap<String, u8>,
    #[serde(default)]
    pub endgames_done: u32,
    #[serde(default)]
    pub tutorials_done: u32,
    #[serde(default)]
    pub themes_used: u32,
    #[serde(default)]
    pub sfx_used: u32,
    #[serde(default)]
    pub replays_watched: u32,
    #[serde(default)]
    pub best_3bvs: f64,
    #[serde(default)]
    pub best_ioe: f64,
    #[serde(default)]
    pub endgames_cleared: HashSet<u32>,
    #[serde(default)]
    pub tutorials_cleared: HashSet<usize>,
    #[serde(default)]
    pub themes_seen: HashSet<String>,
    #[serde(default)]
    pub sfx_seen: HashSet<String>,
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
            camp_stars: HashMap::new(),
            endgames_done: 0,
            tutorials_done: 0,
            themes_used: 0,
            sfx_used: 0,
            replays_watched: 0,
            best_3bvs: 0.0,
            best_ioe: 0.0,
            endgames_cleared: HashSet::new(),
            tutorials_cleared: HashSet::new(),
            themes_seen: HashSet::new(),
            sfx_seen: HashSet::new(),
        }
    }
}

impl MetaData {
    /// 将 2.x 旧存档 `meta.camp` (0..=8) 自动迁移为 3.0 战役第 1–8 关的 1 星记录。
    pub fn migrate_legacy_campaign(&mut self) {
        let legacy = self.camp.min(CAMPAIGN_LEVELS.len());
        for level in 1..=legacy {
            let key = level.to_string();
            let entry = self.camp_stars.entry(key).or_insert(0);
            if *entry == 0 {
                *entry = 1;
            }
        }
    }

    pub fn total_campaign_stars(&self) -> u32 {
        self.camp_stars.values().map(|&s| s.min(3) as u32).sum()
    }
}

/// 3.0 统一成就进度计算（供胜利结算与成就页共用，避免两套判定漂移）。
pub fn eval_achievement_progress(condition: &str, meta: &MetaData) -> u32 {
    match condition {
        "win_1" | "win_10" | "win_50" | "win_100" | "win_300" | "win_1000" => meta.wins,
        "bvs_1_0" | "bvs_1_8" | "bvs_2_5" => (meta.best_3bvs * 100.0).round() as u32,
        "ioe_0_75" | "ioe_0_90" | "ioe_0_98" => (meta.best_ioe * 100.0).round() as u32,
        "ng_1" | "ng_10" | "ng_50" => meta.ng,
        "clean_1" | "clean_20" | "clean_100" => meta.clean,
        "daily_1" | "daily_7" | "daily_30" | "daily_100" => meta.daily.len() as u32,
        "daily_streak_7" | "daily_streak_30" => max_daily_streak(&meta.daily),
        "camp_10" | "camp_25" | "camp_50" => {
            meta.camp_stars.values().filter(|&&s| s > 0).count().max(meta.camp) as u32
        }
        "stars_90" => meta.total_campaign_stars(),
        "endgame_50" | "endgame_500" => meta.endgames_done.max(meta.endgames_cleared.len() as u32),
        "tut_5" | "tut_15" => meta.tutorials_done.max(meta.tutorials_cleared.len() as u32),
        "theme_3" => meta.themes_used.max(meta.themes_seen.len() as u32),
        "sfx_4" => meta.sfx_used.max(meta.sfx_seen.len() as u32),
        "replay_5" | "replay_25" => meta.replays_watched,
        _ => 0,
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
    Puzzles,
    Tutorial,
    About,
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
