//! Bibliothèque (maquette « Bibliothèque ») : onglets, filtres, tri, grille ou
//! liste, carte « Titres aimés » épinglée, cartes de playlist avec pairs et état.
//! Playlists de démo (partagées, locales, importées) et vraies playlists des
//! services connectés ; titres aimés de YouTube Music et Spotify.

use mixtape_core::ProviderId;
use mixtape_ui::components::{
    Button, ButtonSize, ButtonVariant, Chip, Cover, EmptyState, Icon, PresenceStack, Tabs,
    TrackRow, TrackState, select_box,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla, icons};

use super::collection::PlaylistKind;
use super::overlay::{MenuTarget, Modal};
use super::widgets::playlist_banner;
use super::ytmusic::View;
use super::{AppShell, Screen};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibraryTab {
    #[default]
    Playlists,
    Liked,
    Albums,
    Artists,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibraryFilter {
    #[default]
    All,
    Shared,
    Local,
    Imported,
    Service(ProviderId),
}

/// Tris proposés, dans l'ordre du sélecteur.
pub const SORTS: usize = 3;

/// Durée d'une playlist : « 2 h 31 » ou « 48 min ».
pub(super) fn hours(minutes: u32) -> String {
    if minutes >= 60 {
        t!(
            "duration-hm",
            h = minutes / 60,
            m = format!("{:02}", minutes % 60)
        )
    } else {
        t!("duration-m", m = minutes)
    }
}

/// Une carte de la grille : playlist de démo ou d'un service.
enum Card {
    Service {
        provider: ProviderId,
        index: usize,
        title: String,
        subtitle: String,
        image: Option<String>,
        id: String,
    },
}

impl AppShell {
    fn service_cards(&self) -> Vec<Card> {
        let mut cards = Vec::new();
        if let Some(View::Ready(lib)) = &self.browse.library {
            cards.extend(
                lib.playlists
                    .iter()
                    .enumerate()
                    .map(|(index, p)| Card::Service {
                        provider: ProviderId::YtMusic,
                        index,
                        title: p.title.clone(),
                        subtitle: p.subtitle.clone(),
                        image: p.thumbnail.clone(),
                        id: p.id.clone(),
                    }),
            );
        }
        if let Some(View::Ready(lib)) = &self.spotify_state.library {
            cards.extend(
                lib.playlists
                    .iter()
                    .enumerate()
                    .map(|(index, p)| Card::Service {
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
                    }),
            );
        }
        cards
    }

    fn liked_counts(&self) -> (usize, usize) {
        let mut total = self.likes.tracks().len();
        let mut services = usize::from(total > 0);
        if let Some(View::Ready(lib)) = &self.browse.library
            && !lib.liked.is_empty()
        {
            total += lib.liked.len();
            services += 1;
        }
        if let Some(View::Ready(lib)) = &self.spotify_state.library
            && !lib.liked.is_empty()
        {
            total += lib.liked.len();
            services += 1;
        }
        (total, services)
    }

    fn pinned_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let (total, services) = self.liked_counts();
        // Bannière : la pochette du dernier titre aimé, agrandie ; à défaut, le
        // dégradé violet du cœur.
        let art = self.likes.tracks().last().and_then(|t| self.row_artwork(t));
        playlist_banner(art, mixtape_theme::Color::rgb(0xB9, 0xA6, 0xE0), px(12.0))
            .id("pinned-liked")
            .flex()
            .items_end()
            .gap(px(18.0))
            .col_span(2)
            .h_full()
            .p(px(16.0))
            .text_color(white())
            .border_1()
            .border_color(c.text_primary.alpha(0.07))
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.library_tab = LibraryTab::Liked;
                cx.notify();
            }))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(121.0))
                    .rounded(px(10.0))
                    .bg(linear_gradient(
                        135.0,
                        linear_color_stop(rgb(0xB9A6E0), 0.0),
                        linear_color_stop(rgb(0xE77B6B), 1.0),
                    ))
                    .text_color(c.on_accent.hsla())
                    .child(Icon::new(IconName::Heart).size(px(34.0))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .pb(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(white().opacity(0.75))
                            .child(t!("lib-pinned").to_uppercase()),
                    )
                    .child(
                        div()
                            .text_size(px(26.0))
                            .font_weight(FontWeight::BOLD)
                            .child(t!("ytm-library-liked")),
                    )
                    .child(
                        div()
                            .text_size(px(14.0))
                            .text_color(white().opacity(0.85))
                            .child(t!("lib-liked-meta", tracks = total, services = services)),
                    ),
            )
            .into_any_element()
    }

    /// Bas de carte : pairs et présence, appareil, ou service d'origine.
    fn card_footer(&self, index: usize, cx: &App) -> Div {
        let c = &cx.theme().colors;
        let p = &self.playlists[index];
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
                    .map(|m| super::widgets::peer_for(&m.name, &m.user, Some(m.me || m.online())))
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

    fn demo_card(&self, index: usize, cell: f32, cx: &mut Context<Self>) -> AnyElement {
        let footer = self.card_footer(index, cx);
        let theme = cx.theme();
        let c = &theme.colors;
        let p = &self.playlists[index];
        let side = (cell - 24.0).max(40.0);
        let hover_bg = c.surface_raised.mix(c.text_primary, 0.04).alpha(0.9);
        let group = SharedString::from(format!("libcard-{index}"));
        div()
            .id(("libcard", index))
            .group(group.clone())
            .flex()
            .flex_col()
            .gap(px(8.0))
            .p(px(12.0))
            .rounded(px(12.0))
            .bg(c.surface_raised.alpha(0.72))
            .border_1()
            .border_color(c.text_primary.alpha(0.06))
            .cursor_pointer()
            .hover(move |s| s.bg(hover_bg))
            .on_click(cx.listener(move |this, _, _, cx| this.open_lib_playlist(index, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                    this.open_menu(
                        MenuTarget::Playlist(index),
                        ev.position,
                        Anchor::TopLeft,
                        window,
                        cx,
                    )
                }),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .items_end()
                    .justify_between()
                    .size(px(side))
                    .p(px(12.0))
                    .rounded(px(8.0))
                    .overflow_hidden()
                    // Couleur, bord et reflet du monogramme seulement sans image :
                    // sous une pochette, ils dépassent en liseré coloré.
                    .when(p.cover.is_none(), |d| {
                        d.bg(p.color.hsla())
                            .border_1()
                            .border_color(white().opacity(0.10))
                            .child(div().absolute().top_0().left_0().size_full().bg(
                                linear_gradient(
                                    180.0,
                                    linear_color_stop(white().opacity(0.14), 0.0),
                                    linear_color_stop(white().opacity(0.0), 0.55),
                                ),
                            ))
                    })
                    .when_some(p.cover.clone(), |d, path| {
                        d.child(
                            img(path)
                                .absolute()
                                .top_0()
                                .left_0()
                                .size_full()
                                .rounded(px(8.0))
                                .object_fit(ObjectFit::Cover),
                        )
                    })
                    .when(p.cover.is_none(), |d| {
                        d.child(
                            div()
                                .text_size(px(26.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(c.on_accent.hsla())
                                .child(p.monogram.clone()),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(40.0))
                            .rounded_full()
                            .bg(c.surface.hsla())
                            .text_color(c.accent.hsla())
                            .invisible()
                            .group_hover(group, |s| s.visible())
                            .child(Icon::new(IconName::Play).size(px(16.0))),
                    ),
            )
            .child(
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
                            .when(self.pinned.contains(&index), |d| {
                                d.child(
                                    div()
                                        .text_color(c.accent.hsla())
                                        .child(Icon::new(IconName::Pin).size(px(12.0))),
                                )
                            }),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(t!(
                                "lib-card-meta",
                                tracks = p.track_count,
                                duration = hours(p.minutes)
                            )),
                    ),
            )
            .child(footer.pt(px(2.0)))
            .into_any_element()
    }

    fn service_card(&self, card: &Card, cell: f32, cx: &mut Context<Self>) -> AnyElement {
        let Card::Service {
            provider,
            index,
            title,
            subtitle,
            image,
            id,
        } = card;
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

    fn visible_playlists(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.playlists.len())
            .filter(|&i| {
                let k = self.playlists[i].kind;
                match self.library_filter {
                    LibraryFilter::All => true,
                    LibraryFilter::Shared => k == PlaylistKind::Shared,
                    LibraryFilter::Local => k == PlaylistKind::Local,
                    LibraryFilter::Imported => k == PlaylistKind::Imported,
                    LibraryFilter::Service(_) => false,
                }
            })
            .collect();
        match self.library_sort {
            1 => v.sort_by_key(|&i| self.playlists[i].title.to_lowercase()),
            2 => v.sort_by_key(|&i| std::cmp::Reverse(self.playlists[i].track_count)),
            _ => {}
        }
        // Les playlists épinglées passent devant.
        v.sort_by_key(|i| !self.pinned.contains(i));
        v
    }

    fn playlists_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let width = self.main_width;
        let (cols, cell) = super::home::auto_fill(width, 180.0, 16.0);
        let services: Vec<Card> = self
            .service_cards()
            .into_iter()
            .filter(|c| match (self.library_filter, c) {
                (LibraryFilter::All, _) => true,
                (LibraryFilter::Service(p), Card::Service { provider, .. }) => p == *provider,
                (_, Card::Service { .. }) => false,
            })
            .collect();
        let visible = self.visible_playlists();
        if self.playlists.is_empty() && services.is_empty() {
            return self.library_empty(cx);
        }
        if self.library_list {
            return self.playlists_list(&visible, cx);
        }
        let mut cards: Vec<AnyElement> = Vec::new();
        if self.library_filter == LibraryFilter::All && cols >= 3 {
            cards.push(self.pinned_card(cx));
        }
        cards.extend(visible.iter().map(|&i| self.demo_card(i, cell, cx)));
        cards.extend(services.iter().map(|c| self.service_card(c, cell, cx)));
        let mut body = div().flex().flex_col().gap(px(28.0)).child(
            div()
                .grid()
                .grid_cols(cols as u16)
                .gap(px(16.0))
                .children(cards),
        );
        if !self.library.is_empty() && self.library_filter == LibraryFilter::All {
            body = body.child(self.local_files(cx));
        }
        body.into_any_element()
    }

    fn playlists_list(&self, visible: &[usize], cx: &mut Context<Self>) -> AnyElement {
        let rows: Vec<AnyElement> = visible
            .iter()
            .map(|&i| {
                let footer = self.card_footer(i, cx);
                let theme = cx.theme();
                let c = &theme.colors;
                let p = &self.playlists[i];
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
                            .image(p.cover.clone()),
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
            .children(rows)
            .into_any_element()
    }

    fn local_files(&self, cx: &mut Context<Self>) -> AnyElement {
        let current_path = self
            .queue
            .current()
            .and_then(|t| self.local_track(t))
            .map(|t| t.path.clone());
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
            .children(self.library.iter().enumerate().map(|(i, track)| {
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

    /// Titres aimés connus (YouTube Music puis Spotify), du catalogue.
    fn liked_remote(&self) -> Vec<super::search::RemoteTrack> {
        self.liked_ids()
            .iter()
            .filter_map(|id| self.catalog.get(id).cloned())
            .collect()
    }

    /// Onglets Albums et Artistes : regroupement des titres aimés.
    fn collections_tab(&self, albums: bool, cx: &mut Context<Self>) -> AnyElement {
        use std::collections::BTreeMap;
        let theme = cx.theme();
        let c = theme.colors.clone();
        // (nom, sous-titre, identifiant de page YouTube Music, nombre de titres,
        // image : pochette d'un titre pour un album, photo pour un artiste)
        type Group = (
            String,
            String,
            Option<String>,
            usize,
            Option<std::path::PathBuf>,
        );
        let mut groups: BTreeMap<String, Group> = BTreeMap::new();
        for t in self.liked_remote() {
            let (name, sub, page) = if albums {
                match &t.album {
                    Some(a) if !a.is_empty() => (a.clone(), t.artist.clone(), t.album_id.clone()),
                    _ => continue,
                }
            } else {
                let first = t
                    .artist
                    .split([',', '&'])
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .to_owned();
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
                        if albums {
                            IconName::Album
                        } else {
                            IconName::User
                        },
                        if albums {
                            t!("lib-albums-empty")
                        } else {
                            t!("lib-artists-empty")
                        },
                    )
                    .body(t!("lib-collections-body")),
                )
                .into_any_element();
        }
        let mut list: Vec<_> = groups.into_values().collect();
        list.sort_by(|a, b| b.3.cmp(&a.3).then(a.0.cmp(&b.0)));
        let (cols, cell) = super::home::auto_fill(self.main_width, 180.0, 16.0);
        div()
            .grid()
            .grid_cols(cols as u16)
            .gap(px(16.0))
            .children(
                list.into_iter()
                    .enumerate()
                    .map(|(i, (name, sub, page, count, image))| {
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
                            .when(page.is_some(), |d| {
                                d.cursor_pointer().hover(move |s| s.bg(hover))
                            })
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
                    }),
            )
            .into_any_element()
    }

    fn liked_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let ids = self.liked_ids();
        let rows: Vec<AnyElement> = ids
            .iter()
            .enumerate()
            .filter_map(|(i, id)| self.catalog.get(id).map(|t| (i, t.clone())))
            .map(|(i, t)| self.result_row(i, &t, cx).into_any_element())
            .collect();
        if rows.is_empty() {
            let connected = self.ytmusic.is_signed_in() || self.spotify.is_connected();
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
                                    this.settings_tab = super::settings_page::SettingsTab::Accounts;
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
                            let context = super::ytmusic::QueueContext {
                                title: t!("ytm-library-liked"),
                                open: None,
                            };
                            this.play_collection(&ids, 0, Some(context), cx)
                        })),
                ),
            )
            .child(div().flex().flex_col().gap(px(2.0)).children(rows))
            .into_any_element()
    }

    pub(super) fn library_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.library_tab {
            LibraryTab::Playlists => self.playlists_tab(cx),
            LibraryTab::Liked => self.liked_tab(cx),
            LibraryTab::Albums => self.collections_tab(true, cx),
            LibraryTab::Artists => self.collections_tab(false, cx),
        };
        let theme = cx.theme();
        let c = &theme.colors;
        let count = |k: PlaylistKind| self.playlists.iter().filter(|p| p.kind == k).count();
        let services: Vec<(ProviderId, usize)> = [ProviderId::YtMusic, ProviderId::Spotify]
            .into_iter()
            .map(|p| {
                let n = self
                    .service_cards()
                    .iter()
                    .filter(|c| {
                        let Card::Service { provider, .. } = c;
                        *provider == p
                    })
                    .count();
                (p, n)
            })
            .filter(|(_, n)| *n > 0)
            .collect();
        let tab_index = match self.library_tab {
            LibraryTab::Playlists => 0,
            LibraryTab::Liked => 1,
            LibraryTab::Albums => 2,
            LibraryTab::Artists => 3,
        };
        let tab = |value: LibraryTab| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                this.library_tab = value;
                cx.notify();
            })
        };
        let filter = self.library_filter;
        let chip = |id: &'static str, label: String, n: usize, value: LibraryFilter| {
            Chip::new(id, label)
                .count(n)
                .selected(filter == value)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.library_filter = value;
                    cx.notify();
                }))
        };
        let sort_label = match self.library_sort {
            1 => t!("lib-sort-name"),
            2 => t!("lib-sort-size"),
            _ => t!("lib-sort-recent"),
        };
        let toggle = |id: &'static str, icon: IconName, on: bool, list: bool| {
            let hover = c.text_primary.hsla();
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .size(px(30.0))
                .rounded(px(7.0))
                .cursor_pointer()
                .when(on, |d| {
                    d.bg(c.text_primary.alpha(0.08)).text_color(c.accent.hsla())
                })
                .when(!on, |d| {
                    d.text_color(c.text_secondary.hsla())
                        .hover(move |s| s.text_color(hover))
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.library_list = list;
                    cx.notify();
                }))
                .child(Icon::new(icon).size(px(16.0)))
        };
        let mut chips = div()
            .flex()
            .flex_wrap()
            .gap(px(8.0))
            .child(chip(
                "lib-all",
                t!("lib-filter-all"),
                self.playlists.len() + self.service_cards().len(),
                LibraryFilter::All,
            ))
            .child(chip(
                "lib-shared",
                t!("lib-filter-shared"),
                count(PlaylistKind::Shared),
                LibraryFilter::Shared,
            ))
            .child(chip(
                "lib-local",
                t!("lib-filter-local"),
                count(PlaylistKind::Local),
                LibraryFilter::Local,
            ))
            .child(chip(
                "lib-imported",
                t!("lib-filter-imported"),
                count(PlaylistKind::Imported),
                LibraryFilter::Imported,
            ));
        for (p, n) in services {
            chips = chips.child(
                Chip::new(
                    SharedString::from(format!("lib-svc-{p:?}")),
                    super::provider_label(p),
                )
                .count(n)
                .selected(filter == LibraryFilter::Service(p))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.library_filter = LibraryFilter::Service(p);
                    cx.notify();
                })),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(theme.typography.size_xl))
                            .font_weight(FontWeight::BOLD)
                            .child(t!("nav-library")),
                    )
                    .child(
                        Button::new("lib-new-playlist")
                            .label(t!("np-title"))
                            .icon(IconName::Plus)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_modal(
                                    Modal::NewPlaylist {
                                        color: 3,
                                        shared: true,
                                    },
                                    window,
                                    cx,
                                )
                            })),
                    ),
            )
            .child(
                Tabs::new("lib-tabs", tab_index)
                    .tab(t!("lib-tab-playlists"), tab(LibraryTab::Playlists))
                    .tab(t!("ytm-library-liked"), tab(LibraryTab::Liked))
                    .tab(t!("lib-tab-albums"), tab(LibraryTab::Albums))
                    .tab(t!("lib-tab-artists"), tab(LibraryTab::Artists)),
            )
            .when(self.library_tab == LibraryTab::Playlists, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .child(chips)
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    select_box("lib-sort", t!("lib-sort", sort = sort_label), cx)
                                        .w(px(196.0))
                                        .text_size(px(13.0))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.library_sort = (this.library_sort + 1) % SORTS;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(2.0))
                                        .p(px(3.0))
                                        .rounded(px(9.0))
                                        .border_1()
                                        .border_color(c.text_primary.alpha(0.1))
                                        .child(toggle(
                                            "lib-grid",
                                            IconName::Grid,
                                            !self.library_list,
                                            false,
                                        ))
                                        .child(toggle(
                                            "lib-list",
                                            IconName::List,
                                            self.library_list,
                                            true,
                                        )),
                                ),
                        ),
                )
            })
            .child(body)
    }
}
