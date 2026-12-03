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

/// Equal-power gains `(outgoing, incoming)` at progress `t` between 0 and 1: the perceived
/// level stays constant through the fade.
pub fn equal_power(t: f32) -> (f32, f32) {
    let angle = t.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
    (angle.cos(), angle.sin())
}
