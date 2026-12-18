use std::f32::consts::{FRAC_PI_4, TAU};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

#[derive(Debug, Clone, Copy)]
pub enum SoundEvent {
    Reveal { count: usize, value: i8 },
    Flag,
    Unflag,
    Undo,
    Question,
    Deny,
    Hint,
    NewGame,
    Explode,
    Win,
    Tap,
    Select,
    Unlock,
}

/// 13 个 SoundEvent 与 14 个音效文件的精确映射：
/// `Reveal` 按 `count <= 1` / `count > 1` 拆分为 `reveal_single` 与 `reveal_chord`，其余一一对应。
pub fn sfx_asset_name(event: SoundEvent) -> &'static str {
    match event {
        SoundEvent::Reveal { count, .. } => {
            if count > 1 {
                "reveal_chord"
            } else {
                "reveal_single"
            }
        }
        SoundEvent::Flag => "flag",
        SoundEvent::Unflag => "unflag",
        SoundEvent::Undo => "undo",
        SoundEvent::Question => "question",
        SoundEvent::Deny => "deny",
        SoundEvent::Hint => "hint",
        SoundEvent::NewGame => "new_game",
        SoundEvent::Explode => "explode",
        SoundEvent::Win => "win",
        SoundEvent::Tap => "tap",
        SoundEvent::Select => "select",
        SoundEvent::Unlock => "unlock",
    }
}

/// 尝试通过 Android SoundPool 播放指定音效包资源；失败或桌面端返回 false，回退 DSP 合成。
pub fn try_play_sfx_asset(pack_id: &str, event: SoundEvent, volume: f32) -> bool {
    let rate = match event {
        SoundEvent::Reveal { value, .. } if value >= 1 => 0.96 + (value.min(8) as f32) * 0.02,
        _ => 1.0,
    };
    super::jni_bridge::play_sfx_asset(pack_id, sfx_asset_name(event), volume, rate)
}

#[derive(Clone, Copy)]
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
enum Timbre {
    /// 温暖木琴/打击乐：基频 + 快速衰减的 2/3 次泛音
    Marimba,
    /// FM 晶莹钟琴：载波 + 指数衰减调制器
    Bell { mod_ratio: f32, mod_index: f32 },
    /// 柔和三角/正弦滑音：适合 UI 轻触、插拔旗
    WarmTone,
    /// 低频冲击：指数降频 + 轻微奇次谐波饱和
    SubBoom,
    /// 二阶谐振滤波白噪（LowPass / BandPass）
    FilteredNoise { bandpass: bool, q: f32 },
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))]
struct Voice {
    timbre: Timbre,
    freq_start: f32,
    freq_end: f32,
    duration: f32,
    volume: f32,
    delay: f32,
    attack: f32,
    pan: f32,
    elapsed: f32,
    phase: f32,
    mod_phase: f32,
    rng_state: u32,
    // Biquad 状态
    z1: f32,
    z2: f32,
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    coeff_tick: u8,
}

impl Voice {
    fn new(
        timbre: Timbre,
        freq_start: f32,
        freq_end: f32,
        duration: f32,
        volume: f32,
        delay: f32,
        pan: f32,
    ) -> Self {
        Self {
            timbre,
            freq_start,
            freq_end,
            duration: duration.max(0.012),
            volume,
            delay,
            attack: 0.003,
            pan: pan.clamp(-1.0, 1.0),
            elapsed: 0.0,
            phase: 0.0,
            mod_phase: 0.0,
            rng_state: 0x9E3779B9 ^ ((freq_start as u32).wrapping_mul(2654435761)),
            z1: 0.0,
            z2: 0.0,
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            coeff_tick: 0,
        }
    }

    fn marimba(freq: f32, end_freq: f32, dur: f32, vol: f32, delay: f32, pan: f32) -> Self {
        Self::new(Timbre::Marimba, freq, end_freq, dur, vol, delay, pan)
    }

    fn bell(freq: f32, dur: f32, vol: f32, delay: f32, pan: f32, mod_ratio: f32, mod_index: f32) -> Self {
        let mut v = Self::new(
            Timbre::Bell { mod_ratio, mod_index },
            freq,
            freq,
            dur,
            vol,
            delay,
            pan,
        );
        v.attack = 0.002;
        v
    }

    fn warm(freq: f32, end_freq: f32, dur: f32, vol: f32, delay: f32, pan: f32) -> Self {
        Self::new(Timbre::WarmTone, freq, end_freq, dur, vol, delay, pan)
    }

    fn sub(freq: f32, end_freq: f32, dur: f32, vol: f32, delay: f32) -> Self {
        let mut v = Self::new(Timbre::SubBoom, freq, end_freq, dur, vol, delay, 0.0);
        v.attack = 0.004;
        v
    }

    fn noise(
        dur: f32,
        vol: f32,
        cutoff: f32,
        end_cutoff: f32,
        delay: f32,
        pan: f32,
        bandpass: bool,
        q: f32,
    ) -> Self {
        let mut v = Self::new(
            Timbre::FilteredNoise { bandpass, q: q.max(0.5) },
            cutoff,
            end_cutoff,
            dur,
            vol,
            delay,
            pan,
        );
        v.attack = 0.002;
        v
    }

    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    fn update_biquad(&mut self, cutoff: f32, sample_rate: f32, bandpass: bool, q: f32) {
        let fc = cutoff.clamp(30.0, sample_rate * 0.44);
        let w0 = TAU * fc / sample_rate;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);
        let a0 = 1.0 + alpha;
        if bandpass {
            self.b0 = alpha / a0;
            self.b1 = 0.0;
            self.b2 = -alpha / a0;
        } else {
            let one_minus = 1.0 - cos_w0;
            self.b0 = (one_minus * 0.5) / a0;
            self.b1 = one_minus / a0;
            self.b2 = self.b0;
        }
        self.a1 = (-2.0 * cos_w0) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    fn sample(&mut self, dt: f32, sample_rate: f32) -> Option<(f32, f32)> {
        self.elapsed += dt;
        if self.elapsed < self.delay {
            return Some((0.0, 0.0));
        }
        let t = self.elapsed - self.delay;
        if t >= self.duration {
            return None;
        }
        let p = (t / self.duration).clamp(0.0, 1.0);
        // 平滑 ADSR：短促起音 + 自然指数/平方衰减
        let env = if t < self.attack {
            (t / self.attack).clamp(0.0, 1.0)
        } else {
            let rem = ((t - self.attack) / (self.duration - self.attack).max(0.001)).clamp(0.0, 1.0);
            (1.0 - rem).powi(2) * (1.0 - 0.15 * rem)
        };

        let raw = match self.timbre {
            Timbre::FilteredNoise { bandpass, q } => {
                self.rng_state ^= self.rng_state << 13;
                self.rng_state ^= self.rng_state >> 17;
                self.rng_state ^= self.rng_state << 5;
                let n = ((self.rng_state as f32) / (u32::MAX as f32)) * 2.0 - 1.0;
                if self.coeff_tick == 0 {
                    let cutoff = if (self.freq_start - self.freq_end).abs() > f32::EPSILON
                        && self.freq_start > 0.0
                        && self.freq_end > 0.0
                    {
                        self.freq_start * (self.freq_end / self.freq_start).powf(p)
                    } else {
                        self.freq_start
                    };
                    self.update_biquad(cutoff, sample_rate, bandpass, q);
                }
                self.coeff_tick = (self.coeff_tick + 1) & 7;
                // Direct Form II Transposed Biquad
                let y = self.b0 * n + self.z1;
                self.z1 = self.b1 * n - self.a1 * y + self.z2;
                self.z2 = self.b2 * n - self.a2 * y;
                y
            }
            Timbre::Marimba => {
                let freq = self.freq_start + (self.freq_end - self.freq_start) * p;
                self.phase = (self.phase + freq * dt) % 1.0;
                let harm_env = (1.0 - p).powi(4);
                let s1 = (self.phase * TAU).sin();
                let s2 = (self.phase * TAU * 2.0).sin() * 0.28 * harm_env;
                let s3 = (self.phase * TAU * 3.0).sin() * 0.10 * harm_env * harm_env;
                (s1 + s2 + s3) * 0.85
            }
            Timbre::Bell { mod_ratio, mod_index } => {
                let freq = self.freq_start + (self.freq_end - self.freq_start) * p;
                self.phase = (self.phase + freq * dt) % 1.0;
                self.mod_phase = (self.mod_phase + freq * mod_ratio * dt) % 1.0;
                let mod_env = (1.0 - p).powi(3);
                let modulator = (self.mod_phase * TAU).sin() * mod_index * mod_env;
                (self.phase * TAU + modulator).sin()
            }
            Timbre::WarmTone => {
                let freq = self.freq_start + (self.freq_end - self.freq_start) * p;
                self.phase = (self.phase + freq * dt) % 1.0;
                let sine = (self.phase * TAU).sin();
                let tri = 4.0 * (self.phase - 0.5).abs() - 1.0;
                sine * 0.65 + tri * 0.35
            }
            Timbre::SubBoom => {
                let freq = if self.freq_start > 0.0 && self.freq_end > 0.0 {
                    self.freq_start * (self.freq_end / self.freq_start).powf(p)
                } else {
                    self.freq_start
                };
                self.phase = (self.phase + freq * dt) % 1.0;
                let s1 = (self.phase * TAU).sin();
                let s2 = (self.phase * TAU * 2.0).sin() * 0.25 * (1.0 - p);
                (s1 + s2).tanh()
            }
        };

        let mono = raw * env * self.volume;
        // 等功率立体声声像（pan ∈ [-1, 1]）
        let theta = (self.pan + 1.0) * FRAC_PI_4;
        Some((mono * theta.cos(), mono * theta.sin()))
    }
}

pub struct AudioEngine {
    voices: Arc<Mutex<Vec<Voice>>>,
    voices_cv: Arc<Condvar>,
    started: bool,
    haptics_enabled: bool,
    sfx_pack: String,
    stop_flag: Arc<AtomicBool>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl AudioEngine {
    pub fn new() -> Self {
        Self {
            voices: Arc::new(Mutex::new(Vec::new())),
            voices_cv: Arc::new(Condvar::new()),
            started: false,
            haptics_enabled: true,
            sfx_pack: "mechanical".to_string(),
            stop_flag: Arc::new(AtomicBool::new(false)),
            worker: None,
        }
    }

    fn ensure_started(&mut self) {
        if self.started {
            return;
        }
        self.started = true;
        #[cfg(target_os = "android")]
        {
            let voices = self.voices.clone();
            let voices_cv = self.voices_cv.clone();
            let stop_flag = self.stop_flag.clone();
            if let Ok(handle) = std::thread::Builder::new()
                .name("minesweeper-audio".to_string())
                .spawn(move || {
                    android_audio_loop(voices, voices_cv, stop_flag);
                })
            {
                self.worker = Some(handle);
            }
        }
    }

    /// Set once after loading settings and whenever the preference changes.
    /// Sound remains the second argument to `play` for existing game callers.
    pub fn set_haptics_enabled(&mut self, enabled: bool) {
        self.haptics_enabled = enabled;
    }

    pub fn set_sfx_pack(&mut self, pack_id: &str) {
        if !pack_id.is_empty() {
            self.sfx_pack = pack_id.to_string();
        }
    }

    pub fn set_bgm(&mut self, track: &str, volume: f32, enabled: bool) {
        super::jni_bridge::set_ambient_bgm(track, volume, enabled);
    }

    pub fn play(&mut self, event: SoundEvent, enabled: bool) {
        if !super::android_input::is_active() {
            return;
        }
        if self.haptics_enabled {
            trigger_haptic(event);
        }
        if !enabled {
            return;
        }
        #[cfg(target_os = "android")]
        if try_play_sfx_asset(&self.sfx_pack, event, 0.85) {
            return;
        }
        self.ensure_started();
        let mut new_voices = Vec::new();
        match event {
            SoundEvent::Reveal { count, value } => {
                // 轻脆机械触感瞬态
                new_voices.push(Voice::noise(0.025, 0.09, 2600.0, 1400.0, 0.0, 0.0, true, 1.4));
                if count <= 1 {
                    const SINGLE: [f32; 9] =
                        [392.0, 440.0, 493.88, 523.25, 587.33, 659.25, 698.46, 783.99, 880.0];
                    let f = SINGLE[(value.clamp(0, 8)) as usize];
                    new_voices.push(Voice::marimba(f, f * 0.985, 0.13, 0.20, 0.0, 0.0));
                    new_voices.push(Voice::bell(f * 2.0, 0.08, 0.045, 0.004, 0.08, 2.0, 0.8));
                } else {
                    // 泛音琶音：由左向右立体声铺开 + 滤波空气感扫频
                    const CHORD: [f32; 7] = [523.25, 587.33, 659.25, 783.99, 880.0, 1046.5, 1174.66];
                    let n = (3 + (count as f32).log2().floor() as usize).min(7);
                    let span = (0.16 + 0.004 * (count as f32)).min(0.55);
                    for i in 0..n {
                        let p = i as f32 / ((n - 1).max(1) as f32);
                        let f = CHORD[i % CHORD.len()];
                        let pan = -0.45 + 0.90 * p;
                        new_voices.push(Voice::marimba(f, f, 0.17, 0.12 + 0.04 * p, p * span, pan));
                        new_voices.push(Voice::bell(
                            f * 2.0,
                            0.14,
                            0.04,
                            p * span + 0.01,
                            -pan * 0.5,
                            2.0,
                            0.6,
                        ));
                    }
                    new_voices.push(Voice::noise(
                        span + 0.14,
                        0.08,
                        550.0,
                        3600.0,
                        0.0,
                        0.0,
                        true,
                        1.5,
                    ));
                }
            }
            SoundEvent::Flag => {
                new_voices.push(Voice::noise(0.024, 0.09, 1200.0, 2200.0, 0.0, 0.0, true, 1.5));
                new_voices.push(Voice::warm(440.0, 659.25, 0.075, 0.17, 0.0, -0.1));
                new_voices.push(Voice::bell(880.0, 0.11, 0.09, 0.035, 0.15, 2.0, 0.9));
            }
            SoundEvent::Unflag => {
                new_voices.push(Voice::warm(659.25, 392.0, 0.085, 0.14, 0.0, -0.1));
                new_voices.push(Voice::noise(0.02, 0.05, 1600.0, 700.0, 0.0, 0.1, false, 1.0));
            }
            SoundEvent::Undo => {
                new_voices.push(Voice::warm(523.25, 261.63, 0.15, 0.15, 0.0, 0.0));
                new_voices.push(Voice::noise(0.13, 0.06, 1800.0, 420.0, 0.0, 0.0, true, 1.3));
            }
            SoundEvent::Question => {
                new_voices.push(Voice::bell(783.99, 0.09, 0.11, 0.0, -0.12, 2.0, 0.7));
                new_voices.push(Voice::bell(987.77, 0.11, 0.09, 0.055, 0.12, 2.0, 0.6));
            }
            SoundEvent::Deny => {
                new_voices.push(Voice::sub(175.0, 125.0, 0.09, 0.14, 0.0));
                new_voices.push(Voice::sub(165.0, 115.0, 0.10, 0.14, 0.10));
                new_voices.push(Voice::noise(0.04, 0.05, 600.0, 280.0, 0.0, 0.0, false, 1.2));
            }
            SoundEvent::Hint => {
                for (i, &f) in [1046.5, 1318.51, 1567.98, 2093.0].iter().enumerate() {
                    let pan = -0.5 + 0.33 * (i as f32);
                    new_voices.push(Voice::bell(
                        f,
                        0.22,
                        0.085,
                        0.04 + 0.055 * (i as f32),
                        pan,
                        2.756,
                        1.1,
                    ));
                }
            }
            SoundEvent::NewGame => {
                new_voices.push(Voice::noise(0.22, 0.07, 320.0, 2200.0, 0.0, 0.0, true, 1.2));
                new_voices.push(Voice::marimba(329.63, 493.88, 0.14, 0.10, 0.0, -0.15));
                new_voices.push(Voice::bell(659.25, 0.18, 0.07, 0.06, 0.15, 2.0, 0.7));
            }
            SoundEvent::Explode => {
                // 爆破瞬态 + 低频下潜轰鸣 + 共振低通余震
                new_voices.push(Voice::noise(0.06, 0.34, 4200.0, 900.0, 0.0, 0.0, false, 1.1));
                new_voices.push(Voice::noise(0.68, 0.38, 1600.0, 65.0, 0.0, 0.0, false, 1.8));
                new_voices.push(Voice::sub(115.0, 26.0, 0.60, 0.32, 0.0));
                new_voices.push(Voice::sub(68.0, 22.0, 0.72, 0.22, 0.03));
            }
            SoundEvent::Win => {
                // 温暖和弦胜利号角（主音 + 八度钟琴泛音 + 立体声分布）
                let notes = [
                    (523.25, 0.00, 0.18, -0.35),
                    (659.25, 0.10, 0.18, -0.15),
                    (783.99, 0.20, 0.18, 0.15),
                    (1046.50, 0.32, 0.20, 0.35),
                    (783.99, 0.49, 0.18, -0.20),
                    (1046.50, 0.61, 0.22, 0.20),
                    (1318.51, 0.74, 0.85, 0.00),
                ];
                for &(f, d, dur, pan) in &notes {
                    new_voices.push(Voice::marimba(f, f, dur, 0.17, d, pan));
                    new_voices.push(Voice::bell(f * 2.0, dur * 0.9, 0.06, d, -pan * 0.6, 2.0, 0.8));
                }
                // 终音和弦底层丰满度
                new_voices.push(Voice::warm(523.25, 523.25, 0.82, 0.09, 0.74, -0.25));
                new_voices.push(Voice::warm(783.99, 783.99, 0.82, 0.08, 0.74, 0.25));
            }
            SoundEvent::Tap => {
                new_voices.push(Voice::warm(640.0, 480.0, 0.038, 0.085, 0.0, 0.0));
            }
            SoundEvent::Select => {
                new_voices.push(Voice::warm(520.0, 720.0, 0.055, 0.095, 0.0, 0.0));
            }
            SoundEvent::Unlock => {
                new_voices.push(Voice::bell(783.99, 0.16, 0.14, 0.0, -0.2, 2.0, 0.9));
                new_voices.push(Voice::bell(1174.66, 0.30, 0.14, 0.09, 0.2, 2.0, 1.0));
                new_voices.push(Voice::bell(1567.98, 0.36, 0.08, 0.16, 0.0, 2.756, 0.7));
            }
        }
        if let Ok(mut guard) = self.voices.lock() {
            if guard.len() < 64 {
                guard.extend(new_voices);
            }
            self.voices_cv.notify_one();
        }
    }
}


impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        self.voices_cv.notify_all();
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

#[cfg(all(test, not(target_os = "android")))]
mod feedback_tests {
    use super::*;

    #[test]
    fn silent_feedback_does_not_start_or_queue_audio() {
        let mut audio = AudioEngine::new();
        for haptics in [false, true] {
            audio.set_haptics_enabled(haptics);
            audio.play(SoundEvent::Flag, false);
            assert!(!audio.started);
            assert!(audio.voices.lock().unwrap().is_empty());
        }
    }

    #[test]
    fn disabling_haptics_does_not_disable_sound() {
        let mut audio = AudioEngine::new();
        audio.set_haptics_enabled(false);
        audio.play(SoundEvent::Flag, true);
        assert!(audio.started);
        assert!(!audio.voices.lock().unwrap().is_empty());
    }
}

#[cfg(not(target_os = "android"))]
fn trigger_haptic(_event: SoundEvent) {}

#[cfg(target_os = "android")]
fn trigger_haptic(event: SoundEvent) {
    let (ms, amp): (i64, i32) = match event {
        SoundEvent::Reveal { count, .. } => {
            if count > 1 {
                (16, 110)
            } else {
                (7, 55)
            }
        }
        SoundEvent::Flag => (22, 130),
        SoundEvent::Unflag | SoundEvent::Undo => (12, 80),
        SoundEvent::Deny => (28, 160),
        SoundEvent::Hint => (18, 100),
        SoundEvent::Explode => (95, 255),
        SoundEvent::Win => (65, 200),
        SoundEvent::Unlock => (36, 170),
        _ => return,
    };
    static HAPTIC_TX: std::sync::OnceLock<std::sync::mpsc::SyncSender<(i64, i32)>> =
        std::sync::OnceLock::new();
    let tx = HAPTIC_TX.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::sync_channel::<(i64, i32)>(8);
        let _ = std::thread::Builder::new()
            .name("minesweeper-haptic".to_string())
            .spawn(move || {
                // 使用 ApplicationContext 获取 Vibrator 并缓存 GlobalRef，避免长期持有首个 Activity 裸引用；
                // 异常或 Activity 重建时重置并重新获取。
                let mut vib_global: Option<jni::objects::GlobalRef> = None;
                let mut sdk_int: i32 = 24;

                let acquire_vibrator = |env: &mut jni::JNIEnv<'_>, activity: &jni::objects::JObject<'_>|
                 -> Option<(jni::objects::GlobalRef, i32)> {
                    let app_ctx = super::jni_bridge::get_app_context(env, activity)?;
                    let Ok(svc_name) = env.new_string("vibrator") else {
                        super::jni_bridge::clear_jni_exception(env);
                        return None;
                    };
                    let vib_obj = match env
                        .call_method(
                            &app_ctx,
                            "getSystemService",
                            "(Ljava/lang/String;)Ljava/lang/Object;",
                            &[(&svc_name).into()],
                        )
                        .and_then(|v| v.l())
                    {
                        Ok(obj) if !obj.is_null() => obj,
                        Ok(_) => return None,
                        Err(_) => {
                            super::jni_bridge::clear_jni_exception(env);
                            return None;
                        }
                    };
                    let global = match env.new_global_ref(vib_obj) {
                        Ok(g) => g,
                        Err(_) => {
                            super::jni_bridge::clear_jni_exception(env);
                            return None;
                        }
                    };
                    let sdk = match env
                        .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")
                        .and_then(|v| v.i())
                    {
                        Ok(v) => v,
                        Err(_) => {
                            super::jni_bridge::clear_jni_exception(env);
                            24
                        }
                    };
                    Some((global, sdk))
                };

                while let Ok((ms, amp)) = rx.recv() {
                    if !super::android_input::is_active() {
                        continue;
                    }
                    super::jni_bridge::with_env(|env, activity| {
                        if vib_global.is_none() {
                            if let Some((g, sdk)) = acquire_vibrator(env, activity) {
                                vib_global = Some(g);
                                sdk_int = sdk;
                            } else {
                                return None;
                            }
                        }
                        let Some(vib_ref) = vib_global.as_ref() else {
                            return None;
                        };
                        let vib_obj = vib_ref.as_obj();
                        if sdk_int >= 26 {
                            match env.call_static_method(
                                "android/os/VibrationEffect",
                                "createOneShot",
                                "(JI)Landroid/os/VibrationEffect;",
                                &[ms.into(), amp.into()],
                            ) {
                                Ok(effect) => {
                                    if let Ok(eff_obj) = effect.l() {
                                        if env
                                            .call_method(
                                                vib_obj,
                                                "vibrate",
                                                "(Landroid/os/VibrationEffect;)V",
                                                &[(&eff_obj).into()],
                                            )
                                            .is_err()
                                        {
                                            super::jni_bridge::clear_jni_exception(env);
                                            vib_global = None;
                                        }
                                        let _ = env.delete_local_ref(eff_obj);
                                        return Some(());
                                    }
                                }
                                Err(_) => {
                                    super::jni_bridge::clear_jni_exception(env);
                                }
                            }
                        }
                        if env.call_method(vib_obj, "vibrate", "(J)V", &[ms.into()]).is_err() {
                            super::jni_bridge::clear_jni_exception(env);
                            vib_global = None;
                        }
                        Some(())
                    });
                }
            });
        tx
    });
    let _ = tx.try_send((ms, amp));
}

#[cfg(target_os = "android")]
fn android_audio_loop(voices: Arc<Mutex<Vec<Voice>>>, voices_cv: Arc<Condvar>, stop_flag: Arc<AtomicBool>) {
    use jni::objects::JValue;
    let ctx = ndk_context::android_context();
    let Ok(vm) = (unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }) else {
        return;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return;
    };

    const SAMPLE_RATE: i32 = 44100;
    const CHANNEL_OUT_STEREO: i32 = 12;
    const ENCODING_PCM_16BIT: i32 = 2;
    const CHUNK_FRAMES: usize = 512;

    let min_buf = match env
        .call_static_method(
            "android/media/AudioTrack",
            "getMinBufferSize",
            "(III)I",
            &[
                SAMPLE_RATE.into(),
                CHANNEL_OUT_STEREO.into(),
                ENCODING_PCM_16BIT.into(),
            ],
        )
        .and_then(|v| v.i())
    {
        Ok(v) => v,
        Err(_) => {
            super::jni_bridge::clear_jni_exception(&mut env);
            8192
        }
    }
    .max((CHUNK_FRAMES * 4) as i32);

    let track = match env.new_object(
        "android/media/AudioTrack",
        "(IIIIII)V",
        &[
            JValue::Int(3), // STREAM_MUSIC
            JValue::Int(SAMPLE_RATE),
            JValue::Int(CHANNEL_OUT_STEREO),
            JValue::Int(ENCODING_PCM_16BIT),
            JValue::Int(min_buf),
            JValue::Int(1), // MODE_STREAM
        ],
    ) {
        Ok(obj) => obj,
        Err(_) => {
            super::jni_bridge::clear_jni_exception(&mut env);
            return;
        }
    };
    if env.call_method(&track, "play", "()V", &[]).is_err() {
        super::jni_bridge::clear_jni_exception(&mut env);
    }

    let jbuf = match env.new_short_array((CHUNK_FRAMES * 2) as i32) {
        Ok(arr) => arr,
        Err(_) => {
            super::jni_bridge::clear_jni_exception(&mut env);
            if env.call_method(&track, "release", "()V", &[]).is_err() {
                super::jni_bridge::clear_jni_exception(&mut env);
            }
            return;
        }
    };
    let mut pcm = vec![0i16; CHUNK_FRAMES * 2];
    let dt = 1.0 / (SAMPLE_RATE as f32);

    // 轻量立体声早期反射环形缓冲区（17ms & 29ms 交叉反射，赋予空间感）
    const DELAY_LEN: usize = 2048;
    const TAP_L: usize = 750;  // ~17ms @ 44.1kHz
    const TAP_R: usize = 1280; // ~29ms @ 44.1kHz
    let mut rev_l = vec![0.0f32; DELAY_LEN];
    let mut rev_r = vec![0.0f32; DELAY_LEN];
    let mut rev_idx: usize = 0;
    let mut tail_frames: usize = 0;
    let mut paused = false;

    while !stop_flag.load(Ordering::Relaxed) {
        if !super::android_input::is_active() {
            if let Ok(mut guard) = voices.lock() {
                guard.clear();
            }
            if !paused {
                if env.call_method(&track, "pause", "()V", &[]).is_err() { super::jni_bridge::clear_jni_exception(&mut env); }
                if env.call_method(&track, "flush", "()V", &[]).is_err() { super::jni_bridge::clear_jni_exception(&mut env); }
                rev_l.fill(0.0);
                rev_r.fill(0.0);
                tail_frames = 0;
                paused = true;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
            continue;
        }
        if paused {
            if env.call_method(&track, "play", "()V", &[]).is_err() { super::jni_bridge::clear_jni_exception(&mut env); }
            paused = false;
        }
        let has_audio = {
            let mut guard = match voices.lock() {
                Ok(g) => g,
                Err(_) => break,
            };
            if !guard.is_empty() {
                tail_frames = 2200; // 留出约 50ms 空间尾音
            }
            if guard.is_empty() && tail_frames == 0 {
                let _ = voices_cv.wait_timeout(guard, std::time::Duration::from_millis(250));
                false
            } else {
                for frame in 0..CHUNK_FRAMES {
                    let mut sum_l = 0.0f32;
                    let mut sum_r = 0.0f32;
                    guard.retain_mut(|v| {
                        if let Some((l, r)) = v.sample(dt, SAMPLE_RATE as f32) {
                            sum_l += l;
                            sum_r += r;
                            true
                        } else {
                            false
                        }
                    });

                    let dl = rev_l[(rev_idx + DELAY_LEN - TAP_L) & (DELAY_LEN - 1)];
                    let dr = rev_r[(rev_idx + DELAY_LEN - TAP_R) & (DELAY_LEN - 1)];
                    rev_l[rev_idx] = sum_l + dr * 0.16;
                    rev_r[rev_idx] = sum_r + dl * 0.16;
                    rev_idx = (rev_idx + 1) & (DELAY_LEN - 1);

                    let out_l = (sum_l + dr * 0.14).tanh();
                    let out_r = (sum_r + dl * 0.14).tanh();
                    pcm[frame * 2] = (out_l.clamp(-0.98, 0.98) * 32767.0) as i16;
                    pcm[frame * 2 + 1] = (out_r.clamp(-0.98, 0.98) * 32767.0) as i16;
                }
                if guard.is_empty() {
                    tail_frames = tail_frames.saturating_sub(CHUNK_FRAMES);
                }
                true
            }
        };

        if has_audio {
            if env.set_short_array_region(&jbuf, 0, &pcm).is_err() {
                super::jni_bridge::clear_jni_exception(&mut env);
            } else if env
                .call_method(
                    &track,
                    "write",
                    "([SII)I",
                    &[
                        (&jbuf).into(),
                        0i32.into(),
                        ((CHUNK_FRAMES * 2) as i32).into(),
                    ],
                )
                .is_err()
            {
                super::jni_bridge::clear_jni_exception(&mut env);
            }
        }
    }
    if env.call_method(&track, "pause", "()V", &[]).is_err() {
        super::jni_bridge::clear_jni_exception(&mut env);
    }
    if env.call_method(&track, "flush", "()V", &[]).is_err() {
        super::jni_bridge::clear_jni_exception(&mut env);
    }
    if env.call_method(&track, "stop", "()V", &[]).is_err() {
        super::jni_bridge::clear_jni_exception(&mut env);
    }
    if env.call_method(&track, "release", "()V", &[]).is_err() {
        super::jni_bridge::clear_jni_exception(&mut env);
    }
}
