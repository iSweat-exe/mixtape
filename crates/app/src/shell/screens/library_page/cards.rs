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
        cell: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (total, services) = self.liked_counts();
        // Banner: cover of the latest liked track. The three latest covers fan out in the
        // corner, oldest first so the newest sits on top.
        let art = self.likes.tracks().last().and_then(|t| self.row_artwork(t));
        let thumbs: Vec<std::path::PathBuf> = self
            .likes
            .tracks()
            .iter()
            .rev()
            .filter_map(|t| self.row_artwork(t))
            .take(3)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        // Two columns wide, as tall as its neighbours.
        let (_, height) = playlist_card_size(cell);
        ArtCard::new("pinned-liked", ArtCardKind::Liked, t!("ytm-library-liked"))
            .size(cell * 2.0 + GRID_GAP, height)
            .image(art)
            .placeholder("♥", mixtape_theme::Color::rgb(0xB9, 0xA6, 0xE0))
            .eyebrow(IconName::Pin, t!("lib-pinned"))
            .meta(Some(IconName::Music), t!("lib-tracks", count = total))
            .meta(Some(IconName::Layers), t!("lib-services", count = services))
            .thumbs(thumbs)
            .col_span(2)
            .on_click(cx.listener(|this, _, _, cx| {
                this.lib.library_tab = LibraryTab::Liked;
                cx.notify();
            }))
            .on_play(cx.listener(|this, _, _, cx| {
                let ids = this.liked_ids();
                let context = crate::shell::ytmusic::QueueContext {
                    title: t!("ytm-library-liked"),
                    open: None,
                };
                this.play_collection(&ids, 0, Some(context), cx)
            }))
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

    /// Last line of a playlist card (the same information as `card_footer`, laid out for
    /// the cover cards).
    fn art_footer(
        &self,
        index: usize,
        cx: &App,
    ) -> ArtCardFooter {
        let c = &cx.theme().colors;
        let p = &self.lib.playlists[index];
        match p.kind {
            PlaylistKind::Shared => {
                let peers = p
                    .members
                    .iter()
                    .map(|m| {
                        crate::shell::widgets::peer_for(&m.name, &m.user, None)
                    })
                    .collect();
                let (dot, label) = if p.online > 0 {
                    (c.success.hsla(), t!("lib-online", count = p.online))
                } else {
                    (white().opacity(0.3), t!("presence-offline"))
                };
                ArtCardFooter::Presence { peers, dot, label: label.into() }
            }
            PlaylistKind::Local => ArtCardFooter::Note {
                icon: Some(Icon::new(IconName::Monitor).size(px(14.0)).into_any_element()),
                label: t!("lib-on-device").into(),
            },
            PlaylistKind::Imported => ArtCardFooter::Note {
                icon: Some(icons::service_icon(ProviderId::Spotify).into_any_element()),
                label: t!("lib-imported-from", service = "Spotify").into(),
            },
        }
    }

    pub(super) fn demo_card(
        &self,
        index: usize,
        cell: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.playlist_art_card(("libcard", index), index, cell, cx).into_any_element()
    }

    /// Cover card of a playlist (library and home): same look, same actions.
    pub(in crate::shell) fn playlist_art_card(
        &self,
        id: impl Into<ElementId>,
        index: usize,
        cell: f32,
        cx: &mut Context<Self>,
    ) -> ArtCard {
        let footer = self.art_footer(index, cx);
        let p = &self.lib.playlists[index];
        let playlist = p.id;
        let (width, height) = playlist_card_size(cell);
        let context_menu = cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
            this.open_menu(MenuTarget::Playlist(index), ev.position, Anchor::TopLeft, window, cx)
        });
        ArtCard::new(id, ArtCardKind::Playlist, p.title.clone())
            .size(width, height)
            .image(self.playlist_image(p))
            .placeholder(p.monogram.clone(), p.color)
            .when(self.lib.pinned.contains(&index), |card| {
                card.eyebrow(IconName::Pin, t!("lib-pinned"))
            })
            .meta(Some(IconName::Music), t!("lib-tracks", count = p.track_count))
            .meta(Some(IconName::Clock), hours(p.minutes))
            .footer(footer)
            .on_click(cx.listener(move |this, _, _, cx| this.open_lib_playlist(index, cx)))
            .on_play(cx.listener(move |this, _, _, cx| {
                if this.playlist_has_current(&playlist) {
                    this.toggle_play(cx);
                } else {
                    this.play_shared(playlist, 0, cx);
                }
            }))
            .decorate(move |d| d.on_mouse_down(MouseButton::Right, context_menu))
    }

    pub(super) fn service_card(
        &self,
        card: &Card,
        cell: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Card::Service { provider, index, title, subtitle, image, id } = card;
        let (provider, id) = (*provider, id.clone());
        let (monogram, color) = crate::library::placeholder(title, title);
        let (width, height) = playlist_card_size(cell);
        ArtCard::new(
            (SharedString::from(format!("lib-{provider:?}")), *index),
            ArtCardKind::Playlist,
            title.clone(),
        )
        .size(width, height)
        .image(image.as_deref().and_then(|u| self.artwork.lookup(u)))
        .placeholder(monogram, color)
        .meta(None, subtitle.clone())
        .footer(ArtCardFooter::Note {
            icon: Some(icons::service_icon(provider).into_any_element()),
            label: crate::shell::provider_label(provider).into(),
        })
        .on_click(cx.listener(move |this, _, _, cx| match provider {
            ProviderId::Spotify => this.open_spotify_playlist(id.clone(), cx),
            _ => this.open_album(id.clone(), cx),
        }))
        .into_any_element()
    }
}

/// Gap between the cards of the grid.
pub(super) const GRID_GAP: f32 = 16.0;

/// Size of a playlist card in a grid cell `cell` pixels wide: the mockup's 320 × 420.
pub(super) fn playlist_card_size(cell: f32) -> (f32, f32) {
    (cell, (cell * 420.0 / 320.0).round())
}
