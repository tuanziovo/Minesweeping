use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};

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

#[derive(Clone, Copy)]
enum WaveType {
    Sine,
    Triangle,
    Square,
    Noise,
}

// 以下字段/方法仅在 Android 音频线程（android_audio_loop）中使用；
// 桌面目标下不参与编译。
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
struct Voice {
    wave: WaveType,
    freq_start: f32,
    freq_end: f32,
    duration: f32,
    volume: f32,
    delay: f32,
    attack: f32,
    elapsed: f32,
    phase: f32,
    rng_state: u32,
    lp_state: f32,
}

impl Voice {
    fn tone(wave: WaveType, freq: f32, end_freq: f32, duration: f32, volume: f32, delay: f32) -> Self {
        Self {
            wave,
            freq_start: freq,
            freq_end: end_freq,
            duration: duration.max(0.01),
            volume,
            delay,
            attack: 0.004,
            elapsed: 0.0,
            phase: 0.0,
            rng_state: 0x12345678,
            lp_state: 0.0,
        }
    }

    fn noise(duration: f32, volume: f32, cutoff: f32, cutoff_end: f32, delay: f32) -> Self {
        Self {
            wave: WaveType::Noise,
            freq_start: cutoff,
            freq_end: cutoff_end,
            duration: duration.max(0.01),
            volume,
            delay,
            attack: 0.004,
            elapsed: 0.0,
            phase: 0.0,
            rng_state: 0x9E3779B9,
            lp_state: 0.0,
        }
    }

    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    fn sample(&mut self, dt: f32, sample_rate: f32) -> Option<f32> {
        self.elapsed += dt;
        if self.elapsed < self.delay {
            return Some(0.0);
        }
        let t = self.elapsed - self.delay;
        if t >= self.duration {
            return None;
        }
        let p = (t / self.duration).clamp(0.0, 1.0);
        let env = if t < self.attack {
            (t / self.attack).clamp(0.0, 1.0)
        } else {
            let rem = ((t - self.attack) / (self.duration - self.attack).max(0.001)).clamp(0.0, 1.0);
            (1.0 - rem).powi(2)
        };

        let raw = match self.wave {
            WaveType::Noise => {
                self.rng_state ^= self.rng_state << 13;
                self.rng_state ^= self.rng_state >> 17;
                self.rng_state ^= self.rng_state << 5;
                let n = ((self.rng_state as f32) / (u32::MAX as f32)) * 2.0 - 1.0;
                // 对应网页版 Web Audio 滤波器：
                //   setValueAtTime(cutoff) + exponentialRampToValueAtTime(endCutoff, t + duration)
                let cutoff = if (self.freq_start - self.freq_end).abs() > f32::EPSILON
                    && self.freq_start > 0.0
                    && self.freq_end > 0.0
                {
                    self.freq_start * (self.freq_end / self.freq_start).powf(p)
                } else {
                    self.freq_start
                };
                let alpha = (TAU * cutoff / sample_rate).clamp(0.02, 0.95);
                self.lp_state += alpha * (n - self.lp_state);
                self.lp_state
            }
            _ => {
                let freq = self.freq_start + (self.freq_end - self.freq_start) * p;
                self.phase = (self.phase + freq * dt) % 1.0;
                match self.wave {
                    WaveType::Sine => (self.phase * TAU).sin(),
                    WaveType::Triangle => 4.0 * (self.phase - 0.5).abs() - 1.0,
                    WaveType::Square => {
                        if self.phase < 0.5 {
                            1.0
                        } else {
                            -1.0
                        }
                    }
                    WaveType::Noise => 0.0,
                }
            }
        };
        Some(raw * env * self.volume)
    }
}

pub struct AudioEngine {
    voices: Arc<Mutex<Vec<Voice>>>,
    started: bool,
}

impl AudioEngine {
    pub fn new() -> Self {
        Self {
            voices: Arc::new(Mutex::new(Vec::new())),
            started: false,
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
            std::thread::spawn(move || {
                android_audio_loop(voices);
            });
        }
    }

    pub fn play(&mut self, event: SoundEvent, enabled: bool) {
        if !enabled {
            return;
        }
        self.ensure_started();
        trigger_haptic(event);
        let mut new_voices = Vec::new();
        match event {
            SoundEvent::Reveal { count, value } => {
                new_voices.push(Voice::noise(0.03, 0.1, 2500.0, 2500.0, 0.0));
                if count <= 1 {
                    const SINGLE: [f32; 9] = [392.0, 440.0, 494.0, 523.0, 587.0, 659.0, 698.0, 784.0, 880.0];
                    let f = SINGLE[(value.clamp(0, 8)) as usize];
                    new_voices.push(Voice::tone(WaveType::Triangle, f, f * 0.96, 0.11, 0.17, 0.0));
                    new_voices.push(Voice::tone(WaveType::Sine, f * 2.0, f * 2.0, 0.06, 0.05, 0.0));
                } else {
                    const CHORD: [f32; 7] = [523.0, 587.0, 659.0, 784.0, 880.0, 1047.0, 1175.0];
                    let n = (3 + (count as f32).log2().floor() as usize).min(7);
                    let span = (0.16 + 0.004 * (count as f32)).min(0.6);
                    for i in 0..n {
                        let p = i as f32 / ((n - 1).max(1) as f32);
                        let f = CHORD[i % CHORD.len()];
                        new_voices.push(Voice::tone(
                            WaveType::Triangle,
                            f,
                            f,
                            0.13,
                            0.10 + 0.05 * p,
                            p * span,
                        ));
                    }
                    // 网页版：noise({ duration: span + 0.1, volume: 0.07, cutoff: 600, endCutoff: 3200, q: 1.2 })
                    new_voices.push(Voice::noise(span + 0.1, 0.07, 600.0, 3200.0, 0.0));
                }
            }
            SoundEvent::Flag => {
                new_voices.push(Voice::noise(0.03, 0.1, 900.0, 900.0, 0.0));
                new_voices.push(Voice::tone(WaveType::Sine, 440.0, 660.0, 0.07, 0.15, 0.0));
                new_voices.push(Voice::tone(WaveType::Triangle, 880.0, 880.0, 0.05, 0.08, 0.05));
            }
            SoundEvent::Unflag => {
                new_voices.push(Voice::tone(WaveType::Sine, 660.0, 400.0, 0.08, 0.12, 0.0));
            }
            SoundEvent::Undo => {
                new_voices.push(Voice::tone(WaveType::Triangle, 500.0, 250.0, 0.14, 0.13, 0.0));
                new_voices.push(Voice::noise(0.12, 0.05, 1500.0, 500.0, 0.0));
            }
            SoundEvent::Question => {
                new_voices.push(Voice::tone(WaveType::Sine, 784.0, 988.0, 0.07, 0.11, 0.0));
                new_voices.push(Voice::tone(WaveType::Sine, 988.0, 988.0, 0.05, 0.07, 0.06));
            }
            SoundEvent::Deny => {
                new_voices.push(Voice::tone(WaveType::Square, 180.0, 140.0, 0.10, 0.07, 0.0));
                new_voices.push(Voice::tone(WaveType::Square, 180.0, 140.0, 0.10, 0.07, 0.11));
            }
            SoundEvent::Hint => {
                for (i, &f) in [1047.0, 1319.0, 1568.0, 2093.0].iter().enumerate() {
                    new_voices.push(Voice::tone(WaveType::Sine, f, f, 0.12, 0.07, 0.06 + 0.05 * i as f32));
                }
            }
            SoundEvent::NewGame => {
                new_voices.push(Voice::noise(0.22, 0.08, 300.0, 1800.0, 0.0));
                new_voices.push(Voice::tone(WaveType::Sine, 330.0, 494.0, 0.12, 0.07, 0.0));
            }
            SoundEvent::Explode => {
                new_voices.push(Voice::noise(0.55, 0.35, 1400.0, 80.0, 0.0));
                new_voices.push(Voice::tone(WaveType::Sine, 110.0, 32.0, 0.50, 0.22, 0.0));
            }
            SoundEvent::Win => {
                let notes = [
                    (523.0, 0.0, 0.16),
                    (659.0, 0.1, 0.16),
                    (784.0, 0.2, 0.16),
                    (1047.0, 0.32, 0.16),
                    (784.0, 0.5, 0.16),
                    (1047.0, 0.62, 0.16),
                    (1319.0, 0.74, 0.70),
                ];
                for &(f, d, dur) in &notes {
                    new_voices.push(Voice::tone(WaveType::Triangle, f, f, dur, 0.15, d));
                    new_voices.push(Voice::tone(WaveType::Sine, f * 2.0, f * 2.0, dur * 0.85, 0.05, d));
                }
            }
            SoundEvent::Tap => {
                new_voices.push(Voice::tone(WaveType::Triangle, 620.0, 520.0, 0.04, 0.08, 0.0));
            }
            SoundEvent::Select => {
                new_voices.push(Voice::tone(WaveType::Sine, 520.0, 700.0, 0.06, 0.09, 0.0));
            }
            SoundEvent::Unlock => {
                new_voices.push(Voice::tone(WaveType::Triangle, 784.0, 784.0, 0.12, 0.12, 0.0));
                new_voices.push(Voice::tone(WaveType::Triangle, 1175.0, 1175.0, 0.24, 0.12, 0.10));
            }
        }
        if let Ok(mut guard) = self.voices.lock() {
            if guard.len() < 40 {
                guard.extend(new_voices);
            }
        }
    }
}

#[cfg(not(target_os = "android"))]
fn trigger_haptic(_event: SoundEvent) {}

#[cfg(target_os = "android")]
fn trigger_haptic(event: SoundEvent) {
    let ms: i64 = match event {
        SoundEvent::Reveal { count, .. } => if count > 1 { 18 } else { 8 },
        SoundEvent::Flag => 25,
        SoundEvent::Unflag | SoundEvent::Undo => 15,
        SoundEvent::Deny => 30,
        SoundEvent::Hint => 20,
        SoundEvent::Explode => 90,
        SoundEvent::Win => 70,
        SoundEvent::Unlock => 40,
        _ => return,
    };
    std::thread::spawn(move || {
        let ctx = ndk_context::android_context();
        let Ok(vm) = (unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }) else { return };
        let Ok(mut env) = vm.attach_current_thread() else { return };
        let activity = unsafe { jni::objects::JObject::from_raw(ctx.context().cast()) };
        let Ok(svc_name) = env.new_string("vibrator") else { return };
        let Ok(vib) = env.call_method(
            &activity,
            "getSystemService",
            "(Ljava/lang/String;)Ljava/lang/Object;",
            &[(&svc_name).into()],
        ) else { return };
        let Ok(vib_obj) = vib.l() else { return };
        if vib_obj.is_null() {
            return;
        }
        let sdk_int = env
            .get_static_field("android/os/Build$VERSION", "SDK_INT", "I")
            .and_then(|v| v.i())
            .unwrap_or(24);
        if sdk_int >= 26 {
            if let Ok(effect) = env.call_static_method(
                "android/os/VibrationEffect",
                "createOneShot",
                "(JI)Landroid/os/VibrationEffect;",
                &[ms.into(), (-1i32).into()],
            ) {
                if let Ok(eff_obj) = effect.l() {
                    let _ = env.call_method(
                        &vib_obj,
                        "vibrate",
                        "(Landroid/os/VibrationEffect;)V",
                        &[(&eff_obj).into()],
                    );
                    return;
                }
            }
        }
        let _ = env.call_method(&vib_obj, "vibrate", "(J)V", &[ms.into()]);
    });
}

#[cfg(target_os = "android")]
fn android_audio_loop(voices: Arc<Mutex<Vec<Voice>>>) {
    use jni::objects::JValue;
    let ctx = ndk_context::android_context();
    let Ok(vm) = (unsafe { jni::JavaVM::from_raw(ctx.vm().cast()) }) else { return };
    let Ok(mut env) = vm.attach_current_thread() else { return };

    const SAMPLE_RATE: i32 = 22050;
    const CHUNK: usize = 512;
    let min_buf = env
        .call_static_method(
            "android/media/AudioTrack",
            "getMinBufferSize",
            "(III)I",
            &[SAMPLE_RATE.into(), 4i32.into(), 2i32.into()],
        )
        .and_then(|v| v.i())
        .unwrap_or(4096)
        .max(CHUNK as i32 * 2);

    let Ok(track) = env.new_object(
        "android/media/AudioTrack",
        "(IIIIII)V",
        &[
            JValue::Int(3), // STREAM_MUSIC
            JValue::Int(SAMPLE_RATE),
            JValue::Int(4), // CHANNEL_OUT_MONO
            JValue::Int(2), // ENCODING_PCM_16BIT
            JValue::Int(min_buf),
            JValue::Int(1), // MODE_STREAM
        ],
    ) else {
        return;
    };
    let _ = env.call_method(&track, "play", "()V", &[]);

    let Ok(jbuf) = env.new_short_array(CHUNK as i32) else { return };
    let mut pcm = vec![0i16; CHUNK];
    let dt = 1.0 / (SAMPLE_RATE as f32);

    loop {
        let has_voices = {
            let mut guard = match voices.lock() {
                Ok(g) => g,
                Err(_) => break,
            };
            if guard.is_empty() {
                false
            } else {
                for sample in pcm.iter_mut() {
                    let mut sum = 0.0f32;
                    guard.retain_mut(|v| {
                        if let Some(s) = v.sample(dt, SAMPLE_RATE as f32) {
                            sum += s;
                            true
                        } else {
                            false
                        }
                    });
                    *sample = (sum.clamp(-0.95, 0.95) * 32767.0) as i16;
                }
                true
            }
        };

        if has_voices {
            let _ = env.set_short_array_region(&jbuf, 0, &pcm);
            let _ = env.call_method(
                &track,
                "write",
                "([SII)I",
                &[(&jbuf).into(), 0i32.into(), (CHUNK as i32).into()],
            );
        } else {
            std::thread::sleep(std::time::Duration::from_millis(12));
        }
    }
}
