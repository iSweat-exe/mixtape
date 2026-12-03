//! Accueil, au pixel près de la maquette « Accueil » (Main.dc.html), et
//! bibliothèque des fichiers locaux.

use mixtape_core::ProviderId;
use mixtape_theme::Color;
use mixtape_ui::components::{Avatar, Icon, Surface, format_duration};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla, icons};

use crate::settings::SoundCloudMode;
use crate::shell::AppShell;
use crate::shell::player_bar::provider_name;

/// Surface commune des cartes de playlist (accueil, bibliothèque) : fond qui
/// s'éclaircit, léger soulèvement et ombre au survol.
pub(in crate::shell) fn card_surface(
    id: impl Into<ElementId>,
    gap: f32,
    c: &mixtape_theme::tokens::Colors,
) -> Surface {
    Surface::new(id)
        .flex()
        .flex_col()
        .gap(px(gap))
        .p(px(12.0))
        .rounded(px(12.0))
        .border_1()
        .border_color(c.text_primary.alpha(0.06))
        .cursor_pointer()
        .rest_bg(c.surface_raised.alpha(0.72))
        .hover_bg(c.surface_raised.mix(c.text_primary, 0.04).alpha(0.9))
        .lift(2.0)
        .hover_shadow(Color::BLACK.alpha(0.28))
        .sink()
}

/// Pochette d'une carte : image ou monogramme coloré, et bouton de lecture qui
/// monte en fondu avec le survol.
pub(in crate::shell) struct CardTile {
    cover: Option<std::path::PathBuf>,
    color: Color,
    monogram: SharedString,
    side: f32,
    on_accent: Hsla,
    surface: Hsla,
    accent: Hsla,
}

impl CardTile {
    pub(in crate::shell) fn new(
        cover: Option<std::path::PathBuf>,
        color: Color,
        monogram: impl Into<SharedString>,
        side: f32,
        c: &mixtape_theme::tokens::Colors,
    ) -> Self {
        Self {
            cover,
            color,
            monogram: monogram.into(),
            side,
            on_accent: c.on_accent.hsla(),
            surface: c.surface.hsla(),
            accent: c.accent.hsla(),
        }
    }

    /// `hover` : avancement du survol de la carte (0 à 1).
    pub(in crate::shell) fn render(
        &self,
        hover: f32,
    ) -> AnyElement {
        let has_cover = self.cover.is_some();
        div()
            .relative()
            .flex()
            .items_end()
            .justify_between()
            .size(px(self.side))
            .p(px(12.0))
            .rounded(px(8.0))
            .overflow_hidden()
            // Couleur, bord et reflet du monogramme seulement sans image :
            // sous une pochette, ils dépassent en liseré coloré.
            .when(!has_cover, |d| {
                d.bg(self.color.hsla()).border_1().border_color(white().opacity(0.10)).child(
                    div().absolute().top_0().left_0().size_full().bg(linear_gradient(
                        180.0,
                        linear_color_stop(white().opacity(0.14), 0.0),
                        linear_color_stop(white().opacity(0.0), 0.55),
                    )),
                )
            })
            .when_some(self.cover.clone(), |d, path| {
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
            .when(!has_cover, |d| {
                d.child(
                    div()
                        .text_size(px(26.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(self.on_accent)
                        .child(self.monogram.clone()),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(40.0))
                    .rounded_full()
                    .bg(self.surface)
                    .text_color(self.accent)
                    // Fondu et montée de 6 px avec le survol.
                    .opacity(hover)
                    .relative()
                    .top(px((1.0 - hover) * 6.0))
                    .child(Icon::new(IconName::Play).size(px(16.0))),
            )
            .into_any_element()
    }
}

/// Colonnes d'une grille `repeat(auto-fill, minmax(min, 1fr))` pour une largeur donnée.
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
    /// En-tête de l'accueil : faux champ de recherche (ouvre la recherche) et
    /// pastilles d'état des services.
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
                .bg(c.surface_raised.hsla())
                .text_size(px(12.0))
                .text_color(c.text_secondary.hsla())
                .child(icons::service_icon(provider))
                .child(label)
        };
        let spotify = if !self.spotify.is_connected() {
            t!("status-spotify-off")
        } else if self.spotify.can_stream() {
            t!("status-spotify-premium")
        } else {
            t!("status-spotify-fallback")
        };
        let soundcloud = match (self.settings.soundcloud.mode, self.soundcloud.is_configured()) {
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
                    .child(pill(ProviderId::Spotify, spotify))
                    .child(pill(ProviderId::YtMusic, t!("status-ytmusic")))
                    .child(pill(ProviderId::SoundCloud, soundcloud)),
            )
    }

    /// Carte de playlist : pochette carrée, monogramme en bas à gauche, bouton de
    /// lecture qui apparaît au survol ; la carte se soulève et son fond s'éclaircit.
    fn playlist_card(
        &self,
        index: usize,
        cell: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let p = &self.playlists[index];
        let side = (cell - 24.0).max(40.0);
        let tile = CardTile::new(self.playlist_image(p), p.color, p.monogram.clone(), side, c);
        let text = div()
            .flex()
            .flex_col()
            .gap(px(3.0))
            .child(
                div()
                    .truncate()
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(p.title.clone()),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .child(p.card_meta.clone()),
            )
            .into_any_element();
        card_surface(("plcard", index), 10.0, c)
            .w(px(cell))
            .on_click(cx.listener(move |this, _, _, cx| this.open_lib_playlist(index, cx)))
            .content(move |hover| vec![tile.render(hover), text])
    }

    /// Ajouts récents des amis dans les playlists communes, du plus récent au plus ancien.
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

    /// Ligne « Ajouté par vos amis » : colonnes 40 · 1fr · 132 · 110 · 48, écart 14.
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

    /// Panneau « Pairs » : état de la synchronisation avec chaque ami.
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
                    .child(div().text_size(px(12.0)).text_color(tone).child(state)),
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
                    Some(mixtape_sync::LinkKind::Direct) => (t!("peer-direct"), c.success.hsla()),
                    Some(mixtape_sync::LinkKind::Relay) => (t!("peer-relay"), c.warning.hsla()),
                    Some(mixtape_sync::LinkKind::Connecting) => {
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
                    .gap(px(10.0))
                    .rounded(px(8.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.navigate(crate::shell::Screen::Friend(user), cx)
                    }))
                    .child(
                        Avatar::new(crate::shell::widgets::peer_for(&name, &f.user, None))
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

    pub(in crate::shell) fn home(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let width = self.main_width;
        let online = self.online_friends().len();
        let (cols, cell) = auto_fill(width, 180.0, 16.0);
        // Ajouts (flex 999 1 520) et panneau Pairs (flex 1 1 280, 360 au plus).
        let side_by_side = width >= 520.0 + 24.0 + 280.0;
        let aside = if side_by_side { (width - 520.0 - 24.0).min(360.0) } else { width };

        let header = self.home_header(cx).into_any_element();
        let cards: Vec<AnyElement> = (0..self.playlists.len().min(6))
            .map(|i| self.playlist_card(i, cell, cx).into_any_element())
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
        let no_playlists = self.playlists.is_empty();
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
