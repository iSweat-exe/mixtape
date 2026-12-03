//! Search: state, background provider queries, and the mockup screen.

use std::sync::Arc;
use std::time::Duration;

use mixtape_core::{ProviderId, TrackRef};
use mixtape_theme::Color;
use mixtape_ui::components::{
    Banner, Button, Cover, EmptyState, FieldSize, Icon, IconButton, TextField, Tone,
    format_duration,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, InputEvent, InputState, ToHsla, icons};

use crate::shell::settings_page::SettingsTab;
use crate::shell::{AppShell, Screen};

mod order;
mod results;

use order::{SearchKind, SearchSort};

/// An artist found among the tracks of the results.
struct ResultArtist {
    name: String,
    count: usize,
    color: Color,
    /// Their page on the service, when a track says which.
    page: Option<String>,
    /// One of their tracks.
    track: (ProviderId, String),
}

/// Delay after the last keystroke before querying the service.
const DEBOUNCE: Duration = Duration::from_millis(350);
/// A track from a service, as displayed.
#[derive(Debug, Clone)]
pub struct RemoteTrack {
    pub provider: ProviderId,
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: u64,
    pub artwork_url: Option<String>,
    pub monogram: String,
    pub color: Color,
    pub playable: bool,
    /// Artist and album page on the service (YouTube Music).
    pub artist_id: Option<String>,
    pub album_id: Option<String>,
    pub isrc: Option<String>,
}

impl RemoteTrack {
    fn from_soundcloud(t: &mixtape_provider_soundcloud::Track) -> Self {
        let (monogram, color) = crate::library::placeholder(&t.title, &t.id.to_string());
        Self {
            provider: ProviderId::SoundCloud,
            id: t.id.to_string(),
            title: t.title.clone(),
            artist: t.artist(),
            album: t.album(),
            duration_ms: t.duration,
            artwork_url: t.artwork(),
            monogram,
            color,
            // The official API does not describe streams in the track: assume playable.
            playable: !matches!(t.policy.as_deref(), Some("BLOCK" | "SNIP")),
            artist_id: None,
            album_id: None,
            isrc: None,
        }
    }

    pub fn track_ref(&self) -> TrackRef {
        TrackRef {
            provider: self.provider,
            id: self.id.clone(),
            isrc: self.isrc.clone(),
            title: Some(self.title.clone()),
            artist: Some(self.artist.clone()),
            duration_ms: u32::try_from(self.duration_ms).ok(),
            artwork_url: self.artwork_url.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SearchStatus {
    Idle,
    Loading,
    Done,
    NotConfigured,
    Error(String),
}

pub struct SearchState {
    pub input: Entity<InputState>,
    query: String,
    /// Result ids (in `AppShell::catalog`), in order.
    results: Vec<String>,
    status: SearchStatus,
    /// YouTube Music albums and artists from the last search.
    yt_albums: Vec<mixtape_provider_ytmusic::AlbumSummary>,
    yt_artists: Vec<mixtape_provider_ytmusic::ArtistSummary>,
    /// Service selected in the chips (`None`: all).
    filter: Option<ProviderId>,
    /// Kind of result shown (songs, albums, EPs and singles, artists) and their order.
    kind: SearchKind,
    sort: SearchSort,
    generation: u64,
    debounce: Option<Task<()>>,
    _subscription: Option<Subscription>,
}

impl SearchState {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<AppShell>,
    ) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t!("search-placeholder"))
                .clean_on_escape()
        });
        let subscription =
            cx.subscribe_in(&input, window, |this, input, event: &InputEvent, _, cx| match event {
                InputEvent::Change => {
                    this.search.query = input.read(cx).value().to_string();
                    this.search.debounce = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(DEBOUNCE).await;
                        let _ = this.update(cx, |shell, cx| shell.run_search(cx));
                    }));
                }
                InputEvent::PressEnter { .. } => {
                    this.search.debounce = None;
                    this.run_search(cx);
                }
                _ => {}
            });
        Self {
            input,
            query: String::new(),
            results: Vec::new(),
            status: SearchStatus::Idle,
            yt_albums: Vec::new(),
            yt_artists: Vec::new(),
            filter: None,
            kind: SearchKind::default(),
            sort: SearchSort::default(),
            generation: 0,
            debounce: None,
            _subscription: Some(subscription),
        }
    }
}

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

        // YouTube Music (no account needed) and SoundCloud (if configured), in parallel.
        let yt = self.services.ytmusic.clone();
        let q = query.clone();
        let yt_task = cx.background_executor().spawn(async move { yt.search_all(&q) });
        // Spotify, if an account is connected (Web API).
        let spotify = self.services.spotify.clone();
        let q = query.clone();
        let sp_task = cx
            .background_executor()
            .spawn(async move { spotify.is_connected().then(|| spotify.search_tracks(&q, 10)) });
        let soundcloud = self.services.soundcloud.clone();
        let sc_task = cx.background_executor().spawn(async move {
            soundcloud.is_configured().then(|| soundcloud.search_tracks(&query, 30))
        });
        cx.spawn(async move |this, cx| {
            let yt_result = yt_task.await;
            let sc_result = sc_task.await;
            let sp_result = sp_task.await;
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

    fn set_search_filter(
        &mut self,
        filter: Option<ProviderId>,
        cx: &mut Context<Self>,
    ) {
        self.search.filter = filter;
        cx.notify();
    }

    fn set_search_kind(
        &mut self,
        kind: SearchKind,
        cx: &mut Context<Self>,
    ) {
        self.search.kind = kind;
        // The order chosen may not exist for this kind of result (no year for songs).
        if !kind.sorts().contains(&self.search.sort) {
            self.search.sort = SearchSort::Relevance;
        }
        cx.notify();
    }

    fn set_search_sort(
        &mut self,
        sort: SearchSort,
        cx: &mut Context<Self>,
    ) {
        self.search.sort = sort;
        cx.notify();
    }

    /// Chip with a text only (kind of result, order): same look as the service chips.
    #[allow(clippy::too_many_arguments, reason = "internal render function")]
    fn option_chip(
        &self,
        id: SharedString,
        label: String,
        active: bool,
        small: bool,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        let c = &theme.colors;
        let idle_fg = c.text_primary.mix(c.text_secondary, 0.35).hsla();
        div()
            .id(id)
            .flex()
            .items_center()
            .h(px(if small { 28.0 } else { 34.0 }))
            .px(px(if small { 12.0 } else { 14.0 }))
            .rounded(px(if small { 14.0 } else { 17.0 }))
            .border_1()
            .cursor_pointer()
            .text_size(px(if small { 12.0 } else { 13.0 }))
            .font_weight(FontWeight::MEDIUM)
            .when(active, |d| {
                d.bg(c.text_primary.hsla())
                    .border_color(c.text_primary.hsla())
                    .text_color(c.surface.hsla())
            })
            .when(!active, |d| {
                d.bg(c.surface_raised.hsla())
                    .border_color(c.text_primary.alpha(0.07))
                    .text_color(idle_fg)
            })
            .on_click(cx.listener(move |this, _, _, cx| on_click(this, cx)))
            .child(label)
    }

    /// What to show: all, songs, albums, EPs and singles, artists.
    fn search_kind_chips(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        div().flex().flex_wrap().items_center().gap(px(8.0)).children(
            SearchKind::ALL.into_iter().map(|kind| {
                let label = match kind {
                    SearchKind::All => t!("search-all"),
                    SearchKind::Songs => t!("search-kind-songs"),
                    SearchKind::Albums => t!("search-albums"),
                    SearchKind::Singles => t!("search-singles"),
                    SearchKind::Artists => t!("search-artists"),
                };
                self.option_chip(
                    SharedString::from(format!("kind-{kind:?}")),
                    label,
                    self.search.kind == kind,
                    false,
                    move |this, cx| this.set_search_kind(kind, cx),
                    cx,
                )
            }),
        )
    }

    /// How to order what is shown.
    fn search_sort_chips(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let label = div()
            .text_size(px(12.0))
            .text_color(theme.colors.text_secondary.hsla())
            .child(t!("search-sort-by"));
        div().flex().flex_wrap().items_center().gap(px(6.0)).child(label).children(
            self.search.kind.sorts().iter().map(|sort| {
                let sort = *sort;
                let label = match sort {
                    SearchSort::Relevance => t!("search-sort-relevance"),
                    SearchSort::Title if self.search.kind == SearchKind::Artists => {
                        t!("search-sort-name")
                    }
                    SearchSort::Title => t!("search-sort-title"),
                    SearchSort::Artist => t!("search-sort-artist"),
                    SearchSort::Year => t!("search-sort-year"),
                    SearchSort::Duration => t!("search-sort-duration"),
                };
                self.option_chip(
                    SharedString::from(format!("sort-{sort:?}")),
                    label,
                    self.search.sort == sort,
                    true,
                    move |this, cx| this.set_search_sort(sort, cx),
                    cx,
                )
            }),
        )
    }

    /// Service chip: light background when active, monospaced count.
    fn search_chip(
        &self,
        id: &'static str,
        label: String,
        provider: Option<ProviderId>,
        count: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let active = self.search.filter == provider;
        let idle_fg = c.text_primary.mix(c.text_secondary, 0.35).hsla();
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(8.0))
            .h(px(34.0))
            .px(px(14.0))
            .rounded(px(17.0))
            .border_1()
            .cursor_pointer()
            .text_size(px(13.0))
            .font_weight(FontWeight::MEDIUM)
            .when(active, |d| {
                d.bg(c.text_primary.hsla())
                    .border_color(c.text_primary.hsla())
                    .text_color(c.surface.hsla())
            })
            .when(!active, |d| {
                d.bg(c.surface_raised.hsla())
                    .border_color(c.text_primary.alpha(0.07))
                    .text_color(idle_fg)
            })
            .on_click(cx.listener(move |this, _, _, cx| this.set_search_filter(provider, cx)))
            .children(provider.map(icons::service_icon))
            .child(label)
            .child(
                div()
                    .font_family(theme.typography.font_mono.clone())
                    .text_size(px(11.0))
                    .opacity(0.7)
                    .child(count.to_string()),
            )
    }

    /// Artists in the results, in order of appearance, with their track count and one of
    /// their tracks (to find their photo).
    fn result_artists(tracks: &[&RemoteTrack]) -> Vec<ResultArtist> {
        let mut artists: Vec<ResultArtist> = Vec::new();
        for t in tracks {
            if t.artist.is_empty() {
                continue;
            }
            match artists.iter_mut().find(|a| a.name == t.artist) {
                Some(a) => a.count += 1,
                None => artists.push(ResultArtist {
                    name: t.artist.clone(),
                    count: 1,
                    color: t.color,
                    page: t.artist_id.clone(),
                    track: (t.provider, t.id.clone()),
                }),
            }
        }
        artists
    }

    /// Photo of an artist, if it is already on disk. Otherwise it is looked up in the
    /// background (their page, the SoundCloud avatar of the uploader, a search) and the
    /// card shows it as soon as it arrives.
    fn artist_photo_path(
        &self,
        name: &str,
        page: Option<&str>,
        track: Option<(ProviderId, String)>,
    ) -> Option<std::path::PathBuf> {
        self.artwork
            .artist_url(crate::artwork::ArtistQuery {
                name: name.to_owned(),
                page: page.map(str::to_owned),
                track,
            })
            .and_then(|url| self.artwork.lookup(&url))
    }

    fn album_card(
        &self,
        index: usize,
        track: &RemoteTrack,
        cell: f32,
        cx: &App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let side = (cell - 24.0).max(40.0);
        div()
            .id(("album", index))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .w(px(cell))
            .p(px(12.0))
            .rounded(px(12.0))
            .bg(c.surface_raised.alpha(0.72))
            .border_1()
            .border_color(c.text_primary.alpha(0.06))
            .child(
                Cover::new(track.monogram.clone(), track.color)
                    .size(px(side))
                    .radius(px(8.0))
                    .image(self.artwork_for(track)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(track.album.clone().unwrap_or_default()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(track.artist.clone()),
                    ),
            )
    }

    // Refactor this shit
    pub(in crate::shell) fn search_page(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let width = self.main_width;
        // References: the catalog is no longer copied on each render.
        let all: Vec<&RemoteTrack> = self
            .search
            .results
            .iter()
            .filter_map(|id| self.services.catalog.get(id))
            .collect();
        let count_for = |p: ProviderId| all.iter().filter(|t| t.provider == p).count();
        let tracks: Vec<&RemoteTrack> = all
            .iter()
            .copied()
            .filter(|t| self.search.filter.is_none_or(|f| t.provider == f))
            .collect();

        let field = div().max_w(px(640.0)).child(
            TextField::new(&self.search.input)
                .size(FieldSize::Large)
                .icon(IconName::Search)
                .hint(t!("search-hint")),
        );
        let (n_sp, n_yt, n_sc) = (
            count_for(ProviderId::Spotify),
            count_for(ProviderId::YtMusic),
            count_for(ProviderId::SoundCloud),
        );
        let chips = self.search_page_chips(&all, n_sc, n_sp, n_yt, cx);
        // Kind and order only mean something once there are results.
        let refine = (self.search.status == SearchStatus::Done).then(|| {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(px(24.0))
                .gap_y(px(10.0))
                .child(self.search_kind_chips(cx))
                .child(self.search_sort_chips(cx))
        });

        // SoundCloud filter without a configured account: explain how to configure it.
        let sc_missing = self.search.filter == Some(ProviderId::SoundCloud)
            && !self.services.soundcloud.is_configured();
        let status =
            if sc_missing { SearchStatus::NotConfigured } else { self.search.status.clone() };
        let body = self.search_page_body(&status, &tracks, width, cx);

        div()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(field)
                    .child(chips)
                    .children(refine),
            )
            .child(body)
    }

    fn search_page_chips(
        &self,
        all: &[&RemoteTrack],
        n_sc: usize,
        n_sp: usize,
        n_yt: usize,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(self.search_chip("chip-all", t!("search-all"), None, all.len(), cx))
            .child(self.search_chip(
                "chip-sp",
                "Spotify".into(),
                Some(ProviderId::Spotify),
                n_sp,
                cx,
            ))
            .child(self.search_chip(
                "chip-yt",
                "YouTube Music".into(),
                Some(ProviderId::YtMusic),
                n_yt,
                cx,
            ))
            .child(self.search_chip(
                "chip-sc",
                "SoundCloud".into(),
                Some(ProviderId::SoundCloud),
                n_sc,
                cx,
            ))
    }

    fn search_page_body(
        &self,
        status: &SearchStatus,
        tracks: &[&RemoteTrack],
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match &status {
            SearchStatus::NotConfigured => div()
                .flex()
                .justify_center()
                .pt(px(24.0))
                .child(
                    EmptyState::new(IconName::Settings, t!("search-not-configured-title"))
                        .body(t!("search-not-configured-body"))
                        .action(
                            Button::new("open-accounts")
                                .label(t!("search-open-settings"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.settings_tab = SettingsTab::Accounts;
                                    this.navigate(Screen::Settings, cx);
                                })),
                        ),
                )
                .into_any_element(),
            SearchStatus::Idle => div()
                .flex()
                .justify_center()
                .pt(px(24.0))
                .child(
                    EmptyState::new(IconName::Search, t!("search-idle-title"))
                        .body(t!("search-idle-body")),
                )
                .into_any_element(),
            SearchStatus::Loading => {
                let theme = cx.theme();
                div()
                    .text_size(px(13.0))
                    .text_color(theme.colors.text_secondary.hsla())
                    .child(t!("search-loading"))
                    .into_any_element()
            }
            SearchStatus::Error(e) => Banner::new(Tone::Danger, t!("playback-error"))
                .description(e.clone())
                .into_any_element(),
            SearchStatus::Done => self.search_results(tracks, width, cx),
        }
    }

    /// The results: top result, songs, artists and albums, or only the kind chosen, in the
    /// order chosen.
    fn search_results(
        &self,
        tracks: &[&RemoteTrack],
        width: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let kind = self.search.kind;
        let sort = self.search.sort;
        // Two rows of cards next to the songs; the whole list on its own page.
        let limit = |cols: usize| if kind == SearchKind::All { cols * 2 } else { cols * 8 };

        // Top result: the service's first, before any sorting.
        let side_by_side = kind == SearchKind::All && width >= 300.0 + 28.0 + 520.0;
        let best_w = if side_by_side { 380.0f32.min(width - 520.0 - 28.0) } else { width };
        let best = tracks
            .first()
            .filter(|_| kind == SearchKind::All)
            .map(|b| self.best_result(b, best_w, cx).into_any_element());
        let mut sorted: Vec<&RemoteTrack> = tracks.to_vec();
        order::sort_tracks(&mut sorted, sort);
        let rows: Vec<AnyElement> = sorted
            .iter()
            .enumerate()
            .map(|(i, t)| self.result_row(i, t, cx).into_any_element())
            .collect();

        let (a_cols, a_cell) = crate::shell::home::auto_fill(width, 150.0, 16.0);
        let (b_cols, b_cell) = crate::shell::home::auto_fill(width, 180.0, 16.0);
        // YouTube Music returns real artists and albums, which open their page.
        let show_yt = self.search.filter.is_none_or(|f| f == ProviderId::YtMusic);

        let artist_cards: Vec<AnyElement> = if kind.shows_artists() {
            self.search_artist_cards(tracks, show_yt, limit(a_cols), a_cell, cx)
        } else {
            Vec::new()
        };
        let album_cards: Vec<AnyElement> = if kind.shows_albums() {
            self.search_album_cards(tracks, show_yt, limit(b_cols), b_cell, cx)
        } else {
            Vec::new()
        };

        let count = |p: ProviderId| tracks.iter().filter(|t| t.provider == p).count();
        let counts = [
            (ProviderId::Spotify, count(ProviderId::Spotify)),
            (ProviderId::YtMusic, count(ProviderId::YtMusic)),
            (ProviderId::SoundCloud, count(ProviderId::SoundCloud)),
        ];
        let empty = self.search_empty(counts, cx);
        let no_rows = rows.is_empty();
        let titles = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(if side_by_side { 520.0 } else { 0.0 }))
            .gap(px(2.0))
            .child(
                div()
                    .mb(px(6.0))
                    .text_size(px(18.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("search-tracks")),
            )
            .when(no_rows, |d| d.child(empty))
            .children(self.cascade("results", rows, cx));
        let section = |title: String, cols: usize, cards: Vec<AnyElement>| {
            div()
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(div().text_size(px(18.0)).font_weight(FontWeight::SEMIBOLD).child(title))
                .child(div().grid().grid_cols(cols as u16).gap(px(16.0)).children(cards))
        };
        let albums_title =
            if kind == SearchKind::Singles { t!("search-singles") } else { t!("search-albums") };
        // A kind with nothing in it says so, instead of leaving the page blank.
        let nothing = match kind {
            SearchKind::All | SearchKind::Songs => false,
            SearchKind::Artists => artist_cards.is_empty(),
            SearchKind::Albums | SearchKind::Singles => album_cards.is_empty(),
        };

        div()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .when(kind.shows_songs(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_start()
                        .gap(px(28.0))
                        .children(best)
                        .child(titles),
                )
            })
            .when(!artist_cards.is_empty(), |d| {
                d.child(section(t!("search-artists"), a_cols, artist_cards))
            })
            .when(!album_cards.is_empty(), |d| d.child(section(albums_title, b_cols, album_cards)))
            .when(nothing, |d| {
                d.child(
                    div().flex().justify_center().pt(px(24.0)).child(
                        EmptyState::new(IconName::Search, t!("search-kind-empty-title"))
                            .body(t!("search-kind-empty-body")),
                    ),
                )
            })
            .into_any_element()
    }

    /// Artist cards: the service's artists when it gives some, otherwise the artists of the
    /// tracks. Every card shows the artist's photo.
    fn search_artist_cards(
        &self,
        tracks: &[&RemoteTrack],
        show_yt: bool,
        max: usize,
        cell: f32,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let sort = self.search.sort;
        if show_yt && !self.search.yt_artists.is_empty() {
            let mut artists: Vec<&mixtape_provider_ytmusic::ArtistSummary> =
                self.search.yt_artists.iter().collect();
            order::sort_names(&mut artists, sort, |a| a.name.as_str());
            return artists
                .into_iter()
                .take(max)
                .enumerate()
                .map(|(i, a)| {
                    let id = a.id.clone();
                    // The photo of the search result, or the one found for this artist.
                    let url = a.thumbnail.clone().or_else(|| {
                        self.artwork.artist_url(crate::artwork::ArtistQuery {
                            name: a.name.clone(),
                            page: Some(a.id.clone()),
                            track: None,
                        })
                    });
                    self.collection_card(
                        ("yt-artist", i),
                        &a.name,
                        "YouTube Music",
                        url.as_deref(),
                        true,
                        cell,
                        move |this, cx| this.open_artist(id.clone(), cx),
                        cx,
                    )
                })
                .collect();
        }
        let mut artists = Self::result_artists(tracks);
        order::sort_names(&mut artists, sort, |a| a.name.as_str());
        artists
            .iter()
            .take(max)
            .enumerate()
            .map(|(i, a)| {
                let photo =
                    self.artist_photo_path(&a.name, a.page.as_deref(), Some(a.track.clone()));
                self.artist_card(i, &a.name, a.count, a.color, photo, cell, cx).into_any_element()
            })
            .collect()
    }

    /// Album, EP and single cards: the service's when it gives some, otherwise the albums of
    /// the tracks.
    fn search_album_cards(
        &self,
        tracks: &[&RemoteTrack],
        show_yt: bool,
        max: usize,
        cell: f32,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        use mixtape_provider_ytmusic::ReleaseKind;
        let (kind, sort) = (self.search.kind, self.search.sort);
        if show_yt && !self.search.yt_albums.is_empty() {
            let mut albums: Vec<&mixtape_provider_ytmusic::AlbumSummary> =
                self.search.yt_albums.iter().filter(|a| kind.accepts(a.kind)).collect();
            order::sort_albums(&mut albums, sort);
            return albums
                .into_iter()
                .take(max)
                .enumerate()
                .map(|(i, a)| {
                    let id = a.id.clone();
                    let release = match a.kind {
                        ReleaseKind::Album => None,
                        ReleaseKind::Single => Some(t!("search-release-single")),
                        ReleaseKind::Ep => Some(t!("search-release-ep")),
                    };
                    let parts: Vec<String> = release
                        .into_iter()
                        .chain((!a.artist.is_empty()).then(|| a.artist.clone()))
                        .chain(a.year.clone())
                        .collect();
                    self.collection_card(
                        ("yt-album", i),
                        &a.title,
                        &parts.join(" · "),
                        a.thumbnail.as_deref(),
                        false,
                        cell,
                        move |this, cx| this.open_album(id.clone(), cx),
                        cx,
                    )
                })
                .collect();
        }
        // Without the service's albums, the tracks' ones are plain albums.
        if !kind.accepts(ReleaseKind::Album) {
            return Vec::new();
        }
        let mut seen: Vec<String> = Vec::new();
        let mut album_tracks: Vec<&RemoteTrack> = tracks
            .iter()
            .copied()
            .filter(|t| match &t.album {
                Some(a) if !seen.contains(a) => {
                    seen.push(a.clone());
                    true
                }
                _ => false,
            })
            .collect();
        match sort {
            SearchSort::Title => album_tracks.sort_by_key(|t| {
                t.album.as_deref().unwrap_or_default().to_lowercase()
            }),
            SearchSort::Artist => album_tracks.sort_by_key(|t| t.artist.to_lowercase()),
            _ => {}
        }
        album_tracks
            .iter()
            .take(max)
            .enumerate()
            .map(|(i, t)| self.album_card(i, t, cell, cx).into_any_element())
            .collect()
    }
}
