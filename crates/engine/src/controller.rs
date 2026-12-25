use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mixtape_audio::{PlaybackState, PlayerEvent, SourceSpec};
use mixtape_core::{ProviderId, Queue, RepeatMode, TrackRef};
use mixtape_userdata::settings::AudioSettings;

use crate::{Choice, Output, Resolved, Snapshot, TrackDto};

/// "Previous" restarts the track when it has played longer than this.
const RESTART_AFTER: Duration = Duration::from_secs(3);
/// How long before the end of a track the next one is opened, on top of the crossfade.
const LEAD: Duration = Duration::from_secs(20);

/// The next track, opened before the current one ends so that they follow without a gap.
struct Ahead {
    track: TrackRef,
    generation: u64,
    /// The load the output knows it by, and the service it comes from, once opened.
    opened: Option<(u64, ProviderId)>,
    /// It could not be opened: it is loaded when its turn comes, and not tried before.
    failed: bool,
}

/// Where a track is to be started from: `None` when nothing is known of it, zero for an
/// episode heard to the end.
pub type ResumePoints = Arc<dyn Fn(&TrackRef) -> Option<Duration> + Send + Sync>;

/// The audio of a track is wanted: resolve it and give the answer to [`Controller::finish`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub generation: u64,
    pub track: TrackRef,
}

pub struct Controller {
    queue: Queue,
    output: Option<Box<dyn Output>>,
    /// Raised at every new wish: a late answer is then ignored.
    generation: u64,
    loading: bool,
    /// The output holds the current track.
    loaded: Option<u64>,
    volume: f32,
    via: Option<ProviderId>,
    error: Option<String>,
    choices: Vec<(TrackRef, f32)>,
    /// Audio settings, applied again when the output changes.
    audio: AudioSettings,
    /// Position to start from once the current track is loaded.
    resume_at: Option<Duration>,
    /// Where podcast episodes were left.
    points: Option<ResumePoints>,
    ahead: Option<Ahead>,
    /// The queue ran out: what [`Controller::fill`] brings is played at once.
    ran_out: bool,
}

impl std::fmt::Debug for Controller {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Controller")
            .field("tracks", &self.queue.len())
            .finish_non_exhaustive()
    }
}

impl Controller {
    /// `output` is `None` when there is no sound device: everything else still works.
    pub fn new(output: Option<Box<dyn Output>>) -> Self {
        Self {
            queue: Queue::new(),
            output,
            generation: 0,
            loading: false,
            loaded: None,
            volume: 1.0,
            via: None,
            error: None,
            choices: Vec::new(),
            audio: AudioSettings::default(),
            resume_at: None,
            points: None,
            ahead: None,
            ran_out: false,
        }
    }

    /// From now on, tracks start where `points` says.
    pub fn resume_from(
        &mut self,
        points: ResumePoints,
    ) {
        self.points = Some(points);
    }

    fn resume_point(
        &self,
        track: &TrackRef,
    ) -> Option<Duration> {
        self.points.as_ref().and_then(|points| points(track))
    }

    pub fn configure(
        &mut self,
        audio: AudioSettings,
    ) {
        self.audio = audio;
        if let Some(o) = &self.output {
            o.configure(&self.audio);
        }
    }

    /// Changes the sound device: the current track starts again where it was.
    pub fn set_output(
        &mut self,
        output: Option<Box<dyn Output>>,
    ) -> Option<Job> {
        let position = self.position();
        self.output = output;
        if let Some(o) = &self.output {
            o.configure(&self.audio);
            o.set_volume(self.volume);
        }
        self.loaded?;
        self.resume_at = Some(position);
        self.start()
    }

    /// Puts back the track of the last session, without playing it.
    pub fn restore(
        &mut self,
        track: Option<TrackRef>,
        position_ms: u64,
        volume: f32,
    ) {
        self.set_volume(volume);
        let Some(track) = track else { return };
        self.queue.play_next_collection(vec![track], 0);
        self.resume_at = Some(Duration::from_millis(position_ms));
    }

    pub fn current_track(&self) -> Option<&TrackRef> {
        self.queue.current()
    }

    pub fn position(&self) -> Duration {
        match self.output.as_ref().filter(|_| self.loaded.is_some()) {
            Some(o) => o.status().position,
            None => self.resume_at.unwrap_or_default(),
        }
    }

    /// Length of the current track, when it is known.
    pub fn duration_ms(&self) -> Option<u64> {
        self.output
            .as_ref()
            .filter(|_| self.loaded.is_some())
            .and_then(|o| o.status().duration)
            .map(|d| d.as_millis() as u64)
            .or_else(|| self.queue.current().and_then(|t| t.duration_ms).map(u64::from))
    }

    pub fn is_playing(&self) -> bool {
        self.loaded.is_some()
            && self.output.as_ref().is_some_and(|o| o.status().state == PlaybackState::Playing)
    }

    /// What is being heard, for a visualizer; silence without an output.
    pub fn spectrum(
        &self,
        bands: usize,
    ) -> Vec<f32> {
        self.output.as_ref().map_or_else(|| vec![0.0; bands], |o| o.spectrum(bands))
    }

    pub fn volume(&self) -> f32 {
        self.volume
    }

    /// The current track, when nothing follows it: the one to look for others from.
    pub fn last_track(&self) -> Option<&TrackRef> {
        self.queue.current().filter(|_| self.queue.peek_next_auto().is_none())
    }

    pub fn tracks(&self) -> &[TrackRef] {
        self.queue.tracks()
    }

    /// Adds what follows the last track, unless something does by now. Plays it if it was
    /// waited for.
    pub fn fill(
        &mut self,
        tracks: Vec<TrackRef>,
    ) -> Option<Job> {
        self.last_track()?;
        self.append(tracks, usize::MAX);
        if self.ran_out { self.skip_next() } else { None }
    }

    /// Adds tracks at the very end of the queue, skipping those already there.
    pub fn append(
        &mut self,
        tracks: Vec<TrackRef>,
        limit: usize,
    ) {
        let mut added = 0;
        for track in tracks {
            if added == limit {
                break;
            }
            if !self.queue.tracks().iter().any(|t| t.same_track(&track)) {
                self.queue.push(track);
                added += 1;
            }
        }
    }

    pub fn play_next(
        &mut self,
        track: TrackRef,
    ) -> Option<Job> {
        self.queue.insert_next(track);
        if self.queue.current().is_none() && self.queue.advance().is_some() {
            return self.begin();
        }
        None
    }

    pub fn move_track(
        &mut self,
        from: usize,
        to: usize,
    ) {
        self.queue.move_track(from, to);
    }

    pub fn clear_upcoming(&mut self) {
        self.queue.clear_upcoming();
    }

    /// Plays `tracks[first]`, the others following.
    pub fn play_list(
        &mut self,
        tracks: Vec<TrackRef>,
        first: usize,
    ) -> Option<Job> {
        if first >= tracks.len() {
            return None;
        }
        self.queue.play_next_collection(tracks, first);
        self.begin()
    }

    /// Plays the track of a shared session: the host says where it is, not what was heard here.
    pub fn play_shared(
        &mut self,
        track: TrackRef,
    ) -> Option<Job> {
        self.queue.play_next_collection(vec![track], 0);
        self.resume_at = Some(Duration::ZERO);
        self.start()
    }

    /// Adds to the end of what was asked for; starts if nothing is playing.
    pub fn enqueue(
        &mut self,
        track: TrackRef,
    ) -> Option<Job> {
        self.queue.add_to_queue(track);
        if self.queue.current().is_none() && self.queue.advance().is_some() {
            return self.begin();
        }
        None
    }

    pub fn jump(
        &mut self,
        index: usize,
    ) -> Option<Job> {
        self.queue.jump_to(index)?;
        self.begin()
    }

    pub fn remove(
        &mut self,
        index: usize,
    ) -> Option<Job> {
        if index >= self.queue.len() {
            return None;
        }
        let was_current = self.queue.current_index() == Some(index);
        self.queue.remove(index);
        if !was_current {
            return None;
        }
        if self.queue.current().is_some() {
            return self.begin();
        }
        self.resume_at = None;
        self.halt();
        None
    }

    pub fn skip_next(&mut self) -> Option<Job> {
        if self.queue.advance().is_none() {
            self.ran_out = self.queue.current().is_some();
            return None;
        }
        self.begin()
    }

    pub fn skip_previous(&mut self) -> Option<Job> {
        let position = self.output.as_ref().map(|o| o.status().position).unwrap_or_default();
        if self.loaded.is_some() && position > RESTART_AFTER {
            self.seek(0);
            return None;
        }
        self.queue.back()?;
        self.begin()
    }

    /// Play or pause. Retries the current track if it is not loaded (after an error).
    pub fn toggle(&mut self) -> Option<Job> {
        self.ran_out = false;
        if self.loading || self.queue.current().is_none() {
            return None;
        }
        let Some(output) = self.output.as_ref().filter(|_| self.loaded.is_some()) else {
            // The episode of the last session may have gone further on another device since.
            let point = self.queue.current().and_then(|t| self.resume_point(t));
            self.resume_at = point.or(self.resume_at);
            return self.start();
        };
        match output.status().state {
            PlaybackState::Playing => output.pause(),
            PlaybackState::Paused => output.play(),
            _ => return self.start(),
        }
        None
    }

    pub fn seek(
        &mut self,
        position_ms: u64,
    ) {
        self.ran_out = false;
        // The output drops what was opened ahead when the seek falls in a crossfade: it is
        // opened again near the end.
        self.drop_ahead();
        if let Some(o) = self.output.as_ref().filter(|_| self.loaded.is_some()) {
            o.seek(Duration::from_millis(position_ms));
        } else if self.loading {
            self.resume_at = Some(Duration::from_millis(position_ms));
        }
    }

    pub fn set_volume(
        &mut self,
        volume: f32,
    ) {
        self.volume = if volume.is_nan() { 0.0 } else { volume.clamp(0.0, 1.0) };
        if let Some(o) = &self.output {
            o.set_volume(self.volume);
        }
    }

    pub fn toggle_shuffle(&mut self) {
        let on = !self.queue.shuffle();
        let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
        self.queue.set_shuffle(on, seed);
    }

    pub fn cycle_repeat(&mut self) {
        let mode = self.queue.repeat().cycle();
        self.queue.set_repeat(mode);
    }

    /// Answer to the proposed look-alikes; `None` skips to the next track.
    pub fn choose(
        &mut self,
        index: Option<usize>,
    ) -> Option<Job> {
        let choices = std::mem::take(&mut self.choices);
        match index.and_then(|i| choices.into_iter().nth(i)) {
            Some((track, _)) => {
                self.generation += 1;
                self.loading = true;
                Some(Job { generation: self.generation, track })
            }
            None => self.skip_next(),
        }
    }

    /// Answer to a [`Job`].
    pub fn finish(
        &mut self,
        generation: u64,
        result: Result<Resolved, String>,
    ) {
        if self.ahead.as_ref().is_some_and(|a| a.generation == generation) {
            self.finish_ahead(result);
            return;
        }
        if generation != self.generation {
            return;
        }
        self.loading = false;
        match result {
            Ok(Resolved::Ready { spec, via }) => self.load(spec, via),
            Ok(Resolved::Confirm(choices)) => self.choices = choices,
            Err(e) => self.error = Some(e),
        }
    }

    /// To call regularly: follows the end of a track and output failures.
    pub fn tick(&mut self) -> Option<Job> {
        let events = self.output.as_ref()?.poll_events();
        for event in events {
            match event {
                PlayerEvent::Ended { load_id } if Some(load_id) == self.loaded => {
                    if self.queue.advance_auto().is_some() {
                        return self.begin();
                    }
                    self.ran_out = true;
                }
                PlayerEvent::Advanced { load_id } => {
                    if let Some(job) = self.advanced(load_id) {
                        return Some(job);
                    }
                }
                PlayerEvent::PreloadFailed { load_id, .. } => {
                    if let Some(a) = self.ahead.as_mut()
                        && a.opened.is_some_and(|(id, _)| id == load_id)
                    {
                        a.opened = None;
                        a.failed = true;
                    }
                }
                PlayerEvent::Failed { load_id, message } if Some(load_id) == self.loaded => {
                    self.loaded = None;
                    self.error = Some(message);
                }
                PlayerEvent::OutputError(message) => self.error = Some(message),
                _ => {}
            }
        }
        self.open_ahead()
    }

    /// Asks for the next track once the current one is nearly over, and forgets what was
    /// opened when the queue no longer leads there.
    fn open_ahead(&mut self) -> Option<Job> {
        let next = self.queue.peek_next_auto().cloned();
        if self.ahead.as_ref().is_some_and(|a| next.as_ref() != Some(&a.track)) {
            self.drop_ahead();
        }
        if self.ahead.is_some() || self.loading {
            return None;
        }
        // What is opened ahead starts from the beginning: an episode to resume waits its turn.
        let track = next.filter(|t| self.resume_point(t).is_none_or(|at| at.is_zero()))?;
        let status = self.output.as_ref().filter(|_| self.loaded.is_some())?.status();
        let window = self.audio.crossfade_length() + LEAD;
        if status.state != PlaybackState::Playing
            || status.duration?.saturating_sub(status.position) > window
        {
            return None;
        }
        // No play is being waited for here: the number is only this request's.
        self.generation += 1;
        self.ahead = Some(Ahead {
            track: track.clone(),
            generation: self.generation,
            opened: None,
            failed: false,
        });
        Some(Job { generation: self.generation, track })
    }

    fn finish_ahead(
        &mut self,
        result: Result<Resolved, String>,
    ) {
        let (Some(ahead), Some(output)) = (self.ahead.as_mut(), self.output.as_ref()) else {
            return;
        };
        if ahead.opened.is_some() || ahead.failed {
            return;
        }
        // A doubtful match is asked about when its turn comes, not before.
        if let Ok(Resolved::Ready { spec, via }) = result {
            let hint = ahead.track.duration_ms.map(|ms| Duration::from_millis(u64::from(ms)));
            ahead.opened = output.preload(spec, hint).map(|id| (id, via));
        }
        ahead.failed = ahead.opened.is_none();
    }

    /// The output went on to the track opened ahead: the queue follows.
    fn advanced(
        &mut self,
        load_id: u64,
    ) -> Option<Job> {
        let (_, via) = self.ahead.as_ref()?.opened.filter(|(id, _)| *id == load_id)?;
        let ahead = self.ahead.take()?;
        self.queue.advance_auto()?;
        // The queue changed in the meantime: what it says now wins.
        if self.queue.current() != Some(&ahead.track) {
            return self.begin();
        }
        self.loaded = Some(load_id);
        self.via = Some(via);
        self.error = None;
        self.choices.clear();
        None
    }

    fn drop_ahead(&mut self) {
        if self.ahead.take().is_some_and(|a| a.opened.is_some())
            && let Some(o) = &self.output
        {
            o.cancel_preload();
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        let status = self.output.as_ref().filter(|_| self.loaded.is_some()).map(|o| o.status());
        let current = self.queue.current();
        Snapshot {
            queue: self.queue.tracks().iter().map(TrackDto::from).collect(),
            current: self.queue.current_index(),
            loading: self.loading,
            playing: status.as_ref().is_some_and(|s| s.state == PlaybackState::Playing),
            position_ms: self.position().as_millis() as u64,
            duration_ms: self.duration_ms(),
            volume: self.volume,
            shuffle: self.queue.shuffle(),
            repeat: match self.queue.repeat() {
                RepeatMode::Off => "off",
                RepeatMode::All => "all",
                RepeatMode::One => "one",
            },
            via: self
                .via
                .filter(|v| current.is_some_and(|t| t.provider != *v))
                .map(|v| v.as_str().to_owned()),
            error: self.error.clone(),
            choices: self
                .choices
                .iter()
                .map(|(t, score)| Choice { track: t.into(), score: (score * 100.0).round() as u8 })
                .collect(),
        }
    }

    fn halt(&mut self) {
        self.drop_ahead();
        self.ran_out = false;
        self.generation += 1;
        self.loading = false;
        self.loaded = None;
        self.via = None;
        self.error = None;
        self.choices.clear();
        if let Some(o) = &self.output {
            o.stop();
        }
    }

    /// The current track changed: it starts where it was left if it is an episode, from its
    /// beginning otherwise.
    fn begin(&mut self) -> Option<Job> {
        self.resume_at = self.queue.current().and_then(|t| self.resume_point(t));
        self.start()
    }

    /// Silence, then asks for the audio of the current track, to play from `resume_at`.
    fn start(&mut self) -> Option<Job> {
        self.halt();
        let track = self.queue.current()?.clone();
        self.loading = true;
        Some(Job { generation: self.generation, track })
    }

    fn load(
        &mut self,
        spec: SourceSpec,
        via: ProviderId,
    ) {
        let hint = self
            .queue
            .current()
            .and_then(|t| t.duration_ms)
            .map(|ms| Duration::from_millis(u64::from(ms)));
        let Some(o) = &self.output else {
            self.error = Some("no audio device".into());
            return;
        };
        o.set_volume(self.volume);
        self.loaded = Some(o.load(spec, hint));
        if let Some(at) = self.resume_at.take().filter(|at| !at.is_zero()) {
            o.seek(at);
        }
        self.via = Some(via);
    }
}

#[cfg(test)]
mod tests;
