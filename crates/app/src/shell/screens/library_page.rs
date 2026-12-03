//! Library ("Library" mockup): tabs, filters, sort, grid or list, the pinned
//! "Liked tracks" card, and playlist cards with peers and status. Demo playlists
//! (shared, local, imported) and real playlists from connected services; liked
//! tracks from YouTube Music and Spotify.

use mixtape_core::ProviderId;
use mixtape_ui::components::{
    Button, ButtonSize, ButtonVariant, Chip, Cover, EmptyState, Icon, PresenceStack, Tabs,
    TrackRow, TrackState, select_box,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla, icons};

use crate::shell::collection::PlaylistKind;
use crate::shell::home::{CardTile, card_surface};
use crate::shell::overlay::{MenuTarget, Modal};
use crate::shell::widgets::playlist_banner;
use crate::shell::ytmusic::View;
use crate::shell::{AppShell, Screen};

mod cards;
mod tabs;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LibraryTab {
    #[default]
    Playlists,
    Liked,
    Albums,
    Artists,
    History,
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

/// Sort options, in selector order.
pub const SORTS: usize = 3;

/// Playlist duration: "2 h 31" or "48 min".
pub(in crate::shell) fn hours(minutes: u32) -> String {
    if minutes >= 60 {
        t!("duration-hm", h = minutes / 60, m = format!("{:02}", minutes % 60))
    } else {
        t!("duration-m", m = minutes)
    }
}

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
    pub(in crate::shell) fn library_page(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let body = match self.lib.library_tab {
            LibraryTab::Playlists => self.playlists_tab(cx),
            LibraryTab::Liked => self.liked_tab(cx),
            LibraryTab::Albums => self.collections_tab(true, cx),
            LibraryTab::Artists => self.collections_tab(false, cx),
            LibraryTab::History => self.history_tab(cx),
        };
        let theme = cx.theme();
        let c = &theme.colors;
        let count = |k: PlaylistKind| self.lib.playlists.iter().filter(|p| p.kind == k).count();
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
        let tab_index = match self.lib.library_tab {
            LibraryTab::Playlists => 0,
            LibraryTab::Liked => 1,
            LibraryTab::Albums => 2,
            LibraryTab::Artists => 3,
            LibraryTab::History => 4,
        };
        let tab = |value: LibraryTab| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                this.lib.library_tab = value;
                cx.notify();
            })
        };
        let filter = self.lib.library_filter;
        let chip = |id: &'static str, label: String, n: usize, value: LibraryFilter| {
            Chip::new(id, label).count(n).selected(filter == value).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.lib.library_filter = value;
                    cx.notify();
                },
            ))
        };
        let sort_label = match self.lib.library_sort {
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
                .when(on, |d| d.bg(c.text_primary.alpha(0.08)).text_color(c.accent.hsla()))
                .when(!on, |d| {
                    d.text_color(c.text_secondary.hsla()).hover(move |s| s.text_color(hover))
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.lib.library_list = list;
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
                self.lib.playlists.len() + self.service_cards().len(),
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
                    crate::shell::provider_label(p),
                )
                .count(n)
                .selected(filter == LibraryFilter::Service(p))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.lib.library_filter = LibraryFilter::Service(p);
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
                                    Modal::NewPlaylist { color: 3, shared: true },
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
                    .tab(t!("lib-tab-artists"), tab(LibraryTab::Artists))
                    .tab(t!("lib-tab-history"), tab(LibraryTab::History)),
            )
            .when(self.lib.library_tab == LibraryTab::Playlists, |d| {
                d.child(
                    div().flex().items_center().justify_between().gap(px(12.0)).child(chips).child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                select_box("lib-sort", t!("lib-sort", sort = sort_label), cx)
                                    .w(px(196.0))
                                    .text_size(px(13.0))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.lib.library_sort = (this.lib.library_sort + 1) % SORTS;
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
                                        !self.lib.library_list,
                                        false,
                                    ))
                                    .child(toggle(
                                        "lib-list",
                                        IconName::List,
                                        self.lib.library_list,
                                        true,
                                    )),
                            ),
                    ),
                )
            })
            .child(body)
    }
}
