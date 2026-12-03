//! Tabs of the library page: playlists, collections, local files and liked tracks.

use super::*;

impl AppShell {
    pub(super) fn visible_playlists(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.lib.playlists.len())
            .filter(|&i| {
                let k = self.lib.playlists[i].kind;
                match self.lib.library_filter {
                    LibraryFilter::All => true,
                    LibraryFilter::Shared => k == PlaylistKind::Shared,
                    LibraryFilter::Local => k == PlaylistKind::Local,
                    LibraryFilter::Imported => k == PlaylistKind::Imported,
                    LibraryFilter::Service(_) => false,
                }
            })
            .collect();
        match self.lib.library_sort {
            1 => v.sort_by_key(|&i| self.lib.playlists[i].title.to_lowercase()),
            2 => v.sort_by_key(|&i| std::cmp::Reverse(self.lib.playlists[i].track_count)),
            _ => {}
        }
        v.sort_by_key(|i| !self.lib.pinned.contains(i));
        v
    }

    pub(super) fn playlists_tab(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let width = self.main_width;
        // Cover cards are 320 × 420 in the mockup: wider columns than the old square tiles.
        let (cols, cell) = crate::shell::home::auto_fill(width, 200.0, GRID_GAP);
        let services: Vec<Card> = self
            .service_cards()
            .into_iter()
            .filter(|c| match (self.lib.library_filter, c) {
                (LibraryFilter::All, _) => true,
                (LibraryFilter::Service(p), Card::Service { provider, .. }) => p == *provider,
                (_, Card::Service { .. }) => false,
            })
            .collect();
        let visible = self.visible_playlists();
        if self.lib.playlists.is_empty() && services.is_empty() {
            return self.library_empty(cx);
        }
        if self.lib.library_list {
            return self.playlists_list(&visible, cx);
        }
        // The pinned card spans two grid columns: it must stay a direct child
        // (an animation wrapper would lose its width).
        let pinned = (self.lib.library_filter == LibraryFilter::All && cols >= 3)
            .then(|| self.pinned_card(cell, cx));
        let mut cards: Vec<AnyElement> = Vec::new();
        cards.extend(visible.iter().map(|&i| self.demo_card(i, cell, cx)));
        cards.extend(services.iter().map(|c| self.service_card(c, cell, cx)));
        let cards: Vec<AnyElement> =
            pinned.into_iter().chain(self.cascade("cards", cards, cx)).collect();
        let mut body = div()
            .flex()
            .flex_col()
            .gap(px(28.0))
            .child(div().grid().grid_cols(cols as u16).gap(px(GRID_GAP)).children(cards));
        if !self.lib.library.is_empty() && self.lib.library_filter == LibraryFilter::All {
            body = body.child(self.local_files(cx));
        }
        body.into_any_element()
    }

    pub(super) fn playlists_list(
        &self,
        visible: &[usize],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rows: Vec<AnyElement> = visible
            .iter()
            .map(|&i| {
                let footer = self.card_footer(i, cx);
                let theme = cx.theme();
                let c = &theme.colors;
                let p = &self.lib.playlists[i];
                let hover = c.text_primary.alpha(0.05);
                div()
                    .id(("librow", i))
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .h(px(60.0))
                    .px(px(12.0))
                    .rounded(px(8.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(cx.listener(move |this, _, _, cx| this.open_lib_playlist(i, cx)))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                            this.open_menu(
                                MenuTarget::Playlist(i),
                                ev.position,
                                Anchor::TopLeft,
                                window,
                                cx,
                            )
                        }),
                    )
                    .child(
                        Cover::new(p.monogram.clone(), p.color)
                            .size(px(44.0))
                            .image(self.playlist_image(p)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(p.title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(t!(
                                        "lib-card-meta",
                                        tracks = p.track_count,
                                        duration = hours(p.minutes)
                                    )),
                            ),
                    )
                    .child(footer.w(px(220.0)))
                    .into_any_element()
            })
            .collect();
        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .children(self.cascade("rows", rows, cx))
            .into_any_element()
    }

    pub(super) fn local_files(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let current_path =
            self.queue.current().and_then(|t| self.local_track(t)).map(|t| t.path.clone());
        let playing = self.is_playing();
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(Self::section_title(t!("lib-files")).text_size(px(15.0)))
                    .child(self.add_files_button("add-files-library", cx)),
            )
            .children(self.lib.library.iter().enumerate().map(|(i, track)| {
                let state = match (current_path.as_ref() == Some(&track.path), playing) {
                    (true, true) => TrackState::Playing,
                    (true, false) => TrackState::Selected,
                    _ => TrackState::Rest,
                };
                div().min_w_0().child(
                    TrackRow::new(("file", i), i, track.title.clone(), track.artist.clone())
                        .provider(ProviderId::Local)
                        .duration_ms(track.duration_ms)
                        .cover(track.monogram.clone(), track.color)
                        .state(state)
                        .on_click(
                            cx.listener(move |this, _, _, cx| this.play_library_index(i, cx)),
                        ),
                )
            }))
            .into_any_element()
    }

    /// Known liked tracks (YouTube Music then Spotify), from the catalog.
    pub(super) fn liked_remote(&self) -> Vec<crate::shell::search::RemoteTrack> {
        self.liked_ids()
            .iter()
            .filter_map(|id| self.services.catalog.get(id).cloned())
            .collect()
    }

    /// Albums and Artists tabs: liked tracks grouped by album or artist.
    pub(super) fn collections_tab(
        &self,
        albums: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        use std::collections::BTreeMap;
        let theme = cx.theme();
        let c = theme.colors.clone();
        // (name, subtitle, YouTube Music page id, track count,
        // image: a track's cover for an album, a photo for an artist)
        type Group = (String, String, Option<String>, usize, Option<std::path::PathBuf>);
        let mut groups: BTreeMap<String, Group> = BTreeMap::new();
        for t in self.liked_remote() {
            let (name, sub, page) = if albums {
                match &t.album {
                    Some(a) if !a.is_empty() => (a.clone(), t.artist.clone(), t.album_id.clone()),
                    _ => continue,
                }
            } else {
                let first = t.artist.split([',', '&']).next().unwrap_or_default().trim().to_owned();
                if first.is_empty() {
                    continue;
                }
                (first, String::new(), t.artist_id.clone())
            };
            let e = groups
                .entry(name.to_lowercase())
                .or_insert_with(|| (name, sub, page.clone(), 0, None));
            e.3 += 1;
            if e.2.is_none() {
                e.2 = page;
            }
            if e.4.is_none() {
                e.4 = if albums {
                    self.artwork_for(&t)
                } else {
                    self.artwork
                        .artist_url(crate::artwork::ArtistQuery {
                            name: e.0.clone(),
                            page: e.2.clone(),
                            track: Some((t.provider, t.id.clone())),
                        })
                        .and_then(|u| self.artwork.lookup(&u))
                };
            }
        }
        if groups.is_empty() {
            return div()
                .flex()
                .justify_center()
                .pt(px(32.0))
                .child(
                    EmptyState::new(
                        if albums { IconName::Album } else { IconName::User },
                        if albums { t!("lib-albums-empty") } else { t!("lib-artists-empty") },
                    )
                    .body(t!("lib-collections-body")),
                )
                .into_any_element();
        }
        let mut list: Vec<_> = groups.into_values().collect();
        list.sort_by(|a, b| b.3.cmp(&a.3).then(a.0.cmp(&b.0)));
        let (cols, cell) = crate::shell::home::auto_fill(self.main_width, 180.0, 16.0);
        div()
            .grid()
            .grid_cols(cols as u16)
            .gap(px(16.0))
            .children(list.into_iter().enumerate().map(|(i, (name, sub, page, count, image))| {
                let (monogram, color) = crate::library::placeholder(&name, &name);
                let hover = c.text_primary.alpha(0.05);
                let radius = if albums { 10.0 } else { (cell - 24.0) / 2.0 };
                div()
                    .id(("lib-collection", i))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .p(px(12.0))
                    .rounded(px(12.0))
                    .when(page.is_some(), |d| d.cursor_pointer().hover(move |s| s.bg(hover)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(id) = page.clone() {
                            if albums {
                                this.open_album(id, cx);
                            } else {
                                this.open_artist(id, cx);
                            }
                        }
                    }))
                    .child(
                        Cover::new(monogram, color)
                            .size(px((cell - 24.0).max(40.0)))
                            .radius(px(radius))
                            .image(image),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(if sub.is_empty() {
                                t!("lib-liked-count", count = count)
                            } else {
                                format!("{sub} · {}", t!("lib-liked-count", count = count))
                            }),
                    )
            }))
            .into_any_element()
    }

    pub(super) fn liked_tab(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ids = self.liked_ids();
        let rows: Vec<AnyElement> = ids
            .iter()
            .enumerate()
            .filter_map(|(i, id)| self.services.catalog.get(id).map(|t| (i, t.clone())))
            .map(|(i, t)| self.result_row(i, &t, cx).into_any_element())
            .collect();
        if rows.is_empty() {
            let connected =
                self.services.ytmusic.is_signed_in() || self.services.spotify.is_connected();
            return div()
                .flex()
                .justify_center()
                .pt(px(32.0))
                .child(
                    EmptyState::new(IconName::Heart, t!("lib-liked-empty-title"))
                        .body(if connected {
                            t!("lib-liked-empty-body")
                        } else {
                            t!("lib-liked-signed-out")
                        })
                        .action(
                            Button::new("lib-liked-settings")
                                .label(t!("sp-open-settings"))
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Secondary)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.settings_tab =
                                        crate::shell::settings_page::SettingsTab::Accounts;
                                    this.navigate(Screen::Settings, cx);
                                })),
                        ),
                )
                .into_any_element();
        }
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(
                div().child(
                    Button::new("lib-liked-play")
                        .label(t!("browse-play-all"))
                        .icon(IconName::Play)
                        .size(ButtonSize::Small)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let context = crate::shell::ytmusic::QueueContext {
                                title: t!("ytm-library-liked"),
                                open: None,
                            };
                            this.play_collection(&ids, 0, Some(context), cx)
                        })),
                ),
            )
            .child(div().flex().flex_col().gap(px(2.0)).children(self.cascade("rows", rows, cx)))
            .into_any_element()
    }
}
