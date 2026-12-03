//! Dialogs and modal events of the social features.

use super::*;

impl AppShell {
    pub(in crate::shell) fn social_modal_event(
        &mut self,
        modal: Modal,
        ev: Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (modal, ev) {
            (Modal::StartListen { mut selected, shared_control, playlist }, Event::Toggle(i)) => {
                if let Some(f) = self.social.friends.get(i) {
                    match selected.iter().position(|u| *u == f.user) {
                        Some(p) => {
                            selected.remove(p);
                        }
                        None => selected.push(f.user),
                    }
                }
                self.layer.modal = Some(Modal::StartListen { selected, shared_control, playlist });
            }
            (Modal::StartListen { selected, playlist, .. }, Event::Set(shared_control)) => {
                self.layer.modal = Some(Modal::StartListen { selected, shared_control, playlist });
            }
            (Modal::StartListen { selected, shared_control, playlist }, Event::Confirm) => {
                self.close_overlays(window, cx);
                self.start_listening(selected, shared_control, playlist, cx);
            }
            (Modal::InviteToPlaylist { .. }, Event::Pick(i)) => {
                let owned: Vec<PlaylistId> = self
                    .sharing
                    .playlists()
                    .iter()
                    .filter(|p| p.my_role == Some(Role::Owner))
                    .map(|p| p.id)
                    .collect();
                if let Some(id) = owned.get(i).copied() {
                    self.open_share_link(id, window, cx);
                }
            }
            _ => {}
        }
        cx.notify();
    }

    pub(in crate::shell) fn social_dialog(
        &self,
        modal: &Modal,
        emit: &Emit,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let on = |ev: Event| {
            let emit = emit.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| emit(ev.clone(), window, cx)
        };
        let c = cx.theme().colors.clone();
        match modal {
            Modal::StartListen { selected, shared_control, .. } => {
                let count = selected.len();
                let rows = self.social.friends.iter().enumerate().map(|(i, f)| {
                    let name = person(f.pseudo.as_deref(), &f.user);
                    let on_sel = selected.contains(&f.user);
                    let (status, tone) = match f.link {
                        Some(LinkKind::Direct) => (t!("net-online"), Tone::Success),
                        Some(LinkKind::Relay) => (t!("listen-via-relay"), Tone::Warning),
                        _ => (t!("net-offline"), Tone::Neutral),
                    };
                    let online = is_online(f.link);
                    div()
                        .id(("listen-friend", i))
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .px(px(12.0))
                        .py(px(10.0))
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(if on_sel {
                            c.accent.alpha(0.4)
                        } else {
                            c.text_primary.alpha(0.08)
                        })
                        .when(on_sel, |d| d.bg(c.accent.alpha(0.06)))
                        .when(!online, |d| d.opacity(0.5))
                        .when(online, |d| d.cursor_pointer().on_click(on(Event::Toggle(i))))
                        .child(Avatar::new(peer_for(&name, &f.user, Some(online))).diameter(32.0))
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::MEDIUM)
                                .child(name),
                        )
                        .child(dot_label(status, tone, cx))
                        .child(
                            div()
                                .size(px(18.0))
                                .rounded(px(5.0))
                                .border_1()
                                .border_color(if on_sel {
                                    c.accent.hsla()
                                } else {
                                    c.text_primary.alpha(0.25)
                                })
                                .when(on_sel, |d| d.bg(c.accent.hsla()))
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(on_sel, |d| {
                                    d.child(
                                        mixtape_ui::components::Icon::new(IconName::Check)
                                            .size(px(12.0))
                                            .color(c.surface.hsla()),
                                    )
                                }),
                        )
                });
                Some(
                    DialogFrame::new("dlg-start-listen")
                        .title(t!("listen-together"))
                        .subtitle(t!("listen-together-body"))
                        .on_close(t!("dialog-close"), on(Event::Close))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c.text_secondary.hsla())
                                .child(t!("listen-start-eyebrow").to_uppercase()),
                        )
                        .when(self.social.friends.is_empty(), |d| {
                            d.child(note(t!("listen-no-friends"), cx))
                        })
                        .child(div().flex().flex_col().gap(px(8.0)).children(rows))
                        .child(
                            Switch::new("listen-shared", *shared_control)
                                .label(t!("listen-shared-switch"))
                                .on_click(on(Event::Set(!*shared_control))),
                        )
                        .footer(
                            Button::new("listen-cancel")
                                .label(t!("dialog-cancel"))
                                .variant(ButtonVariant::Secondary)
                                .on_click(on(Event::Close)),
                        )
                        .footer(
                            Button::new("listen-go")
                                .label(if count == 0 {
                                    t!("listen-start-alone")
                                } else {
                                    t!("listen-start-with", count = count)
                                })
                                .icon(IconName::Headphones)
                                .on_click(on(Event::Confirm)),
                        )
                        .into_any_element(),
                )
            }
            Modal::InviteToPlaylist { user } => {
                let name = self
                    .social
                    .friends
                    .iter()
                    .find(|f| f.user == *user)
                    .map(|f| person(f.pseudo.as_deref(), &f.user))
                    .unwrap_or_default();
                let owned: Vec<_> = self
                    .sharing
                    .playlists()
                    .iter()
                    .filter(|p| p.my_role == Some(Role::Owner))
                    .cloned()
                    .collect();
                Some(
                    DialogFrame::new("dlg-invite-playlist")
                        .title(t!("friend-invite-title", name = name))
                        .on_close(t!("dialog-close"), on(Event::Close))
                        .child(note(t!("friend-invite-body"), cx))
                        .when(owned.is_empty(), |d| d.child(note(t!("friend-invite-none"), cx)))
                        .child(div().flex().flex_col().gap(px(4.0)).children(
                            owned.iter().enumerate().map(|(i, p)| {
                                let (mono_text, color) = playlist_cover(p);
                                let hover = c.text_primary.alpha(0.05);
                                div()
                                    .id(("invite-pl", i))
                                    .flex()
                                    .items_center()
                                    .gap(px(12.0))
                                    .p(px(8.0))
                                    .rounded(px(10.0))
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hover))
                                    .on_click(on(Event::Pick(i)))
                                    .child(
                                        Cover::new(mono_text, color)
                                            .size(px(40.0))
                                            .radius(px(8.0))
                                            .image(self.playlist_cover_image(&p.id)),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .child(
                                                div()
                                                    .text_size(px(14.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .child(p.title.clone()),
                                            )
                                            .child(note(
                                                t!("friend-tracks", count = p.tracks.len()),
                                                cx,
                                            )),
                                    )
                            }),
                        ))
                        .footer(
                            Button::new("invite-pl-close")
                                .label(t!("dialog-close"))
                                .variant(ButtonVariant::Secondary)
                                .on_click(on(Event::Close)),
                        )
                        .into_any_element(),
                )
            }
            _ => None,
        }
    }
}
