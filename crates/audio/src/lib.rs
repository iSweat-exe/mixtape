//! Mixtape audio engine: decoding (symphonia), resampling (rubato) and output
//! (cpal on desktop, Web Audio in the browser). Plays local files and HTTP
//! streams (desktop only for now).
//!
//! This crate knows nothing about the UI or the services: it is given a
//! [`SourceSpec`] and plays it. The playback queue lives in `mixtape-core`.

mod decode;
mod dsp;
#[cfg(not(target_family = "wasm"))]
mod pipeline;
mod source;
mod spectrum;
mod status;
mod tone;

// Two engines, one API: desktop decodes on a thread and plays through a ring
// buffer (cpal); the browser has a single thread and schedules look-ahead blocks
// in Web Audio. Decoding, resampling and the spectrum are shared.
#[cfg(not(target_family = "wasm"))]
mod engine;
#[cfg(target_family = "wasm")]
#[path = "engine_web.rs"]
mod engine;

pub use decode::{Decoder, TrackInfo, probe};
pub use dsp::{
    EQ_BANDS, EQ_FREQS, EQ_RANGE_DB, EqPreset, EqSettings, Equalizer, Limiter, LoudnessMeter,
    Normalizer, RateShifter, TimeStretch, Tuning, crossfade_gains,
};
pub use engine::{OutputDevice, Player, output_devices};
pub use source::{HlsPlaylist, MediaHandle, ReadSeek, SourceSpec};
pub use status::{PlaybackState, PlayerEvent, Status};
pub use tone::tone_wav;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("cannot open source: {0}")]
    Open(String),
    #[error("unsupported format: {0}")]
    Unsupported(String),
    #[error("decoding error: {0}")]
    Decode(String),
    #[error("audio output unavailable: {0}")]
    Output(String),
}
