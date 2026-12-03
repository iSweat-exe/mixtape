//! Decoding side of the desktop engine, without the sound card: tracks, loudness
//! normalization, crossfade between two tracks, and the speed/pitch stages.
//!
//! `Pipeline` turns decoders into output frames (`out`), which the decoding thread then writes
//! to the ring buffer. Keeping the sound card out of it makes the whole chain testable.
//!
//! Positions: `out_total` counts the frames generated since the last reset, which is also
//! the index of the frame the sound card will play next once everything generated has been
//! played. A change of track (or of tempo) is recorded as a [`Boundary`] at that index, so the
//! position shown follows what is heard, not what is decoded.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::Duration;

use crate::dsp::{Normalizer, RateShifter, TimeStretch, Tuning, crossfade_gains};
use crate::{Decoder, Error, SourceSpec, TrackInfo};

/// Source frames handled per step.
const BLOCK: usize = 1024;

/// A track being decoded.
pub(crate) struct Track {
    decoder: Decoder,
    load_id: u64,
    normalizer: Normalizer,
    /// Decoded (at the output rate and channel count) but not read yet.
    pending: Vec<f32>,
    eof: bool,
    /// Frames read since the start or the last seek.
    consumed: u64,
    /// Position of the track when `consumed` was zero.
    base: Duration,
    info: TrackInfo,
    rate: u32,
    channels: usize,
}

impl Track {
    #[cfg(test)]
    pub(crate) fn open(
        spec: &SourceSpec,
        rate: u32,
        channels: usize,
        load_id: u64,
    ) -> Result<Self, Error> {
        Self::open_hinted(spec, rate, channels, load_id, None)
    }

    /// Like `open`; `hint` stands in for the duration when the stream does not tell it (the
    /// crossfade needs to know when the track ends).
    pub(crate) fn open_hinted(
        spec: &SourceSpec,
        rate: u32,
        channels: usize,
        load_id: u64,
        hint: Option<Duration>,
    ) -> Result<Self, Error> {
        let decoder = Decoder::open(spec, rate, channels)?;
        let mut info = decoder.info().clone();
        info.duration = info.duration.or(hint);
        Ok(Self {
            decoder,
            load_id,
            normalizer: Normalizer::new(rate, channels),
            pending: Vec::new(),
            eof: false,
            consumed: 0,
            base: Duration::ZERO,
            info,
            rate,
            channels,
        })
    }

    pub(crate) fn info(&self) -> &TrackInfo {
        &self.info
    }

    pub(crate) fn load_id(&self) -> u64 {
        self.load_id
    }

    fn position(&self) -> Duration {
        self.base + Duration::from_secs_f64(self.consumed as f64 / f64::from(self.rate))
    }

    /// Frames left before the end, if the duration is known.
    fn remaining(&self) -> Option<u64> {
        let duration = self.info.duration?;
        let left = duration.saturating_sub(self.position());
        Some((left.as_secs_f64() * f64::from(self.rate)) as u64)
    }

    fn ended(&self) -> bool {
        self.eof && self.pending.is_empty()
    }

    fn seek(
        &mut self,
        position: Duration,
    ) -> Result<Duration, Error> {
        let actual = self.decoder.seek(position)?;
        self.pending.clear();
        self.eof = false;
        self.consumed = 0;
        self.base = actual;
        Ok(actual)
    }

    /// Appends up to `frames` frames to `out` (fewer only at the end of the track). Returns the
    /// number of frames read.
    fn read(
        &mut self,
        frames: usize,
        normalize: bool,
        out: &mut Vec<f32>,
    ) -> Result<usize, Error> {
        let ch = self.channels;
        let want = frames * ch;
        let start = out.len();
        while out.len() - start < want && !self.ended() {
            if self.pending.is_empty() {
                if !self.decoder.decode_into(&mut self.pending)? {
                    self.eof = true;
                }
                continue;
            }
            let take = (want - (out.len() - start)).min(self.pending.len());
            out.extend(self.pending.drain(..take));
        }
        let read = (out.len() - start) / ch;
        if normalize {
            self.normalizer.process(&mut out[start..], ch);
        }
        self.consumed += read as u64;
        Ok(read)
    }
}

/// Where a part of the output stream comes from: used to compute the position and to know
/// which track is audible.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Segment {
    /// First output frame (since the last reset) of this part.
    pub start_frame: u64,
    /// Position in the track at that frame.
    pub base: Duration,
    /// Track time per output time.
    pub tempo: f64,
    pub load_id: u64,
    pub duration: Option<Duration>,
    pub info: TrackInfo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BoundaryKind {
    /// Everything before is gone (load, seek, stop): the segments start over.
    Reset,
    /// The next track takes over (crossfade or gapless).
    Advance,
    /// Same track, new tempo.
    Retune,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Boundary {
    pub kind: BoundaryKind,
    pub segment: Segment,
}

/// Preloading outcome the engine must report.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum PreloadEvent {
    Failed { load_id: u64, message: String },
}

/// Crossfade in progress.
struct Fade {
    total: u64,
    done: u64,
}

/// Output chain: tempo, then pitch.
struct Stages {
    tuning: Tuning,
    stretch: Option<TimeStretch>,
    shifter: Option<RateShifter>,
    scratch: Vec<f32>,
}

impl Stages {
    fn new(
        rate: u32,
        channels: usize,
        tuning: Tuning,
    ) -> Self {
        let stretch = tuning.stretch_speed();
        let ratio = tuning.pitch_ratio();
        Self {
            tuning,
            stretch: ((stretch - 1.0).abs() > 0.005)
                .then(|| TimeStretch::new(rate, channels, stretch)),
            shifter: ((ratio - 1.0).abs() > 0.0005).then(|| RateShifter::new(channels, ratio)),
            scratch: Vec::new(),
        }
    }

    fn process(
        &mut self,
        input: &[f32],
        out: &mut Vec<f32>,
    ) {
        match (&mut self.stretch, &mut self.shifter) {
            (None, None) => out.extend_from_slice(input),
            (Some(s), None) => s.process(input, out),
            (None, Some(r)) => r.process(input, out),
            (Some(s), Some(r)) => {
                self.scratch.clear();
                s.process(input, &mut self.scratch);
                r.process(&self.scratch, out);
            }
        }
    }

    /// End of the stream: what the stages still hold goes out.
    fn finish(
        &mut self,
        out: &mut Vec<f32>,
    ) {
        match (&mut self.stretch, &mut self.shifter) {
            (None, _) => {}
            (Some(s), None) => s.finish(out),
            (Some(s), Some(r)) => {
                self.scratch.clear();
                s.finish(&mut self.scratch);
                r.process(&self.scratch, out);
            }
        }
    }
}

pub(crate) struct Pipeline {
    rate: u32,
    channels: usize,
    current: Option<Track>,
    /// Track opened ahead, ready to follow the current one.
    next: Option<Track>,
    opening: Option<(u64, Receiver<Result<Track, Error>>)>,
    fade: Option<Fade>,
    crossfade_frames: u64,
    normalize: bool,
    stages: Stages,
    /// Tuning received during a crossfade, applied when it ends.
    deferred_tuning: Option<Tuning>,
    a: Vec<f32>,
    b: Vec<f32>,
    /// Output frames not taken yet (interleaved).
    pub(crate) out: Vec<f32>,
    out_total: u64,
    boundaries: Vec<Boundary>,
    preload_events: Vec<PreloadEvent>,
    /// The last track has been read to the end and the stages flushed.
    finished: bool,
}

impl Pipeline {
    pub(crate) fn new(
        rate: u32,
        channels: usize,
    ) -> Self {
        Self {
            rate,
            channels,
            current: None,
            next: None,
            opening: None,
            fade: None,
            crossfade_frames: 0,
            normalize: false,
            stages: Stages::new(rate, channels, Tuning::NEUTRAL),
            deferred_tuning: None,
            a: Vec::new(),
            b: Vec::new(),
            out: Vec::new(),
            out_total: 0,
            boundaries: Vec::new(),
            preload_events: Vec::new(),
            finished: false,
        }
    }

    // --- Configuration --------------------------------------------------------------------

    /// Length of the crossfade; zero turns it off (the next track then follows without a gap).
    pub(crate) fn set_crossfade(
        &mut self,
        length: Duration,
    ) {
        self.crossfade_frames = (length.as_secs_f64() * f64::from(self.rate)) as u64;
    }

    pub(crate) fn set_normalize(
        &mut self,
        on: bool,
    ) {
        self.normalize = on;
    }

    #[cfg(test)]
    pub(crate) fn tuning(&self) -> Tuning {
        self.stages.tuning
    }

    /// New speed and pitch. Applied right away, except during a crossfade.
    pub(crate) fn set_tuning(
        &mut self,
        tuning: Tuning,
    ) {
        let tuning = tuning.clamped();
        if tuning == self.stages.tuning {
            self.deferred_tuning = None;
            return;
        }
        if self.fade.is_some() {
            self.deferred_tuning = Some(tuning);
            return;
        }
        // What the old stages still hold goes out first.
        let before = self.out.len();
        self.stages.finish(&mut self.out);
        self.out_total += ((self.out.len() - before) / self.channels) as u64;
        self.stages = Stages::new(self.rate, self.channels, tuning);
        if let Some(track) = &self.current {
            self.boundaries.push(self.boundary(BoundaryKind::Retune, track));
        }
    }

    // --- Tracks ---------------------------------------------------------------------------

    fn boundary(
        &self,
        kind: BoundaryKind,
        track: &Track,
    ) -> Boundary {
        Boundary {
            kind,
            segment: Segment {
                start_frame: self.out_total,
                base: track.position(),
                tempo: f64::from(self.stages.tuning.speed),
                load_id: track.load_id,
                duration: track.info.duration,
                info: track.info.clone(),
            },
        }
    }

    /// Starts a track now: everything else is dropped.
    pub(crate) fn load(
        &mut self,
        track: Track,
    ) {
        self.clear();
        self.current = Some(track);
        if let Some(track) = &self.current {
            self.boundaries.push(self.boundary(BoundaryKind::Reset, track));
        }
    }

    /// Back to idle.
    pub(crate) fn clear(&mut self) {
        self.current = None;
        self.next = None;
        self.opening = None;
        self.fade = None;
        self.deferred_tuning = None;
        self.stages = Stages::new(self.rate, self.channels, self.stages.tuning);
        self.out.clear();
        self.out_total = 0;
        self.boundaries.clear();
        self.finished = false;
    }

    /// Opens a track in the background, to follow the current one.
    #[cfg(test)]
    pub(crate) fn preload(
        &mut self,
        spec: SourceSpec,
        load_id: u64,
    ) {
        self.preload_hinted(spec, load_id, None);
    }

    pub(crate) fn preload_hinted(
        &mut self,
        spec: SourceSpec,
        load_id: u64,
        hint: Option<Duration>,
    ) {
        if self.fade.is_some() {
            return;
        }
        self.next = None;
        let (tx, rx) = mpsc::channel();
        let (rate, channels) = (self.rate, self.channels);
        let spawned = thread::Builder::new().name("mixtape-preload".into()).spawn(move || {
            let _ = tx.send(Track::open_hinted(&spec, rate, channels, load_id, hint));
        });
        self.opening = spawned.is_ok().then_some((load_id, rx));
    }

    pub(crate) fn cancel_preload(&mut self) {
        if self.fade.is_none() {
            self.next = None;
            self.opening = None;
        }
    }

    /// Identifier of the track ready to follow, once opened.
    pub(crate) fn next_load(&self) -> Option<u64> {
        self.next.as_ref().map(Track::load_id)
    }

    fn poll_opening(&mut self) {
        let Some((load_id, rx)) = &self.opening else {
            return;
        };
        let load_id = *load_id;
        match rx.try_recv() {
            Ok(Ok(track)) => {
                self.next = Some(track);
                self.opening = None;
            }
            Ok(Err(e)) => {
                self.preload_events
                    .push(PreloadEvent::Failed { load_id, message: e.to_string() });
                self.opening = None;
            }
            Err(TryRecvError::Disconnected) => self.opening = None,
            Err(TryRecvError::Empty) => {}
        }
    }

    pub(crate) fn seek(
        &mut self,
        position: Duration,
    ) -> Result<Duration, Error> {
        let current =
            self.current.as_mut().ok_or_else(|| Error::Decode("nothing is loaded".into()))?;
        let actual = current.seek(position)?;
        if self.fade.take().is_some() {
            // The incoming track already started: it cannot be taken back.
            self.next = None;
        }
        self.finished = false;
        self.stages = Stages::new(self.rate, self.channels, self.stages.tuning);
        self.out.clear();
        self.out_total = 0;
        self.boundaries.clear();
        if let Some(track) = &self.current {
            self.boundaries.push(self.boundary(BoundaryKind::Reset, track));
        }
        Ok(actual)
    }

    // --- State ----------------------------------------------------------------------------

    pub(crate) fn is_idle(&self) -> bool {
        self.current.is_none()
    }

    /// The last track is over and everything has been generated.
    pub(crate) fn is_finished(&self) -> bool {
        self.current.is_some() && self.finished
    }

    pub(crate) fn current_load(&self) -> Option<u64> {
        self.current.as_ref().map(Track::load_id)
    }

    pub(crate) fn take_boundaries(&mut self) -> Vec<Boundary> {
        std::mem::take(&mut self.boundaries)
    }

    pub(crate) fn take_preload_events(&mut self) -> Vec<PreloadEvent> {
        std::mem::take(&mut self.preload_events)
    }

    // --- Production -----------------------------------------------------------------------

    /// Generates one block of output. On a decoding error of the current track, returns its
    /// identifier and the error.
    pub(crate) fn step(&mut self) -> Result<(), (u64, Error)> {
        self.poll_opening();
        if self.finished {
            return Ok(());
        }
        let normalize = self.normalize;
        let Some(current) = self.current.as_mut() else {
            return Ok(());
        };
        let load_id = current.load_id;

        if self.fade.is_none()
            && self.crossfade_frames > 0
            && self.next.is_some()
            && let Some(left) = current.remaining()
            && left <= self.crossfade_frames
        {
            self.fade = Some(Fade { total: left.max(1), done: 0 });
        }

        self.a.clear();
        let n = current.read(BLOCK, normalize, &mut self.a).map_err(|e| (load_id, e))?;
        let ended = current.ended();

        if let Some(fade) = &mut self.fade {
            self.b.clear();
            let incoming = match self.next.as_mut() {
                Some(next) => next.read(n, normalize, &mut self.b),
                None => Ok(0),
            };
            if incoming.is_err() {
                // The incoming track is broken: finish this one normally.
                self.next = None;
                self.fade = None;
            } else {
                self.b.resize(n * self.channels, 0.0);
                for i in 0..n {
                    let (going, coming) =
                        crossfade_gains((fade.done + i as u64) as f32 / fade.total as f32);
                    for c in 0..self.channels {
                        let k = i * self.channels + c;
                        self.a[k] = self.a[k] * going + self.b[k] * coming;
                    }
                }
                fade.done += n as u64;
            }
        }

        let before = self.out.len();
        self.stages.process(&self.a, &mut self.out);
        self.out_total += ((self.out.len() - before) / self.channels) as u64;

        if ended {
            self.track_ended();
        }
        Ok(())
    }

    /// The current track has been read to the end.
    fn track_ended(&mut self) {
        if let Some(next) = self.next.take() {
            self.fade = None;
            self.current = Some(next);
            if let Some(track) = &self.current {
                self.boundaries.push(self.boundary(BoundaryKind::Advance, track));
            }
            if let Some(tuning) = self.deferred_tuning.take() {
                self.set_tuning(tuning);
            }
            return;
        }
        let before = self.out.len();
        self.stages.finish(&mut self.out);
        self.out_total += ((self.out.len() - before) / self.channels) as u64;
        self.finished = true;
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

    use std::io::Cursor;

    use super::*;
    use crate::{MediaHandle, tone_wav};

    const RATE: u32 = 48_000;
    const CH: usize = 2;

    fn spec(
        freq: f32,
        seconds: f32,
    ) -> SourceSpec {
        let wav = tone_wav(&[freq], seconds, RATE);
        let len = wav.len() as u64;
        SourceSpec::Media {
            media: MediaHandle::new(Box::new(Cursor::new(wav)), len),
            container: Some("wav".into()),
        }
    }

    fn track(
        freq: f32,
        seconds: f32,
        id: u64,
    ) -> Track {
        Track::open(&spec(freq, seconds), RATE, CH, id).unwrap()
    }

    /// Waits for the background opening of the preloaded track.
    fn wait_ready(pipe: &mut Pipeline) {
        for _ in 0..500 {
            pipe.poll_opening();
            if pipe.next_load().is_some() {
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("preload did not finish");
    }

    /// Runs the pipeline to the end and returns everything it produced.
    fn run(pipe: &mut Pipeline) -> Vec<f32> {
        let mut all = Vec::new();
        for _ in 0..100_000 {
            pipe.step().unwrap();
            all.append(&mut pipe.out);
            if pipe.is_finished() {
                return all;
            }
        }
        panic!("the pipeline never finished");
    }

    fn rms(
        buf: &[f32],
        from_s: f32,
        to_s: f32,
    ) -> f32 {
        let a = (from_s * RATE as f32) as usize * CH;
        let b = ((to_s * RATE as f32) as usize * CH).min(buf.len());
        (buf[a..b].iter().map(|s| s * s).sum::<f32>() / (b - a) as f32).sqrt()
    }

    #[test]
    fn plays_a_track_to_its_end() {
        let mut pipe = Pipeline::new(RATE, CH);
        pipe.load(track(440.0, 1.0, 1));
        let out = run(&mut pipe);
        assert_eq!(out.len() / CH, RATE as usize);
        assert_eq!(pipe.current_load(), Some(1));
        let boundaries = pipe.take_boundaries();
        assert_eq!(boundaries.len(), 1);
        assert_eq!(boundaries[0].kind, BoundaryKind::Reset);
    }

    #[test]
    fn next_track_follows_without_a_gap() {
        let mut pipe = Pipeline::new(RATE, CH);
        pipe.load(track(440.0, 1.0, 1));
        pipe.preload(spec(880.0, 1.0), 2);
        wait_ready(&mut pipe);
        assert_eq!(pipe.next_load(), Some(2));
        let out = run(&mut pipe);
        // Two seconds, nothing added between the tracks.
        assert_eq!(out.len() / CH, 2 * RATE as usize);
        assert_eq!(pipe.current_load(), Some(2));
        let boundaries = pipe.take_boundaries();
        let advance = boundaries.iter().find(|b| b.kind == BoundaryKind::Advance).unwrap();
        assert_eq!(advance.segment.load_id, 2);
        assert_eq!(advance.segment.start_frame, u64::from(RATE));
        assert_eq!(advance.segment.base, Duration::ZERO);
    }

    #[test]
    fn crossfade_lowers_one_track_while_the_next_one_rises() {
        let mut pipe = Pipeline::new(RATE, CH);
        pipe.set_crossfade(Duration::from_secs(1));
        pipe.load(track(440.0, 3.0, 1));
        pipe.preload(spec(880.0, 3.0), 2);
        wait_ready(&mut pipe);
        let out = run(&mut pipe);
        // 3 s + 3 s minus the second they share.
        let seconds = out.len() as f32 / CH as f32 / RATE as f32;
        assert!((seconds - 5.0).abs() < 0.05, "{seconds} s");
        let boundaries = pipe.take_boundaries();
        let advance = boundaries.iter().find(|b| b.kind == BoundaryKind::Advance).unwrap();
        // The second track had already played one second when it took over.
        let base = advance.segment.base.as_secs_f32();
        assert!((base - 1.0).abs() < 0.05, "base {base}");
        let start = advance.segment.start_frame as f32 / RATE as f32;
        assert!((start - 3.0).abs() < 0.05, "start {start}");
        // Level: steady before and after the fade, and never both tracks loud together: the
        // first goes down, the second comes up, and the middle of the fade is quiet.
        let before = rms(&out, 1.0, 1.8);
        let middle = rms(&out, 2.45, 2.55);
        let after = rms(&out, 3.3, 4.0);
        assert!(middle < before * 0.4, "before {before}, middle {middle}");
        assert!((after / before - 1.0).abs() < 0.2, "before {before}, after {after}");
        // The first track already fades out before the second one is heard.
        let going = rms(&out, 2.2, 2.3);
        assert!(going < before, "before {before}, going {going}");
    }

    #[test]
    fn crossfade_needs_a_preloaded_track() {
        let mut pipe = Pipeline::new(RATE, CH);
        pipe.set_crossfade(Duration::from_secs(1));
        pipe.load(track(440.0, 2.0, 1));
        let out = run(&mut pipe);
        assert_eq!(out.len() / CH, 2 * RATE as usize);
        assert!(pipe.take_boundaries().iter().all(|b| b.kind != BoundaryKind::Advance));
    }

    #[test]
    fn a_failing_preload_is_reported() {
        let mut pipe = Pipeline::new(RATE, CH);
        pipe.load(track(440.0, 1.0, 1));
        pipe.preload(SourceSpec::File("/nonexistent/track.mp3".into()), 9);
        for _ in 0..500 {
            pipe.poll_opening();
            if !pipe.preload_events.is_empty() {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        let events = pipe.take_preload_events();
        assert!(matches!(events.as_slice(), [PreloadEvent::Failed { load_id: 9, .. }]));
        assert_eq!(pipe.next_load(), None);
    }

    #[test]
    fn seek_restarts_the_segments() {
        let mut pipe = Pipeline::new(RATE, CH);
        pipe.load(track(440.0, 4.0, 1));
        for _ in 0..40 {
            pipe.step().unwrap();
        }
        let actual = pipe.seek(Duration::from_secs(2)).unwrap();
        assert!((actual.as_secs_f32() - 2.0).abs() < 0.05);
        assert!(pipe.out.is_empty());
        let boundaries = pipe.take_boundaries();
        assert_eq!(boundaries.len(), 1);
        assert_eq!(boundaries[0].kind, BoundaryKind::Reset);
        assert_eq!(boundaries[0].segment.start_frame, 0);
        let out = run(&mut pipe);
        assert!((out.len() as f32 / CH as f32 / RATE as f32 - 2.0).abs() < 0.05);
    }

    #[test]
    fn double_speed_halves_the_duration() {
        let mut pipe = Pipeline::new(RATE, CH);
        pipe.set_tuning(Tuning { speed: 2.0, preserve_pitch: true, semitones: 0.0 });
        pipe.load(track(440.0, 4.0, 1));
        let out = run(&mut pipe);
        let seconds = out.len() as f32 / CH as f32 / RATE as f32;
        assert!((seconds - 2.0).abs() < 0.1, "{seconds} s");
        let boundaries = pipe.take_boundaries();
        assert!((boundaries[0].segment.tempo - 2.0).abs() < 1e-6);
    }

    #[test]
    fn changing_the_tempo_midway_adds_a_boundary() {
        let mut pipe = Pipeline::new(RATE, CH);
        pipe.load(track(440.0, 4.0, 1));
        for _ in 0..47 {
            pipe.step().unwrap();
        }
        pipe.set_tuning(Tuning { speed: 0.5, preserve_pitch: false, semitones: 0.0 });
        let boundaries = pipe.take_boundaries();
        let retune = boundaries.iter().find(|b| b.kind == BoundaryKind::Retune).unwrap();
        assert!((retune.segment.tempo - 0.5).abs() < 1e-6);
        // About a second of the track was read when the tempo changed.
        assert!((retune.segment.base.as_secs_f32() - 1.0).abs() < 0.1);
        assert_eq!(pipe.tuning().speed, 0.5);
    }

    #[test]
    fn normalization_levels_two_tracks() {
        let level = |on: bool| {
            let mut pipe = Pipeline::new(RATE, CH);
            pipe.set_normalize(on);
            pipe.load(track(440.0, 8.0, 1));
            let out = run(&mut pipe);
            rms(&out, 5.0, 7.5)
        };
        // The test tone (0.2 on both channels) measures about -14.7 LUFS, close to the -14 LUFS
        // target: normalizing raises it by a little under 1 dB, and never lowers it.
        let ratio = level(true) / level(false);
        assert!((1.03..1.15).contains(&ratio), "ratio {ratio}");
    }
}
