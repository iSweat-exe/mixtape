//! Contenu de la zone centrale : accueil, file d'attente, et écrans à venir.

use mixtape_core::ProviderId;
use mixtape_ui::components::{
    Badge, Button, ButtonSize, ButtonVariant, EmptyState, IconButton, TrackRow, TrackState,
    format_duration,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla};

use super::{AppShell, Screen};

/// Piste de la file en cours de glissement.
#[derive(Debug, Clone)]
struct DraggedRow {
    index: usize,
    title: SharedString,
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
            Screen::Playlist(i) => (self.playlists[i].title.to_owned(), IconName::Queue),
        }
    }

    pub(super) fn page(&self, cx: &mut Context<Self>) -> AnyElement {
        match self.screen {
            Screen::Home => self.home(cx).into_any_element(),
            Screen::Queue => self.queue_page(cx).into_any_element(),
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

    fn add_files_button(&self, id: &'static str, cx: &mut Context<Self>) -> Button {
        Button::new(id)
            .label(t!("player-add-files"))
            .icon(IconName::Plus)
            .size(ButtonSize::Small)
            .variant(ButtonVariant::Secondary)
            .disabled(self.player.is_none())
            .on_click(cx.listener(|this, _, _, cx| this.open_files(cx)))
    }

    fn home(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let online = self.online_friends().len();
        let current_path = self
            .queue
            .current()
            .and_then(|t| self.local_track(t))
            .map(|t| t.path.clone());
        let playing = self.is_playing();

        let files: AnyElement = if self.library.is_empty() {
            div()
                .flex()
                .justify_center()
                .py(px(12.0))
                .child(
                    EmptyState::new(IconName::Import, t!("home-files-empty-title"))
                        .body(t!("home-files-empty-body"))
                        .action(self.add_files_button("add-files-home", cx)),
                )
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .children(self.library.iter().enumerate().take(12).map(|(i, track)| {
                    let state = if current_path.as_ref() == Some(&track.path) {
                        if playing {
                            TrackState::Playing
                        } else {
                            TrackState::Selected
                        }
                    } else {
                        TrackState::Rest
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
            .gap(px(28.0))
            .child(
                div()
                    .flex()
                    .items_end()
                    .justify_between()
                    .child(page_title(
                        t!("greeting-evening", name = "Sacha"),
                        theme.typography.size_xl,
                    ))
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
                        section_header(t!("home-your-files"), theme.typography.size_lg)
                            .when(!self.library.is_empty(), |d| {
                                d.child(self.add_files_button("add-files-home-2", cx))
                            }),
                    )
                    .child(files),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(
                        section_header(t!("home-added-by-friends"), theme.typography.size_lg)
                            .child(Badge::new(t!("home-preview"))),
                    )
                    .children(self.demo_tracks.iter().enumerate().map(|(i, track)| {
                        let adder = self
                            .friends
                            .iter()
                            .find(|p| p.name.as_ref() == track.added_by)
                            .cloned();
                        div().min_w_0().child(
                            TrackRow::new(("demo-track", i), i, track.title, track.artist)
                                .provider(track.provider)
                                .duration_ms(track.duration_ms)
                                .cover(track.monogram, track.color)
                                .peers(adder.into_iter().collect()),
                        )
                    })),
            )
    }

    fn queue_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let accent = c.accent.hsla();
        let total_ms: u64 = self
            .queue
            .tracks()
            .iter()
            .filter_map(|t| self.local_track(t))
            .map(|t| t.duration_ms)
            .sum();
        let current = self.queue.current_index();
        let playing = self.is_playing();

        let header = div()
            .flex()
            .items_end()
            .justify_between()
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(page_title(t!("nav-queue"), theme.typography.size_xl))
                    .when(!self.queue.is_empty(), |d| {
                        d.child(
                            div()
                                .text_size(px(13.0))
                                .text_color(c.text_secondary.hsla())
                                .child(t!(
                                    "queue-count",
                                    count = self.queue.len(),
                                    duration = format_duration(total_ms)
                                )),
                        )
                    }),
            )
            .child(self.add_files_button("add-files-queue", cx));

        if self.queue.is_empty() {
            return div().flex().flex_col().gap(px(24.0)).child(header).child(
                div().flex().justify_center().pt(px(32.0)).child(
                    EmptyState::new(IconName::Queue, t!("queue-empty-title"))
                        .body(t!("queue-empty-body"))
                        .action(self.add_files_button("add-files-queue-empty", cx)),
                ),
            );
        }

        let rows = self
            .queue
            .tracks()
            .iter()
            .enumerate()
            .filter_map(|(i, track)| {
                let local = self.local_track(track)?;
                let state = match current {
                    Some(c) if c == i && playing => TrackState::Playing,
                    Some(c) if c == i => TrackState::Selected,
                    _ => TrackState::Rest,
                };
                let dragged = DraggedRow {
                    index: i,
                    title: local.title.clone().into(),
                };
                Some(
                    div()
                        .id(("queue-row", i))
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .min_w_0()
                        .border_t_2()
                        .border_color(transparent_black())
                        .cursor_grab()
                        // Glisser une ligne sur une autre la place à cet endroit.
                        .on_drag(dragged, |row, _, _, cx| {
                            cx.new(|_| DragGhost(row.title.clone()))
                        })
                        .drag_over::<DraggedRow>(move |s, _, _, _| s.border_color(accent))
                        .on_drop(cx.listener(move |this, row: &DraggedRow, _, cx| {
                            this.move_in_queue(row.index, i, cx);
                        }))
                        .child(
                            div().flex_1().min_w_0().child(
                                TrackRow::new(
                                    ("queue-track", i),
                                    i,
                                    local.title.clone(),
                                    local.artist.clone(),
                                )
                                .provider(track.provider)
                                .duration_ms(local.duration_ms)
                                .cover(local.monogram.clone(), local.color)
                                .state(state)
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.play_queue_index(i, cx)),
                                ),
                            ),
                        )
                        .child(
                            IconButton::new(
                                ("queue-remove", i),
                                IconName::Close,
                                t!("queue-remove"),
                            )
                            .size(px(32.0), px(16.0))
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.remove_from_queue(i, cx)),
                            ),
                        ),
                )
            });

        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(header)
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .child(t!("queue-drag-hint")),
            )
            .child(div().flex().flex_col().gap(px(2.0)).children(rows))
    }
}

fn page_title(text: String, size: f32) -> Div {
    div()
        .text_size(px(size))
        .font_weight(FontWeight::BOLD)
        .child(text)
}

fn section_header(text: String, size: f32) -> Div {
    div().flex().items_center().gap(px(12.0)).mb(px(6.0)).child(
        div()
            .text_size(px(size))
            .font_weight(FontWeight::SEMIBOLD)
            .child(text),
    )
}

/// Aperçu affiché sous le curseur pendant un glissement.
struct DragGhost(SharedString);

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
