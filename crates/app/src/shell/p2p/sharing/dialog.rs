//! Sharing dialogs: modal events and the share/join dialog.

use super::*;

impl AppShell {
    /// Sharing dialog events.
    pub(in crate::shell) fn sharing_modal_event(
        &mut self,
        modal: Modal,
        ev: Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (modal, ev) {
            (Modal::ShareLink { id, role, single_use, expiry, .. }, Event::Pick(i)) => {
                let (role, expiry) = if i >= 10 {
                    (role, (i - 10) as u8)
                } else {
                    (if i == 0 { Role::Editor } else { Role::Reader }, expiry)
                };
                self.share_link(id, role, single_use, expiry, cx);
            }
            (Modal::ShareLink { id, role, expiry, .. }, Event::Set(single_use)) => {
                self.share_link(id, role, single_use, expiry, cx);
            }
            (Modal::ShareLink { id, role, .. }, Event::Invite(i)) => {
                let target = self
                    .social
                    .friends
                    .get(i)
                    .map(|f| (f.user, person(f.pseudo.as_deref(), &f.user)));
                if let Some((user, name)) = target {
                    let sent = self
                        .sharing
                        .service
                        .as_ref()
                        .is_some_and(|s| s.node().offer(&id, user, role).is_ok());
                    self.sharing.message = Some(if sent {
                        self.sharing.invited.insert(user);
                        (true, t!("invite-sent-ok", name = name))
                    } else {
                        (false, t!("invite-sent-fail", name = name))
                    });
                }
            }
            (Modal::ShareLink { .. }, Event::Copy(link)) => {
                cx.write_to_clipboard(ClipboardItem::new_string(link));
                self.sharing.message = Some((true, t!("share-copied")));
            }
            (Modal::ShareLink { id, role, single_use, expiry, .. }, Event::Secondary) => {
                self.shared_edit(cx, |n| n.revoke_links(&id));
                if self.sharing.message.is_none() {
                    self.sharing.message = Some((true, t!("invite-revoked")));
                }
                // The displayed link was revoked too: replace it with a new one.
                self.share_link(id, role, single_use, expiry, cx);
            }
            (Modal::JoinLink, Event::Confirm) => {
                let link = self.join_text(cx);
                if let Ok(invite) = mixtape_p2p::ListenInvite::parse(&link)
                    && link.trim_start().starts_with(mixtape_p2p::listen::LISTEN_SCHEME)
                {
                    self.close_overlays(window, cx);
                    self.join_listening(invite, cx);
                } else if !link.is_empty() && !self.sharing.busy {
                    self.join_shared(link, window, cx);
                }
            }
            _ => {}
        }
        cx.notify();
    }

    pub(in crate::shell) fn sharing_dialog(
        &self,
        modal: &Modal,
        emit: &Emit,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let on = |ev: Event| {
            let emit = emit.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| emit(ev.clone(), window, cx)
        };
        let message = self
            .sharing
            .message
            .clone()
            .map(|(ok, text)| Banner::new(if ok { Tone::Success } else { Tone::Danger }, text));
        let c = cx.theme().colors.clone();
        match modal {
            Modal::ShareLink { id, role, single_use, link, expiry } => {
                let view = self.sharing.view(id)?;
                let owner = view.my_role == Some(Role::Owner);
                let active =
                    self.sharing.service.as_ref().map(|s| s.node().active_links(id)).unwrap_or(0);
                let (mono_text, placeholder_color) = playlist_cover(view);
                let entry = self.lib.playlists.iter().find(|p| p.id == *id);
                let color = entry.map_or(placeholder_color, |p| p.color);
                let cover = entry.and_then(|p| self.playlist_image(p));
                // App friends: those online first, invitable in one click.
                let mut friends: Vec<(usize, _)> = self.social.friends.iter().enumerate().collect();
                friends.sort_by_key(|(_, f)| !f.online());
                let friend_rows = friends
                    .into_iter()
                    .map(|(i, f)| {
                        let name = person(f.pseudo.as_deref(), &f.user);
                        let member = view.members.iter().find(|m| m.user == f.user).map(|m| m.role);
                        let online = f.online();
                        let action: AnyElement = if let Some(role) = member {
                            Badge::new(role_name(role)).into_any_element()
                        } else if self.sharing.invited.contains(&f.user) {
                            Badge::new(t!("invite-friend-sent"))
                                .tone(Tone::Success)
                                .icon(IconName::Check)
                                .into_any_element()
                        } else {
                            Button::new(("invite-friend", i))
                                .label(t!("invite-friend-send"))
                                .icon(IconName::UserPlus)
                                .size(ButtonSize::Small)
                                .disabled(!online || !owner)
                                .on_click(on(Event::Invite(i)))
                                .into_any_element()
                        };
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .px(px(8.0))
                            .py(px(6.0))
                            .rounded(px(8.0))
                            .child(
                                Avatar::new(peer_for(&name, &f.user, Some(online))).diameter(32.0),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(name),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .text_color(if online {
                                                c.success.hsla()
                                            } else {
                                                c.text_secondary.hsla()
                                            })
                                            .child(if online {
                                                t!("net-online")
                                            } else {
                                                t!("net-offline")
                                            }),
                                    ),
                            )
                            .child(action)
                    })
                    .collect::<Vec<_>>();
                let friends_block: AnyElement = if friend_rows.is_empty() {
                    note(t!("invite-friends-empty"), cx).into_any_element()
                } else {
                    div()
                        .id("invite-friends")
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .max_h(px(196.0))
                        .overflow_y_scroll()
                        .p(px(4.0))
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(c.text_primary.alpha(0.08))
                        .bg(c.surface.alpha(0.45))
                        .children(friend_rows)
                        .into_any_element()
                };
                let role_card = |i: usize, title: String, body: String, on_it: bool| {
                    div()
                        .id(("invite-role", i))
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .p(px(12.0))
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(if on_it {
                            c.accent.hsla()
                        } else {
                            c.text_primary.alpha(0.08)
                        })
                        .when(on_it, |d| d.bg(c.accent.alpha(0.06)))
                        .cursor_pointer()
                        .on_click(on(Event::Pick(i)))
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(c.text_secondary.hsla())
                                .child(body),
                        )
                };
                let expiry_chip = |i: u8, label: String| {
                    let on_it = *expiry == i;
                    div()
                        .id(("invite-expiry", i as usize))
                        .h(px(32.0))
                        .px(px(12.0))
                        .flex()
                        .items_center()
                        .rounded(px(8.0))
                        .text_size(px(13.0))
                        .cursor_pointer()
                        .border_1()
                        .border_color(if on_it {
                            c.accent.hsla()
                        } else {
                            c.text_primary.alpha(0.1)
                        })
                        .when(on_it, |d| {
                            d.bg(c.accent.alpha(0.08)).font_weight(FontWeight::SEMIBOLD)
                        })
                        .on_click(on(Event::Pick(10 + i as usize)))
                        .child(label)
                };
                let link_row: AnyElement = match link {
                    Some(link) => div()
                        .flex()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex()
                                .flex_1()
                                .min_w_0()
                                .items_center()
                                .h(px(40.0))
                                .px(px(12.0))
                                .rounded(px(8.0))
                                .bg(c.surface.alpha(0.7))
                                .border_1()
                                .border_color(c.text_primary.alpha(0.08))
                                .overflow_hidden()
                                .child(mono(link.clone(), cx).truncate()),
                        )
                        .child(
                            Button::new("share-copy")
                                .label(t!("share-copy"))
                                .icon(IconName::Copy)
                                .on_click(on(Event::Copy(link.clone()))),
                        )
                        .into_any_element(),
                    None => note(t!("invite-owner-only"), cx).into_any_element(),
                };
                Some(
                    DialogFrame::new("dlg-share-link")
                        .width(580.0)
                        .on_close(t!("dialog-close"), on(Event::Close))
                        .child(opt(message))
                        .child(
                            playlist_banner(cover.clone(), color, px(12.0)).h(px(132.0)).child(
                                div()
                                    .absolute()
                                    .left(px(16.0))
                                    .right(px(16.0))
                                    .bottom(px(14.0))
                                    .flex()
                                    .items_end()
                                    .gap(px(14.0))
                                    .child(
                                        div()
                                            .shadow(vec![BoxShadow {
                                                color: hsla(0.0, 0.0, 0.0, 0.45),
                                                offset: point(px(0.0), px(8.0)),
                                                blur_radius: px(20.0),
                                                spread_radius: px(0.0),
                                                inset: false,
                                            }])
                                            .rounded(px(10.0))
                                            .child(
                                                Cover::new(mono_text, color)
                                                    .image(cover)
                                                    .size(px(72.0))
                                                    .radius(px(10.0)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .flex_1()
                                            .min_w_0()
                                            .gap(px(3.0))
                                            .text_color(white())
                                            .child(
                                                div()
                                                    .truncate()
                                                    .text_size(px(22.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .child(t!(
                                                        "invite-dialog-title",
                                                        title = view.title.clone()
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(13.0))
                                                    .text_color(white().opacity(0.78))
                                                    .child(t!("invite-dialog-body")),
                                            ),
                                    ),
                            ),
                        )
                        .child(field_label(t!("share-role"), cx))
                        .child(
                            div()
                                .flex()
                                .gap(px(10.0))
                                .child(role_card(
                                    0,
                                    role_name(Role::Editor),
                                    t!("invite-role-editor"),
                                    *role == Role::Editor,
                                ))
                                .child(role_card(
                                    1,
                                    role_name(Role::Reader),
                                    t!("invite-role-reader"),
                                    *role == Role::Reader,
                                )),
                        )
                        .child(field_label(t!("invite-friends"), cx))
                        .child(friends_block)
                        .child(field_label(t!("invite-or-link"), cx))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(12.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(note(t!("invite-expires"), cx))
                                        .child(expiry_chip(0, t!("invite-24h")))
                                        .child(expiry_chip(1, t!("invite-7d")))
                                        .child(expiry_chip(2, t!("invite-never"))),
                                )
                                .child(
                                    Switch::new("share-single", *single_use)
                                        .label(t!("invite-single-use"))
                                        .on_click(on(Event::Set(!*single_use))),
                                ),
                        )
                        .child(link_row)
                        .child(note(t!("invite-link-note"), cx))
                        .footer(
                            Button::new("share-revoke")
                                .label(t!("invite-revoke", count = active))
                                .variant(ButtonVariant::Ghost)
                                .disabled(!owner || active == 0)
                                .on_click(on(Event::Secondary)),
                        )
                        .footer(
                            Button::new("share-done")
                                .label(t!("invite-done"))
                                .on_click(on(Event::Close)),
                        )
                        .into_any_element(),
                )
            }
            Modal::JoinLink => {
                let text = self.join_text(cx);
                let preview: AnyElement = if text.trim().is_empty() {
                    note(t!("join-hint"), cx).into_any_element()
                } else {
                    match Invite::parse(&text) {
                        Ok(inv) => {
                            let (mono_text, color) =
                                crate::library::placeholder(&inv.title, &inv.playlist.to_string());
                            let expired = inv.capability.is_expired(now_ms());
                            div()
                                .flex()
                                .items_center()
                                .gap(px(14.0))
                                .child(Cover::new(mono_text, color).size(px(56.0)).radius(px(10.0)))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.0))
                                        .child(
                                            div()
                                                .text_size(px(17.0))
                                                .font_weight(FontWeight::BOLD)
                                                .child(t!(
                                                    "invite-title",
                                                    name =
                                                        inv.inviter.clone().unwrap_or_else(|| {
                                                            short(&inv.playlist.owner)
                                                        }),
                                                    playlist = inv.title.clone()
                                                )),
                                        )
                                        .child(note(
                                            t!(
                                                "join-meta",
                                                tracks = inv.track_count,
                                                role = role_name(inv.capability.capability.role)
                                            ),
                                            cx,
                                        ))
                                        .when(expired, |d| {
                                            d.child(
                                                Badge::new(t!("join-expired")).tone(Tone::Danger),
                                            )
                                        }),
                                )
                                .into_any_element()
                        }
                        Err(_) => Banner::new(Tone::Warning, t!("join-invalid")).into_any_element(),
                    }
                };
                Some(
                    DialogFrame::new("dlg-join")
                        .title(t!("join-title"))
                        .on_close(t!("dialog-close"), on(Event::Close))
                        .child(opt(message))
                        .child(TextField::new(&self.sharing.join).icon(IconName::Link))
                        .child(preview)
                        .child(note(t!("invite-body"), cx))
                        .footer(
                            Button::new("join-cancel")
                                .label(t!("invite-decline"))
                                .variant(ButtonVariant::Secondary)
                                .on_click(on(Event::Close)),
                        )
                        .footer(
                            Button::new("join-confirm")
                                .label(t!("invite-join"))
                                .loading(self.sharing.busy)
                                .disabled(
                                    Invite::parse(&text).is_err()
                                        && mixtape_p2p::ListenInvite::parse(&text).is_err(),
                                )
                                .on_click(on(Event::Confirm)),
                        )
                        .into_any_element(),
                )
            }
            _ => None,
        }
    }

    /// Sidebar entry "Join by link".
    pub(in crate::shell) fn join_button(
        &self,
        cx: &mut Context<Self>,
    ) -> IconButton {
        IconButton::new("join-playlist", IconName::Link, t!("join-title"))
            .size(px(28.0), px(16.0))
            .on_click(cx.listener(|this, _, window, cx| this.open_join(window, cx)))
    }
}
