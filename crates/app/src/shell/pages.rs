//! Contenu de la zone centrale : accueil, file d'attente, et écrans à venir.

use mixtape_ui::components::{Button, ButtonSize, ButtonVariant, EmptyState};
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla};

use super::{AppShell, Screen};

/// Piste de la file en cours de glissement.
#[derive(Debug, Clone)]
pub(super) struct DraggedRow {
    pub index: usize,
    pub title: SharedString,
}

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
            Screen::Playlist(i) => (
                self.playlists
                    .get(i)
                    .map(|p| p.title.to_owned())
                    .unwrap_or_default(),
                IconName::Queue,
            ),
            Screen::Artist => (t!("browse-artist"), IconName::Friends),
            Screen::Album => (t!("browse-album"), IconName::Library),
            Screen::SpotifyPlaylist => (t!("browse-playlist"), IconName::Library),
            Screen::Shared(_) | Screen::SharedConflicts(_) | Screen::SharedActivity(_) => {
                (t!("sidebar-shared"), IconName::Users)
            }
            Screen::Listen => (t!("listen-title"), IconName::Headphones),
            Screen::Friend(_) => (t!("nav-friends"), IconName::Friends),
        }
    }

    pub(super) fn page(&self, cx: &mut Context<Self>) -> AnyElement {
        match self.screen {
            Screen::Home => self.home(cx).into_any_element(),
            Screen::Queue => self.queue_page(cx).into_any_element(),
            Screen::Library => self.library_page(cx).into_any_element(),
            Screen::Search => self.search_page(cx).into_any_element(),
            Screen::Settings => self.settings_page(cx).into_any_element(),
            Screen::Artist => self.artist_page(cx).into_any_element(),
            Screen::Album => self.album_page(cx).into_any_element(),
            Screen::SpotifyPlaylist => self.spotify_playlist_page(cx).into_any_element(),
            Screen::Playlist(i) => self.playlist_page(i, cx),
            Screen::Shared(id) => self.shared_playlist_page(id, cx),
            Screen::SharedConflicts(id) => self.conflicts_page(id, cx),
            Screen::SharedActivity(id) => self.activity_page(id, cx),
            Screen::Listen => self.listen_page(cx),
            Screen::Friends => self.friends_page(cx),
            Screen::Friend(user) => self.friend_page(user, cx),
            _ => {
                let theme = cx.theme();
                let (title, icon) = self.screen_title();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(24.0))
                    .child(page_title(title, theme.typography.size_xl))
                    .child(div().flex().justify_center().pt(px(48.0)).child(
                        EmptyState::new(icon, t!("screen-soon-title")).body(t!("screen-soon-body")),
                    ))
                    .into_any_element()
            }
        }
    }

    pub(super) fn add_files_button(&self, id: &'static str, cx: &mut Context<Self>) -> Button {
        Button::new(id)
            .label(t!("player-add-files"))
            .icon(IconName::Plus)
            .size(ButtonSize::Small)
            .variant(ButtonVariant::Secondary)
            .disabled(self.player.is_none())
            .on_click(cx.listener(|this, _, _, cx| this.open_files(cx)))
    }
}

fn page_title(text: String, size: f32) -> Div {
    div()
        .text_size(px(size))
        .font_weight(FontWeight::BOLD)
        .child(text)
}

/// Aperçu affiché sous le curseur pendant un glissement.
pub(super) struct DragGhost(pub SharedString);

impl Render for DragGhost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px(px(12.0))
            .py(px(8.0))
            .rounded(px(8.0))
            .bg(theme.colors.surface_raised.hsla())
            .border_1()
            .border_color(theme.colors.accent.alpha(0.5))
            .text_size(px(13.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.colors.text_primary.hsla())
            .font_family(theme.typography.font_ui.clone())
            .child(self.0.clone())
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
