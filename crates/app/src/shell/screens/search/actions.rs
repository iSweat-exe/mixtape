//! Search actions: running the queries, covers and artist photos, playing a result.

use std::sync::Arc;

use mixtape_core::{ProviderId, TrackRef};
use mixtape_ui::gpui::*;

use crate::shell::{AppShell, Screen};

use super::{RemoteTrack, SearchStatus};

impl AppShell {
    /// Opens the Search screen and focuses the input.
    pub(in crate::shell) fn open_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.navigate(Screen::Search, cx);
        self.search.input.update(cx, |input, cx| input.focus(window, cx));
    }

    pub(in crate::shell) fn run_search(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let query = self.search.query.trim().to_owned();
        self.search.generation += 1;
        let generation = self.search.generation;
        if query.chars().count() < 2 {
            self.search.results.clear();
            self.search.status = SearchStatus::Idle;
            cx.notify();
            return;
        }
        self.search.status = SearchStatus::Loading;
        cx.notify();

        // Pasted Spotify track link: public metadata, playback via fallback.
        if let Some(id) = mixtape_provider_spotify::public::track_id(&query) {
            let task = cx.background_executor().spawn(async move {
                mixtape_provider_spotify::public::track(&id).map(|m| (id, m))
            });
            cx.spawn(async move |this, cx| {
                let result = task.await;
                let _ = this.update(cx, |shell, cx| {
                    if shell.search.generation != generation {
                        return;
                    }
                    shell.search.yt_albums.clear();
                    shell.search.yt_artists.clear();
                    match result {
                        Ok((id, meta)) => {
                            let r = mixtape_provider_spotify::public::track_ref(&id, &meta);
                            let track = RemoteTrack::from_meta(&r, &meta);
                            if let Some(u) = track.artwork_url.clone() {
                                shell.ensure_artwork(&u, cx);
                            }
                            shell.search.results = vec![track.id.clone()];
                            shell.services.catalog.insert(track.id.clone(), track);
                            shell.search.status = SearchStatus::Done;
                        }
                        Err(e) => shell.search.status = SearchStatus::Error(e.to_string()),
                    }
                    cx.notify();
                });
            })
            .detach();
            return;
        }

        // YouTube Music and Deezer (no account needed), SoundCloud (if configured), in
        // parallel.
        let yt = self.services.ytmusic.clone();
        let q = query.clone();
        let yt_task = cx.background_executor().spawn(async move { yt.search_all(&q) });
        // Spotify, if an account is connected (Web API).
        let spotify = self.services.spotify.clone();
        let q = query.clone();
        let sp_task = cx
            .background_executor()
            .spawn(async move { spotify.is_connected().then(|| spotify.search_tracks(&q, 10)) });
        let deezer_on = self.settings.deezer.enabled;
        let q = query.clone();
        let dz_task = cx.background_executor().spawn(async move {
            deezer_on.then(|| mixtape_provider_deezer::Deezer::new().search_tracks(&q, 30))
        });
        let soundcloud = self.services.soundcloud.clone();
        let sc_task = cx.background_executor().spawn(async move {
            soundcloud.is_configured().then(|| soundcloud.search_tracks(&query, 30))
        });
        cx.spawn(async move |this, cx| {
            let yt_result = yt_task.await;
            let sc_result = sc_task.await;
            let sp_result = sp_task.await;
            let dz_result = dz_task.await;
            let _ = this.update(cx, |shell, cx| {
                // A newer search was started in the meantime: ignore this one.
                if shell.search.generation != generation {
                    return;
                }
                let mut results = Vec::new();
                let mut errors = Vec::new();
                match sp_result {
                    Some(Ok(tracks)) => results.extend(shell.catalog_spotify(&tracks, cx)),
                    Some(Err(e)) => errors.push(format!("Spotify: {e}")),
                    None => {}
                }
                match yt_result {
                    Ok(r) => {
                        results.extend(shell.catalog_songs(&r.songs, cx));
                        for u in r
                            .albums
                            .iter()
                            .filter_map(|a| a.thumbnail.as_ref())
                            .chain(r.artists.iter().filter_map(|a| a.thumbnail.as_ref()))
                        {
                            shell.ensure_artwork(u, cx);
                        }
                        shell.search.yt_albums = r.albums;
                        shell.search.yt_artists = r.artists;
                    }
                    Err(e) => {
                        shell.search.yt_albums.clear();
                        shell.search.yt_artists.clear();
                        errors.push(format!("YouTube Music: {e}"));
                    }
                }
                match sc_result {
                    Some(Ok(tracks)) => {
                        let urls: Vec<String> = tracks.iter().filter_map(|t| t.artwork()).collect();
                        for t in &tracks {
                            results.push(t.id.to_string());
                            shell
                                .services
                                .catalog
                                .insert(t.id.to_string(), RemoteTrack::from_soundcloud(t));
                        }
                        for url in urls {
                            shell.ensure_artwork(&url, cx);
                        }
                    }
                    Some(Err(e)) => errors.push(format!("SoundCloud: {e}")),
                    None => {}
                }
                // Last: the catalog is keyed by identifier alone, and Deezer numbers its
                // tracks like SoundCloud does. On a clash the track already there stays.
                match dz_result {
                    Some(Ok(tracks)) => {
                        for t in &tracks {
                            let track = RemoteTrack::from_deezer(t);
                            let taken = shell
                                .services
                                .catalog
                                .get(&track.id)
                                .is_some_and(|c| c.provider != ProviderId::Deezer);
                            if taken {
                                continue;
                            }
                            if let Some(url) = track.artwork_url.clone() {
                                shell.ensure_artwork(&url, cx);
                            }
                            results.push(track.id.clone());
                            shell.services.catalog.insert(track.id.clone(), track);
                        }
                    }
                    Some(Err(e)) => errors.push(format!("Deezer: {e}")),
                    None => {}
                }
                shell.search.status = if results.is_empty() && !errors.is_empty() {
                    SearchStatus::Error(errors.join("; "))
                } else {
                    SearchStatus::Done
                };
                shell.search.results = results;
                cx.notify();
            });
        })
        .detach();
    }

    /// Downloads a cover if it is not cached, then redraws.
    pub(in crate::shell) fn ensure_artwork(
        &mut self,
        url: &str,
        cx: &mut Context<Self>,
    ) {
        let Some((url, path)) = self.artwork.claim(url) else {
            return;
        };
        let key = url.clone();
        let task = cx
            .background_executor()
            .spawn(async move { crate::artwork::download(&url, &path) });
        cx.spawn(async move |this, cx| {
            let ok = task.await.is_ok();
            let _ = this.update(cx, |shell, cx| {
                shell.artwork.finished(&key, ok);
                if ok {
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(in crate::shell) fn artwork_for(
        &self,
        track: &RemoteTrack,
    ) -> Option<std::path::PathBuf> {
        self.artwork
            .url_for(track.provider, &track.id, track.artwork_url.as_deref())
            .and_then(|u| self.artwork.lookup(&u))
    }

    /// Artist photo, looked up in the background: the SoundCloud avatar of whoever
    /// uploaded the track, otherwise their page or a YouTube Music search.
    pub(in crate::shell) fn resolve_artist_photo(
        &mut self,
        query: crate::artwork::ArtistQuery,
        cx: &mut Context<Self>,
    ) {
        let yt = self.services.ytmusic.clone();
        let soundcloud = self
            .provider_usable(ProviderId::SoundCloud)
            .then(|| self.services.soundcloud.clone());
        let name = query.name.clone();
        let task = cx.background_executor().spawn(async move {
            if let (Some(sc), Some((ProviderId::SoundCloud, id))) = (soundcloud, &query.track)
                && let Ok(id) = id.parse::<u64>()
                && let Ok(Some(url)) = sc.uploader_avatar(id)
            {
                return Ok(Some(url));
            }
            yt.artist_photo(&query.name, query.page.as_deref())
                .map(|url| url.map(|u| crate::artwork::hires_url(&u).unwrap_or(u)))
        });
        cx.spawn(async move |this, cx| {
            // Network error: nothing stored, retry on the next launch.
            let Ok(found) = task.await else { return };
            let _ = this.update(cx, |shell, cx| {
                shell.artwork.remember_artist(&name, found.as_deref());
                if let Some(url) = found {
                    shell.ensure_artwork(&url, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Track received without a cover (from a friend, a shared playlist): its
    /// record is requested from the service, and the address found is kept.
    pub(in crate::shell) fn resolve_artwork(
        &mut self,
        provider: ProviderId,
        id: String,
        cx: &mut Context<Self>,
    ) {
        let service: Arc<dyn mixtape_provider::Provider> = match provider {
            ProviderId::SoundCloud if self.services.soundcloud.is_configured() => {
                self.services.soundcloud.clone()
            }
            ProviderId::Spotify => self.services.spotify.clone(),
            ProviderId::Deezer if self.settings.deezer.enabled => {
                Arc::new(mixtape_provider_deezer::Deezer::new())
            }
            _ => return,
        };
        let track = TrackRef::new(provider, id.clone());
        let task = cx
            .background_executor()
            .spawn(async move { futures::executor::block_on(service.resolve(&track)) });
        cx.spawn(async move |this, cx| {
            let Some(url) = task.await.ok().and_then(|meta| meta.artwork_url) else {
                return;
            };
            let _ = this.update(cx, |shell, cx| {
                shell.artwork.remember(provider, &id, &url);
                if let Some(r) = shell
                    .services
                    .catalog
                    .get_mut(&id)
                    .filter(|r| r.provider == provider && r.artwork_url.is_none())
                {
                    r.artwork_url = Some(url.clone());
                }
                shell.ensure_artwork(&url, cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Plays a search track: inserted right after the current track.
    pub(in crate::shell) fn play_remote(
        &mut self,
        id: &str,
        cx: &mut Context<Self>,
    ) {
        if !self.can_pick_tracks() {
            return;
        }
        let Some(track) = self.services.catalog.get(id).cloned() else {
            return;
        };
        let existing = self
            .queue
            .tracks()
            .iter()
            .position(|t| t.provider == track.provider && t.id == track.id);
        match existing {
            Some(i) => self.play_queue_index(i, cx),
            None => {
                self.queue.insert_next(track.track_ref());
                self.queue.advance();
                self.load_current(true, cx);
            }
        }
    }

    pub(in crate::shell) fn enqueue_remote(
        &mut self,
        id: &str,
        cx: &mut Context<Self>,
    ) {
        if let Some(track) = self.services.catalog.get(id).map(RemoteTrack::track_ref) {
            self.queue_tracks(vec![track], false, cx);
        }
    }
}
