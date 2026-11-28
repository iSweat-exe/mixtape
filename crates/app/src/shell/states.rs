//! États vides et d'erreur (maquettes « États vides par écran » et « États
//! d'erreur et de services ») : chaque écran garde sa structure et propose une
//! action, jamais d'impasse ; aucune erreur n'interrompt l'écoute.

use mixtape_core::ProviderId;
use mixtape_sync::{ActivityKind, PlaylistId};
use mixtape_ui::components::{Banner, Button, ButtonSize, ButtonVariant, EmptyState, Tone};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla};

use super::overlay::Modal;
use super::widgets::card;
use super::{AppShell, Screen};

impl AppShell {
    /// Playlist vide : le lien d'invitation est déjà prêt.
    pub(super) fn empty_playlist(&self, id: PlaylistId, cx: &mut Context<Self>) -> AnyElement {
        let c = cx.theme().colors.clone();
        let owner = self
            .playlists
            .iter()
            .find(|p| p.id == id)
            .is_some_and(|p| p.owner());
        let can_edit = self
            .playlists
            .iter()
            .find(|p| p.id == id)
            .is_some_and(|p| p.can_edit());
        card(cx)
            .items_center()
            .gap(px(12.0))
            .py(px(28.0))
            .child(
                div()
                    .text_size(px(18.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("pl-empty-title")),
            )
            .child(
                div()
                    .max_w(px(460.0))
                    .text_size(px(13.0))
                    .text_color(c.text_secondary.hsla())
                    .child(if can_edit {
                        t!("pl-empty-body")
                    } else {
                        t!("shared-empty-reader")
                    }),
            )
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .when(can_edit, |d| {
                        d.child(
                            Button::new("pl-empty-add")
                                .label(t!("pl-empty-add"))
                                .icon(IconName::Search)
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.open_search(window, cx)),
                                ),
                        )
                    })
                    .when(owner, |d| {
                        d.child(
                            Button::new("pl-empty-invite")
                                .label(t!("pl-empty-invite"))
                                .icon(IconName::UserPlus)
                                .variant(ButtonVariant::Secondary)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_share_link(id, window, cx)
                                })),
                        )
                    }),
            )
            .into_any_element()
    }

    /// Accueil sans amis : remplace le panneau Pairs.
    pub(super) fn home_no_friends(&self, width: f32, cx: &mut Context<Self>) -> AnyElement {
        let c = cx.theme().colors.clone();
        card(cx)
            .w(px(width))
            .flex_none()
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(15.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("home-nobody-title")),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .line_height(relative(1.5))
                    .text_color(c.text_secondary.hsla())
                    .child(t!("home-nobody-body")),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        Button::new("home-invite")
                            .label(t!("home-nobody-invite"))
                            .icon(IconName::UserPlus)
                            .size(ButtonSize::Small)
                            .on_click(cx.listener(|this, _, window, cx| {
                                match this.playlists.iter().find(|p| p.owner()).map(|p| p.id) {
                                    Some(id) => this.open_share_link(id, window, cx),
                                    None => this.open_modal(
                                        Modal::NewPlaylist {
                                            color: 0,
                                            shared: true,
                                        },
                                        window,
                                        cx,
                                    ),
                                }
                            })),
                    )
                    .child(
                        Button::new("home-later")
                            .label(t!("home-nobody-later"))
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Ghost)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings.app.hide_no_friends = true;
                                this.persist_settings();
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }

    /// Bibliothèque sans aucune playlist.
    pub(super) fn library_empty(&self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .justify_center()
            .pt(px(32.0))
            .child(
                EmptyState::new(IconName::Library, t!("lib-empty-title"))
                    .body(t!("lib-empty-body"))
                    .action(
                        Button::new("lib-empty-create")
                            .label(t!("ob-create"))
                            .icon(IconName::Plus)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_modal(
                                    Modal::NewPlaylist {
                                        color: 0,
                                        shared: false,
                                    },
                                    window,
                                    cx,
                                )
                            })),
                    ),
            )
            .child(
                div().pl(px(12.0)).pt(px(8.0)).child(
                    Button::new("lib-empty-import")
                        .label(t!("ob-import"))
                        .icon(IconName::Import)
                        .variant(ButtonVariant::Secondary)
                        .on_click(cx.listener(|this, _, _, cx| this.navigate(Screen::Import, cx))),
                ),
            )
            .into_any_element()
    }

    /// File : rien après le titre en cours.
    pub(super) fn queue_nothing_next(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = cx.theme().colors.clone();
        let current = self.now_playing().map(|n| n.title).unwrap_or_default();
        card(cx)
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(15.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("queue-nothing-title")),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(c.text_secondary.hsla())
                    .child(t!("queue-nothing-body", title = current)),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        Button::new("queue-shuffle")
                            .label(t!("queue-shuffle-all"))
                            .icon(IconName::Shuffle)
                            .size(ButtonSize::Small)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if !this.queue.shuffle() {
                                    this.toggle_shuffle(cx);
                                }
                                this.replay_context(cx);
                            })),
                    )
                    .child(
                        Button::new("queue-replay")
                            .label(t!("queue-replay"))
                            .icon(IconName::Repeat)
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| this.replay_context(cx))),
                    ),
            )
            .into_any_element()
    }

    /// Relance la file depuis le début.
    fn replay_context(&mut self, cx: &mut Context<Self>) {
        if !self.queue.is_empty() {
            self.play_queue_index(0, cx);
        }
    }

    /// Recherche sans résultat : nombre par service et « Effacer la recherche ».
    pub(super) fn search_empty(
        &self,
        counts: [(ProviderId, usize); 3],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let c = cx.theme().colors.clone();
        let q = self.search.input.read(cx).value().to_string();
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(10.0))
            .py(px(28.0))
            .child(
                div()
                    .text_size(px(16.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("palette-none", query = q)),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(c.text_secondary.hsla())
                    .child(t!("search-empty-body")),
            )
            .child(
                div()
                    .flex()
                    .gap(px(14.0))
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .children(counts.iter().map(|(p, n)| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(mixtape_ui::icons::service_icon(*p))
                            .child(format!("{} · {n}", super::player_bar::provider_name(*p)))
                    })),
            )
            .child(
                Button::new("search-clear")
                    .label(t!("search-clear"))
                    .size(ButtonSize::Small)
                    .variant(ButtonVariant::Secondary)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.search.input.update(cx, |i, cx| {
                            i.set_value("", window, cx);
                            i.focus(window, cx)
                        });
                        cx.notify();
                    })),
            )
            .into_any_element()
    }

    /// Bandeau « Vous êtes hors ligne » : modifications en attente, lecture libre.
    pub(super) fn offline_banner(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let service = self.sharing.service_handle()?;
        let node = service.node();
        let unsent = node.unsent_edits();
        let known = self.sharing.playlists().iter().any(|p| p.devices.len() > 1);
        let offline = !node.is_online() || (known && node.connected_devices() == 0);
        if !offline || unsent == 0 {
            return None;
        }
        let c = cx.theme().colors.clone();
        let me = node.identity().user();
        // Mes modifications pas encore parties, toutes playlists confondues.
        let mut pending = Vec::new();
        for p in self.sharing.playlists() {
            let Some(since) = node.unsent_since(&p.id) else {
                continue;
            };
            for a in node.activity(&p.id) {
                if a.author == me && a.at_ms >= since {
                    let (sign, text) = match &a.kind {
                        ActivityKind::Added(t) => (
                            "+",
                            t!(
                                "offline-added",
                                title = t.first().and_then(|t| t.title.clone()).unwrap_or_default()
                            ),
                        ),
                        ActivityKind::Removed(t) => (
                            "−",
                            t!(
                                "offline-removed",
                                title = t.first().and_then(|t| t.title.clone()).unwrap_or_default()
                            ),
                        ),
                        ActivityKind::Moved { .. } => ("↕", t!("offline-moved")),
                        _ => ("·", super::collection::activity_action(&a, true)),
                    };
                    pending.push(format!("{sign} {text}"));
                }
            }
        }
        Some(
            Banner::new(Tone::Warning, t!("offline-title", count = unsent))
                .description(t!("offline-body"))
                .into_any_element(),
        )
        .map(|b| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(b)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(12.0))
                        .px(px(12.0))
                        .text_size(px(12.0))
                        .text_color(c.text_secondary.hsla())
                        .children(
                            pending
                                .into_iter()
                                .take(6)
                                .map(|p| div().child(format!("{p} · {}", t!("offline-pending")))),
                        ),
                )
                .into_any_element()
        })
    }

    fn spotify_session_expired(&self) -> bool {
        matches!(&self.spotify_state.library, Some(super::ytmusic::View::Failed(e)) if *e == t!("sp-session-expired"))
    }

    /// Service à reconnecter : bandeau persistant, action en un clic.
    pub(super) fn service_banner(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.spotify_session_expired() {
            return None;
        }
        Some(
            Banner::new(Tone::Warning, t!("svc-expired-title"))
                .description(t!("svc-expired-body"))
                .action(
                    Button::new("svc-reconnect")
                        .label(t!("svc-reconnect"))
                        .size(ButtonSize::Small)
                        .on_click(cx.listener(|this, _, _, cx| this.sign_in_spotify(cx))),
                )
                .into_any_element(),
        )
    }
}
