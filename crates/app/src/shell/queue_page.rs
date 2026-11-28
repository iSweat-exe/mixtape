//! File d'attente, d'après la maquette : piste en cours (avec le service qui la
//! joue vraiment après un repli), pistes « ajoutées à la file », suite de la
//! playlist ou de l'album, et panneau Session d'écoute.

use mixtape_ui::components::{
    Avatar, Button, ButtonVariant, Cover, EmptyState, Equalizer, Icon, IconButton, format_duration,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla, icons};

use super::AppShell;
use super::pages::{DragGhost, DraggedRow};
use super::player_bar::provider_name;
use super::ytmusic::OpenTarget;

/// Place d'une ligne dans la file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowKind {
    /// Ajoutée à la file : poignée et bouton Retirer.
    Added,
    /// Suite de la playlist : numéro et bouton Lire.
    Next(usize),
}

impl AppShell {
    fn kicker(text: String, cx: &App) -> Div {
        div()
            .text_size(px(12.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(cx.theme().colors.text_secondary.hsla())
            .child(text.to_uppercase())
    }

    /// Carte « En cours de lecture ».
    fn now_playing_card(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let now = self.now_playing()?;
        let theme = cx.theme();
        let c = &theme.colors;
        let mono = theme.typography.font_mono.clone();
        let progress = if now.duration_ms > 0 {
            (now.position_ms as f32 / now.duration_ms as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let service = match now.fallback_from {
            Some(_) => t!("queue-via", service = provider_name(now.provider)),
            None => provider_name(now.provider),
        };
        let subtitle = match &now.album {
            Some(a) if !a.is_empty() => format!("{} · {a}", now.artist),
            _ => now.artist.clone(),
        };
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(20.0))
                .p(px(16.0))
                .rounded(px(14.0))
                .bg(c.surface_raised.alpha(0.72))
                .border_1()
                .border_color(c.text_primary.alpha(0.09))
                .child(
                    Cover::new(now.monogram.clone(), now.color)
                        .size(px(88.0))
                        .radius(px(8.0))
                        .image(now.image.clone()),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(4.0))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .min_w_0()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .flex_1()
                                        .min_w_0()
                                        .when(now.playing, |d| d.child(Equalizer::new("queue-eq")))
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(20.0))
                                                .font_weight(FontWeight::BOLD)
                                                .child(now.title.clone()),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_none()
                                        .items_center()
                                        .gap(px(6.0))
                                        .h(px(26.0))
                                        .px(px(10.0))
                                        .rounded(px(13.0))
                                        .bg(c.text_primary.alpha(0.05))
                                        .text_size(px(12.0))
                                        .text_color(
                                            c.text_primary.mix(c.text_secondary, 0.3).hsla(),
                                        )
                                        .child(icons::service_icon_sized(now.provider, 13.0))
                                        .child(service),
                                ),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(14.0))
                                .text_color(c.text_secondary.hsla())
                                .child(subtitle),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(12.0))
                                .pt(px(6.0))
                                .max_w(px(520.0))
                                .font_family(mono)
                                .text_size(px(12.0))
                                .text_color(c.text_secondary.hsla())
                                .child(format_duration(now.position_ms))
                                .child(
                                    div()
                                        .flex_1()
                                        .h(px(3.0))
                                        .rounded_full()
                                        .bg(c.text_primary.alpha(0.14))
                                        .child(
                                            div()
                                                .h_full()
                                                .rounded_full()
                                                .w(relative(progress))
                                                .bg(c.accent.hsla()),
                                        ),
                                )
                                .child(format_duration(now.duration_ms)),
                        ),
                )
                .into_any_element(),
        )
    }

    /// Ligne de la file (ajoutée, ou suite de la playlist).
    fn queue_row(&self, index: usize, kind: RowKind, cx: &mut Context<Self>) -> Option<AnyElement> {
        let track = self.queue.tracks().get(index)?;
        let shown = self.display(track)?;
        let theme = cx.theme();
        let c = &theme.colors;
        let accent = c.accent;
        let hover = c.text_primary.alpha(0.04);
        let play_bg = c.surface_raised.mix(c.text_primary, 0.04).hsla();
        let dragged = DraggedRow {
            index,
            title: shown.title.clone().into(),
        };
        let leading = match kind {
            RowKind::Added => div()
                .flex()
                .justify_center()
                .w(px(24.0))
                .text_color(c.text_secondary.hsla())
                .child(Icon::new(IconName::Grip).size(px(16.0)))
                .into_any_element(),
            RowKind::Next(n) => div()
                .flex()
                .justify_center()
                .w(px(24.0))
                .font_family(theme.typography.font_mono.clone())
                .text_size(px(13.0))
                .text_color(c.text_secondary.hsla())
                .child(n.to_string())
                .into_any_element(),
        };
        let trailing = match kind {
            RowKind::Added => {
                IconButton::new(("queue-remove", index), IconName::Close, t!("queue-remove"))
                    .size(px(36.0), px(16.0))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.remove_from_queue(index, cx);
                    }))
                    .into_any_element()
            }
            RowKind::Next(_) => div()
                .id(("queue-play", index))
                .flex()
                .items_center()
                .justify_center()
                .size(px(36.0))
                .rounded_full()
                .bg(play_bg)
                .text_color(c.accent.hsla())
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.play_queue_index(index, cx);
                }))
                .child(Icon::new(IconName::Play).size(px(13.0)))
                .into_any_element(),
        };
        Some(
            div()
                .id(("queue-row", index))
                .flex()
                .items_center()
                .gap(px(14.0))
                .h(px(60.0))
                .px(px(10.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(transparent_black())
                .cursor_grab()
                .hover(move |s| s.bg(hover))
                .on_click(cx.listener(move |this, _, _, cx| this.play_queue_index(index, cx)))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                        this.open_menu(
                            super::overlay::MenuTarget::QueueRow(index),
                            ev.position,
                            Anchor::TopLeft,
                            window,
                            cx,
                        )
                    }),
                )
                // Glisser une ligne sur une autre la place à cet endroit.
                .on_drag(dragged, |row, _, _, cx| {
                    cx.new(|_| DragGhost(row.title.clone()))
                })
                .drag_over::<DraggedRow>(move |s, _, _, _| {
                    s.border_color(accent.hsla()).bg(accent.alpha(0.06))
                })
                .on_drop(cx.listener(move |this, row: &DraggedRow, _, cx| {
                    this.move_in_queue(row.index, index, cx);
                }))
                .child(leading)
                .child(
                    Cover::new(shown.monogram.clone(), shown.color)
                        .size(px(40.0))
                        .radius(px(6.0))
                        .image(shown.image.clone()),
                )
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
                                .text_size(px(15.0))
                                .font_weight(FontWeight::MEDIUM)
                                .child(shown.title.clone()),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(13.0))
                                .text_color(c.text_secondary.hsla())
                                .child(shown.artist.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(8.0))
                        .w(px(150.0))
                        .text_size(px(13.0))
                        .text_color(c.text_secondary.hsla())
                        .child(icons::service_icon_sized(track.provider, 14.0))
                        .child(div().truncate().child(provider_name(track.provider))),
                )
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .justify_end()
                        .w(px(48.0))
                        .font_family(theme.typography.font_mono.clone())
                        .text_size(px(13.0))
                        .text_color(c.text_secondary.hsla())
                        .child(format_duration(shown.duration_ms)),
                )
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .justify_center()
                        .w(px(36.0))
                        .child(trailing),
                )
                .into_any_element(),
        )
    }

    fn open_context(&mut self, cx: &mut Context<Self>) {
        match self.queue_context.as_ref().and_then(|c| c.open.clone()) {
            Some(OpenTarget::Artist(id)) => self.open_artist(id, cx),
            Some(OpenTarget::Album(id)) => self.open_album(id, cx),
            Some(OpenTarget::SpotifyPlaylist(id)) => self.open_spotify_playlist(id, cx),
            None => {}
        }
    }

    fn clear_queue(&mut self, cx: &mut Context<Self>) {
        self.queue.clear_upcoming();
        self.queue_context = None;
        cx.notify();
    }

    /// Panneau « Session d'écoute » : la session en cours (participants, contrôle
    /// partagé), ou l'invitation à en démarrer une.
    fn session_panel(&self, width: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let view = self.social.listen.clone();
        let mut people: Vec<(mixtape_ui::components::Peer, String, String, Hsla)> = Vec::new();
        if let Some(v) = &view {
            for p in &v.participants {
                let name = super::widgets::person(p.pseudo.as_deref(), &p.user);
                let peer = super::widgets::peer_for(&name, &p.user, None);
                let shown = if p.is_me {
                    t!("session-you", name = name.clone())
                } else {
                    name.clone()
                };
                let (status, dot) = match (p.is_host, p.status) {
                    (true, _) => (t!("session-host"), c.success.hsla()),
                    (_, mixtape_sync::ListenStatus::Listening) => {
                        (t!("session-live"), c.success.hsla())
                    }
                    (_, mixtape_sync::ListenStatus::Drifted) => {
                        (t!("listen-status-drifted"), c.danger.hsla())
                    }
                    (_, mixtape_sync::ListenStatus::Buffering) => {
                        (t!("listen-status-buffering"), c.warning.hsla())
                    }
                    (_, mixtape_sync::ListenStatus::Paused) => {
                        (t!("listen-status-paused"), c.text_secondary.hsla())
                    }
                };
                people.push((peer, shown, status, dot));
            }
        }
        let count = people.len();
        let am_host = view.as_ref().is_some_and(|v| v.am_host);
        let shared = view
            .as_ref()
            .is_some_and(|v| v.rights.pause && v.rights.skip);
        let check_bg = if shared {
            c.accent.hsla()
        } else {
            transparent_black()
        };
        let check_border = if shared {
            c.accent.hsla()
        } else {
            c.text_secondary.alpha(0.6)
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
                            .child(t!("session-title")),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(c.success.hsla())
                            .child(t!("session-participants", count = count)),
                    ),
            )
            .when(view.is_none(), |d| {
                d.child(
                    div()
                        .text_size(px(12.0))
                        .line_height(relative(1.45))
                        .text_color(c.text_secondary.hsla())
                        .child(t!("listen-none-body")),
                )
                .child(
                    Button::new("session-start")
                        .label(t!("listen-start"))
                        .icon(IconName::Headphones)
                        .full_width()
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.open_start_listen(None, None, window, cx)
                        })),
                )
            })
            .children(people.into_iter().map(|(peer, name, status, dot)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        Avatar::new(mixtape_ui::components::Peer {
                            online: None,
                            ..peer
                        })
                        .diameter(30.0),
                    )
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
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(name),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(status),
                            ),
                    )
                    .child(div().size(px(8.0)).rounded_full().bg(dot))
            }))
            .when(view.is_some(), |d| {
                d.child(
                    div()
                        .id("shared-control")
                        .flex()
                        .items_start()
                        .gap(px(10.0))
                        .pt(px(14.0))
                        .border_t_1()
                        .border_color(c.text_primary.alpha(0.07))
                        .when(am_host, |d| d.cursor_pointer())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if am_host && let Some(s) = this.sharing.service_handle() {
                                s.node().set_listen_rights(if shared {
                                    mixtape_sync::GuestRights::HOST_ONLY
                                } else {
                                    mixtape_sync::GuestRights::ALL
                                });
                            }
                            cx.notify();
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .mt(px(1.0))
                                .size(px(16.0))
                                .rounded(px(4.0))
                                .border_1()
                                .border_color(check_border)
                                .bg(check_bg)
                                .text_color(c.on_accent.hsla())
                                .when(shared, |d| {
                                    d.child(Icon::new(IconName::Check).size(px(12.0)))
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(t!("session-shared")),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .line_height(relative(1.45))
                                        .text_color(c.text_secondary.hsla())
                                        .child(t!("session-shared-body")),
                                ),
                        ),
                )
            })
            .when(view.is_some(), |d| {
                d.child(
                    Button::new("session-open")
                        .label(t!("listen-title"))
                        .icon(IconName::Headphones)
                        .variant(ButtonVariant::Secondary)
                        .full_width()
                        .on_click(
                            cx.listener(|this, _, _, cx| this.navigate(super::Screen::Listen, cx)),
                        ),
                )
                .child(
                    Button::new("session-leave")
                        .label(t!("session-leave"))
                        .variant(ButtonVariant::Secondary)
                        .full_width()
                        .on_click(cx.listener(|this, _, _, cx| this.leave_listening(cx))),
                )
            })
    }

    pub(super) fn queue_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let width = self.main_width;
        // File (flex 999 1 520) et panneau Session (flex 1 1 260, 300 au plus).
        let side_by_side = width >= 520.0 + 24.0 + 260.0;
        let aside = if side_by_side {
            (width - 520.0 - 24.0).min(300.0)
        } else {
            width
        };
        let upcoming: Vec<usize> = self.queue.upcoming().collect();
        let added: Vec<usize> = upcoming
            .iter()
            .copied()
            .filter(|&i| self.queue.is_added(i))
            .collect();
        let rest: Vec<usize> = upcoming
            .iter()
            .copied()
            .filter(|&i| !self.queue.is_added(i))
            .collect();

        let header = {
            let theme = cx.theme();
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(16.0))
                .child(
                    div()
                        .text_size(px(theme.typography.size_xl))
                        .font_weight(FontWeight::BOLD)
                        .child(t!("nav-queue")),
                )
                .child(
                    Button::new("queue-clear")
                        .label(t!("queue-clear"))
                        .icon(IconName::Trash)
                        .variant(ButtonVariant::Secondary)
                        .disabled(upcoming.is_empty())
                        .on_click(cx.listener(|this, _, _, cx| this.clear_queue(cx))),
                )
        };

        if self.queue.is_empty() {
            return div().flex().flex_col().gap(px(24.0)).child(header).child(
                div().flex().justify_center().pt(px(32.0)).child(
                    EmptyState::new(IconName::Queue, t!("queue-empty-title"))
                        .body(t!("queue-empty-body"))
                        .action(self.add_files_button("add-files-queue-empty", cx)),
                ),
            );
        }

        let mut main = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w(px(if side_by_side { 520.0 } else { 0.0 }))
            .gap(px(28.0));

        if let Some(card) = self.now_playing_card(cx) {
            main = main.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(12.0))
                    .child(Self::kicker(t!("queue-now-playing"), cx))
                    .child(card),
            );
        }

        let section_head = |title: String, meta: Option<AnyElement>, cx: &App| {
            div()
                .flex()
                .items_baseline()
                .gap(px(12.0))
                .mb(px(4.0))
                .child(
                    div()
                        .text_size(px(18.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .children(meta)
                .text_color(cx.theme().colors.text_primary.hsla())
        };

        if !added.is_empty() {
            let rows: Vec<AnyElement> = added
                .iter()
                .filter_map(|&i| self.queue_row(i, RowKind::Added, cx))
                .collect();
            let meta = div()
                .text_size(px(13.0))
                .text_color(cx.theme().colors.text_secondary.hsla())
                .child(t!("queue-added-meta", count = added.len()))
                .into_any_element();
            main = main.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(section_head(t!("queue-added-title"), Some(meta), cx))
                    .children(rows),
            );
        }

        if !rest.is_empty() {
            let rows: Vec<AnyElement> = rest
                .iter()
                .enumerate()
                .filter_map(|(n, &i)| self.queue_row(i, RowKind::Next(n + 1), cx))
                .collect();
            let (title, link) = match &self.queue_context {
                Some(ctx) => (
                    t!("queue-next-from", title = ctx.title.clone()),
                    ctx.open.as_ref().map(|o| match o {
                        OpenTarget::Artist(_) => t!("queue-open-artist"),
                        OpenTarget::Album(_) => t!("queue-open-album"),
                        OpenTarget::SpotifyPlaylist(_) => t!("queue-open-playlist"),
                    }),
                ),
                None => (t!("queue-next"), None),
            };
            let accent = cx.theme().colors.accent.hsla();
            let link = link.map(|label| {
                div()
                    .id("queue-open-context")
                    .text_size(px(13.0))
                    .text_color(accent)
                    .cursor_pointer()
                    .hover(|s| s.underline())
                    .on_click(cx.listener(|this, _, _, cx| this.open_context(cx)))
                    .child(label)
                    .into_any_element()
            });
            main = main.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(section_head(title, link, cx))
                    .children(rows),
            );
        }

        if added.is_empty() && rest.is_empty() {
            main = main.child(self.queue_nothing_next(cx));
        }

        div().flex().flex_col().gap(px(24.0)).child(header).child(
            div()
                .flex()
                .flex_wrap()
                .items_start()
                .gap(px(24.0))
                .child(main)
                .child(self.session_panel(aside, cx)),
        )
    }
}
