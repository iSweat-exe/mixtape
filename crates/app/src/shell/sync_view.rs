//! Transparence de la synchronisation (maquettes « Conflits de
//! synchronisation », « Modifications fusionnées », « Diagnostic réseau ») :
//!
//! - ce qui a changé pendant l'absence (hors ligne, ou depuis la dernière
//!   visite), avec annulation par modification ;
//! - choix à faire quand deux personnes ont décidé des choses incompatibles
//!   sur le même titre (l'un l'a retiré, l'autre l'a déplacé) ;
//! - historique des versions avec « Restaurer » ;
//! - diagnostic : état, services, journal réseau.

use mixtape_core::{ProviderId, TrackRef};
use mixtape_sync::{Activity, ActivityKind, JournalKind, PlaylistId};
use mixtape_ui::components::{
    Avatar, Banner, Button, ButtonSize, ButtonVariant, DialogFrame, EmptyState, Tone,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla, icons};

use super::AppShell;
use super::collection::activity_action;
use super::overlay::Modal;
use super::widgets::{ago, card, heading, note, peer_for, person};
use crate::dialogs::{Emit, Event};

use mixtape_core::now_ms;

/// Conflit à trancher : un membre a retiré un titre qu'un autre déplaçait.
#[derive(Debug, Clone, PartialEq)]
pub struct Conflict {
    pub key: String,
    pub track: TrackRef,
    pub removed_by: String,
    pub moved_by: String,
    pub from: usize,
    pub to: usize,
    pub at_ms: u64,
    /// Le titre est-il encore dans la playlist (le déplacement l'a emporté) ?
    pub present: bool,
}

/// Fenêtre dans laquelle un retrait et un déplacement du même titre se contredisent.
const CONFLICT_WINDOW_MS: u64 = 24 * 3600 * 1000;

/// Conflits retrait contre déplacement : un membre a retiré un titre qu'un autre
/// a déplacé dans les 24 h. `resolved` écarte ceux déjà tranchés ; `tracks` est
/// le contenu actuel (pour savoir lequel l'a emporté).
fn find_conflicts(
    id: &PlaylistId,
    activity: &[Activity],
    tracks: &[TrackRef],
    resolved: impl Fn(&str) -> bool,
) -> Vec<Conflict> {
    let mut out = Vec::new();
    for r in activity {
        let ActivityKind::Removed(removed) = &r.kind else {
            continue;
        };
        for t in removed {
            let moved = activity.iter().find_map(|m| match &m.kind {
                ActivityKind::Moved { track, from, to }
                    if m.author != r.author
                        && m.at_ms.abs_diff(r.at_ms) < CONFLICT_WINDOW_MS
                        && track.same_track(t) =>
                {
                    Some((m, *from, *to))
                }
                _ => None,
            });
            let Some((m, from, to)) = moved else { continue };
            let key = format!("{}|{}|{}", id, r.id, m.id);
            if resolved(&key) {
                continue;
            }
            out.push(Conflict {
                key,
                track: t.clone(),
                removed_by: person(r.author_pseudo.as_deref(), &r.author),
                moved_by: person(m.author_pseudo.as_deref(), &m.author),
                from,
                to,
                at_ms: r.at_ms.max(m.at_ms),
                present: tracks.iter().any(|x| x.same_track(t)),
            });
        }
    }
    out
}

fn title(t: &TrackRef) -> String {
    t.title.clone().unwrap_or_else(|| t.id.clone())
}

impl AppShell {
    /// Modifications des autres depuis `since`.
    fn changes_since(&self, id: &PlaylistId, since: u64) -> Vec<Activity> {
        let me = self.sharing.me_key();
        self.sharing
            .service_handle()
            .map(|s| s.node().activity(id))
            .unwrap_or_default()
            .into_iter()
            .filter(|a| a.at_ms > since && Some(a.author) != me)
            .collect()
    }

    /// Début de la période à résumer : la dernière coupure, sinon la dernière visite.
    fn absence_start(&self, id: &PlaylistId) -> (u64, Option<(u64, u64)>) {
        if let Some((from, to)) = self.social.last_offline {
            return (from, Some((from, to)));
        }
        let seen = self
            .settings
            .app
            .seen
            .get(&id.to_string())
            .copied()
            .unwrap_or(0);
        (seen, None)
    }

    /// Conflits encore ouverts d'une playlist partagée.
    pub(super) fn conflicts_of(&self, id: &PlaylistId) -> Vec<Conflict> {
        let Some(s) = self.sharing.service_handle() else {
            return Vec::new();
        };
        let activity = s.node().activity(id);
        let tracks: Vec<TrackRef> = self
            .sharing
            .playlists()
            .iter()
            .find(|p| &p.id == id)
            .map(|p| p.tracks.iter().map(|t| t.track.clone()).collect())
            .unwrap_or_default();
        find_conflicts(id, &activity, &tracks, |key| {
            self.social.resolved.contains(key)
        })
    }

    /// Tranche un conflit : `keep` garde le titre, sinon le retire.
    fn resolve_conflict(
        &mut self,
        id: PlaylistId,
        c: Conflict,
        keep: bool,
        cx: &mut Context<Self>,
    ) {
        let position = self
            .sharing
            .playlists()
            .iter()
            .find(|p| p.id == id)
            .and_then(|p| p.tracks.iter().position(|t| t.track.same_track(&c.track)));
        match (keep, position) {
            (false, Some(pos)) => self.shared_edit(cx, |n| n.remove_track(&id, pos)),
            (true, None) => {
                let len = self
                    .sharing
                    .playlists()
                    .iter()
                    .find(|p| p.id == id)
                    .map_or(0, |p| p.tracks.len());
                let to = c.to.min(len);
                let track = c.track.clone();
                self.shared_edit(cx, |n| n.insert_track(&id, to, &track));
            }
            _ => {}
        }
        self.social.resolved.insert(c.key);
        self.refresh_sharing();
        cx.notify();
    }

    /// Le dialogue « Modifications fusionnées » s'ouvre une fois par conflit.
    pub(super) fn check_merges(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.modal.is_some() {
            return;
        }
        let ids: Vec<PlaylistId> = self.sharing.playlists().iter().map(|p| p.id).collect();
        for id in ids {
            if let Some(c) = self
                .conflicts_of(&id)
                .into_iter()
                .find(|c| !self.social.announced.contains(&c.key))
            {
                self.social.announced.insert(c.key.clone());
                self.open_modal(
                    Modal::Merged {
                        playlist: id,
                        key: c.key,
                    },
                    window,
                    cx,
                );
                return;
            }
        }
    }

    pub(super) fn merged_dialog(
        &self,
        playlist: PlaylistId,
        key: &str,
        emit: &Emit,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let c = self
            .conflicts_of(&playlist)
            .into_iter()
            .find(|c| c.key == key)?;
        let on = |ev: Event| {
            let emit = emit.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| emit(ev.clone(), window, cx)
        };
        let col = cx.theme().colors.clone();
        let row = |who: String, what: String, detail: String| {
            div()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .p(px(12.0))
                .rounded(px(10.0))
                .bg(col.surface.alpha(0.6))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(col.text_secondary.hsla())
                        .child(who),
                )
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(what),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(col.text_secondary.hsla())
                        .child(detail),
                )
        };
        let name = title(&c.track);
        Some(
            DialogFrame::new("dlg-merged")
                .title(t!("merged-title"))
                .subtitle(t!("merged-eyebrow"))
                .on_close(t!("dialog-close"), on(Event::Close))
                .child(row(
                    c.moved_by.clone(),
                    t!("merged-moved", title = name.clone()),
                    t!("merged-position", from = c.from + 1, to = c.to + 1),
                ))
                .child(row(
                    c.removed_by.clone(),
                    t!("merged-removed", title = name.clone()),
                    ago(c.at_ms),
                ))
                .child(note(
                    if c.present {
                        t!("merged-result-kept", title = name.clone())
                    } else {
                        t!("merged-result-removed", title = name.clone())
                    },
                    cx,
                ))
                .footer(
                    Button::new("merged-other")
                        .label(if c.present {
                            t!("merged-remove", title = name.clone())
                        } else {
                            t!("merged-restore", title = name.clone())
                        })
                        .variant(ButtonVariant::Secondary)
                        .on_click(on(Event::Secondary)),
                )
                .footer(
                    Button::new("merged-keep")
                        .label(t!("merged-keep"))
                        .on_click(on(Event::Confirm)),
                )
                .into_any_element(),
        )
    }

    pub(super) fn merged_event(
        &mut self,
        playlist: PlaylistId,
        key: String,
        ev: Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let c = self
            .conflicts_of(&playlist)
            .into_iter()
            .find(|c| c.key == key);
        match (ev, c) {
            (Event::Secondary, Some(c)) => {
                let keep = !c.present;
                self.resolve_conflict(playlist, c, keep, cx);
                self.close_overlays(window, cx);
            }
            (Event::Confirm, Some(c)) => {
                self.social.resolved.insert(c.key);
                self.close_overlays(window, cx);
            }
            _ => self.close_overlays(window, cx),
        }
    }

    /// Écran « Ce qui a changé pendant votre absence » (et refus éventuels).
    pub(super) fn changes_page(&self, id: PlaylistId, cx: &mut Context<Self>) -> AnyElement {
        let Some(view) = self
            .sharing
            .playlists()
            .iter()
            .find(|p| p.id == id)
            .cloned()
        else {
            return EmptyState::new(IconName::Users, t!("shared-missing")).into_any_element();
        };
        let c = cx.theme().colors.clone();
        let (since, offline) = self.absence_start(&id);
        let changes = self.changes_since(&id, since);
        let conflicts = self.conflicts_of(&id);
        let clock = |ms: u64| super::widgets::short_when(ms);
        let intro = match offline {
            Some((from, to)) => t!(
                "changes-offline",
                from = clock(from),
                to = clock(to),
                count = conflicts.len()
            ),
            None if since > 0 => t!(
                "changes-since",
                when = clock(since),
                count = conflicts.len()
            ),
            None => t!("changes-all", count = conflicts.len()),
        };
        let can_edit = view.my_role.is_some_and(mixtape_sync::Role::can_edit);
        let others: Vec<String> = view
            .members
            .iter()
            .filter(|m| Some(m.user) != self.sharing.me_key())
            .map(|m| person(m.pseudo.as_deref(), &m.user))
            .collect();

        let conflict_cards = conflicts.iter().enumerate().map(|(i, k)| {
            let keep = k.clone();
            let drop_it = k.clone();
            card(cx)
                .border_color(c.warning.alpha(0.4))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(self.track_cover(&k.track, 40.0, 8.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(title(&k.track)),
                                )
                                .child(note(t!("changes-conflict-sub"), cx)),
                        ),
                )
                .child(note(
                    t!(
                        "merged-moved-by",
                        name = k.moved_by.clone(),
                        from = k.from + 1,
                        to = k.to + 1
                    ),
                    cx,
                ))
                .child(note(
                    t!("merged-removed-by", name = k.removed_by.clone()),
                    cx,
                ))
                .child(note(t!("changes-sync-note", names = others.join(", ")), cx))
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(
                            Button::new(("conflict-keep", i))
                                .label(t!("changes-keep", title = title(&k.track)))
                                .size(ButtonSize::Small)
                                .disabled(!can_edit)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.resolve_conflict(id, keep.clone(), true, cx)
                                })),
                        )
                        .child(
                            Button::new(("conflict-remove", i))
                                .label(t!("changes-remove", title = title(&k.track)))
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Secondary)
                                .disabled(!can_edit)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.resolve_conflict(id, drop_it.clone(), false, cx)
                                })),
                        ),
                )
        });

        let merged = card(cx)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(heading(t!("changes-merged")))
                    .child(note(changes.len().to_string(), cx)),
            )
            .when(changes.is_empty(), |d| {
                d.child(note(t!("changes-none"), cx))
            })
            .children(changes.iter().take(20).enumerate().map(|(i, a)| {
                let who = person(a.author_pseudo.as_deref(), &a.author);
                let aid = a.id.clone();
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .py(px(8.0))
                    .border_t_1()
                    .border_color(c.text_primary.alpha(0.05))
                    .child(Avatar::new(peer_for(&who, &a.author, None)).diameter(28.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .child(format!("{who} {}", activity_action(a, false))),
                            )
                            .child(note(format!("{who} · {}", clock(a.at_ms)), cx)),
                    )
                    .when(a.undo.is_some() && can_edit, |d| {
                        d.child(
                            Button::new(("changes-undo", i))
                                .label(t!("activity-undo"))
                                .icon(IconName::Undo)
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Secondary)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.shared_edit(cx, |n| n.undo(&id, &aid));
                                    this.refresh_sharing();
                                })),
                        )
                    })
            }));

        let versions = self
            .sharing
            .service_handle()
            .map(|s| s.node().versions(&id))
            .unwrap_or_default();
        let history = card(cx).child(heading(t!("changes-history"))).children(
            versions.iter().take(8).enumerate().map(|(i, v)| {
                let vid = v.id.clone();
                let who = person(v.author_pseudo.as_deref(), &v.author);
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .py(px(6.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(format!("{} · {}", clock(v.at_ms), who)),
                            )
                            .child(note(
                                t!(
                                    "changes-version",
                                    title = v.title.clone(),
                                    count = v.track_count
                                ),
                                cx,
                            )),
                    )
                    .when(i > 0 && can_edit, |d| {
                        d.child(
                            Button::new(("changes-restore", i))
                                .label(t!("changes-restore"))
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Secondary)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.shared_edit(cx, |n| n.restore(&id, &vid));
                                    this.refresh_sharing();
                                })),
                        )
                    })
            }),
        );

        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .max_w(px(900.0))
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .child(format!(
                        "{} / {} / {}",
                        t!("crumb-playlists"),
                        view.title,
                        t!("changes-crumb")
                    )),
            )
            .child(
                div()
                    .text_size(px(28.0))
                    .font_weight(FontWeight::BOLD)
                    .child(t!("changes-title")),
            )
            .child(note(intro, cx))
            .children(conflict_cards)
            .child(merged)
            .child(history)
            .child(self.conflicts_page(id, cx))
            .child(
                card(cx)
                    .child(heading(t!("changes-how")))
                    .child(note(t!("changes-how-body"), cx))
                    .child(note(t!("conflicts-rule-move"), cx)),
            )
            .into_any_element()
    }

    // ── Diagnostic ────────────────────────────────────────────────────────

    /// En-tête du diagnostic : état en une phrase et « Lancer le diagnostic ».
    pub(super) fn diagnostic_header(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = cx.theme().colors.clone();
        let diag = self.sharing.diag_ref().cloned();
        let connected = diag
            .as_ref()
            .map(|d| {
                d.peers
                    .iter()
                    .filter(|p| {
                        matches!(
                            p.link,
                            mixtape_sync::LinkKind::Direct | mixtape_sync::LinkKind::Relay
                        )
                    })
                    .count()
            })
            .unwrap_or(0);
        let total = diag.as_ref().map(|d| d.peers.len()).unwrap_or(0);
        let relay_ok = diag
            .as_ref()
            .is_some_and(|d| d.home_relays.iter().any(|(_, ok)| *ok));
        let online = diag.as_ref().is_some_and(|d| d.online);
        let (title, tone) = if !online {
            (t!("diag-offline"), Tone::Warning)
        } else if total > 0 && connected == 0 {
            (t!("diag-nobody"), Tone::Warning)
        } else {
            (t!("diag-ok"), Tone::Success)
        };
        let stat = |label: String, value: String, cx: &App| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .flex_1()
                .p(px(14.0))
                .rounded(px(10.0))
                .bg(cx.theme().colors.surface.alpha(0.6))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(cx.theme().colors.text_secondary.hsla())
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(value),
                )
        };
        card(cx)
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .child(format!("{} / {}", t!("nav-settings"), t!("net-diagnostic"))),
            )
            .child(note(t!("diag-intro"), cx))
            .child(Banner::new(tone, title).description(t!(
                "diag-summary",
                connected = connected,
                total = total
            )))
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(stat(
                        t!("net-home-relay"),
                        if relay_ok {
                            t!("net-connected")
                        } else {
                            t!("net-not-connected")
                        },
                        cx,
                    ))
                    .child(stat(t!("diag-peers"), format!("{connected} / {total}"), cx))
                    .child(stat(
                        t!("net-direct"),
                        diag.as_ref()
                            .map(|d| d.direct_addrs.len().to_string())
                            .unwrap_or_default(),
                        cx,
                    )),
            )
            .child(
                Button::new("diag-run")
                    .label(t!("diag-run"))
                    .icon(IconName::Sync)
                    .loading(self.sharing_busy())
                    .on_click(cx.listener(|this, _, _, cx| this.sync_now(cx))),
            )
            .into_any_element()
    }

    /// Services de musique : connectés, à reconnecter, ou non configurés.
    pub(super) fn services_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = cx.theme().colors.clone();
        let rows = [
            (
                ProviderId::Spotify,
                if self.spotify.can_stream() {
                    (t!("diag-svc-ready"), Tone::Success)
                } else if self.spotify.is_connected() {
                    (t!("diag-svc-no-premium"), Tone::Warning)
                } else {
                    (t!("diag-svc-off"), Tone::Neutral)
                },
            ),
            (
                ProviderId::YtMusic,
                if self.ytmusic.is_signed_in() {
                    (t!("diag-svc-ready"), Tone::Success)
                } else {
                    (t!("diag-svc-guest"), Tone::Info)
                },
            ),
            (
                ProviderId::SoundCloud,
                if self.soundcloud.is_configured() {
                    (t!("diag-svc-ready"), Tone::Success)
                } else {
                    (t!("diag-svc-off"), Tone::Neutral)
                },
            ),
        ];
        card(cx)
            .child(heading(t!("diag-services")))
            .children(rows.into_iter().map(|(p, (state, tone))| {
                let color = match tone {
                    Tone::Success => c.success.hsla(),
                    Tone::Warning => c.warning.hsla(),
                    Tone::Info => c.info.hsla(),
                    _ => c.text_secondary.hsla(),
                };
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .py(px(6.0))
                    .child(icons::service_icon(p))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(13.0))
                            .child(super::player_bar::provider_name(p)),
                    )
                    .child(div().text_size(px(12.0)).text_color(color).child(state))
            }))
            .into_any_element()
    }

    /// Journal réseau, avec « Copier ».
    pub(super) fn journal_card(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = cx.theme().colors.clone();
        let mono = cx.theme().typography.font_mono.clone();
        let entries = self
            .sharing
            .service_handle()
            .map(|s| s.node().journal())
            .unwrap_or_default();
        let lines: Vec<(String, String)> = entries
            .iter()
            .take(40)
            .map(|e| {
                let text = match &e.kind {
                    JournalKind::Connected { who, relay } => {
                        if *relay {
                            t!("journal-connected-relay", who = who.clone())
                        } else {
                            t!("journal-connected", who = who.clone())
                        }
                    }
                    JournalKind::Disconnected { who } => {
                        t!("journal-disconnected", who = who.clone())
                    }
                    JournalKind::Failed { who, error } => {
                        t!("journal-failed", who = who.clone(), error = error.clone())
                    }
                    JournalKind::Refused { reason } => {
                        t!("journal-refused", reason = reason.clone())
                    }
                    JournalKind::Joined { who, playlist } => t!(
                        "journal-joined",
                        who = who.clone(),
                        playlist = playlist.clone()
                    ),
                    JournalKind::Online(true) => t!("journal-online"),
                    JournalKind::Online(false) => t!("journal-offline"),
                    JournalKind::Error { message } => {
                        t!("journal-error", message = message.clone())
                    }
                };
                (super::widgets::short_when(e.at_ms), text)
            })
            .collect();
        let copy: String = lines.iter().map(|(t, m)| format!("{t}  {m}\n")).collect();
        card(cx)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(heading(t!("diag-journal")))
                    .child(
                        Button::new("diag-copy")
                            .label(t!("share-copy"))
                            .icon(IconName::Copy)
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(move |_, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                            })),
                    ),
            )
            .when(lines.is_empty(), |d| {
                d.child(note(t!("diag-journal-empty"), cx))
            })
            .children(lines.into_iter().map(|(time, msg)| {
                div()
                    .flex()
                    .gap(px(12.0))
                    .font_family(mono.clone())
                    .text_size(px(12.0))
                    .child(
                        div()
                            .w(px(48.0))
                            .flex_none()
                            .text_color(c.text_secondary.hsla())
                            .child(time),
                    )
                    .child(div().flex_1().child(msg))
            }))
            .into_any_element()
    }

    /// Mémorise la visite d'une playlist (pour « depuis votre dernière visite »).
    pub(super) fn mark_seen(&mut self, id: PlaylistId) {
        self.settings.app.seen.insert(id.to_string(), now_ms());
        self.persist_settings();
    }
}

#[cfg(test)]
mod tests {
    use super::{CONFLICT_WINDOW_MS, find_conflicts};
    use mixtape_core::{ProviderId, TrackRef};
    use mixtape_sync::{Activity, ActivityKind, Identity, PlaylistId, PublicKey};

    fn act(id: &str, author: PublicKey, at_ms: u64, kind: ActivityKind) -> Activity {
        Activity {
            id: id.into(),
            author,
            author_pseudo: Some(id.into()),
            at_ms,
            kind,
            undo: None,
        }
    }

    #[test]
    fn a_removal_against_someone_elses_move_is_a_conflict() {
        let (a, b) = (Identity::generate().user(), Identity::generate().user());
        let pl = PlaylistId::new(a);
        let t = TrackRef::new(ProviderId::YtMusic, "x");
        let other = TrackRef::new(ProviderId::YtMusic, "y");
        let moved = |who, at| {
            act(
                "m",
                who,
                at,
                ActivityKind::Moved {
                    track: t.clone(),
                    from: 1,
                    to: 4,
                },
            )
        };
        let removed = act("r", a, 1_000, ActivityKind::Removed(vec![t.clone()]));

        let found = find_conflicts(
            &pl,
            &[removed.clone(), moved(b, 2_000)],
            std::slice::from_ref(&t),
            |_| false,
        );
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].from, found[0].to, found[0].present), (1, 4, true));
        // Le titre n'est plus là : c'est le retrait qui l'a emporté.
        assert!(
            !find_conflicts(&pl, &[removed.clone(), moved(b, 2_000)], &[other], |_| {
                false
            })[0]
                .present
        );
        // Même auteur, trop éloigné dans le temps, ou déjà tranché : pas de conflit.
        assert!(
            find_conflicts(&pl, &[removed.clone(), moved(a, 2_000)], &[], |_| false).is_empty()
        );
        assert!(
            find_conflicts(
                &pl,
                &[removed.clone(), moved(b, 1_000 + CONFLICT_WINDOW_MS)],
                &[],
                |_| false
            )
            .is_empty()
        );
        assert!(find_conflicts(&pl, &[removed, moved(b, 2_000)], &[], |_| true).is_empty());
    }
}
