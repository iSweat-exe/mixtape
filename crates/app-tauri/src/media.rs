//! Keeps the phone's media controls in step with the player, and does what they ask.

use std::time::Instant;

use mixtape_engine::Snapshot;
use tauri_plugin_media_controls::NowPlaying;

/// The system counts the time by itself: it is told again only past this gap, after a seek.
const DRIFT_MS: u64 = 2_000;

/// What the controls were last told, and when.
#[derive(Default)]
pub struct Controls(Option<(NowPlaying, Instant)>);

impl Controls {
    #[cfg(mobile)]
    pub fn follow(
        &mut self,
        app: &tauri::AppHandle,
        state: &Snapshot,
    ) {
        let Some(change) = self.changed(state, Instant::now()) else {
            return;
        };
        // Refused only when the system does not let playback start: the next change asks again.
        if tauri_plugin_media_controls::show(app, change.as_ref()).is_err() {
            self.0 = None;
        }
    }

    /// `Some` when the controls must be told something: `Some(None)` to take them away.
    fn changed(
        &mut self,
        state: &Snapshot,
        at: Instant,
    ) -> Option<Option<NowPlaying>> {
        let next = now_playing(state);
        let same = match (&self.0, &next) {
            (None, None) => true,
            (Some((last, then)), Some(next)) => {
                let played = if last.playing { at.duration_since(*then).as_millis() } else { 0 };
                let expected = last.position_ms.saturating_add(played as u64);
                let still = NowPlaying { position_ms: next.position_ms, ..last.clone() };
                still == *next && expected.abs_diff(next.position_ms) < DRIFT_MS
            }
            _ => false,
        };
        if same {
            return None;
        }
        self.0 = next.clone().map(|n| (n, at));
        Some(next)
    }
}

fn now_playing(state: &Snapshot) -> Option<NowPlaying> {
    let track = state.queue.get(state.current?)?;
    Some(NowPlaying {
        title: track.title.clone(),
        artist: track.artist.clone(),
        artwork: track.artwork_url.clone(),
        // While the next track loads, the phone must not go to sleep.
        playing: state.playing || state.loading,
        position_ms: state.position_ms,
        duration_ms: state.duration_ms,
    })
}

#[cfg(mobile)]
pub fn obey(
    app: &tauri::AppHandle,
    command: tauri_plugin_media_controls::Command,
) {
    use tauri::Manager;
    use tauri_plugin_media_controls::Command;

    let app = app.clone();
    // Asked from the phone's main thread, which must not wait for the player.
    std::thread::spawn(move || {
        let core = app.state::<crate::core::Core>();
        let Ok(running) = core.get() else {
            return;
        };
        running.session.act(|c| match command {
            Command::Play if !c.is_playing() => c.toggle(),
            Command::Pause if c.is_playing() => c.toggle(),
            Command::Play | Command::Pause => None,
            Command::Toggle => c.toggle(),
            Command::Next => c.skip_next(),
            Command::Previous => c.skip_previous(),
            Command::Seek { position_ms } => {
                c.seek(position_ms);
                None
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use mixtape_engine::TrackDto;

    use super::*;

    fn state(position_ms: u64) -> Snapshot {
        Snapshot {
            queue: vec![TrackDto {
                provider: "ytmusic".into(),
                id: "a".into(),
                title: "A".into(),
                artist: "B".into(),
                duration_ms: None,
                artwork_url: None,
                isrc: None,
            }],
            current: Some(0),
            loading: false,
            playing: true,
            position_ms,
            duration_ms: Some(60_000),
            volume: 1.0,
            shuffle: false,
            repeat: "off",
            via: None,
            error: None,
            choices: Vec::new(),
        }
    }

    #[test]
    fn the_passing_of_time_is_not_news_but_a_seek_and_a_pause_are() {
        let start = Instant::now();
        let later = start + Duration::from_secs(10);
        let mut controls = Controls::default();
        assert!(controls.changed(&state(0), start).is_some());
        assert!(controls.changed(&state(10_100), later).is_none());
        assert!(controls.changed(&state(40_000), later).is_some());
        let paused = Snapshot { playing: false, ..state(40_000) };
        assert!(controls.changed(&paused, later).is_some());
    }

    #[test]
    fn an_empty_queue_takes_the_controls_away_once() {
        let mut controls = Controls::default();
        let at = Instant::now();
        let empty = Snapshot { queue: Vec::new(), current: None, ..state(0) };
        assert!(controls.changed(&empty, at).is_none());
        assert!(controls.changed(&state(0), at).is_some());
        assert!(matches!(controls.changed(&empty, at), Some(None)));
        assert!(controls.changed(&empty, at).is_none());
    }
}
