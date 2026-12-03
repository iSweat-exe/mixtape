//! Spotify in the UI: account (settings), library (playlists and liked tracks),
//! playlist page, and playback via librespot, falling back to YouTube Music when
//! that is not possible.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mixtape_core::{ProviderId, TrackRef};
use mixtape_provider::Error;
use mixtape_provider_spotify::{PlaybackStatus, Playlist, PlaylistPage, Product, Spotify, Track};
use mixtape_ui::components::{
    Badge, Banner, Button, ButtonSize, ButtonVariant, EmptyState, TextField, Tone, format_duration,
};
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, InputState, ToHsla, icons};

use crate::library::placeholder;
use crate::settings::{Settings, SpotifyMode};
use crate::shell::integrations::credentials;
use crate::shell::search::RemoteTrack;
use crate::shell::ytmusic::{OpenTarget, QueueContext, View};
use crate::shell::{AppShell, Screen};

/// Account library: playlists and liked tracks (catalog IDs).
#[derive(Debug, Clone)]
pub struct SpotifyLibrary {
    pub playlists: Vec<Playlist>,
    pub liked: Vec<String>,
}

pub struct SpotifyState {
    pub client_id: Entity<InputState>,
    pub library: Option<View<SpotifyLibrary>>,
    pub playlist: Option<View<PlaylistPage>>,
    /// Sign-in in progress (cancellation flag).
    pub signing_in: Option<Arc<AtomicBool>>,
    /// Result of the last account action: (success, message).
    pub account_message: Option<(bool, String)>,
    generation: u64,
}

impl std::fmt::Debug for SpotifyState {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("SpotifyState")
            .field("signing_in", &self.signing_in.is_some())
            .finish_non_exhaustive()
    }
}

impl SpotifyState {
    pub fn new(
        settings: &Settings,
        window: &mut Window,
        cx: &mut Context<AppShell>,
    ) -> Self {
        let value = settings.spotify.client_id.clone();
        let client_id = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t!("sp-client-id-placeholder"))
                .default_value(value)
        });
        Self {
            client_id,
            library: None,
            playlist: None,
            signing_in: None,
            account_message: None,
            generation: 0,
        }
    }
}

/// Provider built from the settings and the keystore.
pub fn provider(settings: &Settings) -> Arc<Spotify> {
    Arc::new(Spotify::new(credentials::spotify_config(settings)))
}

impl RemoteTrack {
    pub fn from_spotify(t: &Track) -> Self {
        let (monogram, color) = placeholder(&t.title, &t.id);
        Self {
            provider: ProviderId::Spotify,
            id: t.id.clone(),
            title: t.title.clone(),
            artist: t.artists.join(", "),
            album: t.album.clone(),
            duration_ms: u64::from(t.duration_ms),
            artwork_url: t.artwork_url.clone(),
            monogram,
            color,
            playable: t.playable,
            artist_id: None,
            album_id: None,
            isrc: t.isrc.clone(),
        }
    }
}

fn playback_message(status: &PlaybackStatus) -> Option<(bool, String)> {
    match status {
        PlaybackStatus::Ready => None,
        PlaybackStatus::PremiumRequired => Some((false, t!("sp-premium-required"))),
        PlaybackStatus::Unavailable => Some((false, t!("sp-playback-unavailable"))),
        PlaybackStatus::Failed(e) => Some((false, t!("sp-playback-failed", error = e.clone()))),
    }
}

impl AppShell {
    pub(in crate::shell) fn catalog_spotify(
        &mut self,
        tracks: &[Track],
        cx: &mut Context<Self>,
    ) -> Vec<String> {
        let mut ids = Vec::with_capacity(tracks.len());
        for t in tracks {
            let track = RemoteTrack::from_spotify(t);
            if let Some(url) = track.artwork_url.clone() {
                self.ensure_artwork(&url, cx);
            }
            ids.push(track.id.clone());
            self.services.catalog.insert(track.id.clone(), track);
        }
        ids
    }

    /// Checks the account and opens the playback session, in the background.
    pub(in crate::shell) fn check_spotify(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if !self.services.spotify.is_connected() && !self.services.spotify.has_playback() {
            return;
        }
        let spotify = self.services.spotify.clone();
        let task = cx.background_executor().spawn(async move {
            // Unofficial login: no Web API, so there is no account to check.
            let account = if spotify.is_connected() { spotify.account().map(drop) } else { Ok(()) };
            spotify.warm_up();
            account
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                if let Err(e) = result {
                    shell.services.spotify_state.account_message = Some((
                        false,
                        match e {
                            Error::NotAuthenticated => t!("sp-session-expired"),
                            e => e.to_string(),
                        },
                    ));
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Plays a Spotify track with librespot; otherwise (free account, playback
    /// unavailable), falls back to YouTube Music.
    pub(in crate::shell) fn load_spotify(
        &mut self,
        track: TrackRef,
        generation: u64,
        autoplay: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(player) = self.playback.player.clone() else {
            return;
        };
        if !self.services.spotify.can_stream() {
            self.load_via_fallback(track, generation, autoplay, cx);
            return;
        }
        player.stop();
        self.playback.resolving = Some(generation);
        cx.notify();
        let spotify = self.services.spotify.clone();
        let id = track.id.clone();
        let task = cx.background_executor().spawn(async move {
            spotify
                .stream(&id)
                .map(|s| crate::shell::playback::to_spec(s).map_err(Error::Other))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                if shell.playback.resolve_generation != generation {
                    return;
                }
                shell.playback.resolving = None;
                match result {
                    Ok(Ok(spec)) => {
                        shell.playback.current_load =
                            player.load_hinted(spec, !autoplay, shell.duration_hint());
                    }
                    Ok(Err(e)) => shell.playback.playback_error = Some(e.to_string()),
                    // Spotify refuses playback (free account) or cannot find the
                    // file: replay the track elsewhere.
                    Err(Error::PremiumRequired | Error::NotFound(_)) => {
                        shell.load_via_fallback(track, generation, autoplay, cx);
                    }
                    Err(e) => shell.playback.playback_error = Some(format!("Spotify: {e}")),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::shell) fn load_spotify_library(
        &mut self,
        force: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.services.spotify.is_connected()
            || (!force
                && matches!(
                    self.services.spotify_state.library,
                    Some(View::Ready(_) | View::Loading)
                ))
        {
            return;
        }
        self.services.spotify_state.library = Some(View::Loading);
        cx.notify();
        let spotify = self.services.spotify.clone();
        let task = cx
            .background_executor()
            .spawn(async move { Ok::<_, Error>((spotify.playlists()?, spotify.liked()?)) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.services.spotify_state.library = Some(match result {
                    Ok((playlists, liked)) => {
                        for u in playlists.iter().filter_map(|p| p.image.as_ref()) {
                            shell.ensure_artwork(u, cx);
                        }
                        let liked = shell.catalog_spotify(&liked, cx);
                        View::Ready(SpotifyLibrary { playlists, liked })
                    }
                    Err(Error::NotAuthenticated) => View::Failed(t!("sp-session-expired")),
                    Err(e) => View::Failed(e.to_string()),
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::shell) fn open_spotify_playlist(
        &mut self,
        id: String,
        cx: &mut Context<Self>,
    ) {
        self.browse.back.push(self.screen);
        self.services.spotify_state.playlist = Some(View::Loading);
        self.navigate(Screen::SpotifyPlaylist, cx);
        self.services.spotify_state.generation += 1;
        let generation = self.services.spotify_state.generation;
        let spotify = self.services.spotify.clone();
        let task = cx.background_executor().spawn(async move { spotify.playlist(&id) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                if shell.services.spotify_state.generation != generation {
                    return;
                }
                shell.services.spotify_state.playlist = Some(match result {
                    Ok(page) => {
                        shell.catalog_spotify(&page.tracks, cx);
                        if let Some(u) = &page.playlist.image {
                            shell.ensure_artwork(u, cx);
                        }
                        View::Ready(page)
                    }
                    Err(Error::NotAuthenticated) => View::Failed(t!("sp-session-expired")),
                    Err(e) => View::Failed(e.to_string()),
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::shell) fn sign_in_spotify(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if self.services.spotify_state.signing_in.is_some() {
            return;
        }
        if self.settings.spotify.mode == SpotifyMode::Unofficial {
            self.sign_in_spotify_unofficial(cx);
            return;
        }
        let client_id = self.services.spotify_state.client_id.read(cx).value().trim().to_owned();
        if client_id.is_empty() {
            self.services.spotify_state.account_message = Some((false, t!("sp-client-id-missing")));
            cx.notify();
            return;
        }
        self.settings.spotify.client_id = client_id.clone();
        if let Err(e) = self.settings.save() {
            self.services.spotify_state.account_message = Some((false, e));
            cx.notify();
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.services.spotify_state.signing_in = Some(cancel.clone());
        self.services.spotify_state.account_message = Some((true, t!("sp-signing-in")));
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { mixtape_provider_spotify::login(&client_id, &cancel) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                let cancelled = shell
                    .services
                    .spotify_state
                    .signing_in
                    .take()
                    .is_some_and(|c| c.load(Ordering::Relaxed));
                shell.services.spotify_state.account_message = Some(match result {
                    Ok(outcome) => match credentials::store_spotify_secrets(Some(&outcome.secrets))
                    {
                        Ok(()) => {
                            shell.services.spotify = provider(&shell.settings);
                            shell.services.spotify_state.library = None;
                            shell.load_spotify_library(true, cx);
                            shell.check_spotify(cx);
                            playback_message(&outcome.playback).unwrap_or_else(|| {
                                (true, t!("sp-signed-in", name = outcome.account.name.clone()))
                            })
                        }
                        Err(e) => (false, e),
                    },
                    Err(_) if cancelled => (false, t!("sp-sign-in-cancelled")),
                    Err(e) => (false, e.to_string()),
                });
                cx.notify();
            });
        })
        .detach();
    }

    /// Unofficial login: librespot only, no Client ID. Playback (Premium) only;
    /// no playlists or liked tracks.
    fn sign_in_spotify_unofficial(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if let Err(e) = self.settings.save() {
            self.services.spotify_state.account_message = Some((false, e));
            cx.notify();
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.services.spotify_state.signing_in = Some(cancel.clone());
        self.services.spotify_state.account_message = Some((true, t!("sp-signing-in-unofficial")));
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { mixtape_provider_spotify::login_playback(&cancel) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                let cancelled = shell
                    .services
                    .spotify_state
                    .signing_in
                    .take()
                    .is_some_and(|c| c.load(Ordering::Relaxed));
                shell.services.spotify_state.account_message = Some(match result {
                    Ok(outcome) => {
                        let secrets = mixtape_provider_spotify::Secrets {
                            web_refresh: String::new(),
                            playback: outcome.credentials.clone(),
                        };
                        match credentials::store_spotify_secrets(Some(&secrets)) {
                            Ok(()) => {
                                shell.services.spotify = provider(&shell.settings);
                                shell.services.spotify_state.library = None;
                                shell.check_spotify(cx);
                                playback_message(&outcome.playback)
                                    .unwrap_or_else(|| (true, t!("sp-signed-in-unofficial")))
                            }
                            Err(e) => (false, e),
                        }
                    }
                    Err(_) if cancelled => (false, t!("sp-sign-in-cancelled")),
                    Err(e) => (false, e.to_string()),
                });
                cx.notify();
            });
        })
        .detach();
    }

    /// Chooses the sign-in mode (before signing in).
    fn set_spotify_mode(
        &mut self,
        mode: SpotifyMode,
        cx: &mut Context<Self>,
    ) {
        if self.settings.spotify.mode != mode {
            self.settings.spotify.mode = mode;
            self.persist_settings();
        }
        self.services.spotify_state.account_message = None;
        cx.notify();
    }

    fn cancel_spotify_sign_in(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if let Some(c) = &self.services.spotify_state.signing_in {
            c.store(true, Ordering::Relaxed);
        }
        cx.notify();
    }

    fn sign_out_spotify(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let result = credentials::store_spotify_secrets(None);
        self.services.spotify = Arc::new(Spotify::disconnected());
        self.services.spotify_state.library = None;
        self.services.spotify_state.playlist = None;
        self.services.spotify_state.account_message = Some(match result {
            Ok(()) => (true, t!("sp-signed-out")),
            Err(e) => (false, e),
        });
        cx.notify();
    }

    /// Spotify card in the settings (Accounts tab).
    pub(in crate::shell) fn spotify_account_card(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        // Connected: Web API (official) or read-only (unofficial).
        let connected =
            self.services.spotify.is_connected() || self.services.spotify.has_playback();
        let mode = self.settings.spotify.mode;
        let account = self.services.spotify.cached_account();
        let playback = self.services.spotify.playback_status();
        let status = match (&account, &playback) {
            (_, _) if !connected => Badge::new(t!("sp-status-off")),
            (_, PlaybackStatus::Ready) => {
                Badge::new(t!("sp-status-premium")).tone(Tone::Success).dot()
            }
            (Some(a), _) if a.product == Product::Free => {
                Badge::new(t!("sp-status-free")).tone(Tone::Warning).dot()
            }
            _ => Badge::new(t!("sp-status-web-only")).tone(Tone::Warning).dot(),
        };
        let note = |text: String| {
            div().text_size(px(12.0)).text_color(c.text_secondary.hsla()).child(text)
        };
        let label = |text: String| {
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.text_primary.hsla())
                .child(text)
        };
        let signing_in = self.services.spotify_state.signing_in.is_some();

        let mut card = div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .p(px(20.0))
            .rounded(px(theme.shape.radius_md))
            .bg(c.surface_raised.alpha(theme.background.glass))
            .border_1()
            .border_color(c.text_primary.alpha(0.06))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(icons::service_icon(ProviderId::Spotify))
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Spotify"),
                    )
                    .child(div().flex_1())
                    .child(status),
            );

        if connected {
            if let Some(a) = &account {
                card = card.child(note(t!("sp-connected-as", name = a.name.clone())));
            } else {
                card = card.child(note(t!("sp-connected-playback")));
            }
            if mode == SpotifyMode::Unofficial {
                card = card.child(
                    Banner::new(Tone::Warning, t!("sp-unofficial-title"))
                        .description(t!("sp-unofficial-body")),
                );
            }
            // Free account: clear message, playback goes through YouTube Music.
            if playback == PlaybackStatus::PremiumRequired
                || account.as_ref().is_some_and(|a| a.product == Product::Free)
            {
                card = card.child(
                    Banner::new(Tone::Warning, t!("sp-free-title")).description(t!("sp-free-body")),
                );
            } else if let PlaybackStatus::Failed(e) = &playback {
                card = card.child(
                    Banner::new(Tone::Danger, t!("sp-playback-error-title")).description(e.clone()),
                );
            }
        } else {
            let mode_button = |id: &'static str, text: String, value: SpotifyMode| {
                Button::new(id)
                    .label(text)
                    .size(ButtonSize::Small)
                    .variant(if mode == value {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.set_spotify_mode(value, cx)))
            };
            card = card.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.0))
                    .child(mode_button(
                        "sp-mode-official",
                        t!("sp-mode-official"),
                        SpotifyMode::Official,
                    ))
                    .child(mode_button(
                        "sp-mode-unofficial",
                        t!("sp-mode-unofficial"),
                        SpotifyMode::Unofficial,
                    )),
            );
            card = match mode {
                SpotifyMode::Official => card
                    .child(note(t!("sp-account-note")))
                    .child(label(t!("sp-client-id")))
                    .child(TextField::new(&self.services.spotify_state.client_id))
                    .child(note(t!(
                        "sp-redirect-note",
                        uri = mixtape_provider_spotify::redirect_uri()
                    ))),
                SpotifyMode::Unofficial => card
                    .child(
                        Banner::new(Tone::Warning, t!("sp-unofficial-title"))
                            .description(t!("sp-unofficial-body")),
                    )
                    .child(note(t!("sp-unofficial-note"))),
            };
        }

        let action = if connected {
            Button::new("sp-sign-out")
                .label(t!("sp-sign-out"))
                .variant(ButtonVariant::Secondary)
                .on_click(cx.listener(|this, _, _, cx| this.sign_out_spotify(cx)))
        } else if signing_in {
            Button::new("sp-cancel")
                .label(t!("sp-cancel"))
                .variant(ButtonVariant::Secondary)
                .on_click(cx.listener(|this, _, _, cx| this.cancel_spotify_sign_in(cx)))
        } else {
            Button::new("sp-sign-in")
                .label(t!("sp-sign-in"))
                .on_click(cx.listener(|this, _, _, cx| this.sign_in_spotify(cx)))
        };
        card.child(div().flex().items_center().gap(px(12.0)).child(action).children(
            self.services.spotify_state.account_message.clone().map(|(ok, text)| {
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(13.0))
                    .text_color(if ok { c.success.hsla() } else { c.danger.hsla() })
                    .child(text)
            }),
        ))
    }

    pub(in crate::shell) fn spotify_playlist_page(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut page =
            div().flex().flex_col().gap(px(24.0)).child(div().child(self.back_button(cx)));
        if let Some(state) = self.view_state(self.services.spotify_state.playlist.as_ref(), cx) {
            return page.child(state);
        }
        let Some(View::Ready(p)) = &self.services.spotify_state.playlist else {
            return page;
        };
        let ids: Vec<String> = p.tracks.iter().map(|t| t.id.clone()).collect();
        let total: u64 = p.tracks.iter().map(|t| u64::from(t.duration_ms)).sum();
        let context = QueueContext {
            title: p.playlist.title.clone(),
            open: Some(OpenTarget::SpotifyPlaylist(p.playlist.id.clone())),
        };
        let mut meta = vec![p.playlist.owner.clone()];
        meta.push(t!("browse-album-meta", count = ids.len(), duration = format_duration(total)));
        page = page.child(self.page_header(
            ProviderId::Spotify,
            t!("browse-playlist"),
            &p.playlist.title,
            meta.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "),
            p.playlist.image.as_deref(),
            false,
            Some((ids.clone(), context.clone())),
            cx,
        ));
        if let Some(d) = &p.description {
            let theme = cx.theme();
            page = page.child(
                div()
                    .max_w(px(720.0))
                    .text_size(px(13.0))
                    .text_color(theme.colors.text_secondary.hsla())
                    .child(d.clone()),
            );
        }
        if ids.is_empty() {
            return page.child(
                div().flex().justify_center().pt(px(8.0)).child(
                    EmptyState::new(IconName::Library, t!("sp-playlist-empty-title"))
                        .body(t!("sp-playlist-empty-body")),
                ),
            );
        }
        let theme = cx.theme();
        let secondary = theme.colors.text_secondary.hsla();
        let rows: Vec<AnyElement> = ids
            .iter()
            .enumerate()
            .filter_map(|(i, id)| self.services.catalog.get(id).map(|t| (i, t.clone())))
            .map(|(i, t)| {
                let all = ids.clone();
                let context = context.clone();
                div()
                    .id(("sp-playlist-row", i))
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .child(
                        div()
                            .w(px(28.0))
                            .flex_none()
                            .text_size(px(13.0))
                            .text_color(secondary)
                            .child(format!("{}", i + 1)),
                    )
                    .child(div().flex_1().min_w_0().child(self.result_row(i, &t, cx)))
                    // Clicking the number: plays the playlist from this track.
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.play_collection(&all, i, Some(context.clone()), cx)
                    }))
                    .into_any_element()
            })
            .collect();
        page.child(div().flex().flex_col().gap(px(2.0)).children(rows))
    }
}
