//! Home screen, pixel-matched to the "Home" mockup (Main.dc.html), and the
//! local files library.

use mixtape_core::ProviderId;
use mixtape_ui::components::{Avatar, SearchLauncher, format_duration};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, ToHsla, icons};

use crate::settings::SoundCloudMode;
use crate::shell::AppShell;
use crate::shell::player_bar::provider_name;

/// Column count and cell width of a `repeat(auto-fill, minmax(min, 1fr))` grid for a given width.
pub(in crate::shell) fn auto_fill(
    width: f32,
    min: f32,
    gap: f32,
) -> (usize, f32) {
    let cols = (((width + gap) / (min + gap)).floor() as usize).max(1);
    let cell = (width - gap * (cols as f32 - 1.0)) / cols as f32;
    (cols, cell)
}

impl AppShell {
    /// Home header: fake search field (opens search) and service status pills.
    fn home_header(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let pill = |provider: ProviderId, label: String| {
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .h(px(28.0))
                .px(px(10.0))
                .rounded(px(14.0))
                .bg(c.surface_raised.alpha(0.4))
                .border_1()
                .border_color(c.text_primary.alpha(0.08))
                .text_size(px(12.0))
                .text_color(c.text_secondary.hsla())
                .child(icons::service_icon(provider))
                .child(label)
        };
        let spotify = if !self.services.spotify.is_connected() {
            t!("status-spotify-off")
        } else if self.services.spotify.can_stream() {
            t!("status-spotify-premium")
        } else {
            t!("status-spotify-fallback")
        };
        let soundcloud =
            match (self.settings.soundcloud.mode, self.services.soundcloud.is_configured()) {
                (SoundCloudMode::WebClientId, true) => t!("status-sc-web"),
                (SoundCloudMode::Official, true) => t!("status-sc-api"),
                _ => t!("status-sc-off"),
            };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(16.0))
            .child(
                div().flex_1().min_w(px(260.0)).max_w(px(560.0)).child(
                    SearchLauncher::new("home-search", t!("search-placeholder"))
                        .hint("Ctrl K")
                        .on_click(cx.listener(|this, _, window, cx| this.open_search(window, cx))),
                ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .ml_auto()
                    .child(pill(ProviderId::Spotify, spotify))
                    .child(pill(ProviderId::YtMusic, t!("status-ytmusic")))
                    .child(pill(ProviderId::SoundCloud, soundcloud))
                    .when(self.settings.deezer.enabled, |d| {
                        d.child(pill(ProviderId::Deezer, t!("status-deezer")))
                    }),
            )
    }

    /// Recent additions by friends to shared playlists, newest first.
    fn friend_adds(&self) -> Vec<(mixtape_core::TrackRef, String, u64)> {
        let mut out: Vec<_> = self
            .social
            .friends
            .iter()
            .flat_map(|f| {
                let name = crate::shell::widgets::person(f.pseudo.as_deref(), &f.user);
                f.added.iter().map(move |a| (a.track.clone(), name.clone(), a.at_ms))
            })
            .collect();
        out.sort_by_key(|(_, _, at)| std::cmp::Reverse(*at));
        out.truncate(8);
        out
    }

    /// "Added by your friends" row: columns 40 · 1fr · 132 · 110 · 48, gap 14.
    fn friend_add_row(
        &self,
        index: usize,
        add: &(mixtape_core::TrackRef, String, u64),
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let (track, who, at) = add;
        let title = track.title.clone().unwrap_or_else(|| track.id.clone());
        let hover = c.text_primary.alpha(0.05);
        let play = track.clone();
        div()
            .id(("friend-add", index))
            .flex()
            .items_center()
            .gap(px(14.0))
            .h(px(56.0))
            .px(px(12.0))
            .rounded(px(8.0))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
                if ev.click_count() >= 2 {
                    this.play_track_ref(&play, cx);
                }
            }))
            .child(self.track_cover(track, 40.0, 6.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.0))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::MEDIUM)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(track.artist.clone().unwrap_or_default()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.0))
                    .w(px(132.0))
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .child(icons::service_icon(track.provider))
                    .child(provider_name(track.provider)),
            )
            .child(
                div()
                    .flex_none()
                    .w(px(110.0))
                    .truncate()
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .child(format!("{} · {}", who, crate::shell::widgets::short_when(*at))),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_end()
                    .w(px(48.0))
                    .font_family(theme.typography.font_mono.clone())
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .child(
                        track
                            .duration_ms
                            .map(|d| format_duration(u64::from(d)))
                            .unwrap_or_default(),
                    ),
            )
    }

    /// "Peers" panel: sync state with each friend.
    fn peers_panel(
        &self,
        width: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let friends = self.social.friends.clone();
        let unsent = self.sharing.service_handle().map(|s| s.node().unsent_edits()).unwrap_or(0);
        let (state, tone) = if unsent > 0 {
            (t!("peers-pending", count = unsent), c.warning.hsla())
        } else {
            (t!("peers-synced"), c.success.hsla())
        };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(14.0))
            .w(px(width))
            .px(px(20.0))
            .py(px(16.0))
            .rounded(px(22.0))
            // Translucent: the blurred window backdrop shows through.
            .bg(linear_gradient(
                165.0,
                linear_color_stop(c.surface_raised.mix(c.text_primary, 0.06).alpha(0.5), 0.0),
                linear_color_stop(c.surface_raised.alpha(0.36), 1.0),
            ))
            .border_1()
            .border_color(c.text_primary.alpha(0.12))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(18.0))
                            .font_weight(FontWeight::BOLD)
                            .child(t!("peers-title")),
                    )
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(tone)
                            .child(state),
                    ),
            )
            .when(friends.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(12.0))
                        .text_color(c.text_secondary.hsla())
                        .child(t!("net-no-peers")),
                )
            })
            .children(friends.into_iter().enumerate().map(|(i, f)| {
                let (link, dot) = match f.link {
                    Some(mixtape_p2p::LinkKind::Direct) => (t!("peer-direct"), c.success.hsla()),
                    Some(mixtape_p2p::LinkKind::Relay) => (t!("peer-relay"), c.warning.hsla()),
                    Some(mixtape_p2p::LinkKind::Connecting) => {
                        (t!("net-connecting"), c.info.hsla())
                    }
                    _ => (t!("presence-offline"), c.text_secondary.alpha(0.6)),
                };
                let name = crate::shell::widgets::person(f.pseudo.as_deref(), &f.user);
                let user = f.user;
                let hover = c.text_primary.alpha(0.05);
                div()
                    .id(("home-peer", i))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .rounded(px(12.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.navigate(crate::shell::Screen::Friend(user), cx)
                    }))
                    .child(
                        Avatar::new(crate::shell::widgets::peer_for(&name, &f.user, None))
                            .diameter(38.0),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .gap(px(3.0))
                            .child(
                                div()
                                    .text_size(px(14.5))
                                    .font_weight(FontWeight::BOLD)
                                    .child(name),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(7.0))
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(c.text_secondary.hsla())
                                    .child(div().flex_none().size(px(8.0)).rounded_full().bg(dot))
                                    .child(link),
                            ),
                    )
            }))
            .child(
                div()
                    .text_size(px(12.5))
                    .line_height(relative(1.55))
                    .text_color(c.text_secondary.hsla())
                    .child(t!("peers-note")),
            )
    }

    pub(in crate::shell) fn home(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let width = self.main_width;
        let online = self.online_friends().len();
        let (cols, cell) = auto_fill(width, 200.0, 16.0);
        // Additions (flex 999 1 520) and Peers panel (flex 1 1 280, 400 max).
        let side_by_side = width >= 520.0 + 24.0 + 280.0;
        let aside = if side_by_side { (width - 520.0 - 24.0).min(400.0) } else { width };

        let header = self.home_header(cx).into_any_element();
        let recommendations = self.home_recommendations(cx);
        let cards: Vec<AnyElement> = (0..self.lib.playlists.len().min(6))
            .map(|i| self.playlist_art_card(("plcard", i), i, cell, cx).into_any_element())
            .collect();
        let cards = self.cascade("cards", cards, cx);
        let adds = self.friend_adds();
        let rows: Vec<AnyElement> = adds
            .iter()
            .enumerate()
            .map(|(i, a)| self.friend_add_row(i, a, cx).into_any_element())
            .collect();
        let rows = self.cascade("adds", rows, cx);
        let no_adds = rows.is_empty();
        let no_playlists = self.lib.playlists.is_empty();
        let peers = if self.social.friends.is_empty() && !self.settings.app.hide_no_friends {
            self.home_no_friends(aside, cx)
        } else {
            self.peers_panel(aside, cx).into_any_element()
        };
        let theme = cx.theme();
        let c = &theme.colors;

        div()
            .flex()
            .flex_col()
            .gap(px(28.0))
            .child(header)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(28.0))
                                    .font_weight(FontWeight::BOLD)
                                    .child(self.greeting()),
                            )
                            .child(
                                div()
                                    .pb(px(4.0))
                                    .text_size(px(13.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(t!("friends-online", count = online)),
                            ),
                    )
                    .when(no_playlists, |d| {
                        d.child(
                            div()
                                .text_size(px(13.0))
                                .text_color(c.text_secondary.hsla())
                                .child(t!("home-no-playlists")),
                        )
                    })
                    .child(div().grid().grid_cols(cols as u16).gap(px(16.0)).children(cards)),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(24.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(if side_by_side { 520.0 } else { 0.0 }))
                            .gap(px(8.0))
                            .child(
                                div()
                                    .mb(px(6.0))
                                    .text_size(px(18.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(t!("home-added-by-friends")),
                            )
                            .when(no_adds, |d| {
                                d.child(
                                    div()
                                        .text_size(px(13.0))
                                        .text_color(c.text_secondary.hsla())
                                        .child(t!("home-no-adds")),
                                )
                            })
                            .children(rows),
                    )
                    .child(peers),
            )
            .children(recommendations)
    }
}

#[cfg(test)]
mod tests {
    use super::auto_fill;

    #[test]
    fn auto_fill_matches_css() {
        // 1440 px window: 1440 − 240 (sidebar) − 64 (margins) = 1136.
        let (cols, cell) = auto_fill(1136.0, 180.0, 16.0);
        assert_eq!(cols, 5);
        assert!((cell - 214.4).abs() < 0.01);
        assert_eq!(auto_fill(100.0, 180.0, 16.0).0, 1, "at least one column");
    }
}
