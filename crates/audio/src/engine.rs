//! Desktop playback engine: a decoding thread and a cpal output stream, linked by
//! a lock-free ring buffer (rtrb).
//!
//! The decoding thread runs a [`Pipeline`] (tracks, normalization, crossfade, speed and
//! pitch) and writes its output to the ring buffer. The audio callback applies the equalizer,
//! the limiter and the volume, then copies to the sound card. Pause, flush after a seek and
//! the equalizer settings go through atomics, so the real-time thread is never blocked.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use rtrb::{Consumer, Producer, RingBuffer};

use crate::dsp::{EQ_BANDS, EqSettings, Equalizer, Limiter, Tuning};
use crate::pipeline::{BoundaryKind, Pipeline, PreloadEvent, Segment, Track};
use crate::status::{PlaybackState, PlayerEvent, Status};
use crate::{Error, SourceSpec, TrackInfo};

enum Command {
    Load { spec: SourceSpec, load_id: u64, paused: bool, hint: Option<Duration> },
    Preload { spec: SourceSpec, load_id: u64, hint: Option<Duration> },
    CancelPreload,
    Seek(Duration),
    Stop,
    SetTuning(Tuning),
    SetCrossfade(Duration),
    SetNormalize(bool),
}

struct Shared {
    volume: AtomicU32,
    paused: AtomicBool,
    flush: AtomicBool,
    /// Frames the sound card has played since the last reset (load, seek, stop).
    frames_played: AtomicU64,
    shutdown: AtomicBool,
    status: Mutex<Status>,
    /// Where the audible part of the stream comes from (see `pipeline::Segment`).
    segments: Mutex<Vec<Segment>>,
    /// Identifier of the track opened ahead, 0 if none.
    next_ready: AtomicU64,
    rate: u32,
    /// Last mono values sent to the output (before volume), in a ring, for
    /// visualizers. Written by the audio callback without a lock.
    tap: Box<[AtomicU32]>,
    tap_pos: AtomicUsize,
    /// Equalizer settings, read by the audio callback when `eq_version` changes.
    eq_version: AtomicU64,
    eq_enabled: AtomicBool,
    eq_preamp: AtomicU32,
    eq_gains: [AtomicU32; EQ_BANDS],
    limiter_on: AtomicBool,
}

/// Size of the capture ring (power of two, at least one analysis window).
const TAP_LEN: usize = 4096;

impl Shared {
    fn set_state(
        &self,
        state: PlaybackState,
    ) {
        self.status.lock().unwrap_or_else(|e| e.into_inner()).state = state;
    }

    fn eq_settings(&self) -> EqSettings {
        EqSettings {
            enabled: self.eq_enabled.load(Ordering::Relaxed),
            preamp_db: f32::from_bits(self.eq_preamp.load(Ordering::Relaxed)),
            gains_db: std::array::from_fn(|i| {
                f32::from_bits(self.eq_gains[i].load(Ordering::Relaxed))
            }),
        }
    }
}

/// Audio player. Cheap to clone; dropping the last clone stops the threads.
#[derive(Clone)]
pub struct Player {
    inner: Arc<PlayerInner>,
}

struct PlayerInner {
    shared: Arc<Shared>,
    commands: Sender<Command>,
    events: Mutex<Receiver<PlayerEvent>>,
    next_load: AtomicU64,
}

impl Drop for PlayerInner {
    fn drop(&mut self) {
        self.shared.shutdown.store(true, Ordering::Relaxed);
        let _ = self.commands.send(Command::Stop);
    }
}

impl std::fmt::Debug for Player {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Player")
            .field("rate", &self.inner.shared.rate)
            .finish_non_exhaustive()
    }
}

/// About 0.5 s of audio buffered ahead between decoding and the sound card.
const BUFFER_SECONDS: f32 = 0.5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputDevice {
    /// Name given by the system (also serves as the identifier for the user's choice).
    pub name: String,
    /// This is the system's default output.
    pub is_default: bool,
    /// Output sample rate, in Hz.
    pub sample_rate: u32,
    pub channels: u16,
}

fn device_name(device: &cpal::Device) -> Option<String> {
    device.description().ok().map(|d| d.name().to_owned())
}

/// Available audio outputs, the system's default output first.
pub fn output_devices() -> Vec<OutputDevice> {
    let host = cpal::default_host();
    let default = host.default_output_device().and_then(|d| device_name(&d));
    let mut out: Vec<OutputDevice> = host
        .output_devices()
        .map(|devices| {
            devices
                .filter_map(|d| {
                    let name = device_name(&d)?;
                    let config = d.default_output_config().ok()?;
                    Some(OutputDevice {
                        is_default: default.as_deref() == Some(name.as_str()),
                        name,
                        sample_rate: config.sample_rate(),
                        channels: config.channels(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    // Same name twice (drivers that duplicate an output): keep a single entry.
    let mut seen = std::collections::HashSet::new();
    out.retain(|d| seen.insert(d.name.clone()));
    out.sort_by_key(|d| !d.is_default);
    out
}

impl Player {
    /// Opens the default audio output and starts the threads.
    pub fn new() -> Result<Self, Error> {
        Self::open(None)
    }

    /// Opens the named output (one from `output_devices`), or the default output if
    /// `name` is `None` or that output no longer exists (headphones unplugged).
    pub fn open(name: Option<&str>) -> Result<Self, Error> {
        let host = cpal::default_host();
        let chosen = name.and_then(|wanted| {
            host.output_devices()
                .ok()?
                .find(|d| device_name(d).is_some_and(|n| n == wanted))
        });
        let device = chosen
            .or_else(|| host.default_output_device())
            .ok_or_else(|| Error::Output("no audio output".into()))?;
        let config = device.default_output_config().map_err(|e| Error::Output(e.to_string()))?;
        let rate = config.sample_rate();
        let channels = config.channels() as usize;
        let format = config.sample_format();
        let stream_config = config.config();

        let shared = Arc::new(Shared {
            volume: AtomicU32::new(1.0f32.to_bits()),
            paused: AtomicBool::new(true),
            flush: AtomicBool::new(false),
            frames_played: AtomicU64::new(0),
            shutdown: AtomicBool::new(false),
            status: Mutex::new(Status {
                state: PlaybackState::Idle,
                position: Duration::ZERO,
                duration: None,
                info: TrackInfo::default(),
            }),
            segments: Mutex::new(Vec::new()),
            next_ready: AtomicU64::new(0),
            rate,
            tap: (0..TAP_LEN).map(|_| AtomicU32::new(0)).collect(),
            tap_pos: AtomicUsize::new(0),
            eq_version: AtomicU64::new(0),
            eq_enabled: AtomicBool::new(false),
            eq_preamp: AtomicU32::new(0.0f32.to_bits()),
            eq_gains: std::array::from_fn(|_| AtomicU32::new(0.0f32.to_bits())),
            limiter_on: AtomicBool::new(true),
        });

        let capacity = (rate as f32 * BUFFER_SECONDS) as usize * channels;
        let (producer, consumer) = RingBuffer::<f32>::new(capacity.max(4096));

        // Output thread: the cpal stream is not `Send` on all platforms, so it lives
        // in its own thread until shutdown.
        let (ready_tx, ready_rx) = mpsc::channel::<Result<(), Error>>();
        let (event_tx, event_rx) = mpsc::channel();
        let out_events = event_tx.clone();
        let out_shared = Arc::clone(&shared);
        thread::Builder::new()
            .name("mixtape-output".into())
            .spawn(move || {
                let (d, c, s, e) = (&device, &stream_config, &out_shared, out_events);
                let stream = match format {
                    cpal::SampleFormat::F32 => build::<f32>(d, c, consumer, channels, s, e),
                    cpal::SampleFormat::I16 => build::<i16>(d, c, consumer, channels, s, e),
                    cpal::SampleFormat::U16 => build::<u16>(d, c, consumer, channels, s, e),
                    cpal::SampleFormat::I32 => build::<i32>(d, c, consumer, channels, s, e),
                    other => Err(Error::Output(format!("unsupported output format: {other:?}"))),
                };
                let stream = match stream
                    .and_then(|s| s.play().map(|_| s).map_err(|e| Error::Output(e.to_string())))
                {
                    Ok(s) => {
                        let _ = ready_tx.send(Ok(()));
                        s
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                        return;
                    }
                };
                while !out_shared.shutdown.load(Ordering::Relaxed) {
                    thread::park_timeout(Duration::from_millis(200));
                }
                drop(stream);
            })
            .map_err(|e| Error::Output(e.to_string()))?;
        ready_rx
            .recv()
            .map_err(|_| Error::Output("the output thread stopped".into()))??;

        let (cmd_tx, cmd_rx) = mpsc::channel();
        let dec_shared = Arc::clone(&shared);
        thread::Builder::new()
            .name("mixtape-decoder".into())
            .spawn(move || decoder_loop(cmd_rx, event_tx, producer, dec_shared, channels))
            .map_err(|e| Error::Output(e.to_string()))?;

        Ok(Self {
            inner: Arc::new(PlayerInner {
                shared,
                commands: cmd_tx,
                events: Mutex::new(event_rx),
                next_load: AtomicU64::new(1),
            }),
        })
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

    /// Like `load`, with the duration the service announces for the track. It is used when the
    /// stream does not tell its own (HLS, some WebM): without a duration the engine can neither
    /// show the progress nor crossfade into the next track.
    pub fn load_with_duration(
        &self,
        spec: SourceSpec,
        paused: bool,
        hint: Option<Duration>,
    ) -> u64 {
        let load_id = self.inner.next_load.fetch_add(1, Ordering::Relaxed);
        let _ = self.inner.commands.send(Command::Load { spec, load_id, paused, hint });
        load_id
    }

    pub fn play(&self) {
        let s = &self.inner.shared;
        let mut status = s.status.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(status.state, PlaybackState::Paused | PlaybackState::Playing) {
            status.state = PlaybackState::Playing;
            s.paused.store(false, Ordering::Relaxed);
        }
    }

    pub fn pause(&self) {
        let s = &self.inner.shared;
        let mut status = s.status.lock().unwrap_or_else(|e| e.into_inner());
        if status.state == PlaybackState::Playing {
            status.state = PlaybackState::Paused;
        }
        s.paused.store(true, Ordering::Relaxed);
    }

    pub fn seek(
        &self,
        position: Duration,
    ) {
        let _ = self.inner.commands.send(Command::Seek(position));
    }

    pub fn stop(&self) {
        let _ = self.inner.commands.send(Command::Stop);
    }

    /// Opens a track in the background so that it follows the current one without a gap (or
    /// with a crossfade, see `set_crossfade`). Returns its load identifier: when it takes over,
    /// `PlayerEvent::Advanced` carries it. A new `load` or a `seek` during the crossfade drops it.
    pub fn preload(
        &self,
        spec: SourceSpec,
    ) -> u64 {
        self.preload_with_duration(spec, None)
    }

    /// Like `preload`, with the duration the service announces (see `load_with_duration`).
    pub fn preload_with_duration(
        &self,
        spec: SourceSpec,
        hint: Option<Duration>,
    ) -> u64 {
        let load_id = self.inner.next_load.fetch_add(1, Ordering::Relaxed);
        let _ = self.inner.commands.send(Command::Preload { spec, load_id, hint });
        load_id
    }

    /// Forgets the preloaded track (the queue changed, so the next track is not the same).
    pub fn cancel_preload(&self) {
        let _ = self.inner.commands.send(Command::CancelPreload);
    }

    /// Identifier of the preloaded track once it is opened and ready to follow.
    pub fn next_load(&self) -> Option<u64> {
        match self.inner.shared.next_ready.load(Ordering::Relaxed) {
            0 => None,
            id => Some(id),
        }
    }

    /// Crossfade length between two tracks; zero turns it off.
    pub fn set_crossfade(
        &self,
        length: Duration,
    ) {
        let _ = self.inner.commands.send(Command::SetCrossfade(length));
    }

    /// Brings every track toward the same loudness.
    pub fn set_normalization(
        &self,
        on: bool,
    ) {
        let _ = self.inner.commands.send(Command::SetNormalize(on));
    }

    /// Playback speed and pitch.
    pub fn set_tuning(
        &self,
        tuning: Tuning,
    ) {
        let _ = self.inner.commands.send(Command::SetTuning(tuning));
    }

    /// Equalizer settings, applied right away (the gains glide, no click).
    pub fn set_equalizer(
        &self,
        settings: EqSettings,
    ) {
        let s = &self.inner.shared;
        let settings = settings.clamped();
        s.eq_enabled.store(settings.enabled, Ordering::Relaxed);
        s.eq_preamp.store(settings.preamp_db.to_bits(), Ordering::Relaxed);
        for (slot, gain) in s.eq_gains.iter().zip(settings.gains_db) {
            slot.store(gain.to_bits(), Ordering::Relaxed);
        }
        s.eq_version.fetch_add(1, Ordering::Release);
    }

    /// Peak limiter at the end of the chain: it keeps the equalizer's boosts from clipping.
    pub fn set_limiter(
        &self,
        on: bool,
    ) {
        self.inner.shared.limiter_on.store(on, Ordering::Relaxed);
    }

    /// Linear volume between 0 and 1, applied immediately.
    pub fn set_volume(
        &self,
        volume: f32,
    ) {
        let v = if volume.is_nan() { 0.0 } else { volume.clamp(0.0, 1.0) };
        // Perceptual curve: a slider at mid-travel sounds like "half".
        self.inner.shared.volume.store((v * v).to_bits(), Ordering::Relaxed);
    }

    /// Current state; position computed from the samples actually played.
    pub fn status(&self) -> Status {
        let s = &self.inner.shared;
        let mut status = s.status.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let played = s.frames_played.load(Ordering::Relaxed);
        let segments = s.segments.lock().unwrap_or_else(|e| e.into_inner());
        // The segment being heard: the last one that has started.
        let heard =
            segments.iter().rev().find(|seg| seg.start_frame <= played).or(segments.first());
        if let Some(seg) = heard {
            let seconds = (played - seg.start_frame.min(played)) as f64 / f64::from(s.rate);
            status.position = seg.base + Duration::from_secs_f64(seconds * seg.tempo);
            status.duration = seg.duration;
            status.info = seg.info.clone();
        }
        if let Some(d) = status.duration {
            status.position = status.position.min(d);
        }
        status
    }

    /// Pending events (end of track, error).
    pub fn poll_events(&self) -> Vec<PlayerEvent> {
        let rx = self.inner.events.lock().unwrap_or_else(|e| e.into_inner());
        std::iter::from_fn(|| rx.try_recv().ok()).collect()
    }

    pub fn sample_rate(&self) -> u32 {
        self.inner.shared.rate
    }

    /// Levels from 0 to 1 for `bands` frequency bands (bass → treble) of the audio
    /// currently playing. All zero when paused. Independent of the volume.
    pub fn spectrum(
        &self,
        bands: usize,
    ) -> Vec<f32> {
        let s = &self.inner.shared;
        if s.paused.load(Ordering::Relaxed) {
            return vec![0.0; bands];
        }
        let end = s.tap_pos.load(Ordering::Relaxed);
        let window = crate::spectrum::WINDOW;
        let samples: Vec<f32> = (0..window)
            .map(|i| {
                let idx = (end + TAP_LEN - window + i) % TAP_LEN;
                f32::from_bits(s.tap[idx].load(Ordering::Relaxed))
            })
            .collect();
        crate::spectrum::analyze(&samples, s.rate, bands)
    }
}

/// Frames the audio callback processes at a time (the scratch buffer is allocated once).
const SCRATCH_FRAMES: usize = 4096;

/// What the audio callback applies between the ring buffer and the volume.
struct Dsp {
    eq: Equalizer,
    limiter: Limiter,
    eq_seen: u64,
    scratch: Vec<f32>,
}

impl Dsp {
    fn new(
        rate: u32,
        channels: usize,
    ) -> Self {
        Self {
            eq: Equalizer::new(rate, channels),
            limiter: Limiter::new(rate, channels),
            eq_seen: 0,
            scratch: Vec::with_capacity(SCRATCH_FRAMES * channels),
        }
    }

    /// Equalizer, then limiter, on `scratch`.
    fn apply(
        &mut self,
        shared: &Shared,
    ) {
        let version = shared.eq_version.load(Ordering::Acquire);
        if version != self.eq_seen {
            self.eq_seen = version;
            self.eq.set(shared.eq_settings());
        }
        self.limiter.set_enabled(shared.limiter_on.load(Ordering::Relaxed));
        self.eq.process(&mut self.scratch);
        self.limiter.process(&mut self.scratch);
    }
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut consumer: Consumer<f32>,
    channels: usize,
    shared: &Arc<Shared>,
    events: Sender<PlayerEvent>,
) -> Result<cpal::Stream, Error>
where
    T: SizedSample + FromSample<f32>,
{
    let shared = Arc::clone(shared);
    let mut dsp = Dsp::new(shared.rate, channels);
    device
        .build_output_stream::<T, _, _>(
            *config,
            move |out: &mut [T], _| {
                if shared.flush.swap(false, Ordering::AcqRel) {
                    let n = consumer.slots();
                    if let Ok(chunk) = consumer.read_chunk(n) {
                        chunk.commit_all();
                    }
                }
                let silence = T::from_sample(0.0f32);
                if shared.paused.load(Ordering::Relaxed) {
                    out.fill(silence);
                    return;
                }
                let volume = f32::from_bits(shared.volume.load(Ordering::Relaxed));
                let available = consumer.slots().min(out.len());
                let available = available - available % channels;
                if let Ok(chunk) = consumer.read_chunk(available) {
                    let (a, b) = chunk.as_slices();
                    let mut source = a.iter().chain(b.iter()).copied();
                    let mut tap = shared.tap_pos.load(Ordering::Relaxed);
                    let mut done = 0;
                    while done < available {
                        let n = (available - done).min(SCRATCH_FRAMES * channels);
                        dsp.scratch.clear();
                        dsp.scratch.extend(source.by_ref().take(n));
                        dsp.apply(&shared);
                        for (i, sample) in dsp.scratch.iter().enumerate() {
                            out[done + i] = T::from_sample(*sample * volume);
                            // One sample per frame (first channel) for the visualizer.
                            if (done + i) % channels == 0 {
                                shared.tap[tap % TAP_LEN]
                                    .store(sample.to_bits(), Ordering::Relaxed);
                                tap = tap.wrapping_add(1);
                            }
                        }
                        done += n;
                    }
                    shared.tap_pos.store(tap % TAP_LEN, Ordering::Relaxed);
                    chunk.commit_all();
                }
                out[available..].fill(silence);
                shared.frames_played.fetch_add((available / channels) as u64, Ordering::Relaxed);
            },
            move |err| {
                let _ = events.send(PlayerEvent::OutputError(err.to_string()));
            },
            None,
        )
        .map_err(|e| Error::Output(e.to_string()))
}

/// How long a refused seek keeps being retried.
const SEEK_RETRY_WINDOW: Duration = Duration::from_secs(20);
/// Interval between two attempts.
const SEEK_RETRY_EVERY: Duration = Duration::from_millis(250);

/// Seek request the source refused (stream still downloading).
struct DeferredSeek {
    position: Duration,
    deadline: Instant,
    last_try: Instant,
}

impl DeferredSeek {
    fn new(position: Duration) -> Self {
        let now = Instant::now();
        Self { position, deadline: now + SEEK_RETRY_WINDOW, last_try: now }
    }

    fn expired(&self) -> bool {
        Instant::now() >= self.deadline
    }

    /// True if the interval has elapsed (and the count restarts).
    fn due(&mut self) -> bool {
        if self.last_try.elapsed() < SEEK_RETRY_EVERY {
            return false;
        }
        self.last_try = Instant::now();
        true
    }
}

/// Hands what the pipeline decided to the rest of the engine: where the audible part of the
/// stream comes from, track changes, failed preloads.
fn publish(
    shared: &Shared,
    pipe: &mut Pipeline,
    events: &Sender<PlayerEvent>,
) {
    let boundaries = pipe.take_boundaries();
    let played = shared.frames_played.load(Ordering::Relaxed);
    {
        let mut segments = shared.segments.lock().unwrap_or_else(|e| e.into_inner());
        for boundary in boundaries {
            if boundary.kind == BoundaryKind::Reset {
                segments.clear();
            }
            if boundary.kind == BoundaryKind::Advance {
                let _ = events.send(PlayerEvent::Advanced { load_id: boundary.segment.load_id });
            }
            segments.push(boundary.segment);
        }
        // Parts already behind the audible one are of no use.
        while segments.len() >= 2 && segments[1].start_frame <= played {
            segments.remove(0);
        }
    }
    for event in pipe.take_preload_events() {
        let PreloadEvent::Failed { load_id, message } = event;
        let _ = events.send(PlayerEvent::PreloadFailed { load_id, message });
    }
    shared.next_ready.store(pipe.next_load().unwrap_or(0), Ordering::Relaxed);
}

/// Empties the ring buffer and restarts the count of frames played.
fn reset_output(shared: &Shared) {
    shared.flush.store(true, Ordering::Release);
    shared.frames_played.store(0, Ordering::Relaxed);
}

#[allow(
    clippy::too_many_lines,
    clippy::cognitive_complexity,
    reason = "single decoding loop: splitting it would separate shared state"
)]
fn decoder_loop(
    commands: Receiver<Command>,
    events: Sender<PlayerEvent>,
    mut producer: Producer<f32>,
    shared: Arc<Shared>,
    channels: usize,
) {
    let mut pipe = Pipeline::new(shared.rate, channels);
    let capacity = producer.buffer().capacity();

    // Seek refused: the stream (SoundCloud's HLS...) only allows forward seeks until
    // it is fully received. Retry for a few seconds rather than ignoring the request
    // (otherwise a backward seek did nothing).
    let mut deferred_seek: Option<DeferredSeek> = None;

    // Moves the current track and resets the output. `false` if the stream refuses.
    let apply_seek = |pipe: &mut Pipeline, position: Duration| {
        if pipe.seek(position).is_err() {
            return false;
        }
        reset_output(&shared);
        let mut st = shared.status.lock().unwrap_or_else(|e| e.into_inner());
        if st.state == PlaybackState::Ended {
            st.state = PlaybackState::Paused;
        }
        true
    };

    loop {
        if shared.shutdown.load(Ordering::Relaxed) {
            return;
        }
        if let Some(retry) = &mut deferred_seek
            && (retry.expired()
                || (retry.due() && !pipe.is_idle() && apply_seek(&mut pipe, retry.position)))
        {
            deferred_seek = None;
        }
        // Nothing to decode: wait for a command; otherwise poll for one without blocking.
        let command = if pipe.is_idle() || pipe.is_finished() {
            match commands.recv_timeout(Duration::from_millis(50)) {
                Ok(c) => Some(c),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        } else {
            commands.try_recv().ok()
        };

        match command {
            Some(Command::Load { spec, load_id, paused, hint }) => {
                deferred_seek = None;
                shared.paused.store(true, Ordering::Relaxed);
                reset_output(&shared);
                pipe.clear();
                shared.set_state(PlaybackState::Loading);
                match Track::open(&spec, shared.rate, channels, load_id) {
                    Ok(mut track) => {
                        track.hint_duration(hint);
                        {
                            let mut st = shared.status.lock().unwrap_or_else(|e| e.into_inner());
                            st.info = track.info().clone();
                            st.duration = track.info().duration;
                            st.state =
                                if paused { PlaybackState::Paused } else { PlaybackState::Playing };
                        }
                        pipe.load(track);
                        shared.paused.store(paused, Ordering::Relaxed);
                    }
                    Err(e) => {
                        shared.segments.lock().unwrap_or_else(|e| e.into_inner()).clear();
                        shared.set_state(PlaybackState::Error(e.to_string()));
                        let _ =
                            events.send(PlayerEvent::Failed { load_id, message: e.to_string() });
                    }
                }
                publish(&shared, &mut pipe, &events);
                continue;
            }
            Some(Command::Seek(position)) => {
                deferred_seek = None;
                if !pipe.is_idle() && !apply_seek(&mut pipe, position) {
                    // Source not seekable yet: keep playing from where we were, and
                    // retry a little later.
                    deferred_seek = Some(DeferredSeek::new(position));
                }
                publish(&shared, &mut pipe, &events);
                continue;
            }
            Some(Command::Stop) => {
                deferred_seek = None;
                pipe.clear();
                shared.paused.store(true, Ordering::Relaxed);
                reset_output(&shared);
                shared.segments.lock().unwrap_or_else(|e| e.into_inner()).clear();
                shared.next_ready.store(0, Ordering::Relaxed);
                let mut st = shared.status.lock().unwrap_or_else(|e| e.into_inner());
                *st = Status {
                    state: PlaybackState::Idle,
                    position: Duration::ZERO,
                    duration: None,
                    info: TrackInfo::default(),
                };
                continue;
            }
            Some(Command::Preload { spec, load_id, hint }) => {
                if !pipe.is_idle() && !pipe.is_finished() {
                    pipe.preload_with_duration(spec, load_id, hint);
                }
                continue;
            }
            Some(Command::CancelPreload) => {
                pipe.cancel_preload();
                publish(&shared, &mut pipe, &events);
                continue;
            }
            Some(Command::SetTuning(tuning)) => {
                pipe.set_tuning(tuning);
                publish(&shared, &mut pipe, &events);
                continue;
            }
            Some(Command::SetCrossfade(length)) => {
                pipe.set_crossfade(length);
                continue;
            }
            Some(Command::SetNormalize(on)) => {
                pipe.set_normalize(on);
                continue;
            }
            None => {}
        }

        if pipe.is_idle() {
            continue;
        }

        // Generate a block when the output queue is low.
        if !pipe.is_finished()
            && pipe.out.len() < capacity
            && let Err((load_id, e)) = pipe.step()
        {
            shared.set_state(PlaybackState::Error(e.to_string()));
            let _ = events.send(PlayerEvent::Failed { load_id, message: e.to_string() });
            pipe.clear();
            publish(&shared, &mut pipe, &events);
            continue;
        }
        publish(&shared, &mut pipe, &events);

        // Copy to the ring buffer as far as space allows.
        let n = producer.slots().min(pipe.out.len());
        if n > 0 {
            if let Ok(mut chunk) = producer.write_chunk(n) {
                let (a, b) = chunk.as_mut_slices();
                let split = a.len();
                a.copy_from_slice(&pipe.out[..split]);
                b.copy_from_slice(&pipe.out[split..n]);
                chunk.commit_all();
            }
            pipe.out.drain(..n);
        } else if pipe.is_finished() && pipe.out.is_empty() && producer.slots() == capacity {
            // End of the last track: the sound card has played everything.
            shared.set_state(PlaybackState::Ended);
            shared.paused.store(true, Ordering::Relaxed);
            if let Some(load_id) = pipe.current_load() {
                let _ = events.send(PlayerEvent::Ended { load_id });
            }
            pipe.clear();
        } else {
            // Buffer full (or only waiting for the sound card): wait a little.
            thread::sleep(Duration::from_millis(5));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::output_devices;

    /// Without a sound card (CI), the list is simply empty; otherwise a single
    /// default output, placed first, and no duplicate names.
    #[test]
    fn output_list_is_consistent() {
        let devices = output_devices();
        assert!(devices.iter().filter(|d| d.is_default).count() <= 1);
        if let Some(default) = devices.iter().position(|d| d.is_default) {
            assert_eq!(default, 0);
        }
        let mut names: Vec<_> = devices.iter().map(|d| d.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), devices.len());
    }
}
