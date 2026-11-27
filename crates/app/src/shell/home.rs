//! Accueil, au pixel près de la maquette « Accueil » (Main.dc.html), et
//! bibliothèque des fichiers locaux.

use mixtape_core::ProviderId;
use mixtape_ui::components::{
    Avatar, Button, ButtonSize, ButtonVariant, Cover, EmptyState, Icon, TrackRow, TrackState,
    format_duration,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla, icons};

use super::player_bar::provider_name;
use super::{AppShell, Screen};
use crate::demo::{self, PeerLink};
use crate::settings::SoundCloudMode;

/// Colonnes d'une grille `repeat(auto-fill, minmax(min, 1fr))` pour une largeur donnée.
pub(super) fn auto_fill(width: f32, min: f32, gap: f32) -> (usize, f32) {
    let cols = (((width + gap) / (min + gap)).floor() as usize).max(1);
    let cell = (width - gap * (cols as f32 - 1.0)) / cols as f32;
    (cols, cell)
}

impl AppShell {
    /// En-tête de l'accueil : faux champ de recherche (ouvre la recherche) et
    /// pastilles d'état des services.
    fn home_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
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
                .bg(c.surface_raised.hsla())
                .text_size(px(12.0))
                .text_color(c.text_secondary.hsla())
                .child(icons::service_icon(provider))
                .child(label)
        };
        let soundcloud = match (
            self.settings.soundcloud.mode,
            self.soundcloud.is_configured(),
        ) {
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
                div()
                    .id("home-search")
                    .flex()
                    .flex_1()
                    .items_center()
                    .gap(px(10.0))
                    .min_w(px(260.0))
                    .max_w(px(560.0))
                    .h(px(40.0))
                    .px(px(14.0))
                    .rounded(px(10.0))
                    .bg(c.surface_raised.hsla())
                    .border_1()
                    .border_color(c.text_primary.alpha(0.07))
                    .text_color(c.text_secondary.hsla())
                    .cursor_text()
                    .on_click(cx.listener(|this, _, window, cx| this.open_search(window, cx)))
                    .child(Icon::new(IconName::Search).size(px(16.0)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(14.0))
                            .child(t!("search-placeholder")),
                    )
                    .child(
                        div()
                            .font_family(theme.typography.font_mono.clone())
                            .text_size(px(11.0))
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .border_1()
                            .border_color(c.text_primary.alpha(0.07))
                            .child("Ctrl K"),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .ml_auto()
                    .child(pill(ProviderId::Spotify, t!("status-spotify-off")))
                    .child(pill(ProviderId::YtMusic, t!("status-ytmusic")))
                    .child(pill(ProviderId::SoundCloud, soundcloud)),
            )
    }

    /// Carte de playlist : pochette carrée, monogramme en bas à gauche, bouton de
    /// lecture qui apparaît au survol.
    fn playlist_card(&self, index: usize, cell: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let p = &self.playlists[index];
        let group = SharedString::from(format!("plcard-{index}"));
        let side = (cell - 24.0).max(40.0);
        let hover_bg = c.surface_raised.mix(c.text_primary, 0.04).alpha(0.9);
        div()
            .id(("plcard", index))
            .group(group.clone())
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
            .hover(move |s| s.bg(hover_bg))
            .on_click(cx.listener(move |this, _, _, cx| this.navigate(Screen::Playlist(index), cx)))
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
                    .bg(p.color.hsla())
                    .border_1()
                    .border_color(white().opacity(0.10))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            .bg(linear_gradient(
                                180.0,
                                linear_color_stop(white().opacity(0.14), 0.0),
                                linear_color_stop(white().opacity(0.0), 0.55),
                            )),
                    )
                    .child(
                        div()
                            .text_size(px(26.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(c.on_accent.hsla())
                            .child(p.monogram),
                    )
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
                    .gap(px(3.0))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(p.title),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(p.card_meta),
                    ),
            )
    }

    /// Ligne « Ajouté par vos amis » : colonnes 40 · 1fr · 132 · 110 · 48, écart 14.
    fn friend_add_row(&self, index: usize, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let track = &self.demo_tracks[index];
        let hover = c.text_primary.alpha(0.05);
        div()
            .id(("friend-add", index))
            .flex()
            .items_center()
            .gap(px(14.0))
            .h(px(56.0))
            .px(px(12.0))
            .rounded(px(8.0))
            .hover(move |s| s.bg(hover))
            .child(Cover::new(track.monogram, track.color).size(px(40.0)))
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
                            .child(track.title),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(track.artist),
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
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .child(format!("{} · {}", track.added_by, track.when)),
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
                    .child(format_duration(track.duration_ms)),
            )
    }

    /// Panneau « Pairs » : état de la synchronisation avec chaque ami.
    fn peers_panel(&self, width: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(14.0))
            .w(px(width))
            .p(px(18.0))
            .rounded(px(12.0))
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
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t!("peers-title")),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(c.success.hsla())
                            .child(t!("peers-synced")),
                    ),
            )
            .children(demo::peers().into_iter().map(|p| {
                let (link, dot) = match p.link {
                    PeerLink::Direct => (t!("peer-direct"), c.success.hsla()),
                    PeerLink::Relay => (t!("peer-relay"), c.warning.hsla()),
                    PeerLink::SeenDaysAgo(days) => {
                        (t!("peer-seen", days = days), c.text_secondary.alpha(0.6))
                    }
                };
                let name = p.peer.name.clone();
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        Avatar::new(mixtape_ui::components::Peer {
                            online: None,
                            ..p.peer
                        })
                        .diameter(30.0),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(name),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(link),
                            ),
                    )
                    .child(div().size(px(8.0)).rounded_full().bg(dot))
            }))
            .child(
                div()
                    .pt(px(12.0))
                    .border_t_1()
                    .border_color(c.text_primary.alpha(0.07))
                    .text_size(px(12.0))
                    .line_height(relative(1.5))
                    .text_color(c.text_secondary.hsla())
                    .child(t!("peers-note")),
            )
    }

    pub(super) fn home(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let width = self.main_width;
        let online = self.online_friends().len();
        let (cols, cell) = auto_fill(width, 180.0, 16.0);
        // Ajouts (flex 999 1 520) et panneau Pairs (flex 1 1 280, 360 au plus).
        let side_by_side = width >= 520.0 + 24.0 + 280.0;
        let aside = if side_by_side {
            (width - 520.0 - 24.0).min(360.0)
        } else {
            width
        };

        let header = self.home_header(cx).into_any_element();
        let cards: Vec<AnyElement> = (0..self.playlists.len().min(6))
            .map(|i| self.playlist_card(i, cell, cx).into_any_element())
            .collect();
        let rows: Vec<AnyElement> = (0..self.demo_tracks.len())
            .map(|i| self.friend_add_row(i, cx).into_any_element())
            .collect();
        let peers = self.peers_panel(aside, cx).into_any_element();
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
                                    .child(t!("greeting-evening", name = "Sacha")),
                            )
                            .child(
                                div()
                                    .pb(px(4.0))
                                    .text_size(px(13.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(t!("friends-online", count = online)),
                            ),
                    )
                    .child(
                        div()
                            .grid()
                            .grid_cols(cols as u16)
                            .gap(px(16.0))
                            .children(cards),
                    ),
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
                            .children(rows),
                    )
                    .child(peers),
            )
    }

    /// Bibliothèque : fichiers locaux ajoutés (les services viendront ensuite).
    pub(super) fn library_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let current_path = self
            .queue
            .current()
            .and_then(|t| self.local_track(t))
            .map(|t| t.path.clone());
        let playing = self.is_playing();
        let add = Button::new("add-files-library")
            .label(t!("player-add-files"))
            .icon(IconName::Plus)
            .size(ButtonSize::Small)
            .variant(ButtonVariant::Secondary)
            .disabled(self.player.is_none())
            .on_click(cx.listener(|this, _, _, cx| this.open_files(cx)));

        let body: AnyElement = if self.library.is_empty() {
            div()
                .flex()
                .justify_center()
                .pt(px(32.0))
                .child(
                    EmptyState::new(IconName::Import, t!("home-files-empty-title"))
                        .body(t!("home-files-empty-body"))
                        .action(
                            Button::new("add-files-library-empty")
                                .label(t!("player-add-files"))
                                .icon(IconName::Plus)
                                .on_click(cx.listener(|this, _, _, cx| this.open_files(cx))),
                        ),
                )
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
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
        };

        div()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(
                div()
                    .flex()
                    .items_end()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(theme.typography.size_xl))
                            .font_weight(FontWeight::BOLD)
                            .child(t!("nav-library")),
                    )
                    .when(!self.library.is_empty(), |d| d.child(add)),
            )
            .child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::auto_fill;

    #[test]
    fn auto_fill_matches_css() {
        // 1440 px de fenêtre : 1440 − 240 (barre latérale) − 64 (marges) = 1136.
        let (cols, cell) = auto_fill(1136.0, 180.0, 16.0);
        assert_eq!(cols, 5);
        assert!((cell - 214.4).abs() < 0.01);
        assert_eq!(auto_fill(100.0, 180.0, 16.0).0, 1, "au moins une colonne");
    }
}
