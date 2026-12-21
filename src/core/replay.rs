use crate::core::models::ReplayData;
use std::time::Instant;

pub struct ReplayPlayer {
    pub active: bool,
    pub rows: usize,
    pub cols: usize,
    pub board: String,
    pub state: Vec<u8>,
    pub wrong_flags: Vec<bool>,
    pub exploded_idx: Option<usize>,
    pub mine_total: usize,
    pub timeline: Vec<u64>,
    pub track: Vec<[f64; 3]>,
    pub steps_actions: Vec<String>,
    pub steps_changes: Vec<String>,
    pub steps_pos: Vec<isize>,
    pub final_t: u64,
    pub shown: isize,
    pub target: usize,
    pub playhead_ms: f64,
    pub playing: bool,
    pub last_tick: Instant,
    pub speed: f32,
    pub pulse: Option<(usize, Instant)>,
    pub scale: f32,
    pub offset: egui::Vec2,
}

impl ReplayPlayer {
    pub fn new() -> Self {
        Self {
            active: false,
            rows: 0,
            cols: 0,
            board: String::new(),
            state: Vec::new(),
            wrong_flags: Vec::new(),
            exploded_idx: None,
            mine_total: 0,
            timeline: Vec::new(),
            track: Vec::new(),
            steps_actions: Vec::new(),
            steps_changes: Vec::new(),
            steps_pos: Vec::new(),
            final_t: 0,
            shown: -1,
            target: 0,
            playhead_ms: 0.0,
            playing: false,
            last_tick: Instant::now(),
            speed: 1.0,
            pulse: None,
            scale: 1.0,
            offset: egui::Vec2::ZERO,
        }
    }

    pub fn open(&mut self, rows: usize, cols: usize, rp: &ReplayData) -> bool {
        if rp.v != 1 || rows == 0 || cols == 0 || rp.b.len() != rows * cols || rp.steps.is_empty() {
            return false;
        }
        let n = rows * cols;
        let mut tl = Vec::with_capacity(rp.steps.len());
        let mut prev: Option<u64> = None;
        let mut actions = Vec::with_capacity(rp.steps.len());
        let mut changes = Vec::with_capacity(rp.steps.len());
        let mut positions = Vec::with_capacity(rp.steps.len());

        for st in &rp.steps {
            let mut t = st.t;
            if let Some(p) = prev {
                if t <= p {
                    t = p + 90;
                }
            }
            tl.push(t);
            prev = Some(t);
            actions.push(st.a.clone());
            changes.push(st.c.clone());
            positions.push(st.p);
        }

        let mut track = rp.track.clone();
        // Older replay entries can lack a cursor track; reconstruct the visible
        // action-to-action path from recorded step positions as a fallback.
        if track.is_empty() {
            for (idx, &stored_cell) in positions.iter().enumerate() {
                let cell = if stored_cell >= 0 && (stored_cell as usize) < n {
                    Some(stored_cell as usize)
                } else {
                    changes[idx]
                        .split(',')
                        .next()
                        .and_then(|change| change.split_once(':'))
                        .and_then(|(index, _)| usize::from_str_radix(index, 36).ok())
                        .filter(|&cell| cell < n)
                };
                if let Some(cell) = cell {
                    track.push([tl[idx] as f64, (cell % cols) as f64 + 0.5, (cell / cols) as f64 + 0.5]);
                }
            }
        }

        self.active = true;
        self.rows = rows;
        self.cols = cols;
        self.board = rp.b.clone();
        self.state = vec![0; n];
        self.wrong_flags = vec![false; n];
        self.exploded_idx = None;
        self.mine_total = rp.b.bytes().filter(|&b| b == b'm').count();
        self.final_t = *tl.last().unwrap_or(&0);
        self.timeline = tl;
        self.track = track;
        self.steps_actions = actions;
        self.steps_changes = changes;
        self.steps_pos = positions;
        self.shown = -1;
        self.target = 0;
        self.playhead_ms = 0.0;
        self.playing = false;
        self.last_tick = Instant::now();
        self.speed = 1.0;
        self.pulse = None;
        self.scale = 1.0;
        self.offset = egui::Vec2::ZERO;
        self.show_to(0);
        true
    }

    pub fn close(&mut self) {
        self.active = false;
        self.playing = false;
    }

    pub fn toggle_play(&mut self) {
        if self.playing {
            self.playing = false;
            return;
        }
        if self.shown as usize >= self.steps_actions.len().saturating_sub(1) {
            self.playhead_ms = self.timeline.first().copied().unwrap_or(0) as f64;
            self.target = 0;
            self.show_to(0);
        }
        self.playing = true;
        self.last_tick = Instant::now();
    }

    /// 跳转到指定步。
    ///
    /// 对应网页版 `rpSeek(idx, user)`：用户拖动进度条时不打断播放状态，
    /// 播放头直接对齐目标步的时间戳（网页版 `RP.target = idx; RP.playhead = tl[idx]`）。
    /// `pause` 为 true 时才显式暂停（对应网页版点按钮的 `rpSeek(i)`）。
    pub fn seek_ex(&mut self, idx: usize, pause: bool) {
        if pause {
            self.playing = false;
        }
        let max_idx = self.steps_actions.len().saturating_sub(1);
        let idx = idx.min(max_idx);
        self.playhead_ms = self.timeline.get(idx).copied().unwrap_or(0) as f64;
        self.target = idx;
        self.show_to(idx);
    }

    pub fn seek(&mut self, idx: usize) {
        self.seek_ex(idx, true);
    }

    pub fn tick(&mut self) {
        if !self.active || !self.playing {
            return;
        }
        let now = Instant::now();
        let dt_ms = (now - self.last_tick).as_secs_f64() * 1000.0 * (self.speed as f64);
        self.last_tick = now;
        self.playhead_ms = (self.playhead_ms + dt_ms).min(self.final_t as f64);

        let idx = self
            .timeline
            .partition_point(|&t| (t as f64) <= self.playhead_ms)
            .saturating_sub(1)
            .min(self.steps_actions.len().saturating_sub(1));
        if idx != self.target {
            self.target = idx;
            self.show_to(idx);
        }
        if self.playhead_ms >= self.final_t as f64 {
            self.playing = false;
        }
    }

    fn show_to(&mut self, idx: usize) {
        let max_idx = self.steps_actions.len().saturating_sub(1);
        let idx = idx.min(max_idx);
        if (idx as isize) < self.shown {
            self.pulse = None;
            self.state.fill(0);
            self.wrong_flags.fill(false);
            self.exploded_idx = None;
            self.shown = -1;
        }
        let start = (self.shown + 1) as usize;
        for s in start..=idx {
            self.apply_step(s);
        }
        self.shown = idx as isize;
    }

    fn apply_step(&mut self, step_idx: usize) {
        let ch = &self.steps_changes[step_idx];
        let act = &self.steps_actions[step_idx];
        let pos = self.steps_pos[step_idx];
        if act == "撤销" {
            self.wrong_flags.fill(false);
            self.exploded_idx = None;
        }
        if !ch.is_empty() {
            for tok in ch.split(',') {
                if let Some((i_str, v_str)) = tok.split_once(':') {
                    if let (Ok(i), Ok(v)) = (usize::from_str_radix(i_str, 36), v_str.parse::<u8>()) {
                        if i < self.state.len() && v <= 3 {
                            self.state[i] = v;
                            if v != 2 {
                                self.wrong_flags[i] = false;
                            }
                            if v != 1 && self.exploded_idx == Some(i) {
                                self.exploded_idx = None;
                            }
                        }
                    }
                }
            }
        }
        if act == "失败结算" {
            let bytes = self.board.as_bytes();
            for i in 0..self.state.len() {
                if self.state[i] == 2 && bytes.get(i).copied() != Some(b'm') {
                    self.wrong_flags[i] = true;
                }
            }
            if pos >= 0 && (pos as usize) < self.state.len() && self.state[pos as usize] == 1 {
                self.exploded_idx = Some(pos as usize);
            }
        }
        if (act == "翻开" || act == "标记") && pos >= 0 && (pos as usize) < self.state.len() {
            self.pulse = Some((pos as usize, Instant::now()));
        }
    }

    pub fn cursor_pos(&self) -> Option<(f32, f32)> {
        if self.track.is_empty() || self.playhead_ms < self.track[0][0] {
            return None;
        }
        let lo = self.track.partition_point(|p| p[0] <= self.playhead_ms);
        let a = self.track[lo.saturating_sub(1)];
        let mut x = a[1];
        let mut y = a[2];
        if lo < self.track.len() {
            let b = self.track[lo];
            let gap = (b[0] - a[0]).max(1.0);
            let dur = if gap > 220.0 {
                ((b[1] - a[1]).hypot(b[2] - a[2]) * 42.0).clamp(85.0, 190.0)
            } else {
                gap
            };
            let st = b[0] - dur;
            if self.playhead_ms > st {
                let t = ((self.playhead_ms - st) / dur).clamp(0.0, 1.0);
                let e = t * t * (3.0 - 2.0 * t);
                x += (b[1] - x) * e;
                y += (b[2] - y) * e;
            }
        }
        Some((x as f32, y as f32))
    }

    pub fn flag_count(&self) -> usize {
        self.state.iter().filter(|&&s| s == 2).count()
    }
}

#[cfg(test)]
mod replay_cursor_tests {
    use super::*;
    use crate::core::models::{ReplayData, ReplayStep};

    #[test]
    fn cursor_interpolates_recorded_free_pointer_path() {
        let mut replay = ReplayPlayer::new();
        replay.track = vec![[0.0, 0.5, 0.5], [100.0, 2.5, 0.5]];
        replay.playhead_ms = 50.0;
        let (x, y) = replay.cursor_pos().unwrap();
        assert!((x - 1.5).abs() < 0.001);
        assert!((y - 0.5).abs() < 0.001);
    }

    #[test]
    fn legacy_replay_reconstructs_cursor_from_action_positions() {
        let mut replay = ReplayPlayer::new();
        let data = ReplayData {
            v: 1,
            b: "0000".into(),
            track: Vec::new(),
            steps: vec![
                ReplayStep { t: 0, a: "开始".into(), c: String::new(), p: -1 },
                ReplayStep { t: 100, a: "翻开".into(), c: "2:1".into(), p: -1 },
            ],
        };
        assert!(replay.open(2, 2, &data));
        replay.seek(1);
        assert_eq!(replay.cursor_pos(), Some((0.5, 1.5)));
    }
}
