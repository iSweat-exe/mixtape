//! Autoplay: when the queue is about to run out, similar tracks are added so the music keeps
//! going (Settings › Playback › Radio).
//!
//! "Similar" means what YouTube Music's search finds for the current track's artist and title,
//! without the tracks already in the queue: no recommendation service is involved.

use mixtape_audio::PlaybackState;
use mixtape_core::TrackRef;
use mixtape_ui::components::Tone;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;

use crate::shell::AppShell;
use crate::shell::screens::search::RemoteTrack;

/// Tracks added each time.
const BATCH: usize = 10;
/// How long before the end of the last track the radio starts looking, in seconds.
const LEAD_SECS: u64 = 45;

/// Search results worth adding: not the seed, not already queued, in order.
fn pick_new(
    candidates: Vec<RemoteTrack>,
    queued: &[TrackRef],
    seed: &TrackRef,
) -> Vec<RemoteTrack> {
    let mut seen: std::collections::HashSet<String> =
        queued.iter().map(|t| t.id.clone()).chain([seed.id.clone()]).collect();
    let mut out = Vec::new();
    for c in candidates {
        if out.len() == BATCH {
            break;
        }
        if seen.insert(c.id.clone()) {
            out.push(c);
        }
    }
    out
}

impl AppShell {
    /// Called by every tick: starts the radio when the last track of the queue is nearly over.
    pub(in crate::shell) fn radio_tick(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if !self.settings.audio.radio || self.playback.radio_busy {
            return;
        }
        let Some(seed) = self.queue.current().cloned() else {
            return;
        };
        if self.queue.peek_next_auto().is_some() || self.playback.radio_seed.as_ref() == Some(&seed)
        {
            return;
        }
        let Some(status) = self.playback.status.as_ref() else {
            return;
        };
        let near_end = status
            .duration
            .is_none_or(|d| d.saturating_sub(status.position).as_secs() <= LEAD_SECS);
        if status.state != PlaybackState::Playing || !near_end {
            return;
        }
        let Some(display) = self.display(&seed) else {
            return;
        };
        // One attempt per track, whatever the outcome.
        self.playback.radio_seed = Some(seed.clone());
        self.playback.radio_busy = true;
        let query = format!("{} {}", display.artist, display.title);
        let yt = self.services.ytmusic.clone();
        let task = cx.background_executor().spawn(async move { yt.search_songs(&query) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.playback.radio_busy = false;
                let found: Vec<RemoteTrack> = result
                    .map(|songs| songs.iter().map(RemoteTrack::from_song).collect())
                    .unwrap_or_default();
                let fresh = pick_new(found, shell.queue.tracks(), &seed);
                if fresh.is_empty() {
                    shell.notify_user(Tone::Warning, t!("notice-radio-failed"), None, cx);
                    return;
                }
                for track in fresh {
                    let reference = track.track_ref();
                    shell.services.catalog.insert(track.id.clone(), track);
                    shell.queue.push(reference);
                }
                shell.notify_user(
                    Tone::Info,
                    t!("notice-radio-started"),
                    Some(t!("notice-radio-body", title = display.title)),
                    cx,
                );
                cx.notify();
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use mixtape_core::{ProviderId, TrackRef};

    use super::{BATCH, pick_new};
    use crate::shell::screens::search::RemoteTrack;

    fn remote(id: &str) -> RemoteTrack {
        RemoteTrack {
            provider: ProviderId::YtMusic,
            id: id.into(),
            title: id.into(),
            artist: "A".into(),
            album: None,
            duration_ms: 1000,
            artwork_url: None,
            monogram: "T".into(),
            color: mixtape_theme::Color::BLACK,
            playable: true,
            artist_id: None,
            album_id: None,
            isrc: None,
        }
    }

    #[test]
    fn radio_skips_the_seed_the_queue_and_duplicates() {
        let seed = TrackRef::new(ProviderId::YtMusic, "seed");
        let queued = vec![seed.clone(), TrackRef::new(ProviderId::YtMusic, "q")];
        let found = ["seed", "a", "q", "b", "a"].iter().map(|i| remote(i)).collect();
        let ids: Vec<String> = pick_new(found, &queued, &seed).into_iter().map(|t| t.id).collect();
        assert_eq!(ids, ["a", "b"]);
    }

    #[test]
    fn radio_adds_a_limited_batch() {
        let seed = TrackRef::new(ProviderId::YtMusic, "seed");
        let found = (0..50).map(|i| remote(&i.to_string())).collect();
        assert_eq!(pick_new(found, &[], &seed).len(), BATCH);
    }
}
