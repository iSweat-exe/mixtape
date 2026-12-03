//! Central area content: home, queue, and the remaining screens.

use mixtape_ui::components::{Button, ButtonSize, ButtonVariant};
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::motion;
use mixtape_ui::{ActiveTheme, IconName, ToHsla};

use super::{AppShell, Screen};

/// Queue track currently being dragged.
#[derive(Debug, Clone)]
pub(super) struct DraggedRow {
    pub index: usize,
    pub title: SharedString,
}

impl AppShell {
    /// The current page with its animated entrance (fade and rise), replayed on each page change.
    pub(super) fn page(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let page = self.page_content(cx);
        motion::enter_page(page, self.nav_gen, cx)
    }

    fn page_content(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match self.screen {
            Screen::Home => self.home(cx).into_any_element(),
            Screen::Queue => self.queue_page(cx).into_any_element(),
            Screen::Library => self.library_page(cx).into_any_element(),
            Screen::Search => self.search_page(cx).into_any_element(),
            Screen::Settings => self.settings_page(cx).into_any_element(),
            Screen::Artist => self.artist_page(cx).into_any_element(),
            Screen::Album => self.album_page(cx).into_any_element(),
            Screen::SpotifyPlaylist => self.spotify_playlist_page(cx).into_any_element(),
            Screen::Shared(id) => self.playlist_page(id, cx),
            Screen::SharedConflicts(id) => self.changes_page(id, cx),
            Screen::SharedActivity(id) => self.activity_page(id, cx),
            Screen::Listen => self.listen_page(cx),
            Screen::Friends => self.friends_page(cx),
            Screen::Import => self.import_page(cx),
            Screen::PlaylistEdit(id) => self.playlist_edit_page(id, cx),
            Screen::Friend(user) => self.friend_page(user, cx),
        }
    }

    /// Staggered entrance for the first items of a group (rows, cards); the rest appear at once.
    /// `scope` tells the groups of a page apart.
    pub(in crate::shell) fn cascade(
        &self,
        scope: &'static str,
        items: Vec<AnyElement>,
        cx: &App,
    ) -> Vec<AnyElement> {
        items
            .into_iter()
            .enumerate()
            .map(|(i, item)| motion::enter(scope, item, i, self.nav_gen, cx))
            .collect()
    }

    pub(super) fn add_files_button(
        &self,
        id: &'static str,
        cx: &mut Context<Self>,
    ) -> Button {
        Button::new(id)
            .label(t!("player-add-files"))
            .icon(IconName::Plus)
            .size(ButtonSize::Small)
            .variant(ButtonVariant::Secondary)
            .disabled(self.playback.player.is_none())
            .on_click(cx.listener(|this, _, _, cx| this.open_files(cx)))
    }
}

/// Preview shown under the cursor while dragging.
pub(super) struct DragGhost(pub SharedString);

impl Render for DragGhost {
    fn render(
        &mut self,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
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

/// Plain-text tooltip, shared by the shell.
pub(super) struct Tip(pub SharedString);

impl Render for Tip {
    fn render(
        &mut self,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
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
