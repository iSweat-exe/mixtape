//! Recherche : état, requêtes au provider en arrière-plan, et écran de la maquette.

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

use super::settings_page::SettingsTab;
use super::{AppShell, Screen};

/// Attente après la dernière frappe avant d'interroger le service.
const DEBOUNCE: Duration = Duration::from_millis(350);
/// Couleurs des pochettes de remplacement.
const COVER_COLORS: &[u32] = &[
    0xF0A23B, 0xE77B6B, 0x8FB8A8, 0xB9A6E0, 0xE8C25A, 0x9DB7D9, 0xC9A27E,
];

/// Piste d'un service, telle qu'affichée.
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
}

impl RemoteTrack {
    fn from_soundcloud(t: &mixtape_soundcloud::Track) -> Self {
        let monogram: String = t
            .title
            .split_whitespace()
            .filter_map(|w| w.chars().find(|c| c.is_alphanumeric()))
            .take(2)
            .flat_map(char::to_uppercase)
            .collect();
        let rgb = COVER_COLORS[(t.id % COVER_COLORS.len() as u64) as usize];
        Self {
            provider: ProviderId::SoundCloud,
            id: t.id.to_string(),
            title: t.title.clone(),
            artist: t.artist(),
            album: t.album(),
            duration_ms: t.duration,
            artwork_url: t.artwork(),
            monogram: if monogram.is_empty() {
                "♪".into()
            } else {
                monogram
            },
            color: Color::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8),
            // L'API officielle ne décrit pas les flux dans la piste : on suppose lisible.
            playable: !matches!(t.policy.as_deref(), Some("BLOCK" | "SNIP")),
        }
    }

    pub fn track_ref(&self) -> TrackRef {
        TrackRef {
            provider: self.provider,
            id: self.id.clone(),
            isrc: None,
            title: Some(self.title.clone()),
            artist: Some(self.artist.clone()),
            duration_ms: u32::try_from(self.duration_ms).ok(),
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
    /// Identifiants des résultats (dans `AppShell::catalog`), dans l'ordre.
    results: Vec<String>,
    status: SearchStatus,
    /// Service choisi dans les pastilles (`None` : tous).
    filter: Option<ProviderId>,
    generation: u64,
    debounce: Option<Task<()>>,
    _subscription: Option<Subscription>,
}

impl SearchState {
    pub fn new(window: &mut Window, cx: &mut Context<AppShell>) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t!("search-placeholder"))
                .clean_on_escape()
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, input, event: &InputEvent, _, cx| match event {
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
            },
        );
        Self {
            input,
            query: String::new(),
            results: Vec::new(),
            status: SearchStatus::Idle,
            filter: None,
            generation: 0,
            debounce: None,
            _subscription: Some(subscription),
        }
    }
}

impl AppShell {
    /// Ouvre l'écran Recherche et donne le focus au champ.
    pub(super) fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.navigate(Screen::Search, cx);
        self.search
            .input
            .update(cx, |input, cx| input.focus(window, cx));
    }

    pub(super) fn run_search(&mut self, cx: &mut Context<Self>) {
        let query = self.search.query.trim().to_owned();
        self.search.generation += 1;
        let generation = self.search.generation;
        if query.chars().count() < 2 {
            self.search.results.clear();
            self.search.status = SearchStatus::Idle;
            cx.notify();
            return;
        }
        if !self.soundcloud.is_configured() {
            self.search.status = SearchStatus::NotConfigured;
            cx.notify();
            return;
        }
        self.search.status = SearchStatus::Loading;
        cx.notify();
        let soundcloud = self.soundcloud.clone();
        let task = cx
            .background_executor()
            .spawn(async move { soundcloud.search_tracks(&query, 30) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                // Une recherche plus récente est partie entre-temps : on l'ignore.
                if shell.search.generation != generation {
                    return;
                }
                match result {
                    Ok(tracks) => {
                        shell.search.results = tracks.iter().map(|t| t.id.to_string()).collect();
                        let urls: Vec<String> = tracks.iter().filter_map(|t| t.artwork()).collect();
                        for t in &tracks {
                            shell
                                .catalog
                                .insert(t.id.to_string(), RemoteTrack::from_soundcloud(t));
                        }
                        for url in urls {
                            shell.ensure_artwork(&url, cx);
                        }
                        shell.search.status = SearchStatus::Done;
                    }
                    Err(mixtape_provider::Error::NotAuthenticated) => {
                        shell.search.status = SearchStatus::NotConfigured;
                    }
                    Err(e) => shell.search.status = SearchStatus::Error(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Télécharge une pochette si elle n'est pas en cache, puis redessine.
    pub(super) fn ensure_artwork(&mut self, url: &str, cx: &mut Context<Self>) {
        let Some((url, path)) = self.artwork.claim(url) else {
            return;
        };
        let task = cx
            .background_executor()
            .spawn(async move { crate::artwork::download(&url, &path) });
        cx.spawn(async move |this, cx| {
            if task.await.is_ok() {
                let _ = this.update(cx, |_, cx| cx.notify());
            }
        })
        .detach();
    }

    pub(super) fn artwork_for(&self, track: &RemoteTrack) -> Option<std::path::PathBuf> {
        track
            .artwork_url
            .as_deref()
            .and_then(|u| self.artwork.get(u))
    }

    /// Lit une piste de la recherche : ajoutée juste après la piste en cours.
    fn play_remote(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(track) = self.catalog.get(id).cloned() else {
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

    fn enqueue_remote(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(track) = self.catalog.get(id) {
            let start = self.queue.current().is_none();
            self.queue.push(track.track_ref());
            if start && self.queue.advance().is_some() {
                self.load_current(true, cx);
            }
            cx.notify();
        }
    }

    fn set_search_filter(&mut self, filter: Option<ProviderId>, cx: &mut Context<Self>) {
        self.search.filter = filter;
        cx.notify();
    }

    /// Pastille de service : fond clair si active, compte en chasse fixe.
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

    /// Ligne de titre : colonnes 40 · 1fr · 150 · 56 · 36 · 36, écart 14 ; les
    /// boutons Lire et Ajouter apparaissent au survol.
    fn result_row(
        &self,
        index: usize,
        track: &RemoteTrack,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let group = SharedString::from(format!("result-{index}"));
        let is_current = self
            .queue
            .current()
            .is_some_and(|q| q.provider == track.provider && q.id == track.id);
        let hover = c.text_primary.alpha(0.05);
        let play_bg = c.surface_raised.mix(c.text_primary, 0.04).hsla();
        let (id_row, id_play, id_add) = (track.id.clone(), track.id.clone(), track.id.clone());
        let playable = track.playable;
        div()
            .id(("result-row", index))
            .group(group.clone())
            .flex()
            .items_center()
            .gap(px(14.0))
            .h(px(56.0))
            .px(px(12.0))
            .rounded(px(8.0))
            .hover(move |s| s.bg(hover))
            .when(!playable, |d| d.opacity(0.45))
            .when(playable, |d| {
                d.cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| this.play_remote(&id_row, cx)))
            })
            .child(
                Cover::new(track.monogram.clone(), track.color)
                    .size(px(40.0))
                    .image(self.artwork_for(track)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.0))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::MEDIUM)
                            .when(is_current, |d| d.text_color(c.now_playing.hsla()))
                            .child(track.title.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .min_w_0()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(icons::service_icon_sized(track.provider, 12.0))
                            .child(div().truncate().child(track.artist.clone())),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(150.0))
                    .truncate()
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .child(track.album.clone().unwrap_or_default()),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_end()
                    .w(px(56.0))
                    .font_family(theme.typography.font_mono.clone())
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .child(format_duration(track.duration_ms)),
            )
            .child(
                div()
                    .id(("result-play", index))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(36.0))
                    .rounded_full()
                    .bg(play_bg)
                    .text_color(c.accent.hsla())
                    .invisible()
                    .group_hover(group.clone(), |s| s.visible())
                    .when(playable, |d| {
                        d.cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.play_remote(&id_play, cx);
                            }))
                    })
                    .child(Icon::new(IconName::Play).size(px(14.0))),
            )
            .child(div().invisible().group_hover(group, |s| s.visible()).child(
                IconButton::new(("result-add", index), IconName::Plus, t!("queue-add")).on_click(
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.enqueue_remote(&id_add, cx);
                    }),
                ),
            ))
    }

    fn best_result(
        &self,
        track: &RemoteTrack,
        width: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let id = track.id.clone();
        let playable = track.playable;
        let accent_hover = c.accent.mix(Color::WHITE, 0.14).hsla();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(12.0))
            .w(px(width))
            .child(
                div()
                    .text_size(px(18.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("search-best")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .p(px(20.0))
                    .rounded(px(14.0))
                    .bg(c.surface_raised.alpha(0.72))
                    .border_1()
                    .border_color(c.text_primary.alpha(0.06))
                    .child(
                        Cover::new(track.monogram.clone(), track.color)
                            .size(px(112.0))
                            .radius(px(10.0))
                            .image(self.artwork_for(track)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(26.0))
                                    .font_weight(FontWeight::BOLD)
                                    .line_clamp(2)
                                    .child(track.title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(t!(
                                        "search-track-meta",
                                        artist = track.artist.clone(),
                                        duration = format_duration(track.duration_ms)
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .h(px(26.0))
                                    .px(px(10.0))
                                    .rounded(px(13.0))
                                    .bg(c.surface_raised.mix(c.text_primary, 0.04).hsla())
                                    .text_size(px(12.0))
                                    .text_color(c.text_primary.mix(c.text_secondary, 0.35).hsla())
                                    .child(icons::service_icon(track.provider))
                                    .child(super::player_bar::provider_name(track.provider)),
                            )
                            .child(div().flex_1())
                            .child(
                                div()
                                    .id("best-play")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(52.0))
                                    .rounded_full()
                                    .bg(c.accent.hsla())
                                    .text_color(c.on_accent.hsla())
                                    .when(!playable, |d| d.opacity(0.45))
                                    .when(playable, |d| {
                                        d.cursor_pointer()
                                            .hover(move |s| s.bg(accent_hover))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.play_remote(&id, cx)
                                            }))
                                    })
                                    .child(Icon::new(IconName::Play).size(px(20.0))),
                            ),
                    ),
            )
    }

    /// Artistes des résultats, dans l'ordre d'apparition, avec leur nombre de titres.
    fn result_artists(tracks: &[RemoteTrack]) -> Vec<(String, usize, Color)> {
        let mut artists: Vec<(String, usize, Color)> = Vec::new();
        for t in tracks {
            if t.artist.is_empty() {
                continue;
            }
            match artists.iter_mut().find(|(name, ..)| *name == t.artist) {
                Some(a) => a.1 += 1,
                None => artists.push((t.artist.clone(), 1, t.color)),
            }
        }
        artists
    }

    fn artist_card(
        &self,
        index: usize,
        name: &str,
        count: usize,
        color: Color,
        cell: f32,
        cx: &App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let monogram: String = name
            .split_whitespace()
            .filter_map(|w| w.chars().find(|ch| ch.is_alphanumeric()))
            .take(2)
            .flat_map(char::to_uppercase)
            .collect();
        div()
            .id(("artist", index))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(10.0))
            .w(px(cell))
            .px(px(12.0))
            .py(px(16.0))
            .rounded(px(12.0))
            .bg(c.surface_raised.alpha(0.72))
            .border_1()
            .border_color(c.text_primary.alpha(0.06))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(96.0))
                    .rounded_full()
                    .bg(color.hsla())
                    .text_size(px(26.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(c.on_accent.hsla())
                    .child(monogram),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(2.0))
                    .w_full()
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .text_center()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name.to_owned()),
                    )
                    .child(
                        div()
                            .text_center()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(t!("search-artist-meta", count = count)),
                    ),
            )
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

    pub(super) fn search_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let width = self.main_width;
        let all: Vec<RemoteTrack> = self
            .search
            .results
            .iter()
            .filter_map(|id| self.catalog.get(id).cloned())
            .collect();
        let count_for = |p: ProviderId| all.iter().filter(|t| t.provider == p).count();
        let tracks: Vec<RemoteTrack> = all
            .iter()
            .filter(|t| self.search.filter.is_none_or(|f| t.provider == f))
            .cloned()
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
        let chips = div()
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
            ));

        let body: AnyElement = match &self.search.status {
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
            SearchStatus::Done => {
                // Meilleur résultat (flex 1 1 300, 380 au plus) et titres (flex 999 1 520).
                let side_by_side = width >= 300.0 + 28.0 + 520.0;
                let best_w = if side_by_side {
                    380.0f32.min(width - 520.0 - 28.0)
                } else {
                    width
                };
                let best = tracks
                    .first()
                    .map(|b| self.best_result(b, best_w, cx).into_any_element());
                let rows: Vec<AnyElement> = tracks
                    .iter()
                    .enumerate()
                    .map(|(i, t)| self.result_row(i, t, cx).into_any_element())
                    .collect();

                let artists = Self::result_artists(&tracks);
                let (a_cols, a_cell) = super::home::auto_fill(width, 150.0, 16.0);
                let artist_cards: Vec<AnyElement> = artists
                    .iter()
                    .take(a_cols * 2)
                    .enumerate()
                    .map(|(i, (name, n, color))| {
                        self.artist_card(i, name, *n, *color, a_cell, cx)
                            .into_any_element()
                    })
                    .collect();
                let mut seen_albums: Vec<String> = Vec::new();
                let album_tracks: Vec<RemoteTrack> = tracks
                    .iter()
                    .filter(|t| match &t.album {
                        Some(a) if !seen_albums.contains(a) => {
                            seen_albums.push(a.clone());
                            true
                        }
                        _ => false,
                    })
                    .cloned()
                    .collect();
                let (b_cols, b_cell) = super::home::auto_fill(width, 180.0, 16.0);
                let album_cards: Vec<AnyElement> = album_tracks
                    .iter()
                    .take(b_cols * 2)
                    .enumerate()
                    .map(|(i, t)| self.album_card(i, t, b_cell, cx).into_any_element())
                    .collect();

                let theme = cx.theme();
                let c = &theme.colors;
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
                    .when(no_rows, |d| {
                        d.child(
                            div()
                                .py(px(24.0))
                                .px(px(12.0))
                                .text_size(px(13.0))
                                .text_color(c.text_secondary.hsla())
                                .child(t!("search-no-results")),
                        )
                    })
                    .children(rows);
                let section = |title: String, cols: usize, cards: Vec<AnyElement>| {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(14.0))
                        .child(
                            div()
                                .text_size(px(18.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(
                            div()
                                .grid()
                                .grid_cols(cols as u16)
                                .gap(px(16.0))
                                .children(cards),
                        )
                };

                div()
                    .flex()
                    .flex_col()
                    .gap(px(24.0))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_start()
                            .gap(px(28.0))
                            .children(best)
                            .child(titles),
                    )
                    .when(!artist_cards.is_empty(), |d| {
                        d.child(section(t!("search-artists"), a_cols, artist_cards))
                    })
                    .when(!album_cards.is_empty(), |d| {
                        d.child(section(t!("search-albums"), b_cols, album_cards))
                    })
                    .into_any_element()
            }
        };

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
                    .child(chips),
            )
            .child(body)
    }
}
