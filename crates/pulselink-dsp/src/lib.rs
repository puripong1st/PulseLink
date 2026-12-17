//! Zero-algorithmic-latency Rust DSP chain for PulseLink Studio (48 kHz).
//!
//! Includes:
//! - Logarithmic perceptual volume fader curve (% <-> dB <-> linear gain)
//! - 80 Hz 2nd-order Butterworth High-Pass Filter (desk rumble / fan / plosives)
//! - 3-Band Biquad EQ (Low Shelf 120 Hz, Mid Peak 1.2 kHz, High Shelf 6.5 kHz)
//! - Voice Activity / Input Threshold Gate (-60..0 dB) + PTT / Push-to-Mute smooth envelope
//! - Soft-Knee Compressor with live Gain Reduction telemetry
//! - Peak Limiter (-1.5 dB ceiling)
//! - Optional Auto-Ducking Sidechain Envelope (default OFF)

use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

/// Convert linear amplitude [0..inf] to dB (clamped at -60 dB floor).
#[inline]
pub fn linear_to_db(amp: f32) -> f32 {
    if amp <= 1e-3 {
        -60.0
    } else {
        (20.0 * amp.log10()).clamp(-60.0, 12.0)
    }
}

/// Convert dB to linear gain (returns 0.0 when <= -59.9 dB).
#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    if db <= -59.9 {
        0.0
    } else {
        10.0f32.powf(db / 20.0)
    }
}

/// Perceptual logarithmic fader curve:
/// - `0%`   -> 0.000 (-inf dB)
/// - `50%`  -> ~0.25 (-12 dB — feels perceptually half as loud)
/// - `100%` -> 1.000 (0.0 dB unity)
/// - `200%` -> 2.000 (+6.0 dB boost)
#[inline]
pub fn fader_pct_to_gain(pct: f32) -> f32 {
    let p = pct.clamp(0.0, 200.0);
    if p <= 0.05 {
        return 0.0;
    }
    if p <= 100.0 {
        let norm = p / 100.0;
        norm * norm // smooth perceptual quadratic/log curve (50% = -12 dB, 100% = 0 dB)
    } else {
        // 100%..200% maps smoothly from 0 dB to +6.02 dB (1.0..2.0 linear)
        1.0 + ((p - 100.0) / 100.0)
    }
}

#[inline]
pub fn fader_pct_to_db(pct: f32) -> f32 {
    linear_to_db(fader_pct_to_gain(pct))
}

#[inline]
pub fn db_to_fader_pct(db: f32) -> f32 {
    if db <= -59.9 {
        return 0.0;
    }
    let g = db_to_linear(db);
    if g <= 1.0 {
        (g.sqrt() * 100.0).clamp(0.0, 100.0)
    } else {
        (100.0 + (g - 1.0) * 100.0).clamp(100.0, 200.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MicInputMode {
    /// Hold key (default N, or Mouse4/5) to open mic
    PushToTalk,
    /// Always open mic (optional Push-to-Mute hold key)
    AlwaysOpen,
    /// Open mic triggered when input exceeds `threshold_db`
    VoiceActivity,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MicDspConfig {
    pub input_mode: MicInputMode,
    /// Virtual-key code for Push-to-Talk (default 0x4E = 'N')
    pub ptt_vk: u32,
    pub ptt_key_label: String,
    pub ptt_release_ms: f32,
    /// Optional Push-to-Mute virtual-key code (0 = disabled)
    pub ptm_vk: u32,
    pub ptm_key_label: String,
    /// Voice Activity threshold in dB (-60.0 .. 0.0)
    pub threshold_db: f32,
    pub gate_hold_ms: f32,
    pub gate_release_ms: f32,
    /// Pre-DSP input gain in dB (-12 .. +18)
    pub gain_db: f32,
    /// 80 Hz High-Pass Filter
    pub hpf_enabled: bool,
    /// 3-Band EQ (-12 .. +12 dB)
    pub eq_enabled: bool,
    pub eq_low_db: f32,
    pub eq_mid_db: f32,
    pub eq_high_db: f32,
    /// Soft-Knee Compressor
    pub comp_enabled: bool,
    pub comp_threshold_db: f32,
    pub comp_ratio: f32,
    pub comp_makeup_db: f32,
    /// Peak Limiter
    pub limiter_enabled: bool,
    pub limiter_ceiling_db: f32,
}

impl Default for MicDspConfig {
    fn default() -> Self {
        Self {
            input_mode: MicInputMode::VoiceActivity,
            ptt_vk: 0x4E, // 'N'
            ptt_key_label: "N".to_string(),
            ptt_release_ms: 180.0,
            ptm_vk: 0,
            ptm_key_label: String::new(),
            threshold_db: -38.0,
            gate_hold_ms: 180.0,
            gate_release_ms: 160.0,
            gain_db: 0.0,
            hpf_enabled: true,
            eq_enabled: false,
            eq_low_db: 0.0,
            eq_mid_db: 0.0,
            eq_high_db: 0.0,
            comp_enabled: true,
            comp_threshold_db: -18.0,
            comp_ratio: 3.0,
            comp_makeup_db: 2.0,
            limiter_enabled: true,
            limiter_ceiling_db: -1.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DuckTarget {
    GameOnly,
    GameAndChat,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoDuckConfig {
    pub enabled: bool, // Default OFF per user requirement
    pub target: DuckTarget,
    pub amount_db: f32,   // e.g. -6.0 dB
    pub attack_ms: f32,   // e.g. 25 ms
    pub release_ms: f32,  // e.g. 380 ms
}

impl Default for AutoDuckConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            target: DuckTarget::GameOnly,
            amount_db: -6.0,
            attack_ms: 25.0,
            release_ms: 380.0,
        }
    }
}

#[derive(Clone, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            ..Default::default()
        }
    }

    fn set_highpass(&mut self, sr: f32, freq: f32, q: f32) {
        let w0 = 2.0 * PI * freq / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        self.b0 = ((1.0 + cos_w0) * 0.5) / a0;
        self.b1 = -(1.0 + cos_w0) / a0;
        self.b2 = ((1.0 + cos_w0) * 0.5) / a0;
        self.a1 = (-2.0 * cos_w0) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn set_low_shelf(&mut self, sr: f32, freq: f32, gain_db: f32) {
        let a = 10.0f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / 2.0 * ((a + 1.0 / a) * (1.0 / 0.9 - 1.0) + 2.0).sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        self.b0 = (a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha)) / a0;
        self.b1 = (2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0)) / a0;
        self.b2 = (a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha)) / a0;
        self.a1 = (-2.0 * ((a - 1.0) + (a + 1.0) * cos_w0)) / a0;
        self.a2 = ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha) / a0;
    }

    fn set_peak(&mut self, sr: f32, freq: f32, q: f32, gain_db: f32) {
        let a = 10.0f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha / a;
        self.b0 = (1.0 + alpha * a) / a0;
        self.b1 = (-2.0 * cos_w0) / a0;
        self.b2 = (1.0 - alpha * a) / a0;
        self.a1 = (-2.0 * cos_w0) / a0;
        self.a2 = (1.0 - alpha / a) / a0;
    }

    fn set_high_shelf(&mut self, sr: f32, freq: f32, gain_db: f32) {
        let a = 10.0f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / 2.0 * ((a + 1.0 / a) * (1.0 / 0.9 - 1.0) + 2.0).sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        self.b0 = (a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha)) / a0;
        self.b1 = (-2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0)) / a0;
        self.b2 = (a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha)) / a0;
        self.a1 = (2.0 * ((a - 1.0) - (a + 1.0) * cos_w0)) / a0;
        self.a2 = ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha) / a0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MicTelemetry {
    /// Pre-gate raw input level in dB (-60..0) — powers the live Input Threshold bar
    pub input_db: f32,
    /// Post-DSP output peak [0..1] — powers the Mic Bus VU meter
    pub output_peak: f32,
    /// True when mic audio is actively transmitting (PTT pressed or VAD open & not muted)
    pub gate_open: bool,
    /// Compressor gain reduction in dB (0..-24)
    pub comp_gr_db: f32,
}

pub struct MicDspProcessor {
    sr: f32,
    hpf: Biquad,
    eq_low: Biquad,
    eq_mid: Biquad,
    eq_high: Biquad,
    last_eq: (f32, f32, f32),
    gate_gain: f32,
    gate_hold_samples: u32,
    ptt_hold_samples: u32,
    comp_env: f32,
    lim_env: f32,
}

impl MicDspProcessor {
    pub fn new(sample_rate: u32) -> Self {
        let sr = sample_rate as f32;
        let mut hpf = Biquad::identity();
        hpf.set_highpass(sr, 80.0, 0.7071);
        Self {
            sr,
            hpf,
            eq_low: Biquad::identity(),
            eq_mid: Biquad::identity(),
            eq_high: Biquad::identity(),
            last_eq: (0.0, 0.0, 0.0),
            gate_gain: 0.0,
            gate_hold_samples: 0,
            ptt_hold_samples: 0,
            comp_env: 0.0,
            lim_env: 1.0,
        }
    }

    fn sync_eq(&mut self, low: f32, mid: f32, high: f32) {
        if (low - self.last_eq.0).abs() > 0.05 {
            self.eq_low.set_low_shelf(self.sr, 120.0, low.clamp(-12.0, 12.0));
            self.last_eq.0 = low;
        }
        if (mid - self.last_eq.1).abs() > 0.05 {
            self.eq_mid.set_peak(self.sr, 1200.0, 1.0, mid.clamp(-12.0, 12.0));
            self.last_eq.1 = mid;
        }
        if (high - self.last_eq.2).abs() > 0.05 {
            self.eq_high.set_high_shelf(self.sr, 6500.0, high.clamp(-12.0, 12.0));
            self.last_eq.2 = high;
        }
    }

    /// Process one 5 ms mono frame in-place.
    pub fn process_frame(
        &mut self,
        samples: &mut [f32],
        cfg: &MicDspConfig,
        bus_gain: f32,
        muted: bool,
        ptt_down: bool,
        ptm_down: bool,
    ) -> MicTelemetry {
        self.sync_eq(cfg.eq_low_db, cfg.eq_mid_db, cfg.eq_high_db);
        let pre_gain = db_to_linear(cfg.gain_db.clamp(-18.0, 24.0));
        let comp_thresh = db_to_linear(cfg.comp_threshold_db.clamp(-40.0, -2.0));
        let comp_ratio = cfg.comp_ratio.clamp(1.0, 12.0);
        let comp_makeup = db_to_linear(cfg.comp_makeup_db.clamp(-6.0, 18.0));
        let lim_ceil = db_to_linear(cfg.limiter_ceiling_db.clamp(-12.0, -0.1));

        let gate_att = (-1.0 / (0.005 * self.sr)).exp(); // 5 ms smooth click-free attack
        let gate_rel = (-1.0 / ((cfg.gate_release_ms.clamp(20.0, 800.0) / 1000.0) * self.sr)).exp();
        let comp_att = (-1.0 / (0.006 * self.sr)).exp();
        let comp_rel = (-1.0 / (0.075 * self.sr)).exp();

        // Measure pre-gate frame peak after input gain + HPF
        let mut pre_peak = 0.0f32;
        for s in samples.iter_mut() {
            let mut x = *s * pre_gain;
            if cfg.hpf_enabled {
                x = self.hpf.process(x);
            }
            if x.abs() > pre_peak {
                pre_peak = x.abs();
            }
            *s = x;
        }
        let input_db = linear_to_db(pre_peak);

        // Determine gate target based on selected MicInputMode
        let frame_len = samples.len() as u32;
        let should_open = if muted || ptm_down {
            self.gate_hold_samples = 0;
            self.ptt_hold_samples = 0;
            false
        } else {
            match cfg.input_mode {
                MicInputMode::AlwaysOpen => true,
                MicInputMode::PushToTalk => {
                    if ptt_down {
                        self.ptt_hold_samples =
                            ((cfg.ptt_release_ms.clamp(0.0, 600.0) / 1000.0) * self.sr) as u32;
                        true
                    } else if self.ptt_hold_samples > 0 {
                        self.ptt_hold_samples = self.ptt_hold_samples.saturating_sub(frame_len);
                        true
                    } else {
                        false
                    }
                }
                MicInputMode::VoiceActivity => {
                    // 3 dB hysteresis prevents chatter around threshold boundary
                    let open_th = cfg.threshold_db.clamp(-60.0, 0.0);
                    let close_th = (open_th - 3.0).max(-60.0);
                    if input_db >= open_th {
                        self.gate_hold_samples =
                            ((cfg.gate_hold_ms.clamp(20.0, 800.0) / 1000.0) * self.sr) as u32;
                        true
                    } else if self.gate_hold_samples > 0 {
                        self.gate_hold_samples = self.gate_hold_samples.saturating_sub(frame_len);
                        true
                    } else {
                        input_db >= close_th && self.gate_gain > 0.5
                    }
                }
            }
        };

        let mut out_peak = 0.0f32;
        let mut max_gr_db = 0.0f32;

        for s in samples.iter_mut() {
            let mut x = *s;

            // Smooth gate / PTT envelope (prevents pops/clicks)
            let target_g = if should_open { 1.0 } else { 0.0 };
            let coeff = if target_g > self.gate_gain { gate_att } else { gate_rel };
            self.gate_gain = coeff * self.gate_gain + (1.0 - coeff) * target_g;
            x *= self.gate_gain;

            // 3-Band EQ
            if cfg.eq_enabled {
                x = self.eq_low.process(x);
                x = self.eq_mid.process(x);
                x = self.eq_high.process(x);
            }

            // Soft-Knee Compressor
            if cfg.comp_enabled {
                let abs_x = x.abs();
                let c_coeff = if abs_x > self.comp_env { comp_att } else { comp_rel };
                self.comp_env = c_coeff * self.comp_env + (1.0 - c_coeff) * abs_x;
                if self.comp_env > comp_thresh && comp_ratio > 1.01 {
                    let over_db = 20.0 * (self.comp_env / comp_thresh).log10();
                    let gr_db = over_db * (1.0 - 1.0 / comp_ratio);
                    if gr_db > max_gr_db {
                        max_gr_db = gr_db;
                    }
                    x *= db_to_linear(-gr_db);
                }
                x *= comp_makeup;
            }

            // Apply Mic Bus Fader Gain
            x *= bus_gain;

            // Peak Limiter
            if cfg.limiter_enabled {
                let abs_x = x.abs();
                let needed = if abs_x > lim_ceil { lim_ceil / abs_x } else { 1.0 };
                if needed < self.lim_env {
                    self.lim_env = needed;
                } else {
                    self.lim_env = self.lim_env * 0.9992 + 0.0008;
                }
                x *= self.lim_env;
            }

            x = x.clamp(-1.0, 1.0);
            if x.abs() > out_peak {
                out_peak = x.abs();
            }
            *s = x;
        }

        MicTelemetry {
            input_db,
            output_peak: out_peak,
            gate_open: should_open && self.gate_gain > 0.15,
            comp_gr_db: -max_gr_db,
        }
    }
}

/// Smooth Auto-Ducking sidechain envelope (default OFF).
pub struct AutoDucker {
    current_gain: f32,
}

impl AutoDucker {
    pub fn new() -> Self {
        Self { current_gain: 1.0 }
    }

    /// Compute the ducking multiplier for a 5 ms frame based on whether the mic is active.
    pub fn step_5ms(&mut self, cfg: &AutoDuckConfig, mic_active: bool) -> f32 {
        let target = if cfg.enabled && mic_active {
            db_to_linear(cfg.amount_db.clamp(-24.0, 0.0))
        } else {
            1.0
        };
        let dt = 0.005f32;
        let tau = if target < self.current_gain {
            (cfg.attack_ms.clamp(5.0, 200.0)) / 1000.0
        } else {
            (cfg.release_ms.clamp(50.0, 1500.0)) / 1000.0
        };
        let alpha = (-dt / tau).exp();
        self.current_gain = alpha * self.current_gain + (1.0 - alpha) * target;
        self.current_gain
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_logarithmic_fader_curve() {
        assert_eq!(fader_pct_to_gain(0.0), 0.0);
        assert!((fader_pct_to_gain(50.0) - 0.25).abs() < 1e-5);
        assert!((fader_pct_to_gain(100.0) - 1.0).abs() < 1e-5);
        assert!((fader_pct_to_gain(200.0) - 2.0).abs() < 1e-5);
        assert!((db_to_fader_pct(0.0) - 100.0).abs() < 0.2);
    }

    #[test]
    fn test_ptt_and_threshold_and_limiter() {
        let mut dsp = MicDspProcessor::new(48000);
        let mut cfg = MicDspConfig::default();
        cfg.input_mode = MicInputMode::PushToTalk;
        cfg.ptt_release_ms = 20.0;

        // Key NOT pressed -> silence
        let mut buf = vec![0.4f32; 240];
        let t1 = dsp.process_frame(&mut buf, &cfg, 1.0, false, false, false);
        assert!(!t1.gate_open);
        assert!(t1.output_peak < 0.02);

        // Key pressed -> opens cleanly and clamps under limiter ceiling
        let mut loud = vec![0.95f32; 240];
        let t2 = dsp.process_frame(&mut loud, &cfg, 1.5, false, true, false);
        assert!(t2.gate_open);
        assert!(t2.output_peak <= db_to_linear(cfg.limiter_ceiling_db) + 0.02);
    }

    #[test]
    fn test_auto_ducking_off_by_default() {
        let mut ducker = AutoDucker::new();
        let mut cfg = AutoDuckConfig::default();
        assert!(!cfg.enabled);
        assert!((ducker.step_5ms(&cfg, true) - 1.0).abs() < 1e-4);

        cfg.enabled = true;
        cfg.amount_db = -6.0;
        let mut g = 1.0;
        for _ in 0..30 {
            g = ducker.step_5ms(&cfg, true);
        }
        assert!(g < 0.6 && g > 0.45);
    }
}
