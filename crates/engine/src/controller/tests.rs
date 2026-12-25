#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::{Arc, Mutex};

use mixtape_audio::{Status, TrackInfo};

use super::*;

#[derive(Default)]
struct Log {
    calls: Vec<String>,
    events: Vec<PlayerEvent>,
    state: Option<PlaybackState>,
    position: Duration,
    duration: Option<Duration>,
    loads: u64,
}

#[derive(Clone, Default)]
struct Fake(Arc<Mutex<Log>>);

impl Fake {
    fn log(&self) -> std::sync::MutexGuard<'_, Log> {
        self.0.lock().unwrap()
    }
}

impl Output for Fake {
    fn load(
        &self,
        _spec: SourceSpec,
        _hint: Option<Duration>,
    ) -> u64 {
        let mut log = self.log();
        log.loads += 1;
        log.calls.push("load".into());
        log.state = Some(PlaybackState::Playing);
        log.loads
    }
    fn preload(
        &self,
        _spec: SourceSpec,
        _hint: Option<Duration>,
    ) -> Option<u64> {
        let mut log = self.log();
        log.loads += 1;
        log.calls.push("preload".into());
        Some(log.loads)
    }
    fn cancel_preload(&self) {
        self.log().calls.push("cancel preload".into());
    }
    fn play(&self) {
        self.log().state = Some(PlaybackState::Playing);
    }
    fn pause(&self) {
        self.log().state = Some(PlaybackState::Paused);
    }
    fn stop(&self) {
        self.log().calls.push("stop".into());
    }
    fn seek(
        &self,
        position: Duration,
    ) {
        self.log().calls.push(format!("seek {}", position.as_millis()));
    }
    fn set_volume(
        &self,
        volume: f32,
    ) {
        self.log().calls.push(format!("volume {volume}"));
    }
    fn status(&self) -> Status {
        let log = self.log();
        Status {
            state: log.state.clone().unwrap_or(PlaybackState::Idle),
            position: log.position,
            duration: log.duration,
            info: TrackInfo::default(),
        }
    }
    fn poll_events(&self) -> Vec<PlayerEvent> {
        std::mem::take(&mut self.log().events)
    }
}

fn track(id: &str) -> TrackRef {
    TrackRef::new(ProviderId::YtMusic, id)
}

fn ready() -> Result<Resolved, String> {
    let spec = SourceSpec::Http { url: "http://x".into(), headers: Vec::new() };
    Ok(Resolved::Ready { spec, via: ProviderId::YtMusic })
}

fn setup() -> (Controller, Fake) {
    let fake = Fake::default();
    (Controller::new(Some(Box::new(fake.clone()))), fake)
}

/// Starts a list and answers its job.
fn playing(
    c: &mut Controller,
    ids: &[&str],
) {
    let job = c.play_list(ids.iter().map(|i| track(i)).collect(), 0).unwrap();
    c.finish(job.generation, ready());
}

#[test]
fn a_played_list_is_loading_then_playing() {
    let (mut c, _) = setup();
    let job = c.play_list(vec![track("a"), track("b")], 1).unwrap();
    assert_eq!(job.track.id, "b");
    assert!(c.snapshot().loading && !c.snapshot().playing);
    c.finish(job.generation, ready());
    let s = c.snapshot();
    assert!(s.playing && !s.loading);
    assert_eq!(s.current, Some(1));
    assert_eq!(s.via, None);
}

#[test]
fn an_index_outside_the_list_does_nothing() {
    let (mut c, _) = setup();
    assert_eq!(c.play_list(vec![track("a")], 1), None);
    assert_eq!(c.jump(3), None);
    assert_eq!(c.remove(3), None);
}

#[test]
fn a_late_answer_is_ignored() {
    let (mut c, fake) = setup();
    let old = c.play_list(vec![track("a"), track("b")], 0).unwrap();
    let new = c.skip_next().unwrap();
    c.finish(old.generation, ready());
    assert!(c.snapshot().loading);
    assert!(!fake.log().calls.contains(&"load".to_owned()));
    c.finish(new.generation, ready());
    assert!(c.snapshot().playing);
}

#[test]
fn the_end_of_a_track_starts_the_next_one() {
    let (mut c, fake) = setup();
    playing(&mut c, &["a", "b"]);
    fake.log().events.push(PlayerEvent::Ended { load_id: 1 });
    assert_eq!(c.tick().unwrap().track.id, "b");
}

#[test]
fn an_old_end_event_is_ignored() {
    let (mut c, fake) = setup();
    playing(&mut c, &["a", "b", "c"]);
    fake.log().events.push(PlayerEvent::Ended { load_id: 99 });
    assert_eq!(c.tick(), None);
}

#[test]
fn a_failure_is_shown_and_play_retries() {
    let (mut c, fake) = setup();
    playing(&mut c, &["a"]);
    fake.log()
        .events
        .push(PlayerEvent::Failed { load_id: 1, message: "broken".into() });
    assert_eq!(c.tick(), None);
    assert_eq!(c.snapshot().error.as_deref(), Some("broken"));
    assert_eq!(c.toggle().unwrap().track.id, "a");
    assert_eq!(c.snapshot().error, None);
}

#[test]
fn toggle_pauses_and_resumes() {
    let (mut c, _) = setup();
    playing(&mut c, &["a"]);
    assert_eq!(c.toggle(), None);
    assert!(!c.snapshot().playing);
    assert_eq!(c.toggle(), None);
    assert!(c.snapshot().playing);
}

#[test]
fn previous_restarts_a_track_already_under_way() {
    let (mut c, fake) = setup();
    playing(&mut c, &["a", "b"]);
    fake.log().position = Duration::from_secs(10);
    assert_eq!(c.skip_previous(), None);
    assert!(fake.log().calls.contains(&"seek 0".to_owned()));
}

#[test]
fn removing_the_current_track_moves_on_and_the_last_one_stops() {
    let (mut c, _) = setup();
    playing(&mut c, &["a", "b"]);
    assert_eq!(c.remove(0).unwrap().track.id, "b");
    assert_eq!(c.remove(0), None);
    let s = c.snapshot();
    assert!(s.queue.is_empty() && !s.loading && !s.playing);
}

#[test]
fn the_first_queued_track_starts() {
    let (mut c, _) = setup();
    assert_eq!(c.enqueue(track("a")).unwrap().track.id, "a");
    assert_eq!(c.enqueue(track("b")), None);
    assert_eq!(c.snapshot().queue.len(), 2);
}

#[test]
fn look_alikes_wait_for_the_user() {
    let (mut c, _) = setup();
    let job = c.play_list(vec![TrackRef::new(ProviderId::Deezer, "1")], 0).unwrap();
    c.finish(job.generation, Ok(Resolved::Confirm(vec![(track("alike"), 0.7)])));
    assert_eq!(c.snapshot().choices[0].score, 70);
    let job = c.choose(Some(0)).unwrap();
    assert_eq!(job.track.id, "alike");
    c.finish(job.generation, ready());
    assert_eq!(c.snapshot().via.as_deref(), Some(ProviderId::YtMusic.as_str()));
    assert!(c.snapshot().choices.is_empty());
}

#[test]
fn volume_stays_in_range_and_reaches_the_output() {
    let (mut c, fake) = setup();
    c.set_volume(2.0);
    assert!((c.snapshot().volume - 1.0).abs() < f32::EPSILON);
    c.set_volume(f32::NAN);
    assert!(c.snapshot().volume.abs() < f32::EPSILON);
    assert!(fake.log().calls.contains(&"volume 0".to_owned()));
}

#[test]
fn without_a_sound_device_the_queue_still_works() {
    let mut c = Controller::new(None);
    let job = c.play_list(vec![track("a")], 0).unwrap();
    c.finish(job.generation, ready());
    assert_eq!(c.snapshot().error.as_deref(), Some("no audio device"));
    assert_eq!(c.tick(), None);
}

#[test]
fn a_track_survives_the_trip_to_the_front_end() {
    let mut t = track("a");
    t.title = Some("T".into());
    t.artist = Some("A".into());
    let back = TrackDto::from(&t).to_ref().unwrap();
    assert_eq!(back, t);
    let unknown = TrackDto { provider: "nope".into(), ..TrackDto::from(&t) };
    assert_eq!(unknown.to_ref(), None);
}

/// Two tracks playing, near the end of the first: the second is asked for.
fn near_the_end() -> (Controller, Fake, Job) {
    let (mut c, fake) = setup();
    let job = c.play_list(vec![track("a"), track("b"), track("c")], 0).unwrap();
    c.finish(job.generation, ready());
    fake.log().duration = Some(Duration::from_secs(100));
    fake.log().position = Duration::from_secs(10);
    assert_eq!(c.tick(), None);
    fake.log().position = Duration::from_secs(85);
    let ahead = c.tick().unwrap();
    assert_eq!(ahead.track, track("b"));
    // Asked once.
    assert_eq!(c.tick(), None);
    (c, fake, ahead)
}

#[test]
fn the_next_track_is_opened_ahead_and_taken_over_without_a_load() {
    let (mut c, fake, ahead) = near_the_end();
    c.finish(ahead.generation, ready());
    fake.log().events.push(PlayerEvent::Advanced { load_id: 2 });
    fake.log().position = Duration::ZERO;
    assert_eq!(c.tick(), None);
    assert_eq!(c.current_track(), Some(&track("b")));
    let loads = fake.log().calls.iter().filter(|call| *call == "load").count();
    assert_eq!(loads, 1);
}

#[test]
fn a_changed_queue_forgets_what_was_opened_ahead() {
    let (mut c, fake, ahead) = near_the_end();
    c.finish(ahead.generation, ready());
    c.play_next(track("z"));
    let again = c.tick().unwrap();
    assert_eq!(again.track, track("z"));
    assert!(fake.log().calls.iter().any(|call| call == "cancel preload"));
}

#[test]
fn a_late_answer_for_the_next_track_is_ignored_after_a_skip() {
    let (mut c, fake, ahead) = near_the_end();
    let job = c.skip_next().unwrap();
    c.finish(ahead.generation, ready());
    assert!(!fake.log().calls.iter().any(|call| call == "preload"));
    assert_eq!(job.track, track("b"));
}

#[test]
fn something_always_follows_the_last_track() {
    let (mut c, fake) = setup();
    assert_eq!(c.last_track(), None, "nothing is playing");
    playing(&mut c, &["a", "b"]);
    assert_eq!(c.last_track(), None, "b follows");
    let job = c.skip_next().unwrap();
    c.finish(job.generation, ready());
    assert_eq!(c.last_track(), Some(&track("b")));
    // Found while b plays: it goes on, and a late second answer adds nothing.
    assert_eq!(c.fill(vec![track("c")]), None);
    assert_eq!(c.fill(vec![track("d")]), None);
    assert_eq!(c.tracks(), [track("a"), track("b"), track("c")]);
    // Found after the end: it starts by itself.
    let job = c.skip_next().unwrap();
    c.finish(job.generation, ready());
    let load_id = fake.log().loads;
    fake.log().events.push(PlayerEvent::Ended { load_id });
    assert_eq!(c.tick(), None);
    assert_eq!(c.fill(Vec::new()), None, "nothing found yet");
    assert_eq!(c.fill(vec![track("e")]).unwrap().track, track("e"));
}

#[test]
fn next_pressed_on_the_last_track_is_done_once_something_is_found() {
    let (mut c, _) = setup();
    playing(&mut c, &["a"]);
    assert_eq!(c.skip_next(), None);
    assert_eq!(c.fill(vec![track("b")]).unwrap().track, track("b"));
    // Not when the user went back to the track meanwhile.
    assert_eq!(c.skip_next(), None);
    c.seek(0);
    assert_eq!(c.fill(vec![track("c")]), None);
}

/// Episode "b" was left at one minute, "done" was heard to the end.
fn with_points() -> (Controller, Fake) {
    let (mut c, out) = setup();
    c.resume_from(Arc::new(|t| match t.id.as_str() {
        "b" => Some(Duration::from_secs(60)),
        "done" => Some(Duration::ZERO),
        _ => None,
    }));
    out.log().calls.clear();
    (c, out)
}

fn seeks(out: &Fake) -> Vec<String> {
    let calls = std::mem::take(&mut out.log().calls);
    calls.into_iter().filter(|c| c.starts_with("seek")).collect()
}

#[test]
fn an_episode_starts_where_it_was_left_however_it_is_reached() {
    let (mut c, out) = with_points();
    let job = c.play_list(vec![track("a"), track("b"), track("done")], 0).unwrap();
    c.finish(job.generation, ready());
    assert!(seeks(&out).is_empty());
    let job = c.skip_next().unwrap();
    assert_eq!(c.snapshot().position_ms, 60_000, "shown while it loads");
    c.finish(job.generation, ready());
    assert_eq!(seeks(&out), ["seek 60000"]);
    let job = c.skip_next().unwrap();
    assert_eq!(c.snapshot().position_ms, 0);
    c.finish(job.generation, ready());
    assert!(seeks(&out).is_empty());
    let job = c.jump(1).unwrap();
    c.finish(job.generation, ready());
    assert_eq!(seeks(&out), ["seek 60000"]);
}

#[test]
fn a_shared_session_ignores_where_the_episode_was_left() {
    let (mut c, out) = with_points();
    let job = c.play_shared(track("b")).unwrap();
    c.finish(job.generation, ready());
    assert!(seeks(&out).is_empty());
}

#[test]
fn a_seek_made_while_loading_is_kept() {
    let (mut c, out) = with_points();
    let job = c.play_list(vec![track("b")], 0).unwrap();
    c.seek(5_000);
    c.finish(job.generation, ready());
    assert_eq!(seeks(&out), ["seek 5000"]);
}

#[test]
fn the_position_of_the_last_session_does_not_leak_to_another_track() {
    let (mut c, out) = with_points();
    c.restore(Some(track("a")), 42_000, 1.0);
    c.remove(0);
    let job = c.enqueue(track("c")).unwrap();
    c.finish(job.generation, ready());
    assert!(seeks(&out).is_empty());
}

#[test]
fn an_episode_to_resume_is_not_opened_ahead() {
    let (mut c, out) = with_points();
    let job = c.play_list(vec![track("a"), track("b")], 0).unwrap();
    c.finish(job.generation, ready());
    {
        let mut log = out.log();
        log.duration = Some(Duration::from_secs(200));
        log.position = Duration::from_secs(195);
    }
    assert!(c.tick().is_none());
    let load_id = out.log().loads;
    out.log().events.push(PlayerEvent::Ended { load_id });
    let job = c.tick().unwrap();
    assert_eq!(job.track.id, "b");
    c.finish(job.generation, ready());
    assert_eq!(seeks(&out), ["seek 60000"]);
}
