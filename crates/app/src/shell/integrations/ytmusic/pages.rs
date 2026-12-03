//! YouTube Music artist and album pages, collection cards and navigation.

use super::*;

impl AppShell {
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
