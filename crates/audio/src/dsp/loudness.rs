//! Loudness measurement (ITU-R BS.1770 K-weighting) and normalizer.

use std::f64::consts::PI;

use super::equalizer::{BiquadState, Coeffs};

/// K-weighting filter (two sections) of ITU-R BS.1770 for any sample rate.
#[derive(Debug, Clone)]
struct KWeighting {
    shelf: Coeffs,
    high_pass: Coeffs,
}

impl KWeighting {
    fn new(rate: f64) -> Self {
        // Stage 1: high shelf (+4 dB around 1.7 kHz), the head's acoustic effect.
        let (gain_db, q, fc) =
            (3.999_843_853_973_347_f64, 0.707_175_236_955_42_f64, 1_681.974_450_955_53_f64);
        let k = (PI * fc / rate).tan();
        let vh = 10f64.powf(gain_db / 20.0);
        let vb = vh.powf(0.499_666_774_154_542);
        let a0 = 1.0 + k / q + k * k;
        let shelf = Coeffs {
            b0: (vh + vb * k / q + k * k) / a0,
            b1: 2.0 * (k * k - vh) / a0,
            b2: (vh - vb * k / q + k * k) / a0,
            a1: 2.0 * (k * k - 1.0) / a0,
            a2: (1.0 - k / q + k * k) / a0,
        };
        // Stage 2: high-pass around 38 Hz.
        let (q, fc) = (0.500_327_037_323_877_f64, 38.135_470_876_024_44_f64);
        let k = (PI * fc / rate).tan();
        let a0 = 1.0 + k / q + k * k;
        let high_pass = Coeffs {
            b0: 1.0,
            b1: -2.0,
            b2: 1.0,
            a1: 2.0 * (k * k - 1.0) / a0,
            a2: (1.0 - k / q + k * k) / a0,
        };
        Self { shelf, high_pass }
    }
}

/// Measures the loudness (LUFS) of what goes through it, by 400 ms blocks overlapping by 75 %,
/// with the absolute (-70 LUFS) and relative (-10 LU) gates of BS.1770.
#[derive(Debug)]
pub struct LoudnessMeter {
    weighting: KWeighting,
    channels: usize,
    state: Vec<[BiquadState; 2]>,
    /// Energy (sum of mean squares of the channels) of each 100 ms sub-block.
    sub_energy: [f64; 4],
    sub_filled: usize,
    sub_len: usize,
    sub_count: usize,
    sub_acc: f64,
    blocks: Vec<f64>,
}

/// Blocks kept (about ten minutes); the oldest are dropped beyond this.
const MAX_BLOCKS: usize = 6000;

impl LoudnessMeter {
    pub fn new(
        rate: u32,
        channels: usize,
    ) -> Self {
        let channels = channels.max(1);
        Self {
            weighting: KWeighting::new(f64::from(rate.max(8000))),
            channels,
            state: vec![[BiquadState::default(); 2]; channels.min(2)],
            sub_energy: [0.0; 4],
            sub_filled: 0,
            sub_len: (rate as usize / 10).max(1),
            sub_count: 0,
            sub_acc: 0.0,
            blocks: Vec::new(),
        }
    }

    pub fn push(
        &mut self,
        samples: &[f32],
    ) {
        let counted = self.channels.min(2);
        for frame in samples.chunks_exact(self.channels) {
            for (ch, s) in frame.iter().take(counted).enumerate() {
                let st = &mut self.state[ch];
                let y = st[0].run(&self.weighting.shelf, f64::from(*s));
                let y = st[1].run(&self.weighting.high_pass, y);
                self.sub_acc += y * y;
            }
            self.sub_count += 1;
            if self.sub_count == self.sub_len {
                let energy = self.sub_acc / self.sub_len as f64;
                self.sub_energy.rotate_left(1);
                self.sub_energy[3] = energy;
                self.sub_filled = (self.sub_filled + 1).min(4);
                if self.sub_filled == 4 {
                    self.blocks.push(self.sub_energy.iter().sum::<f64>() / 4.0);
                    if self.blocks.len() > MAX_BLOCKS * 2 {
                        self.blocks.drain(..MAX_BLOCKS);
                    }
                }
                self.sub_acc = 0.0;
                self.sub_count = 0;
            }
        }
    }

    /// Integrated loudness so far, in LUFS; `None` before the first block or on silence.
    pub fn integrated(&self) -> Option<f64> {
        let lufs = |energy: f64| -0.691 + 10.0 * energy.log10();
        let absolute: Vec<f64> =
            self.blocks.iter().copied().filter(|&e| e > 0.0 && lufs(e) > -70.0).collect();
        if absolute.is_empty() {
            return None;
        }
        let mean = absolute.iter().sum::<f64>() / absolute.len() as f64;
        let relative_gate = lufs(mean) - 10.0;
        let gated: Vec<f64> = absolute.into_iter().filter(|&e| lufs(e) > relative_gate).collect();
        if gated.is_empty() {
            return None;
        }
        Some(lufs(gated.iter().sum::<f64>() / gated.len() as f64))
    }
}

/// Brings a track toward a target loudness. Without any look-ahead (streams), it measures what
/// went through so far and moves its gain toward the correction, so the first second of a loud
/// track is not corrected yet.
#[derive(Debug)]
pub struct Normalizer {
    meter: LoudnessMeter,
    rate: f64,
    gain_db: f64,
    wanted_db: f64,
    since_update: usize,
}

impl Normalizer {
    /// Loudness aimed at, in LUFS (the level of the main streaming services).
    pub const TARGET_LUFS: f64 = -14.0;
    const MAX_BOOST_DB: f64 = 6.0;
    const MAX_CUT_DB: f64 = 12.0;
    /// How fast the gain moves, in dB per second.
    const SLEW_DB_PER_S: f64 = 12.0;

    pub fn new(
        rate: u32,
        channels: usize,
    ) -> Self {
        Self {
            meter: LoudnessMeter::new(rate, channels),
            rate: f64::from(rate.max(8000)),
            gain_db: 0.0,
            wanted_db: 0.0,
            since_update: 0,
        }
    }

    /// Gain being applied, in dB.
    pub fn gain_db(&self) -> f64 {
        self.gain_db
    }

    pub fn process(
        &mut self,
        buf: &mut [f32],
        channels: usize,
    ) {
        self.meter.push(buf);
        let frames = buf.len() / channels.max(1);
        self.since_update += frames;
        if self.since_update as f64 >= self.rate * 0.5
            && let Some(loudness) = self.meter.integrated()
        {
            self.wanted_db =
                (Self::TARGET_LUFS - loudness).clamp(-Self::MAX_CUT_DB, Self::MAX_BOOST_DB);
            self.since_update = 0;
        }
        let max_step = Self::SLEW_DB_PER_S / self.rate;
        for frame in buf.chunks_exact_mut(channels.max(1)) {
            let delta = self.wanted_db - self.gain_db;
            self.gain_db += delta.clamp(-max_step, max_step);
            let gain = 10f64.powf(self.gain_db / 20.0) as f32;
            for s in frame {
                *s *= gain;
            }
        }
    }
}
