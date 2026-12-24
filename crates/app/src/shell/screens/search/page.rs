//! Layout of the Search screen.

use mixtape_core::ProviderId;
use mixtape_ui::components::{Banner, Button, EmptyState, FieldSize, TextField, Tone};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla};

use crate::shell::settings_page::SettingsTab;
use crate::shell::{AppShell, Screen};

use super::{RemoteTrack, SearchKind, SearchStatus, order};

impl AppShell {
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
        let n_dz = count_for(ProviderId::Deezer);
        let chips = self.search_page_chips(&all, [n_sp, n_yt, n_sc, n_dz], cx);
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

    pub(super) fn search_page_chips(
        &self,
        all: &[&RemoteTrack],
        [n_sp, n_yt, n_sc, n_dz]: [usize; 4],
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
            .when(self.settings.deezer.enabled, |d| {
                d.child(self.search_chip(
                    "chip-dz",
                    "Deezer".into(),
                    Some(ProviderId::Deezer),
                    n_dz,
                    cx,
                ))
            })
    }

    pub(super) fn search_page_body(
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
    pub(super) fn search_results(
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
        let mut counts = vec![
            (ProviderId::Spotify, count(ProviderId::Spotify)),
            (ProviderId::YtMusic, count(ProviderId::YtMusic)),
            (ProviderId::SoundCloud, count(ProviderId::SoundCloud)),
        ];
        if self.settings.deezer.enabled {
            counts.push((ProviderId::Deezer, count(ProviderId::Deezer)));
        }
        let empty = self.search_empty(&counts, cx);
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
}
