//! Browser playback engine: same API as the desktop one, without a thread or a
//! ring buffer.
//!
//! The browser has a single thread, and Web Audio plays on its own. A timer
//! (`setInterval`) decodes a little ahead, and each decoded block becomes an
//! `AudioBufferSourceNode` scheduled right after the previous one, so playback
//! stays continuous even if the main thread stalls briefly. Pause and resume go
//! through `AudioContext.suspend()`/`resume()`, which also freeze `currentTime`,
//! and so the position.
//!
//! The equalizer and the limiter work here too (they run on each decoded block). Crossfade,
//! preloading, speed, pitch and normalization are desktop-only for now: their setters do nothing.
//!
//! Limits: a `Player` cannot be shared between threads (it is neither `Send` nor
//! `Sync`), the audio context only starts after a user gesture (call `load` or
//! `play` from a click), and only `Media` sources can be opened (see
//! `SourceSpec::open`).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{AnalyserNode, AudioBufferSourceNode, AudioContext, GainNode};

use crate::dsp::{EqSettings, Equalizer, Limiter, Tuning};
use crate::status::{PlaybackState, PlayerEvent, Status};
use crate::{Decoder, Error, SourceSpec, TrackInfo};

/// The engine only produces stereo, like the desktop one.
const CHANNELS: usize = 2;
/// Audio decoded ahead (seconds of audio context).
const LOOKAHEAD: f64 = 0.6;
/// Decoding timer interval.
const TICK_MS: i32 = 40;
/// Maximum decoded blocks per pass, so the UI does not freeze.
const MAX_BLOCKS_PER_TICK: usize = 8;
/// Analyser size: at least `spectrum::WINDOW`, a power of two.
const ANALYSER_SIZE: u32 = 2048;
/// Delay between "now" and the start of a track just loaded.
const START_DELAY: f64 = 0.03;

fn out_err(e: JsValue) -> Error {
    Error::Output(e.as_string().unwrap_or_else(|| format!("{e:?}")))
}

struct Inner {
    ctx: AudioContext,
    gain: GainNode,
    analyser: AnalyserNode,
    rate: u32,

    status: Status,
    decoder: Option<Decoder>,
    load_id: u64,
    next_load: u64,
    paused: bool,
    eof: bool,
    /// Decoded samples not yet scheduled (interleaved, stereo).
    pending: Vec<f32>,

    /// Context time at which the next block will start.
    next_start: f64,
    /// Position in the track (seconds) at context time `origin`.
    base: f64,
    origin: f64,
    /// Scheduled blocks and the time each one ends.
    sources: Vec<(AudioBufferSourceNode, f64)>,

    events: Vec<PlayerEvent>,
    timer: Option<(i32, Closure<dyn FnMut()>)>,
    eq: Equalizer,
    limiter: Limiter,
}

struct Handle {
    cell: RefCell<Inner>,
}

impl Drop for Handle {
    fn drop(&mut self) {
        let inner = self.cell.get_mut();
        if let (Some((id, _)), Some(window)) = (inner.timer.take(), web_sys::window()) {
            window.clear_interval_with_handle(id);
        }
        inner.stop_sources();
        let _ = inner.ctx.close();
    }
}

/// Browser audio player. Cheap to clone; dropping the last clone stops the timer
/// and closes the audio context.
#[derive(Clone)]
pub struct Player {
    inner: Rc<Handle>,
}

impl std::fmt::Debug for Player {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Player").field("backend", &"web-audio").finish_non_exhaustive()
    }
}

impl Inner {
    fn now(&self) -> f64 {
        self.ctx.current_time()
    }

    fn fail(
        &mut self,
        message: String,
    ) {
        self.status.state = PlaybackState::Error(message.clone());
        self.events.push(PlayerEvent::Failed { load_id: self.load_id, message });
        self.decoder = None;
        self.pending.clear();
    }

    /// Stops the scheduled blocks (seek, stop, close).
    fn stop_sources(&mut self) {
        for (source, _) in self.sources.drain(..) {
            // The `AudioBufferSourceNode` version of `stop` is deprecated: go through
            // the parent type, which carries the method.
            let scheduled: &web_sys::AudioScheduledSourceNode = &source;
            let _ = scheduled.stop();
            let _ = source.disconnect();
        }
    }

    /// Restarts the timeline to play from position `base`.
    fn restart_timeline(
        &mut self,
        base: f64,
    ) {
        self.stop_sources();
        self.pending.clear();
        self.eof = false;
        self.base = base;
        self.next_start = self.now() + START_DELAY;
        self.origin = self.next_start;
    }

    fn position(&self) -> f64 {
        self.base + (self.now() - self.origin).max(0.0)
    }

    /// Turns decoded samples into a block scheduled right after the previous one.
    fn schedule_pending(&mut self) -> Result<(), JsValue> {
        let frames = self.pending.len() / CHANNELS;
        if frames == 0 {
            self.pending.clear();
            return Ok(());
        }
        self.eq.process(&mut self.pending);
        self.limiter.process(&mut self.pending);
        let now = self.now();
        // Underrun: audio was lost. The gap is not counted in the position, otherwise
        // it would advance faster than what we hear.
        if self.next_start < now {
            self.origin += now - self.next_start;
            self.next_start = now;
        }

        let buffer = self.ctx.create_buffer(CHANNELS as u32, frames as u32, self.rate as f32)?;
        let mut left = Vec::with_capacity(frames);
        let mut right = Vec::with_capacity(frames);
        for frame in self.pending.chunks_exact(CHANNELS) {
            left.push(frame[0]);
            right.push(frame[1]);
        }
        buffer.copy_to_channel(&mut left, 0)?;
        buffer.copy_to_channel(&mut right, 1)?;

        let source = self.ctx.create_buffer_source()?;
        source.set_buffer(Some(&buffer));
        source.connect_with_audio_node(&self.analyser)?;
        source.start_with_when(self.next_start)?;
        self.next_start += frames as f64 / f64::from(self.rate);
        self.sources.push((source, self.next_start));
        self.pending.clear();
        Ok(())
    }

    /// One timer pass: decode until `LOOKAHEAD` is ahead, and signal the end of the
    /// track once everything has played.
    fn tick(&mut self) {
        let now = self.now();
        self.sources.retain(|(_, end)| *end > now);
        if self.decoder.is_none() {
            return;
        }

        if self.eof {
            if self.pending.is_empty() && now >= self.next_start {
                self.status.state = PlaybackState::Ended;
                self.paused = true;
                self.events.push(PlayerEvent::Ended { load_id: self.load_id });
                self.decoder = None;
                let _ = self.ctx.suspend();
            }
            return;
        }

        for _ in 0..MAX_BLOCKS_PER_TICK {
            if self.next_start - self.now() >= LOOKAHEAD {
                break;
            }
            if self.pending.is_empty() {
                let decoded = match self.decoder.as_mut() {
                    Some(d) => d.decode_into(&mut self.pending),
                    None => return,
                };
                match decoded {
                    Ok(more) => self.eof = !more,
                    Err(e) => return self.fail(e.to_string()),
                }
            }
            if let Err(e) = self.schedule_pending() {
                return self.fail(out_err(e).to_string());
            }
            if self.eof {
                break;
            }
        }
    }
}

/// A system audio output. The browser exposes none: the list is empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputDevice {
    pub name: String,
    pub is_default: bool,
    pub sample_rate: u32,
    pub channels: u16,
}

/// The browser picks the output itself: nothing to enumerate.
pub fn output_devices() -> Vec<OutputDevice> {
    Vec::new()
}

impl Player {
    /// Same as [`Player::new`]: the browser has only one output, the name is ignored.
    pub fn open(_name: Option<&str>) -> Result<Self, Error> {
        Self::new()
    }

    /// Creates the browser audio context and starts the decoding timer.
    ///
    /// The context starts suspended until the user has interacted with the page:
    /// `load` and `play` wake it, from a click.
    pub fn new() -> Result<Self, Error> {
        let ctx = AudioContext::new().map_err(out_err)?;
        let gain = ctx.create_gain().map_err(out_err)?;
        let analyser = ctx.create_analyser().map_err(out_err)?;
        analyser.set_fft_size(ANALYSER_SIZE);
        analyser.set_smoothing_time_constant(0.0);
        // source → analyser (before volume) → gain → output.
        analyser.connect_with_audio_node(&gain).map_err(out_err)?;
        gain.connect_with_audio_node(&ctx.destination()).map_err(out_err)?;
        let rate = ctx.sample_rate().round() as u32;

        let inner = Rc::new(Handle {
            cell: RefCell::new(Inner {
                ctx,
                gain,
                analyser,
                rate,
                status: Status {
                    state: PlaybackState::Idle,
                    position: Duration::ZERO,
                    duration: None,
                    info: TrackInfo::default(),
                },
                decoder: None,
                load_id: 0,
                next_load: 1,
                paused: true,
                eof: false,
                pending: Vec::new(),
                next_start: 0.0,
                base: 0.0,
                origin: 0.0,
                sources: Vec::new(),
                events: Vec::new(),
                timer: None,
                eq: Equalizer::new(rate, CHANNELS),
                limiter: Limiter::new(rate, CHANNELS),
            }),
        });

        // The timer only keeps a weak reference: dropping the last `Player` frees it.
        let weak = Rc::downgrade(&inner);
        let closure = Closure::<dyn FnMut()>::new(move || {
            if let Some(handle) = weak.upgrade()
                && let Ok(mut inner) = handle.cell.try_borrow_mut()
            {
                inner.tick();
            }
        });
        let window = web_sys::window().ok_or_else(|| Error::Output("no window".into()))?;
        let id = window
            .set_interval_with_callback_and_timeout_and_arguments_0(
                closure.as_ref().unchecked_ref(),
                TICK_MS,
            )
            .map_err(out_err)?;
        inner.cell.borrow_mut().timer = Some((id, closure));
        Ok(Self { inner })
    }

    fn with<R>(
        &self,
        f: impl FnOnce(&mut Inner) -> R,
    ) -> R {
        f(&mut self.inner.cell.borrow_mut())
    }

    /// Loads a source and plays it (or leaves it paused). Returns the load
    /// identifier, echoed by events.
    pub fn load(
        &self,
        spec: SourceSpec,
        paused: bool,
    ) -> u64 {
        self.load_with_duration(spec, paused, None)
    }

    /// Like `load`, with the duration the service announces for the track.
    pub fn load_with_duration(
        &self,
        spec: SourceSpec,
        paused: bool,
        hint: Option<Duration>,
    ) -> u64 {
        self.with(|s| {
            let load_id = s.next_load;
            s.next_load += 1;
            s.load_id = load_id;
            s.status.state = PlaybackState::Loading;
            s.restart_timeline(0.0);
            match Decoder::open(&spec, s.rate, CHANNELS) {
                Ok(d) => {
                    s.status.info = d.info().clone();
                    s.status.duration = d.info().duration.or(hint.filter(|d| !d.is_zero()));
                    s.status.state =
                        if paused { PlaybackState::Paused } else { PlaybackState::Playing };
                    s.paused = paused;
                    s.decoder = Some(d);
                    // Paused: the context time stays frozen, but the upcoming audio is
                    // still prepared so resuming is immediate.
                    let _ = if paused { s.ctx.suspend() } else { s.ctx.resume() };
                    s.tick();
                }
                Err(e) => s.fail(e.to_string()),
            }
            load_id
        })
    }

    pub fn play(&self) {
        self.with(|s| {
            if matches!(s.status.state, PlaybackState::Paused | PlaybackState::Playing) {
                s.status.state = PlaybackState::Playing;
                s.paused = false;
                let _ = s.ctx.resume();
            }
        });
    }

    pub fn pause(&self) {
        self.with(|s| {
            if s.status.state == PlaybackState::Playing {
                s.status.state = PlaybackState::Paused;
            }
            s.paused = true;
            let _ = s.ctx.suspend();
        });
    }

    pub fn seek(
        &self,
        position: Duration,
    ) {
        self.with(|s| {
            let Some(d) = s.decoder.as_mut() else { return };
            let Ok(actual) = d.seek(position) else { return };
            s.restart_timeline(actual.as_secs_f64());
            if s.status.state == PlaybackState::Ended {
                s.status.state = PlaybackState::Paused;
            }
            s.tick();
        });
    }

    pub fn stop(&self) {
        self.with(|s| {
            s.decoder = None;
            s.paused = true;
            s.restart_timeline(0.0);
            s.status = Status {
                state: PlaybackState::Idle,
                position: Duration::ZERO,
                duration: None,
                info: TrackInfo::default(),
            };
            let _ = s.ctx.suspend();
        });
    }

    /// Linear volume between 0 and 1, applied immediately.
    pub fn set_volume(
        &self,
        volume: f32,
    ) {
        let v = if volume.is_nan() { 0.0 } else { volume.clamp(0.0, 1.0) };
        // Same perceptual curve as on desktop.
        self.with(|s| s.gain.gain().set_value(v * v));
    }

    /// Equalizer settings, applied to the audio decoded from now on.
    pub fn set_equalizer(
        &self,
        settings: EqSettings,
    ) {
        self.with(|s| s.eq.set(settings));
    }

    /// Peak limiter at the end of the chain.
    pub fn set_limiter(
        &self,
        on: bool,
    ) {
        self.with(|s| s.limiter.set_enabled(on));
    }

    /// Not available in the browser yet: the next track is loaded when this one ends.
    pub fn preload(
        &self,
        _spec: SourceSpec,
    ) -> u64 {
        0
    }

    /// Not available in the browser yet.
    pub fn preload_with_duration(
        &self,
        spec: SourceSpec,
        _hint: Option<Duration>,
    ) -> u64 {
        self.preload(spec)
    }

    /// Not available in the browser yet.
    pub fn cancel_preload(&self) {}

    /// Always `None` in the browser (no preloading).
    pub fn next_load(&self) -> Option<u64> {
        None
    }

    /// Not available in the browser yet.
    pub fn set_crossfade(
        &self,
        _length: Duration,
    ) {
    }

    /// Not available in the browser yet.
    pub fn set_normalization(
        &self,
        _on: bool,
    ) {
    }

    /// Not available in the browser yet.
    pub fn set_tuning(
        &self,
        _tuning: Tuning,
    ) {
    }

    /// Current state; the position comes from the audio context time, so from what
    /// was actually played.
    pub fn status(&self) -> Status {
        self.with(|s| {
            let mut status = s.status.clone();
            status.position = Duration::from_secs_f64(s.position().max(0.0));
            if let Some(d) = status.duration {
                status.position = status.position.min(d);
            }
            status
        })
    }

    /// Pending events (end of track, error).
    pub fn poll_events(&self) -> Vec<PlayerEvent> {
        self.with(|s| std::mem::take(&mut s.events))
    }

    pub fn sample_rate(&self) -> u32 {
        self.with(|s| s.rate)
    }

    /// Levels from 0 to 1 for `bands` frequency bands (bass → treble) of the audio
    /// currently playing. All zero when paused. Independent of the volume.
    pub fn spectrum(
        &self,
        bands: usize,
    ) -> Vec<f32> {
        self.with(|s| {
            if s.paused || s.decoder.is_none() {
                return vec![0.0; bands];
            }
            let mut samples = vec![0.0f32; ANALYSER_SIZE as usize];
            s.analyser.get_float_time_domain_data(&mut samples);
            // Most recent last, like the desktop buffer.
            let window = crate::spectrum::WINDOW;
            crate::spectrum::analyze(&samples[samples.len() - window..], s.rate, bands)
        })
    }
}
