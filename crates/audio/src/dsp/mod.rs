//! Portable DSP blocks of the engine: 10-band equalizer, look-ahead limiter, loudness
//! normalizer (ITU-R BS.1770 K-weighting), time stretch (WSOLA) and rate shifter.
//!
//! Pure Rust, no platform dependency (it builds for wasm too) and no allocation while
//! processing, except in the stretch and the shifter whose buffers grow to a fixed size.
//! Every block works on interleaved `f32` samples.

mod equalizer;
mod limiter;
mod loudness;
mod speed;
#[cfg(test)]
mod tests;

pub use equalizer::*;
pub use limiter::*;
pub use loudness::*;
pub use speed::*;

/// Share of the fade during which the outgoing track is still heard.
const FADE_OUT_END: f32 = 0.65;
/// Moment of the fade at which the incoming track starts to rise.
const FADE_IN_START: f32 = 0.35;

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Crossfade gains `(outgoing, incoming)` at progress `t` between 0 and 1.
///
/// The outgoing track goes down first and is gone at 65 % of the fade; the incoming one
/// only starts to rise at 35 % and reaches full level at the end. The two are only heard
/// together in the middle of the fade, and then both are quiet (at most about a fifth of
/// the full level), so the tracks never play at the same time at full volume.
pub fn crossfade_gains(t: f32) -> (f32, f32) {
    let t = t.clamp(0.0, 1.0);
    let going = 1.0 - smooth(t / FADE_OUT_END);
    let coming = smooth((t - FADE_IN_START) / (1.0 - FADE_IN_START));
    (going, coming)
}
