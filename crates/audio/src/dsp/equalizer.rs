//! 10-band graphic equalizer: settings, presets and the biquad cascade.

use std::f64::consts::PI;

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
pub(super) struct Coeffs {
    pub(super) b0: f64,
    pub(super) b1: f64,
    pub(super) b2: f64,
    pub(super) a1: f64,
    pub(super) a2: f64,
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
pub(super) struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    #[inline]
    pub(super) fn run(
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
