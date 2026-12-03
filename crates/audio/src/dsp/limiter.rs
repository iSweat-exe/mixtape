//! Look-ahead limiter.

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
