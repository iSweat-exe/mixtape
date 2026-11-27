//! Playlist partagée (maquette « Playlist partagée ») : en-tête, actions,
//! tableau des pistes (source, ajouté par, durée, repli, hors ligne) et
//! panneaux Membres et Historique. Contenu de démo jusqu'au P2P (milestone 9-10).

use mixtape_core::ProviderId;
use mixtape_ui::components::{
    Avatar, Cover, Equalizer, Icon, IconButton, Peer, TextField, checkbox, format_duration,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla, glow, icons};

use super::AppShell;
use super::library_page::hours;
use super::overlay::{MenuTarget, Modal, role_label};
use crate::demo::{self, PeerLink, PlaylistKind, RowState};

const COL_NUM: f32 = 36.0;
const COL_SOURCE: f32 = 150.0;
const COL_ADDED: f32 = 130.0;
const COL_DURATION: f32 = 56.0;

impl AppShell {
    /// Bouton en pilule de la rangée d'actions (Lecture, Aléatoire…).
    fn pill(
        &self,
        id: &'static str,
        icon: IconName,
        label: String,
        primary: bool,
        cx: &App,
    ) -> Stateful<Div> {
        let c = &cx.theme().colors;
        let hover = if primary {
            c.accent.mix(mixtape_theme::Color::WHITE, 0.12).hsla()
        } else {
            c.text_primary.alpha(0.08)
        };
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(9.0))
            .h(px(43.0))
            .px(px(20.0))
            .rounded_full()
            .cursor_pointer()
            .text_size(px(15.0))
            .font_weight(FontWeight::SEMIBOLD)
            .when(primary, |d| {
                d.bg(c.accent.hsla())
                    .text_color(c.on_accent.hsla())
                    .shadow(vec![BoxShadow {
                        color: c.accent.alpha(0.35),
                        offset: point(px(0.0), px(6.0)),
                        blur_radius: px(20.0),
                        spread_radius: px(0.0),
                        inset: false,
                    }])
            })
            .when(!primary, |d| {
                d.bg(c.surface.alpha(0.35))
                    .border_1()
                    .border_color(c.text_primary.alpha(0.14))
            })
            .hover(move |s| s.bg(hover))
            .child(Icon::new(icon).size(px(16.0)))
            .child(label)
    }

    fn playlist_header(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let p = &self.playlists[index];
        let owner = p.members.first() == Some(&"me");
        let eyebrow = match (p.kind, owner) {
            (PlaylistKind::Shared, true) => t!("pl-eyebrow-owner"),
            (PlaylistKind::Shared, false) => t!("pl-eyebrow-shared"),
            (PlaylistKind::Local, _) => t!("pl-eyebrow-local"),
            (PlaylistKind::Imported, _) => t!("pl-eyebrow-imported"),
        };
        div()
            .flex()
            .items_end()
            .gap(px(24.0))
            .child(
                div()
                    .shadow(vec![BoxShadow {
                        color: hsla(0.0, 0.0, 0.0, 0.4),
                        offset: point(px(0.0), px(14.0)),
                        blur_radius: px(36.0),
                        spread_radius: px(0.0),
                        inset: false,
                    }])
                    .rounded(px(10.0))
                    .child(
                        Cover::new(p.monogram, p.color)
                            .size(px(168.0))
                            .radius(px(10.0)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(8.0))
                    .pb(px(4.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.text_primary.alpha(0.7))
                            .child(eyebrow.to_uppercase()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(46.0))
                            .line_height(relative(1.1))
                            .font_weight(FontWeight::BOLD)
                            .child(p.title),
                    )
                    .when(!p.description.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(14.5))
                                .text_color(c.text_primary.alpha(0.78))
                                .child(p.description),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.0))
                            .text_size(px(13.5))
                            .text_color(c.text_primary.alpha(0.72))
                            .child(t!(
                                "pl-meta",
                                tracks = p.track_count,
                                duration = hours(p.minutes)
                            ))
                            .when(p.kind == PlaylistKind::Shared, |d| {
                                let online = p.online > 0;
                                let tint = if online { c.success } else { c.text_secondary };
                                d.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(7.0))
                                        .h(px(26.0))
                                        .px(px(11.0))
                                        .rounded_full()
                                        .bg(tint.alpha(0.13))
                                        .text_color(tint.hsla())
                                        .child(div().size(px(6.0)).rounded_full().bg(tint.hsla()))
                                        .child(if online {
                                            t!("pl-peers-online", count = p.online)
                                        } else {
                                            t!("pl-peers-offline")
                                        }),
                                )
                            }),
                    ),
            )
    }

    fn playlist_actions(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let shared = self.playlists[index].kind == PlaylistKind::Shared;
        let play = self.pill("pl-play", IconName::Play, t!("pl-play"), true, cx);
        let shuffle = self.pill("pl-shuffle", IconName::Shuffle, t!("pl-shuffle"), false, cx);
        let invite = self.pill("pl-invite", IconName::UserPlus, t!("pl-invite"), false, cx);
        let together = self.pill(
            "pl-together",
            IconName::Headphones,
            t!("pl-together"),
            false,
            cx,
        );
        let c = &cx.theme().colors;
        div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(play)
            .child(shuffle.on_click(cx.listener(|this, _, _, cx| this.toggle_shuffle(cx))))
            .when(shared, |d| {
                d.child(invite.on_click(cx.listener(move |this, _, window, cx| {
                    this.open_modal(
                        Modal::Share {
                            playlist: index,
                            removed: Vec::new(),
                        },
                        window,
                        cx,
                    )
                })))
                .child(together)
            })
            .child(
                div()
                    .id("pl-more")
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(43.0))
                    .rounded_full()
                    .border_1()
                    .border_color(c.text_primary.alpha(0.14))
                    .cursor_pointer()
                    .hover(|s| s.bg(white().opacity(0.06)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            let at = ev.position + point(px(0.0), px(24.0));
                            this.open_menu(
                                MenuTarget::Playlist(index),
                                at,
                                Anchor::TopLeft,
                                window,
                                cx,
                            )
                        }),
                    )
                    .child(Icon::new(IconName::More).size(px(18.0))),
            )
            .child(div().flex_1())
            .child(
                div()
                    .w(px(265.0))
                    .child(TextField::new(&self.inputs.playlist_filter).icon(IconName::Search)),
            )
    }

    fn header_cell(text: String, cx: &App) -> Div {
        div()
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(cx.theme().colors.text_secondary.hsla())
            .child(text.to_uppercase())
    }

    fn click_row(&mut self, row: usize, ev: &ClickEvent, cx: &mut Context<Self>) {
        let m = ev.modifiers();
        if m.control || m.platform {
            if !self.selected_rows.remove(&row) {
                self.selected_rows.insert(row);
            }
        } else if m.shift {
            let anchor = self.selected_rows.iter().next().copied().unwrap_or(row);
            let (a, b) = (anchor.min(row), anchor.max(row));
            self.selected_rows = (a..=b).collect();
        } else {
            self.selected_rows.clear();
        }
        cx.notify();
    }

    fn track_table(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let filter = self.inputs.playlist_filter.read(cx).value().to_lowercase();
        let now_title = self.now_playing().map(|n| n.title);
        let playing = self.is_playing();
        let premium = self.spotify.can_stream();
        let selecting = !self.selected_rows.is_empty();
        let theme = cx.theme();
        let c = &theme.colors;
        let mono = theme.typography.font_mono.clone();
        let header = div()
            .flex()
            .items_center()
            .gap(px(14.0))
            .h(px(36.0))
            .px(px(14.0))
            .border_b_1()
            .border_color(c.text_primary.alpha(0.08))
            .child(Self::header_cell("#".into(), cx).w(px(COL_NUM)))
            .child(Self::header_cell(t!("pl-col-title"), cx).flex_1())
            .child(Self::header_cell(t!("pl-col-source"), cx).w(px(COL_SOURCE)))
            .child(Self::header_cell(t!("pl-col-added"), cx).w(px(COL_ADDED)))
            .child(
                Self::header_cell(t!("pl-col-duration"), cx)
                    .w(px(COL_DURATION))
                    .flex()
                    .justify_end(),
            );
        let rows = self
            .playlist_rows
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                filter.is_empty()
                    || r.title.to_lowercase().contains(&filter)
                    || r.artist.to_lowercase().contains(&filter)
            })
            .map(|(i, r)| {
                let current = now_title.as_deref() == Some(r.title);
                let unavailable = matches!(r.state, RowState::NeedsPremium { .. }) && !premium;
                let pending = r.state == RowState::PendingOffline;
                let selected = self.selected_rows.contains(&i);
                let hover = c.text_primary.alpha(0.04);
                let added = if r.added_by == "me" {
                    t!("you")
                } else {
                    r.added_by.to_owned()
                };
                // Titre Spotify lu ailleurs faute de Premium.
                let read_via = r.provider == ProviderId::Spotify && !premium && !unavailable;
                let num: AnyElement = if selecting {
                    checkbox(selected, cx).into_any_element()
                } else if current && playing {
                    Equalizer::new(("pl-eq", i)).into_any_element()
                } else if unavailable {
                    div()
                        .text_color(c.danger.hsla())
                        .child(Icon::new(IconName::AlertCircle).size(px(16.0)))
                        .into_any_element()
                } else {
                    div().child((i + 1).to_string()).into_any_element()
                };
                let title_block = div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.0))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if current {
                                c.accent.hsla()
                            } else if unavailable {
                                c.text_secondary.hsla()
                            } else {
                                c.text_primary.hsla()
                            })
                            .child(if unavailable {
                                format!("{} · {}", r.title, r.artist)
                            } else {
                                r.title.to_owned()
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .line_height(relative(1.35))
                            .text_color(if pending {
                                c.accent.hsla()
                            } else {
                                c.text_secondary.hsla()
                            })
                            .child(if unavailable {
                                let score = match r.state {
                                    RowState::NeedsPremium { score } => score,
                                    _ => 0,
                                };
                                t!("pl-needs-premium", score = score)
                            } else if pending {
                                t!("pl-pending")
                            } else {
                                r.artist.to_owned()
                            }),
                    )
                    .when(unavailable, |d| {
                        d.child(
                            div()
                                .flex()
                                .gap(px(8.0))
                                .pt(px(6.0))
                                .child(
                                    div()
                                        .id(("pl-use", i))
                                        .flex()
                                        .items_center()
                                        .h(px(26.0))
                                        .px(px(12.0))
                                        .rounded_full()
                                        .bg(c.accent.hsla())
                                        .text_color(c.on_accent.hsla())
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            if let Some(r) = this.playlist_rows.get_mut(i) {
                                                r.state = RowState::Normal;
                                                r.provider = ProviderId::YtMusic;
                                            }
                                            cx.notify();
                                        }))
                                        .child(t!("pl-use")),
                                )
                                .child(
                                    div()
                                        .id(("pl-compare", i))
                                        .flex()
                                        .items_center()
                                        .h(px(26.0))
                                        .px(px(12.0))
                                        .rounded_full()
                                        .border_1()
                                        .border_color(c.text_primary.alpha(0.18))
                                        .text_size(px(13.0))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.open_modal(
                                                Modal::Replace {
                                                    row: i,
                                                    remember: true,
                                                },
                                                window,
                                                cx,
                                            )
                                        }))
                                        .child(t!("pl-compare")),
                                ),
                        )
                    });
                div()
                    .id(("pl-row", i))
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .min_h(px(60.0))
                    .px(px(14.0))
                    .py(px(if unavailable { 12.0 } else { 6.0 }))
                    .rounded(px(10.0))
                    .border_1()
                    .text_size(px(14.0))
                    .map(|d| {
                        if current {
                            d.bg(c.accent.alpha(0.13))
                                .border_color(c.accent.alpha(0.55))
                        } else if selected {
                            d.bg(c.accent.alpha(0.08)).border_color(c.accent.alpha(0.4))
                        } else if unavailable {
                            d.bg(c.surface_raised.alpha(0.6))
                                .border_color(transparent_black())
                        } else if pending {
                            d.border_dashed().border_color(c.text_primary.alpha(0.22))
                        } else {
                            d.border_color(transparent_black())
                                .hover(move |s| s.bg(hover))
                        }
                    })
                    .on_click(
                        cx.listener(move |this, ev: &ClickEvent, _, cx| this.click_row(i, ev, cx)),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                            let target = if this.selected_rows.len() > 1
                                && this.selected_rows.contains(&i)
                            {
                                MenuTarget::Selection
                            } else {
                                this.selected_rows.clear();
                                MenuTarget::PlaylistRow(i)
                            };
                            this.open_menu(target, ev.position, Anchor::TopLeft, window, cx)
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .w(px(COL_NUM))
                            .text_color(c.text_secondary.hsla())
                            .child(num),
                    )
                    .child(title_block)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_none()
                            .w(px(COL_SOURCE))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(7.0))
                                    .child(icons::service_icon(r.provider))
                                    .child(super::provider_label(r.provider)),
                            )
                            .when(read_via, |d| {
                                d.child(
                                    div()
                                        .pl(px(21.0))
                                        .text_size(px(12.0))
                                        .text_color(c.text_secondary.hsla())
                                        .child(t!("pl-read-via", service = "YT Music")),
                                )
                            }),
                    )
                    .child(div().flex_none().w(px(COL_ADDED)).child(added))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .justify_end()
                            .w(px(COL_DURATION))
                            .font_family(mono.clone())
                            .text_size(px(13.0))
                            .child(format_duration(r.duration_ms)),
                    )
            })
            .collect::<Vec<_>>();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(4.0))
            .child(header)
            .children(rows)
    }

    fn members_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let members = demo::members();
        let hover = c.text_primary.alpha(0.05);
        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .p(px(18.0))
            .rounded(px(14.0))
            .bg(c.surface_raised.alpha(0.72))
            .border_1()
            .border_color(c.text_primary.alpha(0.06))
            .child(
                div()
                    .text_size(px(16.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("pl-members", count = members.len())),
            )
            .children(members.into_iter().enumerate().map(|(i, m)| {
                let peer = demo::peer(m.name);
                let (ring, sub) = match m.link {
                    None => (c.success.hsla(), t!("pl-devices", count = m.devices)),
                    Some(PeerLink::Direct) => (c.success.hsla(), t!("peer-direct")),
                    Some(PeerLink::Relay) => (c.warning.hsla(), t!("peer-relay")),
                    Some(PeerLink::SeenDaysAgo(_)) => {
                        (c.text_secondary.alpha(0.5), t!("presence-offline"))
                    }
                };
                let name = if m.name == "me" {
                    t!("you")
                } else {
                    peer.name.to_string()
                };
                let role = role_label(m.name);
                let is_me = m.name == "me";
                div()
                    .id(("member", i))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .p(px(4.0))
                    .rounded(px(8.0))
                    .when(!is_me, |d| d.cursor_pointer().hover(move |s| s.bg(hover)))
                    .when(!is_me, |d| {
                        d.on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                                cx.stop_propagation();
                                this.open_menu(
                                    MenuTarget::Friend(i),
                                    ev.position,
                                    Anchor::TopRight,
                                    window,
                                    cx,
                                )
                            }),
                        )
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                                this.open_menu(
                                    MenuTarget::Friend(i),
                                    ev.position,
                                    Anchor::TopRight,
                                    window,
                                    cx,
                                )
                            }),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(38.0))
                            .rounded_full()
                            .border_2()
                            .border_color(ring)
                            .child(
                                Avatar::new(Peer {
                                    online: None,
                                    ..peer
                                })
                                .diameter(30.0),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(name),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(sub),
                            ),
                    )
                    .child(
                        div()
                            .px(px(10.0))
                            .py(px(3.0))
                            .rounded_full()
                            .border_1()
                            .border_color(c.text_primary.alpha(0.15))
                            .text_size(px(12.0))
                            .text_color(c.text_primary.alpha(0.85))
                            .child(role),
                    )
            }))
    }

    fn history_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .p(px(18.0))
            .rounded(px(14.0))
            .bg(c.surface_raised.alpha(0.72))
            .border_1()
            .border_color(c.text_primary.alpha(0.06))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t!("pl-history")),
                    )
                    .when(!self.history.is_empty(), |d| {
                        d.child(
                            div()
                                .id("history-clear")
                                .text_size(px(13.0))
                                .text_color(c.text_primary.alpha(0.8))
                                .underline()
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.history.clear();
                                    cx.notify();
                                }))
                                .child(t!("pl-history-clear")),
                        )
                    }),
            )
            .when(self.history.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(13.0))
                        .text_color(c.text_secondary.hsla())
                        .child(t!("pl-history-empty")),
                )
            })
            .children(self.history.iter().enumerate().map(|(i, e)| {
                let peer = demo::peer(e.who);
                let who = if e.who == "me" {
                    t!("you-capital")
                } else {
                    peer.name.to_string()
                };
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .w(px(38.0))
                            .flex_none()
                            .font_family(theme.typography.font_mono.clone())
                            .text_size(px(11.5))
                            .text_color(c.text_secondary.hsla())
                            .child(e.when),
                    )
                    .child(
                        Avatar::new(Peer {
                            online: None,
                            ..peer
                        })
                        .diameter(24.0),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(13.0))
                            .line_height(relative(1.35))
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(4.0))
                                    .child(div().font_weight(FontWeight::SEMIBOLD).child(who))
                                    .child(e.action),
                            ),
                    )
                    .child(
                        IconButton::new(
                            ("history-remove", i),
                            IconName::Close,
                            t!("pl-history-remove"),
                        )
                        .size(px(24.0), px(14.0))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if i < this.history.len() {
                                this.history.remove(i);
                            }
                            cx.notify();
                        })),
                    )
            }))
    }

    pub(super) fn playlist_page(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        if index >= self.playlists.len() {
            return div().into_any_element();
        }
        let color = self.playlists[index].color;
        let shared = self.playlists[index].kind == PlaylistKind::Shared;
        let header = self.playlist_header(index, cx).into_any_element();
        let actions = self.playlist_actions(index, cx).into_any_element();
        let table = self.track_table(cx).into_any_element();
        let side: Vec<AnyElement> = if shared {
            vec![
                self.members_panel(cx).into_any_element(),
                self.history_panel(cx).into_any_element(),
            ]
        } else {
            Vec::new()
        };
        let wide = self.main_width >= 980.0;
        div()
            .relative()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(
                glow::halo(color, 0.30, 1500.0, 860.0)
                    .top(px(-420.0))
                    .left(px(-300.0)),
            )
            .child(header)
            .child(actions)
            .child(
                div()
                    .flex()
                    .when(wide, |d| d.flex_row().items_start().gap(px(26.0)))
                    .when(!wide, |d| d.flex_col().gap(px(20.0)))
                    .child(table)
                    .when(!side.is_empty(), |d| {
                        d.child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_none()
                                .gap(px(16.0))
                                .when(wide, |d| d.w(px(262.0)))
                                .children(side),
                        )
                    }),
            )
            .into_any_element()
    }
}
