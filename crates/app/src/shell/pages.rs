//! Contenu de la zone centrale. Seul l'accueil montre déjà des données (fictives) ;
//! les autres écrans arrivent aux milestones suivants.

use mixtape_ui::components::{EmptyState, TrackRow, TrackState};
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla};

use super::{AppShell, Screen};

impl AppShell {
    fn screen_title(&self) -> (String, IconName) {
        match self.screen {
            Screen::Home => (t!("nav-home"), IconName::Home),
            Screen::Search => (t!("nav-search"), IconName::Search),
            Screen::Library => (t!("nav-library"), IconName::Library),
            Screen::Queue => (t!("nav-queue"), IconName::Queue),
            Screen::Friends => (t!("nav-friends"), IconName::Friends),
            Screen::Settings => (t!("nav-settings"), IconName::Settings),
            Screen::Import => (t!("nav-import"), IconName::Import),
            Screen::Playlist(i) => (self.playlists[i].title.to_owned(), IconName::Queue),
        }
    }

    pub(super) fn page(&self, cx: &mut Context<Self>) -> AnyElement {
        if self.screen == Screen::Home {
            return self.home(cx).into_any_element();
        }
        let theme = cx.theme();
        let (title, icon) = self.screen_title();
        div()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(
                div()
                    .text_size(px(theme.typography.size_xl))
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .child(
                div().flex().justify_center().pt(px(48.0)).child(
                    EmptyState::new(icon, t!("screen-soon-title")).body(t!("screen-soon-body")),
                ),
            )
            .into_any_element()
    }

    fn home(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let online = self.online_friends().len();
        div()
            .flex()
            .flex_col()
            .gap(px(28.0))
            .child(
                div()
                    .flex()
                    .items_end()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(theme.typography.size_xl))
                            .font_weight(FontWeight::BOLD)
                            .child(t!("greeting-evening", name = "Sacha")),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(c.text_secondary.hsla())
                            .child(t!("friends-online", count = online)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        div()
                            .mb(px(6.0))
                            .text_size(px(theme.typography.size_lg))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t!("home-added-by-friends")),
                    )
                    .children(self.tracks.iter().enumerate().map(|(i, track)| {
                        let state = if i == self.player.track && self.player.playing {
                            TrackState::Playing
                        } else if i == self.player.track {
                            TrackState::Selected
                        } else {
                            TrackState::Rest
                        };
                        let adder = self
                            .friends
                            .iter()
                            .find(|p| p.name.as_ref() == track.added_by)
                            .cloned();
                        TrackRow::new(("home-track", i), i, track.title, track.artist)
                            .provider(track.provider)
                            .duration_ms(track.duration_ms)
                            .cover(track.monogram, track.color)
                            .peers(adder.into_iter().collect())
                            .state(state)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.play_track(i);
                                cx.notify();
                            }))
                    })),
            )
    }
}

/// Info-bulle de texte simple, partagée par la structure.
pub(super) struct Tip(pub SharedString);

impl Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(6.0))
            .bg(theme.colors.surface_raised.hsla())
            .border_1()
            .border_color(theme.colors.border.hsla())
            .text_size(px(12.0))
            .text_color(theme.colors.text_primary.hsla())
            .font_family(theme.typography.font_ui.clone())
            .child(self.0.clone())
    }
}
