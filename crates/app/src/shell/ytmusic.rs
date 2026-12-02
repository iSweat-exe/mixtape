//! YouTube Music dans l'interface : repli entre services (avec confirmation des
//! correspondances incertaines), pages Artiste et Album, bibliothèque du compte,
//! connexion Google.

use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::Arc;

use mixtape_core::{ProviderId, TrackRef};
use mixtape_provider::matching::{self, Candidate, Match};
use mixtape_ui::components::{
    Banner, Button, ButtonSize, ButtonVariant, Cover, Tone, format_duration,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla, icons};
use mixtape_ytmusic::{AlbumPage, ArtistPage, Library, Song, YtMusic};

use super::search::RemoteTrack;
use super::{AppShell, Screen};
use crate::library::placeholder;

/// Score à partir duquel l'équivalent SoundCloud d'un titre refusé par
/// YouTube est joué sans demander (titre et artiste presque identiques).
const CLOSE_MATCH: f32 = 0.8;

/// Contenu chargé en arrière-plan.
#[derive(Debug, Clone)]
pub enum View<T> {
    Loading,
    Ready(T),
    Failed(String),
}

/// Pages Artiste et Album, et bibliothèque du compte.
#[derive(Debug, Default)]
pub struct BrowseState {
    pub artist: Option<View<ArtistPage>>,
    pub album: Option<View<AlbumPage>>,
    pub library: Option<View<Library>>,
    /// Écran d'où l'on vient, pour le bouton Retour.
    pub back: Vec<Screen>,
    generation: u64,
    pub signing_in: bool,
    /// Résultat de la dernière connexion : (réussie, message).
    pub account_message: Option<(bool, String)>,
}

/// D'où vient la suite de la file (« Ensuite · Random Access Memories »).
#[derive(Debug, Clone)]
pub struct QueueContext {
    pub title: String,
    /// Page à rouvrir depuis la file.
    pub open: Option<OpenTarget>,
}

#[derive(Debug, Clone)]
pub enum OpenTarget {
    Artist(String),
    Album(String),
    SpotifyPlaylist(String),
}

/// Correspondance incertaine qui attend l'avis de l'utilisateur.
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

    pub fn from_meta(track: &TrackRef, meta: &mixtape_core::TrackMeta) -> Self {
        let (monogram, color) = placeholder(&meta.title, &track.id);
        Self {
            provider: track.provider,
            id: track.id.clone(),
            title: meta.title.clone(),
            artist: meta.artists.join(", "),
            album: meta.album.clone(),
            duration_ms: u64::from(meta.duration_ms.unwrap_or(0)),
            artwork_url: meta
                .artwork_url
                .clone()
                .or_else(|| track.artwork_url.clone()),
            monogram,
            color,
            playable: true,
            artist_id: None,
            album_id: None,
            isrc: meta.isrc.clone(),
        }
    }
}

/// Lance la fenêtre de connexion dans un sous-processus et lit les cookies.
fn run_login(title: &str) -> Result<Option<mixtape_ytmusic::Cookies>, String> {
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
        .find_map(|l| l.strip_prefix(mixtape_ytmusic::login::OUTPUT_PREFIX))
        .map(|c| mixtape_ytmusic::Cookies(c.trim().to_owned()))
        .filter(mixtape_ytmusic::Cookies::is_valid))
}

impl AppShell {
    pub(super) fn catalog_songs(&mut self, songs: &[Song], cx: &mut Context<Self>) -> Vec<String> {
        let mut ids = Vec::with_capacity(songs.len());
        for s in songs {
            let track = RemoteTrack::from_song(s);
            if let Some(url) = track.artwork_url.clone() {
                self.ensure_artwork(&url, cx);
            }
            ids.push(track.id.clone());
            self.catalog.insert(track.id.clone(), track);
        }
        ids
    }

    // ------------------------------------------------------------ Lecture

    /// Peut-on lire directement les pistes de ce service ?
    pub(super) fn provider_usable(&self, provider: ProviderId) -> bool {
        match provider {
            ProviderId::YtMusic | ProviderId::Local => true,
            ProviderId::SoundCloud => self.soundcloud.is_configured(),
            // Compte Premium connecté à librespot ; sinon, repli.
            ProviderId::Spotify => self.spotify.can_stream(),
            // Prévus, pas encore branchés : leurs pistes passent par le repli.
            ProviderId::AppleMusic | ProviderId::Deezer | ProviderId::Tidal => false,
        }
    }

    /// Joue une piste YouTube Music (piste elle-même, ou équivalent d'une autre).
    pub(super) fn load_ytmusic(
        &mut self,
        video_id: String,
        generation: u64,
        autoplay: bool,
        cx: &mut Context<Self>,
    ) {
        let yt = self.ytmusic.clone();
        // YouTube refuse parfois tout flux (anti-robot, trop de requêtes, flux
        // « SABR » seulement) : même titre sur SoundCloud, s'il est configuré.
        let soundcloud = self
            .provider_usable(ProviderId::SoundCloud)
            .then(|| self.soundcloud.clone());
        let mut want = TrackRef::new(ProviderId::YtMusic, video_id.clone());
        if let Some(r) = self.catalog.get(&video_id) {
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
            // YouTube a déjà refusé : une correspondance très proche (titre et
            // artiste, durée voisine) vaut mieux que rien du tout.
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

    /// Repli : piste injouable chez son service, on cherche son équivalent sur YouTube Music.
    pub(super) fn load_via_fallback(
        &mut self,
        track: TrackRef,
        generation: u64,
        autoplay: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(found) = self.matches.get(&track.to_string()).cloned() {
            self.load_ytmusic(found.id, generation, autoplay, cx);
            return;
        }
        if let Some(p) = &self.player {
            p.stop();
        }
        self.resolving = Some(generation);
        cx.notify();
        // Métadonnées les plus complètes connues (catalogue) pour la recherche.
        let mut want = track.clone();
        if let Some(r) = self
            .catalog
            .get(&track.id)
            .filter(|r| r.provider == track.provider)
        {
            want.title.get_or_insert_with(|| r.title.clone());
            want.artist.get_or_insert_with(|| r.artist.clone());
            if want.duration_ms.is_none() && r.duration_ms > 0 {
                want.duration_ms = u32::try_from(r.duration_ms).ok();
            }
            want.isrc = want.isrc.or_else(|| r.isrc.clone());
        }
        let yt = self.ytmusic.clone();
        let task = cx.background_executor().spawn(async move {
            matching::find_equivalent(yt.as_ref(), &want)
                .await
                .map_err(|e| e.to_string())
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                if shell.resolve_generation != generation {
                    return;
                }
                match result {
                    Ok(Match::Certain(c)) => {
                        shell.accept_match(&track, *c, generation, autoplay, cx)
                    }
                    Ok(Match::Uncertain(options)) => {
                        shell.resolving = None;
                        shell.pending_match = Some(PendingMatch {
                            original: track,
                            options,
                            index: 0,
                            autoplay,
                        });
                    }
                    Ok(Match::NotFound) => {
                        shell.resolving = None;
                        shell.playback_error = Some(t!("fallback-not-found"));
                    }
                    Err(e) => {
                        shell.resolving = None;
                        shell.playback_error = Some(e);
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
        if !self.catalog.contains_key(&c.track.id) {
            let r = RemoteTrack::from_meta(&c.track, &c.meta);
            if let Some(url) = r.artwork_url.clone() {
                self.ensure_artwork(&url, cx);
            }
            self.catalog.insert(r.id.clone(), r);
        }
        self.matches.insert(original.to_string(), c.track.clone());
        self.load_ytmusic(c.track.id, generation, autoplay, cx);
    }

    /// Réponse de l'utilisateur à une correspondance incertaine.
    pub(super) fn answer_match(&mut self, accept: bool, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_match.take() else {
            return;
        };
        let still_current = self
            .queue
            .current()
            .is_some_and(|t| t.same_track(&pending.original));
        if accept && still_current {
            let (c, _) = pending.options[pending.index].clone();
            self.resolve_generation += 1;
            let generation = self.resolve_generation;
            self.accept_match(&pending.original, c, generation, pending.autoplay, cx);
        } else if !accept {
            self.next(cx);
        }
        cx.notify();
    }

    fn other_match(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = &mut self.pending_match {
            p.index = (p.index + 1) % p.options.len();
            cx.notify();
        }
    }

    /// Bandeau de confirmation d'une correspondance incertaine.
    pub(super) fn match_banner(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = self.pending_match.as_ref()?;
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
                service = super::player_bar::provider_name(p.original.provider),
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

    /// Service qui joue vraiment la piste en cours (YouTube Music après un repli).
    pub(super) fn playing_via(&self, track: &TrackRef) -> ProviderId {
        if self.matches.contains_key(&track.to_string()) {
            ProviderId::YtMusic
        } else {
            track.provider
        }
    }

    /// Remplace la suite de la file par `ids` (catalogue) et lit le `start`-ième.
    pub(super) fn play_collection(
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
            .filter_map(|id| self.catalog.get(id))
            .map(RemoteTrack::track_ref)
            .collect();
        if tracks.is_empty() {
            return;
        }
        // Insérées juste après la piste en cours ; mélangées si l'aléatoire est actif.
        self.queue.play_next_collection(tracks, start);
        self.load_current(true, cx);
    }

    // ------------------------------------------------------------ Navigation

    pub(super) fn open_artist(&mut self, id: String, cx: &mut Context<Self>) {
        self.browse.back.push(self.screen);
        self.browse.artist = Some(View::Loading);
        self.navigate(Screen::Artist, cx);
        self.browse.generation += 1;
        let generation = self.browse.generation;
        let yt = self.ytmusic.clone();
        let task = cx
            .background_executor()
            .spawn(async move { yt.artist(&id) });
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

    /// Album (`MPREb_…`) ou playlist.
    pub(super) fn open_album(&mut self, id: String, cx: &mut Context<Self>) {
        self.browse.back.push(self.screen);
        self.browse.album = Some(View::Loading);
        self.navigate(Screen::Album, cx);
        self.browse.generation += 1;
        let generation = self.browse.generation;
        let yt = self.ytmusic.clone();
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

    pub(super) fn go_back(&mut self, cx: &mut Context<Self>) {
        let screen = self.browse.back.pop().unwrap_or(Screen::Search);
        self.navigate(screen, cx);
    }

    /// Charge la bibliothèque du compte (une fois, ou à nouveau avec `force`).
    pub(super) fn load_library(&mut self, force: bool, cx: &mut Context<Self>) {
        if !self.ytmusic.is_signed_in()
            || (!force && matches!(self.browse.library, Some(View::Ready(_) | View::Loading)))
        {
            return;
        }
        self.browse.library = Some(View::Loading);
        cx.notify();
        let yt = self.ytmusic.clone();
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

    // ------------------------------------------------------------ Compte

    pub(super) fn sign_in_google(&mut self, cx: &mut Context<Self>) {
        if self.browse.signing_in {
            return;
        }
        self.browse.signing_in = true;
        self.browse.account_message = None;
        cx.notify();
        let title = t!("ytm-login-window");
        let task = cx
            .background_executor()
            .spawn(async move { run_login(&title) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.browse.signing_in = false;
                shell.browse.account_message = Some(match result {
                    Ok(Some(cookies)) => {
                        match crate::settings::store_ytmusic_cookies(Some(&cookies)) {
                            Ok(()) => {
                                shell.ytmusic = Arc::new(YtMusic::new(Some(cookies)));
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

    pub(super) fn sign_out_google(&mut self, cx: &mut Context<Self>) {
        let result = crate::settings::store_ytmusic_cookies(None);
        self.ytmusic = Arc::new(YtMusic::new(None));
        self.browse.library = None;
        self.browse.account_message = Some(match result {
            Ok(()) => (true, t!("ytm-signed-out")),
            Err(e) => (false, e),
        });
        cx.notify();
    }

    /// Carte YouTube Music des réglages (onglet Comptes).
    pub(super) fn ytmusic_account_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let signed_in = self.ytmusic.is_signed_in();
        let status = if signed_in {
            mixtape_ui::components::Badge::new(t!("ytm-status-signed-in"))
                .tone(Tone::Success)
                .dot()
        } else {
            mixtape_ui::components::Badge::new(t!("ytm-status-anonymous"))
        };
        let note = |text: String| {
            div()
                .text_size(px(12.0))
                .text_color(c.text_secondary.hsla())
                .child(text)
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
            .child(note(if self.yt_dlp {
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
                    .when(!self.yt_dlp && mixtape_ytmusic::ytdlp::can_install(), |d| {
                        d.child(
                            Button::new("ytm-ytdlp-install")
                                .label(t!("ytm-ytdlp-install"))
                                .variant(ButtonVariant::Secondary)
                                .on_click(
                                    cx.listener(|this, _, window, cx| {
                                        this.offer_ytdlp_install(window, cx)
                                    }),
                                ),
                        )
                    })
                    .children(self.browse.account_message.clone().map(|(ok, text)| {
                        div()
                            .text_size(px(13.0))
                            .text_color(if ok {
                                c.success.hsla()
                            } else {
                                c.danger.hsla()
                            })
                            .child(text)
                    })),
            )
    }

    // ------------------------------------------------------------ Pages

    /// Carte d'album, de playlist ou d'artiste (grilles).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn collection_card(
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

    pub(super) fn back_button(&self, cx: &mut Context<Self>) -> Button {
        Button::new("browse-back")
            .label(t!("browse-back"))
            .size(ButtonSize::Small)
            .variant(ButtonVariant::Ghost)
            .on_click(cx.listener(|this, _, _, cx| this.go_back(cx)))
    }

    pub(super) fn view_state<T>(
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

    /// En-tête commun des pages Artiste et Album.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn page_header(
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
                        div()
                            .text_size(px(13.0))
                            .text_color(c.text_secondary.hsla())
                            .child(meta),
                    )
                    .children(
                        play.filter(|(ids, _)| !ids.is_empty())
                            .map(|(ids, context)| {
                                div().pt(px(8.0)).child(
                                    Button::new("browse-play")
                                        .label(t!("browse-play-all"))
                                        .icon(IconName::Play)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.play_collection(&ids, 0, Some(context.clone()), cx)
                                        })),
                                )
                            }),
                    ),
            )
    }

    pub(super) fn section_title(text: String) -> Div {
        div()
            .text_size(px(18.0))
            .font_weight(FontWeight::SEMIBOLD)
            .child(text)
    }

    pub(super) fn artist_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(div().child(self.back_button(cx)));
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
            t!(
                "browse-artist-meta",
                songs = artist.songs.len(),
                albums = artist.albums.len()
            ),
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
                .filter_map(|(i, id)| self.catalog.get(id).map(|t| (i, t.clone())))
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
            let (cols, cell) = super::home::auto_fill(self.main_width, 180.0, 16.0);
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
                    .child(
                        div()
                            .grid()
                            .grid_cols(cols as u16)
                            .gap(px(16.0))
                            .children(cards),
                    ),
            );
        }
        page
    }

    pub(super) fn album_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(div().child(self.back_button(cx)));
        if let Some(state) = self.view_state(self.browse.album.as_ref(), cx) {
            return page.child(state);
        }
        let Some(View::Ready(album)) = &self.browse.album else {
            return page;
        };
        let ids: Vec<String> = album.tracks.iter().map(|s| s.video_id.clone()).collect();
        let total: u64 = album
            .tracks
            .iter()
            .map(|s| u64::from(s.duration_ms.unwrap_or(0)))
            .sum();
        let is_album = album.id.starts_with("MPRE");
        let album_context = QueueContext {
            title: album.title.clone(),
            open: Some(OpenTarget::Album(album.id.clone())),
        };
        let mut meta = vec![album.artist.clone()];
        meta.extend(album.year.clone());
        meta.push(t!(
            "browse-album-meta",
            count = ids.len(),
            duration = format_duration(total)
        ));
        page = page.child(
            self.page_header(
                ProviderId::YtMusic,
                if is_album {
                    t!("browse-album")
                } else {
                    t!("browse-playlist")
                },
                &album.title,
                meta.into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · "),
                album.thumbnail.as_deref(),
                false,
                Some((ids.clone(), album_context.clone())),
                cx,
            ),
        );
        let theme = cx.theme();
        let secondary = theme.colors.text_secondary.hsla();
        let rows: Vec<AnyElement> = ids
            .iter()
            .enumerate()
            .filter_map(|(i, id)| self.catalog.get(id).map(|t| (i, t.clone())))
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
                    // Clic sur le numéro : lit l'album à partir de cette piste.
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.play_collection(&all, i, Some(context.clone()), cx)
                    }))
                    .into_any_element()
            })
            .collect();
        page.child(div().flex().flex_col().gap(px(2.0)).children(rows))
    }
}
