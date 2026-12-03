//! Portable DSP blocks of the engine: 10-band equalizer, look-ahead limiter, loudness
//! normalizer (ITU-R BS.1770 K-weighting), time stretch (WSOLA) and rate shifter.
//!
//! Pure Rust, no platform dependency (it builds for wasm too) and no allocation while
//! processing, except in the stretch and the shifter whose buffers grow to a fixed size.
//! Every block works on interleaved `f32` samples.

use std::f64::consts::PI;

// ---------------------------------------------------------------------------------------------
// Equalizer
// ---------------------------------------------------------------------------------------------

/// Number of bands of the graphic equalizer.
pub const EQ_BANDS: usize = 10;

/// Center frequency of each band, in Hz (one octave apart).
pub const EQ_FREQS: [f32; EQ_BANDS] =
    [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];

/// Largest boost or cut of a band, in dB.
pub const EQ_RANGE_DB: f32 = 12.0;

/// Equalizer settings: a preamp and one gain per band.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqSettings {
    pub enabled: bool,
    /// Gain applied before the filters, in dB (to leave room for the boosted bands).
    pub preamp_db: f32,
    pub gains_db: [f32; EQ_BANDS],
}

impl EqSettings {
    pub const FLAT: Self = Self { enabled: false, preamp_db: 0.0, gains_db: [0.0; EQ_BANDS] };

    /// Same settings with every value brought back into its range (NaN counts as 0).
    #[must_use]
    pub fn clamped(mut self) -> Self {
        let fix = |v: f32, limit: f32| if v.is_nan() { 0.0 } else { v.clamp(-limit, limit) };
        self.preamp_db = fix(self.preamp_db, EQ_RANGE_DB);
        for g in &mut self.gains_db {
            *g = fix(*g, EQ_RANGE_DB);
        }
        self
    }

    /// Preamp that keeps the loudest boosted band from clipping, in dB (zero or negative).
    pub fn auto_preamp_db(gains_db: &[f32; EQ_BANDS]) -> f32 {
        -gains_db.iter().copied().fold(0.0f32, f32::max)
    }
}

impl Default for EqSettings {
    fn default() -> Self {
        Self::FLAT
    }
}

/// Ready-made curves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EqPreset {
    Flat,
    BassBoost,
    TrebleBoost,
    Vocal,
    Rock,
    Pop,
    Jazz,
    Classical,
    Electronic,
    Acoustic,
    Loudness,
}

impl EqPreset {
    pub const ALL: [Self; 11] = [
        Self::Flat,
        Self::BassBoost,
        Self::TrebleBoost,
        Self::Vocal,
        Self::Rock,
        Self::Pop,
        Self::Jazz,
        Self::Classical,
        Self::Electronic,
        Self::Acoustic,
        Self::Loudness,
    ];

    /// Stable identifier (settings file, translation keys).
    pub fn id(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::BassBoost => "bass-boost",
            Self::TrebleBoost => "treble-boost",
            Self::Vocal => "vocal",
            Self::Rock => "rock",
            Self::Pop => "pop",
            Self::Jazz => "jazz",
            Self::Classical => "classical",
            Self::Electronic => "electronic",
            Self::Acoustic => "acoustic",
            Self::Loudness => "loudness",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.id() == id)
    }

    /// Gains of the ten bands, in dB.
    pub fn gains_db(self) -> [f32; EQ_BANDS] {
        match self {
            Self::Flat => [0.0; EQ_BANDS],
            Self::BassBoost => [6.0, 5.0, 4.0, 2.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0],
            Self::TrebleBoost => [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.5, 4.0, 5.5, 6.0],
            Self::Vocal => [-3.0, -2.5, -1.5, 0.5, 2.5, 3.5, 3.0, 1.5, 0.0, -1.0],
            Self::Rock => [4.5, 3.5, 2.0, -1.0, -2.0, -0.5, 2.0, 3.5, 4.5, 4.5],
            Self::Pop => [-1.5, 1.0, 3.0, 4.0, 3.0, 0.0, -1.0, -1.5, -1.5, -1.5],
            Self::Jazz => [3.0, 2.0, 1.0, 2.0, -1.5, -1.5, 0.0, 1.5, 2.5, 3.0],
            Self::Classical => [3.5, 2.5, 1.5, 1.0, -0.5, -0.5, 0.0, 1.5, 2.5, 3.0],
            Self::Electronic => [5.0, 4.0, 1.0, 0.0, -2.0, 2.0, 1.0, 1.5, 4.0, 5.0],
            Self::Acoustic => [4.0, 3.5, 2.5, 0.5, 1.0, 1.0, 2.5, 3.0, 3.0, 2.0],
            Self::Loudness => [5.0, 3.5, 0.5, 0.0, -1.0, 0.0, -0.5, 1.0, 3.5, 4.5],
        }
    }

    /// Settings of this preset, with the automatic preamp.
    pub fn settings(self) -> EqSettings {
        let gains_db = self.gains_db();
        EqSettings {
            enabled: self != Self::Flat,
            preamp_db: EqSettings::auto_preamp_db(&gains_db),
            gains_db,
        }
    }

    /// The preset whose curve equals `gains_db` (a small tolerance), if any.
    pub fn matching(gains_db: &[f32; EQ_BANDS]) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|p| p.gains_db().iter().zip(gains_db).all(|(a, b)| (a - b).abs() < 0.05))
    }
}

#[derive(Debug, Clone, Copy)]
struct Coeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl Coeffs {
    const IDENTITY: Self = Self { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 };

    #[allow(clippy::many_single_char_names, reason = "names of the RBJ cookbook")]
    fn normalized(
        b: [f64; 3],
        a: [f64; 3],
    ) -> Self {
        Self {
            b0: b[0] / a[0],
            b1: b[1] / a[0],
            b2: b[2] / a[0],
            a1: a[1] / a[0],
            a2: a[2] / a[0],
        }
    }

    /// Peaking filter (RBJ cookbook).
    fn peaking(
        rate: f64,
        freq: f64,
        gain_db: f64,
        q: f64,
    ) -> Self {
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / rate;
        let alpha = w0.sin() / (2.0 * q);
        let cos = w0.cos();
        Self::normalized(
            [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a],
            [1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a],
        )
    }

    /// Low shelf, slope 1 (RBJ cookbook).
    fn low_shelf(
        rate: f64,
        freq: f64,
        gain_db: f64,
    ) -> Self {
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / rate;
        let cos = w0.cos();
        let alpha = w0.sin() / 2.0 * 2.0f64.sqrt();
        let beta = 2.0 * a.sqrt() * alpha;
        Self::normalized(
            [
                a * ((a + 1.0) - (a - 1.0) * cos + beta),
                2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                a * ((a + 1.0) - (a - 1.0) * cos - beta),
            ],
            [
                (a + 1.0) + (a - 1.0) * cos + beta,
                -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                (a + 1.0) + (a - 1.0) * cos - beta,
            ],
        )
    }

    /// High shelf, slope 1 (RBJ cookbook).
    fn high_shelf(
        rate: f64,
        freq: f64,
        gain_db: f64,
    ) -> Self {
        let a = 10f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq / rate;
        let cos = w0.cos();
        let alpha = w0.sin() / 2.0 * 2.0f64.sqrt();
        let beta = 2.0 * a.sqrt() * alpha;
        Self::normalized(
            [
                a * ((a + 1.0) + (a - 1.0) * cos + beta),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                a * ((a + 1.0) + (a - 1.0) * cos - beta),
            ],
            [
                (a + 1.0) - (a - 1.0) * cos + beta,
                2.0 * ((a - 1.0) - (a + 1.0) * cos),
                (a + 1.0) - (a - 1.0) * cos - beta,
            ],
        )
    }
}

/// One second-order section (transposed direct form II).
#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    #[inline]
    fn run(
        &mut self,
        c: &Coeffs,
        x: f64,
    ) -> f64 {
        let y = c.b0 * x + self.z1;
        self.z1 = c.b1 * x - c.a1 * y + self.z2;
        self.z2 = c.b2 * x - c.a2 * y;
        y
    }
}

/// Smoothing applied to the gains at each call, so that dragging a slider does not click.
const EQ_SMOOTHING: f64 = 0.4;
/// Below this gain (dB) a band is skipped.
const EQ_SKIP_DB: f64 = 0.01;

/// Ten-band graphic equalizer with a preamp: low shelf, eight peaking bands and a high shelf.
pub struct Equalizer {
    rate: f64,
    channels: usize,
    target: EqSettings,
    gains: [f64; EQ_BANDS],
    preamp: f64,
    coeffs: [Coeffs; EQ_BANDS],
    state: Vec<BiquadState>,
}

impl std::fmt::Debug for Equalizer {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Equalizer")
            .field("target", &self.target)
            .finish_non_exhaustive()
    }
}

impl Equalizer {
    pub fn new(
        rate: u32,
        channels: usize,
    ) -> Self {
        let channels = channels.max(1);
        Self {
            rate: f64::from(rate.max(8000)),
            channels,
            target: EqSettings::FLAT,
            gains: [0.0; EQ_BANDS],
            preamp: 0.0,
            coeffs: [Coeffs::IDENTITY; EQ_BANDS],
            state: vec![BiquadState::default(); EQ_BANDS * channels],
        }
    }

    /// New settings: the gains glide toward them over the next calls.
    pub fn set(
        &mut self,
        settings: EqSettings,
    ) {
        self.target = settings.clamped();
    }

    /// True if the signal currently goes through untouched.
    pub fn is_bypassed(&self) -> bool {
        self.preamp.abs() < EQ_SKIP_DB && self.gains.iter().all(|g| g.abs() < EQ_SKIP_DB)
    }

    fn coefficients(
        &self,
        band: usize,
    ) -> Coeffs {
        let freq = f64::from(EQ_FREQS[band]);
        let gain = self.gains[band];
        if gain.abs() < EQ_SKIP_DB || freq >= self.rate * 0.45 {
            return Coeffs::IDENTITY;
        }
        match band {
            0 => Coeffs::low_shelf(self.rate, freq * 1.4, gain),
            b if b == EQ_BANDS - 1 => Coeffs::high_shelf(self.rate, freq / 1.4, gain),
            _ => Coeffs::peaking(self.rate, freq, gain, std::f64::consts::SQRT_2),
        }
    }

    /// Moves the gains one step toward the target; true if one of them changed.
    fn glide(&mut self) -> bool {
        let (goal, goal_pre) = if self.target.enabled {
            (self.target.gains_db, f64::from(self.target.preamp_db))
        } else {
            ([0.0; EQ_BANDS], 0.0)
        };
        let step = |current: &mut f64, goal: f64| -> bool {
            let delta = goal - *current;
            if delta.abs() < 1e-6 {
                return false;
            }
            *current = if delta.abs() < 0.02 { goal } else { *current + delta * EQ_SMOOTHING };
            true
        };
        let mut changed = step(&mut self.preamp, goal_pre);
        for (band, goal_gain) in goal.iter().enumerate() {
            if step(&mut self.gains[band], f64::from(*goal_gain)) {
                self.coeffs[band] = self.coefficients(band);
                changed = true;
            }
        }
        changed
    }

    /// Filters `buf` (interleaved frames) in place.
    pub fn process(
        &mut self,
        buf: &mut [f32],
    ) {
        self.glide();
        if self.is_bypassed() {
            self.state.fill(BiquadState::default());
            return;
        }
        let pre = 10f64.powf(self.preamp / 20.0);
        let channels = self.channels;
        for frame in buf.chunks_exact_mut(channels) {
            for (ch, sample) in frame.iter_mut().enumerate() {
                let mut x = f64::from(*sample) * pre;
                for band in 0..EQ_BANDS {
                    if self.gains[band].abs() >= EQ_SKIP_DB {
                        x = self.state[band * channels + ch].run(&self.coeffs[band], x);
                    }
                }
                *sample = x as f32;
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Limiter
// ---------------------------------------------------------------------------------------------

/// Look-ahead peak limiter. The output never exceeds the ceiling: the gain is lowered
/// smoothly before the peak reaches the output (the signal is delayed by about 1.5 ms).
pub struct Limiter {
    channels: usize,
    look: usize,
    ceiling: f32,
    release: f32,
    delay: Vec<f32>,
    /// Gain each of the last `look` frames asks for.
    wanted: Vec<f32>,
    /// Smoothed minimum over the window, for the last `look` frames.
    floor: Vec<f32>,
    floor_sum: f32,
    held: f32,
    pos: usize,
    /// Write position in `delay`, in frames (it has one frame fewer than the window).
    delay_pos: usize,
}

impl std::fmt::Debug for Limiter {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Limiter")
            .field("ceiling", &self.ceiling)
            .finish_non_exhaustive()
    }
}

impl Limiter {
    /// Level above which the limiter works, linear (about -0.4 dBFS).
    pub const CEILING: f32 = 0.955;
    /// Ceiling used when the limiter is off: nothing ever reaches it.
    const OFF: f32 = 1.0e9;

    pub fn new(
        rate: u32,
        channels: usize,
    ) -> Self {
        let channels = channels.max(1);
        let look = ((f64::from(rate) * 0.0015).round() as usize).max(8);
        let release = 1.0 - (-1.0 / (0.08 * f64::from(rate))).exp() as f32;
        Self {
            channels,
            look,
            ceiling: Self::CEILING,
            release,
            delay: vec![0.0; (look - 1) * channels],
            wanted: vec![1.0; look],
            floor: vec![1.0; look],
            floor_sum: look as f32,
            held: 1.0,
            pos: 0,
            delay_pos: 0,
        }
    }

    /// Turns the limiter on or off. The delay stays either way, so switching never clicks.
    pub fn set_enabled(
        &mut self,
        enabled: bool,
    ) {
        self.ceiling = if enabled { Self::CEILING } else { Self::OFF };
    }

    /// Delay added to the signal, in frames.
    pub fn latency_frames(&self) -> usize {
        self.look - 1
    }

    pub fn process(
        &mut self,
        buf: &mut [f32],
    ) {
        let channels = self.channels;
        let look = self.look;
        let delay_frames = look - 1;
        for frame in buf.chunks_exact_mut(channels) {
            let peak = frame.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            let wanted = if peak > self.ceiling { self.ceiling / peak } else { 1.0 };
            self.wanted[self.pos] = wanted;
            // Lowest gain asked in the window: it applies as soon as it is asked, and is
            // released slowly.
            let window_min = self.wanted.iter().copied().fold(1.0f32, f32::min);
            self.held = if window_min < self.held {
                window_min
            } else {
                self.held + (window_min - self.held) * self.release
            };
            self.floor_sum += self.held - self.floor[self.pos];
            self.floor[self.pos] = self.held;
            // Average over the window: the reduction ramps down before the peak comes out.
            let gain = self.floor_sum / look as f32;

            // Delay line: what goes out is the frame from `delay_frames` ago.
            if delay_frames > 0 {
                let slot = self.delay_pos * channels;
                for (c, sample) in frame.iter_mut().enumerate() {
                    let out = self.delay[slot + c];
                    self.delay[slot + c] = *sample;
                    *sample = out * gain;
                }
                self.delay_pos = (self.delay_pos + 1) % delay_frames;
            } else {
                for sample in frame.iter_mut() {
                    *sample *= gain;
                }
            }
            self.pos = (self.pos + 1) % look;
            if self.pos == 0 {
                // Exact sum once per cycle: the running one would drift in `f32`.
                self.floor_sum = self.floor.iter().sum();
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Loudness
// ---------------------------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------------------------
// Crossfade
// ---------------------------------------------------------------------------------------------

/// Equal-power gains `(outgoing, incoming)` at progress `t` between 0 and 1: the perceived
/// level stays constant through the fade.
pub fn equal_power(t: f32) -> (f32, f32) {
    let angle = t.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
    (angle.cos(), angle.sin())
}

// ---------------------------------------------------------------------------------------------
// Playback speed and pitch
// ---------------------------------------------------------------------------------------------

/// Playback speed and pitch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tuning {
    /// Tempo factor: 1.0 normal, 0.5 half speed, 2.0 double.
    pub speed: f32,
    /// True: the pitch does not follow the speed (time stretch). False: tape-like, where a
    /// faster track is also higher.
    pub preserve_pitch: bool,
    /// Pitch shift in semitones, on top of the above.
    pub semitones: f32,
}

impl Tuning {
    pub const NEUTRAL: Self = Self { speed: 1.0, preserve_pitch: true, semitones: 0.0 };
    pub const MIN_SPEED: f32 = 0.5;
    pub const MAX_SPEED: f32 = 2.0;
    pub const MAX_SEMITONES: f32 = 12.0;

    #[must_use]
    pub fn clamped(self) -> Self {
        let fix = |v: f32, lo: f32, hi: f32, default: f32| {
            if v.is_nan() { default } else { v.clamp(lo, hi) }
        };
        Self {
            speed: fix(self.speed, Self::MIN_SPEED, Self::MAX_SPEED, 1.0),
            preserve_pitch: self.preserve_pitch,
            semitones: fix(self.semitones, -Self::MAX_SEMITONES, Self::MAX_SEMITONES, 0.0),
        }
    }

    pub fn is_neutral(&self) -> bool {
        (self.speed - 1.0).abs() < 0.005 && self.semitones.abs() < 0.005
    }

    /// Ratio by which the sound is raised: 1.0 keeps the original pitch.
    pub fn pitch_ratio(&self) -> f64 {
        let tape = if self.preserve_pitch { 1.0 } else { f64::from(self.speed) };
        tape * 2f64.powf(f64::from(self.semitones) / 12.0)
    }

    /// Time-stretch speed to apply first (1.0: none): the pitch ratio is then given by
    /// resampling, which changes the tempo by the same ratio.
    pub fn stretch_speed(&self) -> f64 {
        f64::from(self.speed) / self.pitch_ratio()
    }
}

impl Default for Tuning {
    fn default() -> Self {
        Self::NEUTRAL
    }
}

/// Time stretch by overlap-add with waveform similarity (WSOLA): changes the tempo without
/// changing the pitch. Streaming: feed it blocks, take what it produces.
pub struct TimeStretch {
    channels: usize,
    frame: usize,
    hop: usize,
    search: usize,
    window: Vec<f32>,
    /// Input frames per output frame.
    speed: f64,
    input: Vec<f32>,
    /// Absolute index of the first frame of `input`.
    origin: u64,
    /// Where the next analysis frame would start without the similarity search.
    nominal: f64,
    previous: Option<u64>,
    /// Second half of the previous windowed frame, waiting for the next overlap.
    tail: Vec<f32>,
    /// Absolute index of the real end of the input, once the stream is finished (the
    /// silence added to complete the last frames is not part of it).
    end: Option<u64>,
}

impl std::fmt::Debug for TimeStretch {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("TimeStretch")
            .field("speed", &self.speed)
            .finish_non_exhaustive()
    }
}

impl TimeStretch {
    pub fn new(
        rate: u32,
        channels: usize,
        speed: f64,
    ) -> Self {
        let channels = channels.max(1);
        let frame = (((f64::from(rate) * 0.04).round() as usize) & !1).max(64);
        let hop = frame / 2;
        let window = (0..frame)
            .map(|n| (0.5 - 0.5 * (2.0 * PI * n as f64 / frame as f64).cos()) as f32)
            .collect();
        Self {
            channels,
            frame,
            hop,
            search: ((f64::from(rate) * 0.008).round() as usize).max(8),
            window,
            speed: speed.clamp(0.25, 4.0),
            input: Vec::new(),
            origin: 0,
            nominal: 0.0,
            previous: None,
            tail: vec![0.0; hop * channels],
            end: None,
        }
    }

    /// Frames of the input at this absolute index.
    #[inline]
    fn at(
        &self,
        index: u64,
    ) -> &[f32] {
        let start = (index - self.origin) as usize * self.channels;
        &self.input[start..start + self.channels]
    }

    fn available(&self) -> u64 {
        self.origin + (self.input.len() / self.channels) as u64
    }

    /// Candidate start (absolute) of the next frame, by similarity with what the previous
    /// frame would have continued with.
    fn best_start(
        &self,
        previous: u64,
    ) -> u64 {
        let nominal = self.nominal.round() as i64;
        let low = (nominal - self.search as i64).max(self.origin as i64) as u64;
        let high = (nominal + self.search as i64).max(low as i64) as u64;
        let reference = previous + self.hop as u64;
        let ch = self.channels;
        let mut best = (f64::MIN, nominal.max(low as i64) as u64);
        for candidate in low..=high {
            let (mut dot, mut energy) = (0.0f64, 1e-9f64);
            for i in (0..self.hop).step_by(2) {
                let r = self.at(reference + i as u64);
                let c = self.at(candidate + i as u64);
                for k in 0..ch {
                    dot += f64::from(r[k]) * f64::from(c[k]);
                    energy += f64::from(c[k]) * f64::from(c[k]);
                }
            }
            let score = dot / energy.sqrt();
            if score > best.0 {
                best = (score, candidate);
            }
        }
        best.1
    }

    /// Emits hops while the input holds enough frames for the next one.
    fn pull(
        &mut self,
        out: &mut Vec<f32>,
        finishing: bool,
    ) {
        let ch = self.channels;
        loop {
            let needed = match self.previous {
                None => self.frame as u64,
                Some(prev) => {
                    let high = self.nominal.round() as u64 + self.search as u64;
                    (high + self.frame as u64).max(prev + 2 * self.hop as u64)
                }
            };
            if let Some(end) = self.end
                && self.nominal as u64 >= end
            {
                return;
            }
            if self.available() < needed {
                if !finishing {
                    return;
                }
                // End of the stream: complete with silence.
                let missing = (needed - self.available()) as usize;
                self.input.resize(self.input.len() + missing * ch, 0.0);
            }
            let start = match self.previous {
                None => self.origin,
                Some(prev) => self.best_start(prev),
            };
            let first = self.previous.is_none();
            for i in 0..self.hop {
                // The very first hop has no window: the start of a track stays sharp.
                let w = if first { 1.0 } else { self.window[i] };
                for (k, x) in self.at(start + i as u64).iter().enumerate() {
                    out.push(self.tail[i * ch + k] + x * w);
                }
            }
            let second_half = ((start - self.origin) as usize + self.hop) * ch;
            for i in 0..self.hop {
                for k in 0..ch {
                    self.tail[i * ch + k] =
                        self.input[second_half + i * ch + k] * self.window[self.hop + i];
                }
            }
            self.previous = Some(start);
            self.nominal += self.hop as f64 * self.speed;
            // Frames before the next possible start (or the next reference) are dropped.
            let keep_from = ((self.nominal.round() as i64 - self.search as i64).max(0) as u64)
                .min(start + self.hop as u64)
                .max(self.origin);
            let drop = (keep_from - self.origin) as usize;
            if drop > 0 {
                self.input.drain(..drop * ch);
                self.origin = keep_from;
            }
        }
    }

    /// Feeds `input` and appends the stretched audio to `out`.
    pub fn process(
        &mut self,
        input: &[f32],
        out: &mut Vec<f32>,
    ) {
        self.input.extend_from_slice(input);
        self.pull(out, false);
    }

    /// End of the stream: appends what is left (the last frames fade out).
    pub fn finish(
        &mut self,
        out: &mut Vec<f32>,
    ) {
        self.end = Some(self.available());
        self.pull(out, true);
        out.extend_from_slice(&self.tail);
        self.tail.fill(0.0);
    }
}

/// Plays a signal `ratio` times faster (and so higher) by cubic interpolation.
#[derive(Debug)]
pub struct RateShifter {
    channels: usize,
    ratio: f64,
    /// History frame, then the not yet consumed input.
    buf: Vec<f32>,
    /// Position in `buf`, in frames.
    pos: f64,
}

impl RateShifter {
    pub fn new(
        channels: usize,
        ratio: f64,
    ) -> Self {
        let channels = channels.max(1);
        Self {
            channels,
            ratio: ratio.clamp(0.25, 4.0),
            buf: vec![0.0; channels],
            pos: 1.0,
        }
    }

    pub fn process(
        &mut self,
        input: &[f32],
        out: &mut Vec<f32>,
    ) {
        let ch = self.channels;
        self.buf.extend_from_slice(input);
        let frames = self.buf.len() / ch;
        while (self.pos as usize) + 2 < frames {
            let i = self.pos as usize;
            let t = (self.pos - i as f64) as f32;
            for k in 0..ch {
                let p0 = self.buf[(i - 1) * ch + k];
                let p1 = self.buf[i * ch + k];
                let p2 = self.buf[(i + 1) * ch + k];
                let p3 = self.buf[(i + 2) * ch + k];
                // Catmull-Rom.
                out.push(
                    p1 + 0.5
                        * t
                        * (p2 - p0
                            + t * (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3
                                + t * (3.0 * (p1 - p2) + p3 - p0))),
                );
            }
            self.pos += self.ratio;
        }
        let consumed = (self.pos as usize).saturating_sub(1);
        if consumed > 0 {
            self.buf.drain(..consumed * ch);
            self.pos -= consumed as f64;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn sine(
        freq: f32,
        amp: f32,
        frames: usize,
        channels: usize,
    ) -> Vec<f32> {
        let mut v = Vec::with_capacity(frames * channels);
        for n in 0..frames {
            let s = amp * (2.0 * std::f32::consts::PI * freq * n as f32 / RATE as f32).sin();
            for _ in 0..channels {
                v.push(s);
            }
        }
        v
    }

    /// Peak amplitude of the second half of a mono-like signal (once settled).
    fn settled_peak(
        buf: &[f32],
        channels: usize,
    ) -> f32 {
        buf[buf.len() / 2..]
            .iter()
            .step_by(channels)
            .fold(0.0f32, |m, s| m.max(s.abs()))
    }

    /// Frequency estimated from the zero crossings of the first channel.
    fn frequency(
        buf: &[f32],
        channels: usize,
    ) -> f32 {
        let mono: Vec<f32> = buf.iter().step_by(channels).copied().collect();
        let crossings = mono.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count();
        crossings as f32 * RATE as f32 / mono.len() as f32
    }

    fn eq_with(
        band: usize,
        gain: f32,
    ) -> Equalizer {
        let mut gains = [0.0; EQ_BANDS];
        gains[band] = gain;
        let mut eq = Equalizer::new(RATE, 2);
        eq.set(EqSettings { enabled: true, preamp_db: 0.0, gains_db: gains });
        eq
    }

    fn run_eq(
        eq: &mut Equalizer,
        freq: f32,
    ) -> f32 {
        let mut buf = sine(freq, 0.1, RATE as usize, 2);
        for chunk in buf.chunks_mut(512) {
            eq.process(chunk);
        }
        settled_peak(&buf, 2) / 0.1
    }

    #[test]
    fn flat_equalizer_changes_nothing() {
        let mut eq = Equalizer::new(RATE, 2);
        let original = sine(1000.0, 0.5, 4800, 2);
        let mut buf = original.clone();
        eq.process(&mut buf);
        assert_eq!(buf, original);
        assert!(eq.is_bypassed());
    }

    #[test]
    fn boosted_band_raises_its_own_frequency_only() {
        // +12 dB is a factor of about 3.98.
        let at_center = run_eq(&mut eq_with(5, 12.0), 1000.0);
        assert!((3.5..4.4).contains(&at_center), "center gain {at_center}");
        let far = run_eq(&mut eq_with(5, 12.0), 100.0);
        assert!((0.9..1.15).contains(&far), "far gain {far}");
    }

    #[test]
    fn cut_lowers_the_band() {
        let gain = run_eq(&mut eq_with(7, -12.0), 4000.0);
        assert!((0.2..0.3).contains(&gain), "gain {gain}");
    }

    #[test]
    fn shelves_reach_the_ends_of_the_spectrum() {
        let low = run_eq(&mut eq_with(0, 12.0), 25.0);
        assert!(low > 2.5, "low shelf {low}");
        let high = run_eq(&mut eq_with(9, 12.0), 19_000.0);
        assert!(high > 2.5, "high shelf {high}");
    }

    #[test]
    fn preamp_scales_the_signal() {
        let mut eq = Equalizer::new(RATE, 2);
        eq.set(EqSettings { enabled: true, preamp_db: -6.0, gains_db: [0.0; EQ_BANDS] });
        let gain = run_eq(&mut eq, 1000.0);
        assert!((0.48..0.52).contains(&gain), "gain {gain}");
    }

    #[test]
    fn disabling_glides_back_to_bypass() {
        let mut eq = eq_with(5, 12.0);
        run_eq(&mut eq, 1000.0);
        eq.set(EqSettings::FLAT);
        let mut buf = sine(1000.0, 0.1, 480, 2);
        for _ in 0..40 {
            eq.process(&mut buf);
        }
        assert!(eq.is_bypassed());
    }

    #[test]
    fn out_of_range_settings_are_clamped() {
        let s = EqSettings {
            enabled: true,
            preamp_db: f32::NAN,
            gains_db: [99.0; EQ_BANDS],
        }
        .clamped();
        assert_eq!(s.preamp_db, 0.0);
        assert!(s.gains_db.iter().all(|g| *g == EQ_RANGE_DB));
    }

    #[test]
    fn presets_are_in_range_and_recognised() {
        for preset in EqPreset::ALL {
            let s = preset.settings();
            assert_eq!(s.clamped(), s, "{}", preset.id());
            assert!(s.preamp_db <= 0.0);
            assert_eq!(EqPreset::from_id(preset.id()), Some(preset));
            assert_eq!(EqPreset::matching(&preset.gains_db()), Some(preset));
        }
        assert_eq!(EqPreset::from_id("nope"), None);
    }

    #[test]
    fn limiter_never_exceeds_its_ceiling() {
        let mut limiter = Limiter::new(RATE, 2);
        // A burst at 2.5 times full scale in the middle of quiet music.
        let mut buf = sine(220.0, 0.3, RATE as usize, 2);
        for v in &mut buf[40_000..60_000] {
            *v *= 8.0;
        }
        for chunk in buf.chunks_mut(441 * 2) {
            limiter.process(chunk);
        }
        let peak = buf.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak <= Limiter::CEILING + 1e-4, "peak {peak}");
        assert!(peak > 0.9, "the limiter should still let the level through: {peak}");
    }

    #[test]
    fn limiter_is_transparent_below_the_ceiling() {
        let mut limiter = Limiter::new(RATE, 2);
        let original = sine(440.0, 0.5, 4800, 2);
        let mut buf = original.clone();
        limiter.process(&mut buf);
        let delay = limiter.latency_frames() * 2;
        for i in delay..buf.len() {
            assert!((buf[i] - original[i - delay]).abs() < 1e-5, "sample {i}");
        }
    }

    #[test]
    fn limiter_off_lets_everything_through() {
        let mut limiter = Limiter::new(RATE, 2);
        limiter.set_enabled(false);
        let mut buf = sine(440.0, 2.0, 4800, 2);
        limiter.process(&mut buf);
        let peak = buf.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak > 1.9, "peak {peak}");
    }

    #[test]
    fn loudness_of_a_reference_sine() {
        // A 1 kHz sine at -20 dBFS on both channels is close to -20 LUFS (K-weighting adds
        // about 0.7 dB there, and a stereo pair counts twice).
        let mut meter = LoudnessMeter::new(RATE, 2);
        meter.push(&sine(1000.0, 0.1, RATE as usize * 3, 2));
        let lufs = meter.integrated().expect("measured");
        assert!((-21.2..-19.2).contains(&lufs), "{lufs} LUFS");
    }

    #[test]
    fn loudness_follows_the_level() {
        let measure = |amp: f32| {
            let mut meter = LoudnessMeter::new(RATE, 2);
            meter.push(&sine(1000.0, amp, RATE as usize * 2, 2));
            meter.integrated().expect("measured")
        };
        let diff = measure(0.2) - measure(0.1);
        assert!((diff - 6.02).abs() < 0.1, "{diff} dB");
    }

    #[test]
    fn silence_has_no_loudness() {
        let mut meter = LoudnessMeter::new(RATE, 2);
        meter.push(&vec![0.0; RATE as usize * 4]);
        assert_eq!(meter.integrated(), None);
    }

    #[test]
    fn normalizer_brings_a_loud_track_down_and_a_quiet_one_up() {
        let level = |amp: f32| {
            let mut n = Normalizer::new(RATE, 2);
            let mut buf = sine(1000.0, amp, RATE as usize * 8, 2);
            for chunk in buf.chunks_mut(2048) {
                n.process(chunk, 2);
            }
            (settled_peak(&buf, 2), n.gain_db())
        };
        let (loud_peak, loud_gain) = level(0.9);
        assert!(loud_gain < -1.0 && loud_peak < 0.9, "{loud_gain} dB, peak {loud_peak}");
        let (quiet_peak, quiet_gain) = level(0.05);
        assert!(quiet_gain > 1.0 && quiet_peak > 0.05, "{quiet_gain} dB, peak {quiet_peak}");
        let (_, gain) = level(0.2);
        // About -14 dBFS peak for a stereo sine is near the target: little correction.
        assert!(gain.abs() < 6.5);
    }

    #[test]
    fn crossfade_keeps_the_power_constant() {
        for i in 0..=20 {
            let (out, inn) = equal_power(i as f32 / 20.0);
            assert!((out * out + inn * inn - 1.0).abs() < 1e-5);
        }
        assert_eq!(equal_power(0.0).0, 1.0);
        assert!(equal_power(1.0).0.abs() < 1e-6);
        assert_eq!(equal_power(-3.0), equal_power(0.0));
    }

    #[test]
    fn tuning_derives_the_stages() {
        assert!(Tuning::NEUTRAL.is_neutral());
        // Speed with the pitch kept: stretch only.
        let t = Tuning { speed: 1.5, preserve_pitch: true, semitones: 0.0 };
        assert!((t.pitch_ratio() - 1.0).abs() < 1e-9);
        assert!((t.stretch_speed() - 1.5).abs() < 1e-9);
        // Tape: the pitch follows the speed, nothing to stretch.
        let t = Tuning { speed: 1.5, preserve_pitch: false, semitones: 0.0 };
        assert!((t.pitch_ratio() - 1.5).abs() < 1e-9);
        assert!((t.stretch_speed() - 1.0).abs() < 1e-9);
        // One octave up at normal speed.
        let t = Tuning { speed: 1.0, preserve_pitch: true, semitones: 12.0 };
        assert!((t.pitch_ratio() - 2.0).abs() < 1e-9);
        assert!((t.stretch_speed() - 0.5).abs() < 1e-9);
        assert_eq!(
            Tuning { speed: f32::NAN, preserve_pitch: true, semitones: 99.0 }.clamped(),
            Tuning { speed: 1.0, preserve_pitch: true, semitones: 12.0 }
        );
    }

    fn stretch_all(
        speed: f64,
        input: &[f32],
    ) -> Vec<f32> {
        let mut stretch = TimeStretch::new(RATE, 2, speed);
        let mut out = Vec::new();
        for chunk in input.chunks(1024 * 2) {
            stretch.process(chunk, &mut out);
        }
        stretch.finish(&mut out);
        out
    }

    #[test]
    fn stretch_changes_the_duration_not_the_pitch() {
        let input = sine(440.0, 0.5, RATE as usize * 2, 2);
        for speed in [0.5, 0.75, 1.5, 2.0] {
            let out = stretch_all(speed, &input);
            let ratio = (input.len() as f64 / out.len() as f64) / speed;
            assert!((0.95..1.05).contains(&ratio), "speed {speed}: duration ratio {ratio}");
            let hz = frequency(&out[RATE as usize / 2..out.len() - RATE as usize / 2], 2);
            assert!((hz - 440.0).abs() < 12.0, "speed {speed}: {hz} Hz");
            let peak = settled_peak(&out, 2);
            assert!((0.4..0.6).contains(&peak), "speed {speed}: peak {peak}");
        }
    }

    #[test]
    fn stretch_keeps_the_start_sharp() {
        let input = sine(440.0, 0.5, RATE as usize, 2);
        let out = stretch_all(1.5, &input);
        // No fade-in: the first hop is not windowed, so it carries full level quickly.
        let early = out[..2 * 1200].iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(early > 0.4, "{early}");
    }

    #[test]
    fn shifter_raises_the_pitch() {
        let input = sine(440.0, 0.5, RATE as usize * 2, 2);
        let mut shifter = RateShifter::new(2, 2.0);
        let mut out = Vec::new();
        for chunk in input.chunks(1024 * 2) {
            shifter.process(chunk, &mut out);
        }
        let ratio = input.len() as f64 / out.len() as f64;
        assert!((1.98..2.02).contains(&ratio), "{ratio}");
        let hz = frequency(&out, 2);
        assert!((hz - 880.0).abs() < 8.0, "{hz} Hz");
    }

    #[test]
    fn shifter_at_unit_ratio_is_transparent() {
        let input = sine(440.0, 0.5, 4800, 2);
        let mut shifter = RateShifter::new(2, 1.0);
        let mut out = Vec::new();
        shifter.process(&input, &mut out);
        // One frame of history lags the output; what is produced matches the input.
        let n = out.len();
        assert!(n >= input.len() - 8);
        for i in 2..n / 2 - 2 {
            assert!(
                (out[i * 2] - input[(i - 1) * 2 + 2]).abs() < 1e-3
                    || (out[i * 2] - input[i * 2]).abs() < 1e-3
            );
        }
    }
}
