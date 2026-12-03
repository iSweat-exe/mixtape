//! Opens the next queue track ahead of time, so the engine can chain it without a gap (or with a
//! crossfade, see `AudioSettings::crossfade`).
//!
//! Local files, SoundCloud, YouTube Music and Spotify (librespot) are opened as they are played;
//! any other track is looked up on YouTube Music (only a certain match is used), like the
//! fallback does when playing.

use std::time::Duration;

use mixtape_audio::{PlaybackState, SourceSpec};
use mixtape_core::{ProviderId, TrackRef};
use mixtape_provider::AudioSource;
use mixtape_provider::matching::{self, Match};
use mixtape_ui::gpui::*;

use crate::shell::AppShell;
use crate::shell::player::playback::to_spec;

/// How long before the end of a track the next one starts opening (on top of the crossfade).
const LEAD: Duration = Duration::from_secs(20);

/// State of the track opened ahead.
#[derive(Debug, Clone)]
pub(in crate::shell) struct Preload {
    /// Queue track it was opened for.
    pub track: TrackRef,
    /// Engine identifier, once the engine has accepted the source.
    pub load_id: Option<u64>,
    /// The engine could not open it: it is not retried.
    pub failed: bool,
    generation: u64,
}

type Resolver = Box<dyn FnOnce() -> Result<AudioSource, String> + Send>;

impl AppShell {
    /// Drops the track opened ahead (the queue or the current track changed).
    pub(in crate::shell) fn clear_preload(&mut self) {
        if self.playback.preload.take().is_some()
            && let Some(player) = &self.playback.player
        {
            player.cancel_preload();
        }
        // Answers still being resolved are out of date.
        self.playback.preload_generation += 1;
    }

    /// Keeps the engine's next track in line with the queue; called by every tick.
    pub(in crate::shell) fn preload_tick(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let Some(player) = self.playback.player.clone() else {
            return;
        };
        let next = self.queue.peek_next_auto().cloned();
        // The queue moved: what was opened ahead is not the next track any more.
        if let Some(p) = &self.playback.preload
            && next.as_ref() != Some(&p.track)
        {
            self.clear_preload();
        }
        let (Some(next), Some(status)) = (next, self.playback.status.as_ref()) else {
            return;
        };
        if self.playback.preload.is_some()
            || self.playback.resolving.is_some()
            || status.state != PlaybackState::Playing
        {
            return;
        }
        let Some(duration) = status.duration else {
            return;
        };
        let window = self.settings.audio.crossfade_length() + LEAD;
        if duration.saturating_sub(status.position) > window {
            return;
        }
        if self.guest_wants_track(cx) {
            return;
        }
        let Some(resolve) = self.preload_resolver(&next) else {
            // Cannot be opened ahead: remembered so that it is not looked at again.
            self.playback.preload = Some(Preload {
                track: next,
                load_id: None,
                failed: true,
                generation: self.playback.preload_generation,
            });
            return;
        };
        self.playback.preload_generation += 1;
        let generation = self.playback.preload_generation;
        let hint = self.display(&next).map(|d| d.duration_ms).filter(|ms| *ms > 0);
        let hint = hint.map(Duration::from_millis);
        self.playback.preload =
            Some(Preload { track: next, load_id: None, failed: false, generation });
        let task = match resolve {
            Resolved::Spec(spec) => {
                self.preload_opened(generation, Ok(spec), hint, &player);
                return;
            }
            Resolved::Stream(resolve) => {
                cx.background_executor().spawn(async move { resolve().and_then(to_spec) })
            }
        };
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                if let Some(player) = shell.playback.player.clone() {
                    shell.preload_opened(generation, result, hint, &player);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The source of the next track is known: it goes to the engine.
    fn preload_opened(
        &mut self,
        generation: u64,
        result: Result<SourceSpec, String>,
        hint: Option<Duration>,
        player: &mixtape_audio::Player,
    ) {
        let Some(p) = self.playback.preload.as_mut().filter(|p| p.generation == generation) else {
            return;
        };
        match result {
            Ok(spec) => p.load_id = Some(player.preload_hinted(spec, hint)),
            Err(e) => {
                tracing::debug!("next track not opened ahead: {e}");
                p.failed = true;
            }
        }
    }

    /// How to get the stream of `track` without any fallback; `None` if it needs one.
    fn preload_resolver(
        &self,
        track: &TrackRef,
    ) -> Option<Resolved> {
        if let Some(local) = self.local_track(track) {
            return Some(Resolved::Spec(SourceSpec::File(local.path.clone())));
        }
        match track.provider {
            ProviderId::YtMusic => {
                let yt = self.services.ytmusic.clone();
                let id = track.id.clone();
                Some(Resolved::Stream(Box::new(move || yt.stream(&id).map_err(|e| e.to_string()))))
            }
            ProviderId::SoundCloud if self.provider_usable(ProviderId::SoundCloud) => {
                let sc = self.services.soundcloud.clone();
                let id = track.id.parse::<u64>().ok()?;
                Some(Resolved::Stream(Box::new(move || sc.stream(id).map_err(|e| e.to_string()))))
            }
            ProviderId::Spotify if self.services.spotify.can_stream() => {
                let spotify = self.services.spotify.clone();
                let id = track.id.clone();
                Some(Resolved::Stream(Box::new(move || {
                    spotify.stream(&id).map_err(|e| e.to_string())
                })))
            }
            // Spotify without playback, or another service: the same track on YouTube Music,
            // as when it is played.
            _ => {
                let yt = self.services.ytmusic.clone();
                let known = self.services.matches.get(&track.to_string()).map(|m| m.id.clone());
                let want = self.equivalent_query(track);
                Some(Resolved::Stream(Box::new(move || {
                    let id = match known {
                        Some(id) => id,
                        None => match futures::executor::block_on(matching::find_equivalent(
                            yt.as_ref(),
                            &want,
                        )) {
                            Ok(Match::Certain(c)) => c.track.id.clone(),
                            _ => return Err("no safe equivalent".into()),
                        },
                    };
                    yt.stream(&id).map_err(|e| e.to_string())
                })))
            }
        }
    }

    /// The track with the most complete metadata known, to look for its equivalent.
    fn equivalent_query(
        &self,
        track: &TrackRef,
    ) -> TrackRef {
        let mut want = track.clone();
        if let Some(r) =
            self.services.catalog.get(&track.id).filter(|r| r.provider == track.provider)
        {
            want.title.get_or_insert_with(|| r.title.clone());
            want.artist.get_or_insert_with(|| r.artist.clone());
            if want.duration_ms.is_none() && r.duration_ms > 0 {
                want.duration_ms = u32::try_from(r.duration_ms).ok();
            }
            want.isrc = want.isrc.or_else(|| r.isrc.clone());
        }
        want
    }

    /// The engine chained the track opened ahead: the queue follows.
    pub(in crate::shell) fn preload_advanced(
        &mut self,
        load_id: u64,
        cx: &mut Context<Self>,
    ) {
        if self.playback.preload.as_ref().and_then(|p| p.load_id) != Some(load_id) {
            return;
        }
        self.playback.preload = None;
        self.playback.preload_generation += 1;
        if self.queue.advance_auto().is_some() {
            self.playback.current_load = load_id;
            self.playback.playback_error = None;
            self.services.pending_match = None;
            self.playback.resolve_generation += 1;
            cx.notify();
        }
    }

    /// The engine could not open the track ahead.
    pub(in crate::shell) fn preload_failed(
        &mut self,
        load_id: u64,
    ) {
        if let Some(p) = self.playback.preload.as_mut().filter(|p| p.load_id == Some(load_id)) {
            p.failed = true;
        }
    }
}

enum Resolved {
    Spec(SourceSpec),
    Stream(Resolver),
}
