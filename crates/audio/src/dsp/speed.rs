//! Playback speed and pitch: time stretch (WSOLA) and rate shifter.

use std::f64::consts::PI;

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
