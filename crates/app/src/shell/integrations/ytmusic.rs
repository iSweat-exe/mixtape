//! YouTube Music in the UI: fallback between services (with confirmation of
//! uncertain matches), Artist and Album pages, account library, Google sign-in.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::Arc;

use mixtape_core::{ProviderId, TrackRef};
use mixtape_provider::matching::{self, Candidate, Match};
use mixtape_provider_ytmusic::{AlbumPage, ArtistPage, Library, Song, YtMusic};
use mixtape_ui::components::{
    Banner, Button, ButtonSize, ButtonVariant, Cover, Tone, format_duration,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla, icons};

use crate::library::placeholder;
use crate::shell::search::RemoteTrack;
use crate::shell::{AppShell, Screen};

/// Score from which the SoundCloud equivalent of a track refused by YouTube is
/// played without asking (title and artist almost identical).
const CLOSE_MATCH: f32 = 0.8;

/// Content loaded in the background.
#[derive(Debug, Clone)]
pub enum View<T> {
    Loading,
    Ready(T),
    Failed(String),
}

/// Artist and Album pages, and the account library.
#[derive(Debug, Default)]
pub struct BrowseState {
    pub artist: Option<View<ArtistPage>>,
    pub album: Option<View<AlbumPage>>,
    pub library: Option<View<Library>>,
    /// Screen we came from, for the Back button.
    pub back: Vec<Screen>,
    generation: u64,
    pub signing_in: bool,
    /// Result of the last sign-in: (success, message).
    pub account_message: Option<(bool, String)>,
}

/// Where the rest of the queue comes from (e.g. "Up next · Random Access Memories").
#[derive(Debug, Clone)]
pub struct QueueContext {
    pub title: String,
    /// Page to reopen from the queue.
    pub open: Option<OpenTarget>,
}

#[derive(Debug, Clone)]
pub enum OpenTarget {
    Artist(String),
    Album(String),
    SpotifyPlaylist(String),
}

/// Uncertain match waiting for the user's decision.
#[derive(Debug, Clone)]
pub struct PendingMatch {
    pub original: TrackRef,
    pub options: Vec<(Candidate, f32)>,
    pub index: usize,
    pub autoplay: bool,
}

impl RemoteTrack {
    pub fn from_song(s: &Song) -> Self {
        let (monogram, color) = placeholder(&s.title, &s.video_id);
        Self {
            provider: ProviderId::YtMusic,
            id: s.video_id.clone(),
            title: s.title.clone(),
            artist: s.artist(),
            album: s.album.as_ref().map(|a| a.title.clone()),
            duration_ms: u64::from(s.duration_ms.unwrap_or(0)),
            artwork_url: s.thumbnail.clone(),
            monogram,
            color,
            playable: true,
            artist_id: s.artists.iter().find_map(|a| a.id.clone()),
            album_id: s.album.as_ref().map(|a| a.id.clone()),
            isrc: None,
        }
    }

    pub fn from_meta(
        track: &TrackRef,
        meta: &mixtape_core::TrackMeta,
    ) -> Self {
        let (monogram, color) = placeholder(&meta.title, &track.id);
        Self {
            provider: track.provider,
            id: track.id.clone(),
            title: meta.title.clone(),
            artist: meta.artists.join(", "),
            album: meta.album.clone(),
            duration_ms: u64::from(meta.duration_ms.unwrap_or(0)),
            artwork_url: meta.artwork_url.clone().or_else(|| track.artwork_url.clone()),
            monogram,
            color,
            playable: true,
            artist_id: None,
            album_id: None,
            isrc: meta.isrc.clone(),
        }
    }
}

/// Runs the login window in a subprocess and reads the cookies.
fn run_login(title: &str) -> Result<Option<mixtape_provider_ytmusic::Cookies>, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut child = Command::new(exe)
        .args(["--ytmusic-login", "--title", title])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut out = String::new();
    if let Some(mut stdout) = child.stdout.take() {
        let _ = stdout.read_to_string(&mut out);
    }
    let _ = child.wait();
    Ok(out
        .lines()
        .find_map(|l| l.strip_prefix(mixtape_provider_ytmusic::login::OUTPUT_PREFIX))
        .map(|c| mixtape_provider_ytmusic::Cookies(c.trim().to_owned()))
        .filter(mixtape_provider_ytmusic::Cookies::is_valid))
}

impl AppShell {
    pub(in crate::shell) fn catalog_songs(
        &mut self,
        songs: &[Song],
        cx: &mut Context<Self>,
    ) -> Vec<String> {
        let mut ids = Vec::with_capacity(songs.len());
        for s in songs {
            let track = RemoteTrack::from_song(s);
            if let Some(url) = track.artwork_url.clone() {
                self.ensure_artwork(&url, cx);
            }
            ids.push(track.id.clone());
            self.services.catalog.insert(track.id.clone(), track);
        }
        ids
    }

    /// Can this service's tracks be played directly?
    pub(in crate::shell) fn provider_usable(
        &self,
        provider: ProviderId,
    ) -> bool {
        match provider {
            ProviderId::YtMusic | ProviderId::Local => true,
            ProviderId::SoundCloud => self.services.soundcloud.is_configured(),
            // Premium account signed in to librespot; otherwise, fallback.
            ProviderId::Spotify => self.services.spotify.can_stream(),
            // Planned, not wired up yet: their tracks go through the fallback.
            ProviderId::AppleMusic | ProviderId::Deezer | ProviderId::Tidal => false,
        }
    }

    /// Plays a YouTube Music track (the track itself, or an equivalent of another).
    pub(in crate::shell) fn load_ytmusic(
        &mut self,
        video_id: String,
        generation: u64,
        autoplay: bool,
        cx: &mut Context<Self>,
    ) {
        let yt = self.services.ytmusic.clone();
        // YouTube sometimes refuses every stream (anti-bot, too many requests, SABR-only
        // streams): the same track on SoundCloud, if configured.
        let soundcloud = self
            .provider_usable(ProviderId::SoundCloud)
            .then(|| self.services.soundcloud.clone());
        let mut want = TrackRef::new(ProviderId::YtMusic, video_id.clone());
        if let Some(r) = self.services.catalog.get(&video_id) {
            want.title = Some(r.title.clone());
            want.artist = Some(r.artist.clone());
            want.duration_ms = u32::try_from(r.duration_ms).ok().filter(|d| *d > 0);
            want.isrc = r.isrc.clone();
        }
        self.resolve_and_load(generation, autoplay, cx, move || {
            let err = match yt.stream(&video_id) {
                Ok(source) => return Ok(source),
                Err(e) => e.to_string(),
            };
            let Some(sc) = soundcloud.filter(|_| want.title.is_some()) else {
                return Err(err);
            };
            // YouTube already refused: a very close match (title and artist, similar
            // duration) is better than nothing at all.
            let found =
                match futures::executor::block_on(matching::find_equivalent(sc.as_ref(), &want)) {
                    Ok(Match::Certain(c)) => Some(*c),
                    Ok(Match::Uncertain(options)) => options
                        .into_iter()
                        .next()
                        .filter(|(_, score)| *score >= CLOSE_MATCH)
                        .map(|(c, _)| c),
                    _ => None,
                };
            match found {
                Some(c) => c
                    .track
                    .id
                    .parse::<u64>()
                    .map_err(|_| err.clone())
                    .and_then(|id| sc.stream(id).map_err(|_| err.clone())),
                None => Err(err),
            }
        });
    }

    /// Fallback: the track cannot be played by its service, so look for its
    /// equivalent on YouTube Music.
    pub(in crate::shell) fn load_via_fallback(
        &mut self,
        track: TrackRef,
        generation: u64,
        autoplay: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(found) = self.services.matches.get(&track.to_string()).cloned() {
            self.load_ytmusic(found.id, generation, autoplay, cx);
            return;
        }
        if let Some(p) = &self.playback.player {
            p.stop();
        }
        self.playback.resolving = Some(generation);
        cx.notify();
        // Most complete metadata known (catalog) for the search.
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
        let yt = self.services.ytmusic.clone();
        let task = cx.background_executor().spawn(async move {
            matching::find_equivalent(yt.as_ref(), &want).await.map_err(|e| e.to_string())
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                if shell.playback.resolve_generation != generation {
                    return;
                }
                match result {
                    Ok(Match::Certain(c)) => {
                        shell.accept_match(&track, *c, generation, autoplay, cx)
                    }
                    Ok(Match::Uncertain(options)) => {
                        shell.playback.resolving = None;
                        shell.services.pending_match =
                            Some(PendingMatch { original: track, options, index: 0, autoplay });
                    }
                    Ok(Match::NotFound) => {
                        shell.playback.resolving = None;
                        shell.playback.playback_error = Some(t!("fallback-not-found"));
                    }
                    Err(e) => {
                        shell.playback.resolving = None;
                        shell.playback.playback_error = Some(e);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn accept_match(
        &mut self,
        original: &TrackRef,
        c: Candidate,
        generation: u64,
        autoplay: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.services.catalog.contains_key(&c.track.id) {
            let r = RemoteTrack::from_meta(&c.track, &c.meta);
            if let Some(url) = r.artwork_url.clone() {
                self.ensure_artwork(&url, cx);
            }
            self.services.catalog.insert(r.id.clone(), r);
        }
        self.services.matches.insert(original.to_string(), c.track.clone());
        self.load_ytmusic(c.track.id, generation, autoplay, cx);
    }

    /// The user's answer to an uncertain match.
    pub(in crate::shell) fn answer_match(
        &mut self,
        accept: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(pending) = self.services.pending_match.take() else {
            return;
        };
        let still_current = self.queue.current().is_some_and(|t| t.same_track(&pending.original));
        if accept && still_current {
            let (c, _) = pending.options[pending.index].clone();
            self.playback.resolve_generation += 1;
            let generation = self.playback.resolve_generation;
            self.accept_match(&pending.original, c, generation, pending.autoplay, cx);
        } else if !accept {
            self.next(cx);
        }
        cx.notify();
    }

    fn other_match(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if let Some(p) = &mut self.services.pending_match {
            p.index = (p.index + 1) % p.options.len();
            cx.notify();
        }
    }

    /// Confirmation banner for an uncertain match.
    pub(in crate::shell) fn match_banner(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let p = self.services.pending_match.as_ref()?;
        let (c, score) = &p.options[p.index];
        let original = format!(
            "{} — {}",
            p.original.title.as_deref().unwrap_or("?"),
            p.original.artist.as_deref().unwrap_or("?")
        );
        let candidate = format!(
            "{} — {} ({})",
            c.meta.title,
            c.meta.artists.join(", "),
            format_duration(u64::from(c.meta.duration_ms.unwrap_or(0)))
        );
        let banner = Banner::new(Tone::Warning, t!("fallback-uncertain-title"))
            .description(t!(
                "fallback-uncertain-body",
                original = original,
                service = crate::shell::player_bar::provider_name(p.original.provider),
                candidate = candidate,
                score = format!("{:.0}", score * 100.0)
            ))
            .action(
                Button::new("match-accept")
                    .label(t!("fallback-accept"))
                    .size(ButtonSize::Small)
                    .on_click(cx.listener(|this, _, _, cx| this.answer_match(true, cx))),
            );
        let more = p.options.len() > 1;
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(banner)
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .justify_end()
                        .when(more, |d| {
                            d.child(
                                Button::new("match-other")
                                    .label(t!(
                                        "fallback-other",
                                        index = p.index + 1,
                                        count = p.options.len()
                                    ))
                                    .size(ButtonSize::Small)
                                    .variant(ButtonVariant::Secondary)
                                    .on_click(cx.listener(|this, _, _, cx| this.other_match(cx))),
                            )
                        })
                        .child(
                            Button::new("match-skip")
                                .label(t!("fallback-skip"))
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Ghost)
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.answer_match(false, cx)),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }

    /// Service that actually plays the current track (YouTube Music after a fallback).
    pub(in crate::shell) fn playing_via(
        &self,
        track: &TrackRef,
    ) -> ProviderId {
        if self.services.matches.contains_key(&track.to_string()) {
            ProviderId::YtMusic
        } else {
            track.provider
        }
    }

    /// Replaces the rest of the queue with `ids` (catalog) and plays the `start`-th.
    pub(in crate::shell) fn play_collection(
        &mut self,
        ids: &[String],
        start: usize,
        context: Option<QueueContext>,
        cx: &mut Context<Self>,
    ) {
        if !self.can_pick_tracks() {
            return;
        }
        self.queue_context = context;
        let tracks: Vec<TrackRef> = ids
            .iter()
            .filter_map(|id| self.services.catalog.get(id))
            .map(RemoteTrack::track_ref)
            .collect();
        if tracks.is_empty() {
            return;
        }
        // Inserted right after the current track; shuffled if shuffle is on.
        self.queue.play_next_collection(tracks, start);
        self.load_current(true, cx);
    }

    pub(in crate::shell) fn open_artist(
        &mut self,
        id: String,
        cx: &mut Context<Self>,
    ) {
        self.browse.back.push(self.screen);
        self.browse.artist = Some(View::Loading);
        self.navigate(Screen::Artist, cx);
        self.browse.generation += 1;
        let generation = self.browse.generation;
        let yt = self.services.ytmusic.clone();
        let task = cx.background_executor().spawn(async move { yt.artist(&id) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                if shell.browse.generation != generation {
                    return;
                }
                shell.browse.artist = Some(match result {
                    Ok(page) => {
                        shell.catalog_songs(&page.songs, cx);
                        for a in &page.albums {
                            if let Some(u) = &a.thumbnail {
                                shell.ensure_artwork(u, cx);
                            }
                        }
                        if let Some(u) = &page.thumbnail {
                            shell.ensure_artwork(u, cx);
                        }
                        View::Ready(page)
                    }
                    Err(e) => View::Failed(e.to_string()),
                });
                cx.notify();
            });
        })
        .detach();
    }

    /// Album (`MPREb_…`) or playlist.
    pub(in crate::shell) fn open_album(
        &mut self,
        id: String,
        cx: &mut Context<Self>,
    ) {
        self.browse.back.push(self.screen);
        self.browse.album = Some(View::Loading);
        self.navigate(Screen::Album, cx);
        self.browse.generation += 1;
        let generation = self.browse.generation;
        let yt = self.services.ytmusic.clone();
        let task = cx.background_executor().spawn(async move { yt.album(&id) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                if shell.browse.generation != generation {
                    return;
                }
                shell.browse.album = Some(match result {
                    Ok(page) => {
                        shell.catalog_songs(&page.tracks, cx);
                        if let Some(u) = &page.thumbnail {
                            shell.ensure_artwork(u, cx);
                        }
                        View::Ready(page)
                    }
                    Err(e) => View::Failed(e.to_string()),
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::shell) fn go_back(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let screen = self.browse.back.pop().unwrap_or(Screen::Search);
        self.navigate(screen, cx);
    }

    /// Loads the account library (once, or again with `force`).
    pub(in crate::shell) fn load_library(
        &mut self,
        force: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.services.ytmusic.is_signed_in()
            || (!force && matches!(self.browse.library, Some(View::Ready(_) | View::Loading)))
        {
            return;
        }
        self.browse.library = Some(View::Loading);
        cx.notify();
        let yt = self.services.ytmusic.clone();
        let task = cx.background_executor().spawn(async move { yt.library() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.browse.library = Some(match result {
                    Ok(lib) => {
                        shell.catalog_songs(&lib.liked, cx);
                        for p in &lib.playlists {
                            if let Some(u) = &p.thumbnail {
                                shell.ensure_artwork(u, cx);
                            }
                        }
                        View::Ready(lib)
                    }
                    Err(mixtape_provider::Error::NotAuthenticated) => {
                        View::Failed(t!("ytm-session-expired"))
                    }
                    Err(e) => View::Failed(e.to_string()),
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::shell) fn sign_in_google(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if self.browse.signing_in {
            return;
        }
        self.browse.signing_in = true;
        self.browse.account_message = None;
        cx.notify();
        let title = t!("ytm-login-window");
        let task = cx.background_executor().spawn(async move { run_login(&title) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.browse.signing_in = false;
                shell.browse.account_message = Some(match result {
                    Ok(Some(cookies)) => {
                        match super::credentials::store_ytmusic_cookies(Some(&cookies)) {
                            Ok(()) => {
                                shell.services.ytmusic = Arc::new(YtMusic::new(Some(cookies)));
                                shell.browse.library = None;
                                shell.load_library(true, cx);
                                (true, t!("ytm-signed-in"))
                            }
                            Err(e) => (false, e),
                        }
                    }
                    Ok(None) => (false, t!("ytm-sign-in-cancelled")),
                    Err(e) => (false, e),
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::shell) fn sign_out_google(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let result = super::credentials::store_ytmusic_cookies(None);
        self.services.ytmusic = Arc::new(YtMusic::new(None));
        self.browse.library = None;
        self.browse.account_message = Some(match result {
            Ok(()) => (true, t!("ytm-signed-out")),
            Err(e) => (false, e),
        });
        cx.notify();
    }

    /// YouTube Music card in the settings (Accounts tab).
    pub(in crate::shell) fn ytmusic_account_card(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let signed_in = self.services.ytmusic.is_signed_in();
        let status = if signed_in {
            mixtape_ui::components::Badge::new(t!("ytm-status-signed-in"))
                .tone(Tone::Success)
                .dot()
        } else {
            mixtape_ui::components::Badge::new(t!("ytm-status-anonymous"))
        };
        let note = |text: String| {
            div().text_size(px(12.0)).text_color(c.text_secondary.hsla()).child(text)
        };
        let action = if signed_in {
            Button::new("ytm-sign-out")
                .label(t!("ytm-sign-out"))
                .variant(ButtonVariant::Secondary)
                .on_click(cx.listener(|this, _, _, cx| this.sign_out_google(cx)))
        } else {
            Button::new("ytm-sign-in")
                .label(t!("ytm-sign-in"))
                .loading(self.browse.signing_in)
                .on_click(cx.listener(|this, _, _, cx| this.sign_in_google(cx)))
        };
        div()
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
                    .child(icons::service_icon(ProviderId::YtMusic))
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("YouTube Music"),
                    )
                    .child(div().flex_1())
                    .child(status),
            )
            .child(note(t!("ytm-account-note")))
            .child(note(if self.services.yt_dlp {
                t!("ytm-ytdlp-found")
            } else {
                t!("ytm-ytdlp-missing")
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(action)
                    .when(
                        !self.services.yt_dlp && mixtape_provider_ytmusic::ytdlp::can_install(),
                        |d| {
                            d.child(
                                Button::new("ytm-ytdlp-install")
                                    .label(t!("ytm-ytdlp-install"))
                                    .variant(ButtonVariant::Secondary)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.offer_ytdlp_install(window, cx)
                                    })),
                            )
                        },
                    )
                    .children(self.browse.account_message.clone().map(|(ok, text)| {
                        div()
                            .text_size(px(13.0))
                            .text_color(if ok { c.success.hsla() } else { c.danger.hsla() })
                            .child(text)
                    })),
            )
    }

    /// Album, playlist or artist card (grids).
    #[allow(clippy::too_many_arguments)]
    pub(in crate::shell) fn collection_card(
        &self,
        id: impl Into<ElementId>,
        title: &str,
        subtitle: &str,
        image: Option<&str>,
        round: bool,
        cell: f32,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let side = (cell - 24.0).max(40.0);
        let (monogram, color) = placeholder(title, title);
        let hover = c.text_primary.alpha(0.05);
        let image = image.and_then(|u| self.artwork.lookup(u));
        div()
            .id(id)
            .flex()
            .flex_col()
            .gap(px(10.0))
            .w(px(cell))
            .p(px(12.0))
            .rounded(px(12.0))
            .bg(c.surface_raised.alpha(0.72))
            .border_1()
            .border_color(c.text_primary.alpha(0.06))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
            .child(
                Cover::new(monogram, color)
                    .size(px(side))
                    .radius(px(if round { side / 2.0 } else { 8.0 }))
                    .image(image),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .when(round, |d| d.items_center())
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .when(round, |d| d.text_center())
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title.to_owned()),
                    )
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .when(round, |d| d.text_center())
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(subtitle.to_owned()),
                    ),
            )
            .into_any_element()
    }

    pub(in crate::shell) fn back_button(
        &self,
        cx: &mut Context<Self>,
    ) -> Button {
        Button::new("browse-back")
            .label(t!("browse-back"))
            .size(ButtonSize::Small)
            .variant(ButtonVariant::Ghost)
            .on_click(cx.listener(|this, _, _, cx| this.go_back(cx)))
    }

    pub(in crate::shell) fn view_state<T>(
        &self,
        view: Option<&View<T>>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let theme = cx.theme();
        match view {
            Some(View::Ready(_)) => None,
            Some(View::Failed(e)) => Some(
                Banner::new(Tone::Danger, t!("browse-error"))
                    .description(e.clone())
                    .into_any_element(),
            ),
            _ => Some(
                div()
                    .text_size(px(13.0))
                    .text_color(theme.colors.text_secondary.hsla())
                    .child(t!("search-loading"))
                    .into_any_element(),
            ),
        }
    }

    /// Common header of the Artist and Album pages.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::shell) fn page_header(
        &self,
        provider: ProviderId,
        kicker: String,
        title: &str,
        meta: String,
        image: Option<&str>,
        round: bool,
        play: Option<(Vec<String>, QueueContext)>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let (monogram, color) = placeholder(title, title);
        div()
            .flex()
            .items_end()
            .gap(px(24.0))
            .child(
                Cover::new(monogram, color)
                    .size(px(180.0))
                    .radius(px(if round { 90.0 } else { 12.0 }))
                    .image(image.and_then(|u| self.artwork.lookup(u))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.text_secondary.hsla())
                            .child(icons::service_icon_sized(provider, 12.0))
                            .child(kicker.to_uppercase()),
                    )
                    .child(
                        div()
                            .text_size(px(40.0))
                            .font_weight(FontWeight::BOLD)
                            .line_clamp(2)
                            .child(title.to_owned()),
                    )
                    .child(
                        div().text_size(px(13.0)).text_color(c.text_secondary.hsla()).child(meta),
                    )
                    .children(play.filter(|(ids, _)| !ids.is_empty()).map(|(ids, context)| {
                        div().pt(px(8.0)).child(
                            Button::new("browse-play")
                                .label(t!("browse-play-all"))
                                .icon(IconName::Play)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.play_collection(&ids, 0, Some(context.clone()), cx)
                                })),
                        )
                    })),
            )
    }

    pub(in crate::shell) fn section_title(text: String) -> Div {
        div().text_size(px(18.0)).font_weight(FontWeight::SEMIBOLD).child(text)
    }

    pub(in crate::shell) fn artist_page(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut page =
            div().flex().flex_col().gap(px(24.0)).child(div().child(self.back_button(cx)));
        if let Some(state) = self.view_state(self.browse.artist.as_ref(), cx) {
            return page.child(state);
        }
        let Some(View::Ready(artist)) = &self.browse.artist else {
            return page;
        };
        let ids: Vec<String> = artist.songs.iter().map(|s| s.video_id.clone()).collect();
        page = page.child(self.page_header(
            ProviderId::YtMusic,
            t!("browse-artist"),
            &artist.name,
            t!("browse-artist-meta", songs = artist.songs.len(), albums = artist.albums.len()),
            artist.thumbnail.as_deref(),
            true,
            Some((
                ids.clone(),
                QueueContext {
                    title: artist.name.clone(),
                    open: Some(OpenTarget::Artist(artist.id.clone())),
                },
            )),
            cx,
        ));
        if !ids.is_empty() {
            let rows: Vec<AnyElement> = ids
                .iter()
                .enumerate()
                .filter_map(|(i, id)| self.services.catalog.get(id).map(|t| (i, t.clone())))
                .map(|(i, t)| self.result_row(i, &t, cx).into_any_element())
                .collect();
            page = page.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(Self::section_title(t!("browse-top-songs")).mb(px(6.0)))
                    .children(rows),
            );
        }
        if !artist.albums.is_empty() {
            let (cols, cell) = crate::shell::home::auto_fill(self.main_width, 180.0, 16.0);
            let cards: Vec<AnyElement> = artist
                .albums
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    let id = a.id.clone();
                    self.collection_card(
                        ("artist-album", i),
                        &a.title,
                        a.year.as_deref().unwrap_or(&a.artist),
                        a.thumbnail.as_deref(),
                        false,
                        cell,
                        move |this, cx| this.open_album(id.clone(), cx),
                        cx,
                    )
                })
                .collect();
            page = page.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(Self::section_title(t!("search-albums")))
                    .child(div().grid().grid_cols(cols as u16).gap(px(16.0)).children(cards)),
            );
        }
        page
    }

    pub(in crate::shell) fn album_page(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut page =
            div().flex().flex_col().gap(px(24.0)).child(div().child(self.back_button(cx)));
        if let Some(state) = self.view_state(self.browse.album.as_ref(), cx) {
            return page.child(state);
        }
        let Some(View::Ready(album)) = &self.browse.album else {
            return page;
        };
        let ids: Vec<String> = album.tracks.iter().map(|s| s.video_id.clone()).collect();
        let total: u64 = album.tracks.iter().map(|s| u64::from(s.duration_ms.unwrap_or(0))).sum();
        let is_album = album.id.starts_with("MPRE");
        let album_context = QueueContext {
            title: album.title.clone(),
            open: Some(OpenTarget::Album(album.id.clone())),
        };
        let mut meta = vec![album.artist.clone()];
        meta.extend(album.year.clone());
        meta.push(t!("browse-album-meta", count = ids.len(), duration = format_duration(total)));
        page = page.child(self.page_header(
            ProviderId::YtMusic,
            if is_album { t!("browse-album") } else { t!("browse-playlist") },
            &album.title,
            meta.into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "),
            album.thumbnail.as_deref(),
            false,
            Some((ids.clone(), album_context.clone())),
            cx,
        ));
        let theme = cx.theme();
        let secondary = theme.colors.text_secondary.hsla();
        let rows: Vec<AnyElement> = ids
            .iter()
            .enumerate()
            .filter_map(|(i, id)| self.services.catalog.get(id).map(|t| (i, t.clone())))
            .map(|(i, t)| {
                let all = ids.clone();
                let context = album_context.clone();
                div()
                    .id(("album-row", i))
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
                    // Clicking the number: plays the album from this track.
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.play_collection(&all, i, Some(context.clone()), cx)
                    }))
                    .into_any_element()
            })
            .collect();
        page.child(div().flex().flex_col().gap(px(2.0)).children(rows))
    }
}
