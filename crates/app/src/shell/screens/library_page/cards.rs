//! Cards of the library home: services, pinned and demo playlists.

use super::*;

impl AppShell {
    pub(super) fn service_cards(&self) -> Vec<Card> {
        let mut cards = Vec::new();
        if let Some(View::Ready(lib)) = &self.browse.library {
            cards.extend(lib.playlists.iter().enumerate().map(|(index, p)| Card::Service {
                provider: ProviderId::YtMusic,
                index,
                title: p.title.clone(),
                subtitle: p.subtitle.clone(),
                image: p.thumbnail.clone(),
                id: p.id.clone(),
            }));
        }
        if let Some(View::Ready(lib)) = &self.services.spotify_state.library {
            cards.extend(lib.playlists.iter().enumerate().map(|(index, p)| Card::Service {
                provider: ProviderId::Spotify,
                index,
                title: p.title.clone(),
                subtitle: match p.track_count {
                    Some(n) => {
                        t!("sp-playlist-subtitle", owner = p.owner.clone(), count = n)
                    }
                    None => p.owner.clone(),
                },
                image: p.image.clone(),
                id: p.id.clone(),
            }));
        }
        cards
    }

    pub(super) fn liked_counts(&self) -> (usize, usize) {
        let mut total = self.likes.tracks().len();
        let mut services = usize::from(total > 0);
        if let Some(View::Ready(lib)) = &self.browse.library
            && !lib.liked.is_empty()
        {
            total += lib.liked.len();
            services += 1;
        }
        if let Some(View::Ready(lib)) = &self.services.spotify_state.library
            && !lib.liked.is_empty()
        {
            total += lib.liked.len();
            services += 1;
        }
        (total, services)
    }

    pub(super) fn pinned_card(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let (total, services) = self.liked_counts();
        // Banner: cover of the latest liked track, enlarged; otherwise the purple heart gradient.
        let art = self.likes.tracks().last().and_then(|t| self.row_artwork(t));
        // Last three liked tracks that have a cover, newest first.
        let covers: Vec<(String, mixtape_theme::Color, std::path::PathBuf)> = self
            .likes
            .tracks()
            .iter()
            .rev()
            .filter_map(|t| {
                let path = self.row_artwork(t)?;
                let (mono, color) =
                    crate::library::placeholder(t.title.as_deref().unwrap_or_default(), &t.id);
                Some((mono, color, path))
            })
            .take(3)
            .collect();
        playlist_banner(art, mixtape_theme::Color::rgb(0xB9, 0xA6, 0xE0), px(12.0))
            .id("pinned-liked")
            .flex()
            .items_end()
            .gap(px(18.0))
            .col_span(2)
            .h_full()
            .px(px(20.0))
            .py(px(18.0))
            .text_color(white())
            .border_1()
            .border_color(c.text_primary.alpha(0.07))
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.lib.library_tab = LibraryTab::Liked;
                cx.notify();
            }))
            .child(
                div()
                    .absolute()
                    .top(px(14.0))
                    .left(px(14.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(34.0))
                    .rounded_full()
                    .bg(white().opacity(0.16))
                    .border_1()
                    .border_color(white().opacity(0.24))
                    .text_color(white())
                    .child(
                        Icon::new(IconName::Heart.filled().unwrap_or(IconName::Heart))
                            .size(px(17.0)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(3.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(white().opacity(0.72))
                            .child(t!("lib-pinned").to_uppercase()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(30.0))
                            .line_height(relative(1.1))
                            .font_weight(FontWeight::BOLD)
                            .child(t!("ytm-library-liked")),
                    )
                    .child(div().text_size(px(13.5)).text_color(white().opacity(0.82)).child(t!(
                        "lib-liked-meta",
                        tracks = total,
                        services = services
                    ))),
            )
            // Latest liked covers, overlapping on the right.
            .when(!covers.is_empty(), |d| {
                d.child(div().flex().flex_none().items_end().pr(px(6.0)).children(
                    covers.into_iter().rev().enumerate().map(|(i, (mono, color, path))| {
                        div()
                            .flex_none()
                            .ml(px(if i == 0 { 0.0 } else { -16.0 }))
                            .rounded(px(10.0))
                            .border_2()
                            .border_color(black().opacity(0.35))
                            .shadow(vec![BoxShadow {
                                color: black().opacity(0.35),
                                offset: point(px(0.0), px(6.0)),
                                blur_radius: px(14.0),
                                spread_radius: px(0.0),
                                inset: false,
                            }])
                            .child(
                                Cover::new(mono, color)
                                    .image(Some(path))
                                    .size(px(58.0))
                                    .radius(px(8.0)),
                            )
                    }),
                ))
            })
            .into_any_element()
    }

    /// Card footer: peers and presence, device, or source service.
    pub(super) fn card_footer(
        &self,
        index: usize,
        cx: &App,
    ) -> Div {
        let c = &cx.theme().colors;
        let p = &self.lib.playlists[index];
        let row = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .text_size(px(12.0))
            .text_color(c.text_secondary.hsla());
        match p.kind {
            PlaylistKind::Shared => {
                let peers = p
                    .members
                    .iter()
                    .map(|m| {
                        crate::shell::widgets::peer_for(&m.name, &m.user, Some(m.me || m.online()))
                    })
                    .collect();
                let (dot, label) = if p.online > 0 {
                    (c.success.hsla(), t!("lib-online", count = p.online))
                } else {
                    (c.text_secondary.alpha(0.6), t!("presence-offline"))
                };
                row.child(PresenceStack::new(peers).max(4))
                    .child(div().size(px(6.0)).rounded_full().bg(dot))
                    .child(label)
            }
            PlaylistKind::Local => row
                .child(Icon::new(IconName::Monitor).size(px(14.0)))
                .child(t!("lib-on-device")),
            PlaylistKind::Imported => row
                .child(icons::service_icon(ProviderId::Spotify))
                .child(t!("lib-imported-from", service = "Spotify")),
        }
    }

    pub(super) fn demo_card(
        &self,
        index: usize,
        cell: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let footer = self.card_footer(index, cx);
        let theme = cx.theme();
        let c = &theme.colors;
        let p = &self.lib.playlists[index];
        let side = (cell - 24.0).max(40.0);
        let tile = CardTile::new(self.playlist_image(p), p.color, p.monogram.clone(), side, c);
        let text =
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .truncate()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(p.title.clone()),
                        )
                        .when(self.lib.pinned.contains(&index), |d| {
                            d.child(
                                div()
                                    .text_color(c.accent.hsla())
                                    .child(Icon::new(IconName::Pin).size(px(12.0))),
                            )
                        }),
                )
                .child(
                    div().truncate().text_size(px(12.0)).text_color(c.text_secondary.hsla()).child(
                        t!("lib-card-meta", tracks = p.track_count, duration = hours(p.minutes)),
                    ),
                )
                .into_any_element();
        let footer = footer.pt(px(2.0)).into_any_element();
        let context_menu = cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
            this.open_menu(MenuTarget::Playlist(index), ev.position, Anchor::TopLeft, window, cx)
        });
        card_surface(("libcard", index), 8.0, c)
            .on_click(cx.listener(move |this, _, _, cx| this.open_lib_playlist(index, cx)))
            .decorate(move |d| d.on_mouse_down(MouseButton::Right, context_menu))
            .content(move |hover| vec![tile.render(hover), text, footer])
            .into_any_element()
    }

    pub(super) fn service_card(
        &self,
        card: &Card,
        cell: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Card::Service { provider, index, title, subtitle, image, id } = card;
        let (provider, id) = (*provider, id.clone());
        let el = self.collection_card(
            (SharedString::from(format!("lib-{provider:?}")), *index),
            title,
            subtitle,
            image.as_deref(),
            false,
            cell,
            move |this, cx| match provider {
                ProviderId::Spotify => this.open_spotify_playlist(id.clone(), cx),
                _ => this.open_album(id.clone(), cx),
            },
            cx,
        );
        el.into_any_element()
    }
}
