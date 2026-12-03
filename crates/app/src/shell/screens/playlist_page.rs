//! Shared playlist ("Shared playlist" mockup): header, actions, track table
//! (source, added by, duration, fallback, offline) and the Members and History
//! panels, read from the sharing node.

use mixtape_core::ProviderId;
use mixtape_ui::components::{
    Avatar, Cover, Equalizer, Icon, IconButton, TextField, checkbox, format_duration,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla, glow, icons};

use crate::shell::AppShell;
use crate::shell::collection::{PlaylistKind, RowState};
use crate::shell::library_page::hours;
use crate::shell::overlay::{MenuTarget, Modal, role_label};
use crate::shell::widgets::playlist_banner;
use mixtape_p2p::LinkKind;

mod panels;
mod table;

const COL_NUM: f32 = 36.0;
const COL_SOURCE: f32 = 150.0;
const COL_ADDED: f32 = 130.0;
const COL_DURATION: f32 = 56.0;

impl AppShell {
    /// Pill-shaped button in the action row (Play, Shuffle…).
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
                d.bg(c.accent.hsla()).text_color(c.on_accent.hsla()).shadow(vec![BoxShadow {
                    color: c.accent.alpha(0.35),
                    offset: point(px(0.0), px(6.0)),
                    blur_radius: px(20.0),
                    spread_radius: px(0.0),
                    inset: false,
                }])
            })
            .when(!primary, |d| {
                d.bg(c.surface.alpha(0.35)).border_1().border_color(c.text_primary.alpha(0.14))
            })
            .hover(move |s| s.bg(hover))
            .child(Icon::new(icon).size(px(16.0)))
            .child(label)
    }

    fn playlist_header(
        &self,
        index: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let p = &self.lib.playlists[index];
        let owner = p.owner();
        let eyebrow = match (p.kind, owner) {
            (PlaylistKind::Shared, true) => t!("pl-eyebrow-owner"),
            (PlaylistKind::Shared, false) => t!("pl-eyebrow-shared"),
            (PlaylistKind::Local, _) => t!("pl-eyebrow-local"),
            (PlaylistKind::Imported, _) => t!("pl-eyebrow-imported"),
        };
        // Banner: a cover picked at random from the tracks, enlarged and veiled
        // behind the title; otherwise the playlist's cover; otherwise nothing.
        let cover = self.playlist_image(p);
        let image = self.banner_image(cover.clone());
        let banner = image.is_some();
        let soft = move |alpha: f32| {
            if banner { white().opacity(alpha + 0.05) } else { c.text_primary.alpha(alpha) }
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
                            .image(cover)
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

    /// Is the current queue track part of this playlist?
    pub(in crate::shell) fn playlist_has_current(
        &self,
        id: &mixtape_p2p::PlaylistId,
    ) -> bool {
        let Some(current) = self.queue.current() else {
            return false;
        };
        self.sharing
            .view(id)
            .is_some_and(|v| v.tracks.iter().any(|e| e.track.id == current.id))
    }

    fn playlist_actions(
        &self,
        index: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let id = self.lib.playlists[index].id;
        let owner = self.lib.playlists[index].owner();
        let shared = self.lib.playlists[index].kind == PlaylistKind::Shared;
        // A track from this playlist is playing: the button reflects it (Pause / Resume).
        let current = self.playlist_has_current(&id);
        let playing = current && self.is_playing();
        let (icon, label) = match (current, playing) {
            (true, true) => (IconName::Pause, t!("pl-pause")),
            (true, false) => (IconName::Play, t!("pl-resume")),
            _ => (IconName::Play, t!("pl-play")),
        };
        let play = self.pill("pl-play", icon, label, true, cx);
        let shuffle = self.pill("pl-shuffle", IconName::Shuffle, t!("pl-shuffle"), false, cx);
        let invite = self.pill("pl-invite", IconName::UserPlus, t!("pl-invite"), false, cx);
        let together = self.pill("pl-together", IconName::Headphones, t!("pl-together"), false, cx);
        let c = &cx.theme().colors;
        div()
            .flex()
            .items_center()
            .gap(px(10.0))
            .child(play.on_click(cx.listener(move |this, _, _, cx| {
                if this.playlist_has_current(&id) {
                    this.toggle_play(cx);
                } else {
                    this.play_shared(id, 0, cx);
                }
            })))
            .child(shuffle.on_click(cx.listener(move |this, _, _, cx| {
                if !this.queue.shuffle() {
                    this.toggle_shuffle(cx);
                }
                // First track picked at random, the rest shuffled afterwards.
                let count = this.sharing.view(&id).map_or(0, |v| v.tracks.len());
                this.play_shared(id, crate::shell::playback::random_index(count), cx);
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

    fn header_cell(
        text: String,
        cx: &App,
    ) -> Div {
        div()
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(cx.theme().colors.text_secondary.hsla())
            .child(text.to_uppercase())
    }

    fn click_row(
        &mut self,
        row: usize,
        ev: &ClickEvent,
        cx: &mut Context<Self>,
    ) {
        let m = ev.modifiers();
        if m.control || m.platform {
            if !self.lib.selected_rows.remove(&row) {
                self.lib.selected_rows.insert(row);
            }
        } else if m.shift {
            let anchor = self.lib.selected_rows.iter().next().copied().unwrap_or(row);
            let (a, b) = (anchor.min(row), anchor.max(row));
            self.lib.selected_rows = (a..=b).collect();
        } else {
            // Single click: play the playlist from this track.
            self.lib.selected_rows.clear();
            if let crate::shell::Screen::Shared(id) = self.screen {
                self.play_shared(id, row, cx);
            }
        }
        cx.notify();
    }

    /// Banner image: that of a track picked at random (among those whose cover is
    /// already here), otherwise the playlist cover.
    /// The draw is stable while the seed does not change: the chosen track is the
    /// one whose hash with the seed is the smallest.
    fn banner_image(
        &self,
        cover: Option<std::path::PathBuf>,
    ) -> Option<std::path::PathBuf> {
        let rank = |id: &str| {
            id.bytes()
                .chain(self.lib.banner_seed.to_le_bytes())
                .fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
                    (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
                })
        };
        self.lib
            .playlist_rows
            .iter()
            .filter_map(|r| self.row_artwork(&r.track).map(|path| (rank(&r.track.id), path)))
            .min_by_key(|(h, _)| *h)
            .map(|(_, path)| path)
            .or(cover)
    }

    /// Playlist image: its chosen cover, otherwise that of the highest track in the
    /// list that has one. Until it is downloaded, the monogram holds the place (and
    /// we do not move on to the next track, so the image does not change).
    pub(in crate::shell) fn playlist_image(
        &self,
        p: &crate::shell::collection::LibPlaylist,
    ) -> Option<std::path::PathBuf> {
        if p.cover.is_some() {
            return p.cover.clone();
        }
        p.lead
            .iter()
            .find_map(|t| self.track_artwork_url(t))
            .and_then(|url| self.artwork.lookup(&url))
    }

    fn track_artwork_url(
        &self,
        track: &mixtape_core::TrackRef,
    ) -> Option<String> {
        self.artwork
            .url_for(track.provider, &track.id, track.artwork_url.as_deref())
            .or_else(|| self.services.catalog.get(&track.id).and_then(|r| r.artwork_url.clone()))
    }

    /// Cover of a playlist track, if already cached (otherwise it is queued for
    /// download, and the monogram holds the place).
    pub(in crate::shell) fn row_artwork(
        &self,
        track: &mixtape_core::TrackRef,
    ) -> Option<std::path::PathBuf> {
        let url = self.track_artwork_url(track)?;
        self.artwork.lookup(&url)
    }

    pub(in crate::shell) fn playlist_page(
        &self,
        id: mixtape_p2p::PlaylistId,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(index) = self.lib.playlists.iter().position(|p| p.id == id) else {
            return mixtape_ui::components::EmptyState::new(IconName::Users, t!("shared-missing"))
                .into_any_element();
        };
        let color = self.lib.playlists[index].color;
        let shared = self.lib.playlists[index].kind == PlaylistKind::Shared;
        let header = self.playlist_header(index, cx).into_any_element();
        let actions = self.playlist_actions(index, cx).into_any_element();
        let table = if self.lib.playlist_rows.is_empty() {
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
            .child(glow::halo(color, 0.30, 1500.0, 860.0).top(px(-420.0)).left(px(-300.0)))
            .children(self.sharing_status_banner())
            .children(self.sharing_message())
            .when(self.lib.playlists[index].my_role.is_none(), |d| {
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

/// Subtle section title: small caps, secondary color.
fn section_title(
    text: String,
    color: Hsla,
) -> Div {
    div()
        .px(px(6.0))
        .pb(px(6.0))
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color)
        .child(text.to_uppercase())
}
