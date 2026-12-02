//! Playlist partagée (maquette « Playlist partagée ») : en-tête, actions,
//! tableau des pistes (source, ajouté par, durée, repli, hors ligne) et
//! panneaux Membres et Historique, lus du nœud de partage.

use mixtape_core::ProviderId;
use mixtape_ui::components::{
    Avatar, Cover, Equalizer, Icon, IconButton, TextField, checkbox, format_duration,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla, glow, icons};

use super::AppShell;
use super::collection::{PlaylistKind, RowState};
use super::library_page::hours;
use super::overlay::{MenuTarget, Modal, role_label};
use super::widgets::playlist_banner;
use mixtape_sync::LinkKind;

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
        let owner = p.owner();
        let eyebrow = match (p.kind, owner) {
            (PlaylistKind::Shared, true) => t!("pl-eyebrow-owner"),
            (PlaylistKind::Shared, false) => t!("pl-eyebrow-shared"),
            (PlaylistKind::Local, _) => t!("pl-eyebrow-local"),
            (PlaylistKind::Imported, _) => t!("pl-eyebrow-imported"),
        };
        // Bannière : une pochette tirée au hasard parmi les titres, agrandie et
        // voilée derrière le titre ; à défaut, celle de la playlist ; sinon rien.
        let image = self.banner_image(p.cover.clone());
        let banner = image.is_some();
        let soft = move |alpha: f32| {
            if banner {
                white().opacity(alpha + 0.05)
            } else {
                c.text_primary.alpha(alpha)
            }
        };
        let root = if banner {
            playlist_banner(image, p.color, px(18.0))
                .px(px(28.0))
                .pt(px(84.0))
                .pb(px(26.0))
                .text_color(white())
        } else {
            div()
        };
        root.flex()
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
                        Cover::new(p.monogram.clone(), p.color)
                            .image(p.cover.clone())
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
                            .text_color(soft(0.7))
                            .child(eyebrow.to_uppercase()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(46.0))
                            .line_height(relative(1.1))
                            .font_weight(FontWeight::BOLD)
                            .child(p.title.clone()),
                    )
                    .when(!p.description.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(14.5))
                                .text_color(soft(0.78))
                                .child(p.description.clone()),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(14.0))
                            .text_size(px(13.5))
                            .text_color(soft(0.72))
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
        let id = self.playlists[index].id;
        let owner = self.playlists[index].owner();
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
            .child(play.on_click(cx.listener(move |this, _, _, cx| this.play_shared(id, 0, cx))))
            .child(shuffle.on_click(cx.listener(move |this, _, _, cx| {
                if !this.queue.shuffle() {
                    this.toggle_shuffle(cx);
                }
                // Premier titre tiré au hasard, les autres mélangés ensuite.
                let count = this.sharing.view(&id).map_or(0, |v| v.tracks.len());
                this.play_shared(id, super::playback::random_index(count), cx);
            })))
            .when(owner, |d| {
                d.child(invite.on_click(
                    cx.listener(move |this, _, window, cx| this.open_share_link(id, window, cx)),
                ))
            })
            .when(shared, |d| {
                d.child(together.on_click(cx.listener(move |this, _, window, cx| {
                    this.open_start_listen(None, Some(id), window, cx)
                })))
            })
            .child(self.edit_button(id, cx))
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
            // Clic simple : lecture de la playlist à partir de ce titre.
            self.selected_rows.clear();
            if let super::Screen::Shared(id) = self.screen {
                self.play_shared(id, row, cx);
            }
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
        // Calculés une fois par rendu, pas une fois par ligne.
        let you = t!("you");
        let hover = c.text_primary.alpha(0.04);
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
                let current = now_title.as_deref() == Some(r.title.as_str());
                let unavailable = matches!(r.state, RowState::NeedsPremium { .. }) && !premium;
                let pending = r.state == RowState::PendingOffline;
                let selected = self.selected_rows.contains(&i);
                let added = r.added_by.clone().unwrap_or_else(|| you.clone());
                // Titre Spotify lu ailleurs faute de Premium.
                let read_via = r.provider == ProviderId::Spotify && !premium && !unavailable;
                let (mono_text, mono_color) = crate::library::placeholder(&r.title, &r.track.id);
                let art = self.row_artwork(&r.track);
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
                                r.title.clone()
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
                                r.artist.clone()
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
                                            this.accept_pending_match(cx);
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
                let dragged = {
                    let rows: Vec<usize> =
                        if self.selected_rows.contains(&i) && self.selected_rows.len() > 1 {
                            self.selected_rows.iter().copied().collect()
                        } else {
                            vec![i]
                        };
                    let tracks: Vec<_> = rows
                        .iter()
                        .filter_map(|r| self.playlist_rows.get(*r))
                        .map(|r| r.track.clone())
                        .collect();
                    let label: SharedString = if tracks.len() == 1 {
                        r.title.clone().into()
                    } else {
                        t!("drag-tracks", count = tracks.len()).into()
                    };
                    super::dragdrop::DraggedTracks { tracks, label }
                };
                div()
                    .id(("pl-row", i))
                    .on_drag(dragged, |d, _, _, cx| {
                        cx.new(|_| super::pages::DragGhost(d.label.clone()))
                    })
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
                    .child(
                        Cover::new(mono_text, mono_color)
                            .image(art)
                            .size(px(44.0))
                            .radius(px(6.0)),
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

    /// Pochette de la bannière : celle d'un titre tiré au hasard (parmi ceux dont
    /// la pochette est déjà là), sinon la pochette de la playlist.
    /// Le tirage est stable tant que la graine ne change pas : le titre retenu est
    /// celui dont l'empreinte avec la graine est la plus petite.
    fn banner_image(&self, cover: Option<std::path::PathBuf>) -> Option<std::path::PathBuf> {
        let rank = |id: &str| {
            id.bytes()
                .chain(self.banner_seed.to_le_bytes())
                .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
                    (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
                })
        };
        self.playlist_rows
            .iter()
            .filter_map(|r| {
                self.row_artwork(&r.track)
                    .map(|path| (rank(&r.track.id), path))
            })
            .min_by_key(|(h, _)| *h)
            .map(|(_, path)| path)
            .or(cover)
    }

    /// Pochette d'un titre de la playlist, si elle est déjà en cache (sinon
    /// elle est notée pour être téléchargée, et le monogramme tient la place).
    pub(super) fn row_artwork(&self, track: &mixtape_core::TrackRef) -> Option<std::path::PathBuf> {
        let url = self
            .artwork
            .url_for(track.provider, &track.id, track.artwork_url.as_deref())
            .or_else(|| {
                self.catalog
                    .get(&track.id)
                    .and_then(|r| r.artwork_url.clone())
            })?;
        self.artwork.lookup(&url)
    }

    fn members_panel(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let members = self.playlists[index].members.clone();
        let owner = self.playlists[index].owner();
        let playlist_id = self.playlists[index].id;
        let hover = c.text_primary.alpha(0.05);
        // Membres bannis (le propriétaire seulement) : on peut lever le bannissement.
        let banned: Vec<mixtape_sync::PublicKey> = if owner {
            self.sharing
                .service_handle()
                .map(|s| s.node().banned(&playlist_id))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let banned_block = (!banned.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .pt(px(10.0))
                .mt(px(4.0))
                .border_t_1()
                .border_color(c.text_primary.alpha(0.08))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c.text_secondary.hsla())
                        .child(t!("pl-banned", count = banned.len())),
                )
                .children(banned.into_iter().enumerate().map(|(k, user)| {
                    let name = self
                        .social
                        .friends
                        .iter()
                        .find(|f| f.user == user)
                        .map(|f| super::widgets::person(f.pseudo.as_deref(), &user))
                        .unwrap_or_else(|| super::widgets::short(&user));
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            Avatar::new(super::widgets::peer_for(&name, &user, None))
                                .diameter(24.0),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(13.0))
                                .child(name),
                        )
                        .child(
                            div()
                                .id(("unban", k))
                                .text_size(px(12.5))
                                .text_color(c.text_primary.alpha(0.8))
                                .underline()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.shared_edit(cx, move |n| {
                                        n.unban(&playlist_id, user);
                                        Ok(())
                                    })
                                }))
                                .child(t!("pl-unban")),
                        )
                }))
        });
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
                let peer = super::widgets::peer_for(&m.name, &m.user, None);
                let (ring, sub) = match m.link {
                    None if m.me => (c.success.hsla(), t!("pl-devices", count = m.devices.max(1))),
                    Some(LinkKind::Direct) => (c.success.hsla(), t!("peer-direct")),
                    Some(LinkKind::Relay) => (c.warning.hsla(), t!("peer-relay")),
                    _ => (c.text_secondary.alpha(0.5), t!("presence-offline")),
                };
                let role = role_label(m.role);
                let is_me = m.me;
                let user = m.user;
                // Le propriétaire règle les membres d'un clic sur leur rôle.
                let manage = owner && !is_me && m.role != mixtape_sync::Role::Owner;
                div()
                    .id(("member", i))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .p(px(4.0))
                    .rounded(px(8.0))
                    .when(!is_me, |d| d.cursor_pointer().hover(move |s| s.bg(hover)))
                    .when(!is_me, |d| {
                        d.on_click(cx.listener(move |this, _, _, cx| {
                            this.navigate(super::Screen::Friend(user), cx)
                        }))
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
                            .child(Avatar::new(peer).diameter(30.0)),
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
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(m.name.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(sub),
                            ),
                    )
                    .child(
                        div()
                            .id(("member-role", i))
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(4.0))
                            .px(px(10.0))
                            .py(px(3.0))
                            .rounded_full()
                            .border_1()
                            .border_color(c.text_primary.alpha(0.15))
                            .text_size(px(12.0))
                            .text_color(c.text_primary.alpha(0.85))
                            .when(manage, |d| {
                                d.cursor_pointer()
                                    .hover(move |s| s.bg(hover).border_color(white().opacity(0.3)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                                            cx.stop_propagation();
                                            this.open_menu(
                                                MenuTarget::Friend(i),
                                                ev.position + point(px(0.0), px(18.0)),
                                                Anchor::TopRight,
                                                window,
                                                cx,
                                            )
                                        }),
                                    )
                            })
                            .child(role)
                            .when(manage, |d| {
                                d.child(Icon::new(IconName::ChevronDown).size(px(12.0)))
                            }),
                    )
            }))
            .children(banned_block)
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
                                    if let super::Screen::Shared(id) = this.screen {
                                        let now = std::time::SystemTime::now()
                                            .duration_since(std::time::UNIX_EPOCH)
                                            .map(|d| d.as_millis() as u64)
                                            .unwrap_or(0);
                                        this.history_cleared.insert(id, now);
                                    }
                                    this.rebuild_rows();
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
                let peer = super::widgets::peer_for(&e.who, &e.who_key, None);
                let who = e.who.clone();
                // Nom puis action en colonne : l'action se replie sur la largeur
                // restante au lieu de déborder sous le bouton de retrait.
                div()
                    .flex()
                    .items_start()
                    .gap(px(10.0))
                    .w_full()
                    .min_w_0()
                    .child(
                        div()
                            .w(px(38.0))
                            .flex_none()
                            .pt(px(2.0))
                            .font_family(theme.typography.font_mono.clone())
                            .text_size(px(11.5))
                            .text_color(c.text_secondary.hsla())
                            .child(e.when.clone()),
                    )
                    .child(div().flex_none().child(Avatar::new(peer).diameter(24.0)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .flex_1()
                            .min_w_0()
                            .text_size(px(13.0))
                            .line_height(relative(1.35))
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(who),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .text_color(c.text_primary.alpha(0.78))
                                    .child(e.action.clone()),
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
                            if let Some(e) = this.history.get(i) {
                                this.history_hidden.insert(e.activity.clone());
                            }
                            this.rebuild_rows();
                            cx.notify();
                        })),
                    )
            }))
    }

    pub(super) fn playlist_page(
        &self,
        id: mixtape_sync::PlaylistId,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(index) = self.playlists.iter().position(|p| p.id == id) else {
            return mixtape_ui::components::EmptyState::new(IconName::Users, t!("shared-missing"))
                .into_any_element();
        };
        let color = self.playlists[index].color;
        let shared = self.playlists[index].kind == PlaylistKind::Shared;
        let header = self.playlist_header(index, cx).into_any_element();
        let actions = self.playlist_actions(index, cx).into_any_element();
        let table = if self.playlist_rows.is_empty() {
            self.empty_playlist(id, cx)
        } else {
            self.track_table(cx).into_any_element()
        };
        let side: Vec<AnyElement> = if shared {
            vec![
                self.members_panel(index, cx).into_any_element(),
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
            .children(self.sharing_status_banner())
            .children(self.sharing_message())
            .when(self.playlists[index].my_role.is_none(), |d| {
                d.child(mixtape_ui::components::Banner::new(
                    mixtape_ui::components::Tone::Warning,
                    t!("shared-revoked"),
                ))
            })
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
