//! Settings network tab and the conflicts page.

use super::*;

impl AppShell {
    pub(in crate::shell) fn conflicts_page(
        &self,
        id: PlaylistId,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(view) = self.sharing.view(&id).cloned() else {
            return EmptyState::new(IconName::Users, t!("shared-missing")).into_any_element();
        };
        let theme = cx.theme();
        let list: AnyElement = if view.rejections.is_empty() {
            EmptyState::new(IconName::Check, t!("conflicts-none-title"))
                .tone(Tone::Success)
                .body(t!("conflicts-none-body"))
                .into_any_element()
        } else {
            card(cx)
                .children(view.rejections.iter().map(|r| {
                    let name = person(r.author_pseudo.as_deref(), &r.author);
                    div()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(Avatar::new(peer_for(&name, &r.author, None)).diameter(30.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(t!(
                                            "conflict-row",
                                            name = name.clone(),
                                            count = r.operations
                                        )),
                                )
                                .child(note(reason_text(r.reason), cx)),
                        )
                        .child(mono(short(&r.device), cx))
                }))
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .max_w(px(820.0))
            .child(
                div().flex().items_center().gap(px(12.0)).child(
                    Button::new("conflicts-back")
                        .label(view.title.clone())
                        .icon(IconName::ChevronRight)
                        .variant(ButtonVariant::Ghost)
                        .on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.navigate(Screen::Shared(id), cx)
                            }),
                        ),
                ),
            )
            .child(
                div()
                    .text_size(px(theme.typography.size_xl))
                    .font_weight(FontWeight::BOLD)
                    .child(t!("conflicts-title")),
            )
            .child(note(t!("conflicts-intro"), cx))
            .child(list)
            .child(
                card(cx)
                    .child(heading(t!("conflicts-rules")))
                    .child(note(t!("conflicts-rule-move"), cx))
                    .child(note(t!("conflicts-rule-moves"), cx))
                    .child(note(t!("conflicts-rule-revoke"), cx))
                    .child(note(t!("conflicts-rule-grant"), cx)),
            )
            .into_any_element()
    }

    pub(in crate::shell) fn network_tab(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let c = cx.theme().colors.clone();
        let s = &self.sharing;
        let profile = self.network_tab_profile(cx);
        let network = self.network_tab_network(s, cx);

        let state_badge = match &s.state {
            ServiceState::Starting => Badge::new(t!("net-starting")).tone(Tone::Info).dot(),
            ServiceState::Failed(_) => Badge::new(t!("net-failed")).tone(Tone::Danger).dot(),
            ServiceState::Ready if self.settings.network.offline => {
                Badge::new(t!("net-offline")).dot()
            }
            ServiceState::Ready => Badge::new(t!("net-online")).tone(Tone::Success).dot(),
        };
        let offline = self.settings.network.offline;
        let mut diag_card = card(cx)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(heading(t!("net-diagnostic")))
                    .child(div().flex_1())
                    .child(state_badge),
            )
            .children(match &s.state {
                ServiceState::Failed(e) => {
                    Some(Banner::new(Tone::Danger, t!("share-failed-title")).description(e.clone()))
                }
                _ => None,
            })
            .child(
                Switch::new("net-offline", offline)
                    .label(t!("net-work-offline"))
                    .description(t!("net-work-offline-body"))
                    .disabled(s.busy || s.service.is_none())
                    .on_click(cx.listener(move |this, _, _, cx| this.set_offline(!offline, cx))),
            );

        if let Some(d) = &s.diag {
            let copy = |id: &'static str, value: String| {
                IconButton::new(id, IconName::Copy, t!("share-copy"))
                    .size(px(24.0), px(13.0))
                    .on_click(move |_, _, cx: &mut App| {
                        cx.write_to_clipboard(ClipboardItem::new_string(value.clone()))
                    })
            };
            let relay_label = match &d.relay {
                RelayChoice::Default => t!("net-relay-default"),
                RelayChoice::Custom(urls) => urls.join(", "),
                RelayChoice::Disabled => t!("net-disabled"),
            };
            let home: AnyElement = if d.home_relays.is_empty() {
                note(t!("net-no-home-relay"), cx).into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .children(d.home_relays.iter().map(|(url, ok)| {
                        div().flex().items_center().gap(px(8.0)).child(mono(url.clone(), cx)).child(
                            if *ok {
                                Badge::new(t!("net-connected")).tone(Tone::Success)
                            } else {
                                Badge::new(t!("net-not-connected")).tone(Tone::Warning)
                            },
                        )
                    }))
                    .into_any_element()
            };
            let addrs = if d.direct_addrs.is_empty() {
                t!("net-none")
            } else {
                d.direct_addrs.iter().map(ToString::to_string).collect::<Vec<_>>().join("  ·  ")
            };
            diag_card = diag_card
                .child(kv(
                    t!("net-device"),
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(mono(short(&d.device), cx))
                        .child(copy("net-copy-device", d.device.to_z32())),
                    cx,
                ))
                .child(kv(
                    t!("net-user"),
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(mono(short(&d.user), cx))
                        .child(copy("net-copy-user", d.user.to_z32())),
                    cx,
                ))
                .child(kv(t!("net-relay"), div().text_size(px(13.0)).child(relay_label), cx))
                .child(kv(t!("net-home-relay"), home, cx))
                .child(kv(
                    t!("net-dns"),
                    mono(d.dns_host.clone().unwrap_or_else(|| t!("net-disabled")), cx),
                    cx,
                ))
                .child(kv(t!("net-direct"), mono(addrs, cx).truncate(), cx));

            let peers: AnyElement = if d.peers.is_empty() {
                note(t!("net-no-peers"), cx).into_any_element()
            } else {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .children(d.peers.iter().map(|p| {
                        let name = person(p.pseudo.as_deref(), &p.user);
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .py(px(6.0))
                            .border_b_1()
                            .border_color(c.text_primary.alpha(0.05))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(
                                        Avatar::new(peer_for(&name, &p.user, None)).diameter(24.0),
                                    )
                                    .child(
                                        div()
                                            .w(px(130.0))
                                            .truncate()
                                            .text_size(px(13.0))
                                            .child(name.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .truncate()
                                            .text_size(px(12.0))
                                            .text_color(c.text_secondary.hsla())
                                            .child(p.playlist_title.clone()),
                                    )
                                    .child(mono(short(&p.device), cx))
                                    .child(div().w(px(64.0)).text_size(px(12.0)).child(
                                        p.rtt_ms.map(|r| format!("{r} ms")).unwrap_or_default(),
                                    ))
                                    .child(
                                        div()
                                            .w(px(110.0))
                                            .text_size(px(12.0))
                                            .text_color(c.text_secondary.hsla())
                                            .child(p.last_sync_ms.map(ago).unwrap_or_default()),
                                    )
                                    .child(link_badge(p.link)),
                            )
                            .children(
                                p.last_error.clone().filter(|_| p.link == LinkKind::Offline).map(
                                    |e| {
                                        div()
                                            .pl(px(34.0))
                                            .text_size(px(11.0))
                                            .text_color(c.text_secondary.hsla())
                                            .child(e)
                                    },
                                ),
                            )
                    }))
                    .into_any_element()
            };
            diag_card = diag_card
                .child(
                    div()
                        .flex()
                        .items_center()
                        .pt(px(10.0))
                        .border_t_1()
                        .border_color(c.text_primary.alpha(0.07))
                        .child(heading(t!("net-peers")))
                        .child(div().flex_1())
                        .child(
                            Button::new("net-sync-now")
                                .label(t!("net-sync-now"))
                                .icon(IconName::Sync)
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Secondary)
                                .loading(s.busy)
                                .disabled(offline)
                                .on_click(cx.listener(|this, _, _, cx| this.sync_now(cx))),
                        ),
                )
                .child(peers);
        }

        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .max_w(px(900.0))
            .child(self.diagnostic_header(cx))
            .child(profile)
            .child(network)
            .child(diag_card)
            .child(self.services_card(cx))
            .child(self.journal_card(cx))
            .into_any_element()
    }

    fn network_tab_network(
        &self,
        s: &Sharing,
        cx: &mut Context<Self>,
    ) -> Div {
        let c = cx.theme().colors.clone();
        let field = |label: String, input: &Entity<InputState>| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(6.0))
                .child(field_label(label, cx))
                .child(TextField::new(input))
        };
        card(cx)
            .child(heading(t!("net-section")))
            .child(
                div()
                    .flex()
                    .gap(px(16.0))
                    .child(field(t!("net-relay"), &s.relay))
                    .child(field(t!("net-dns"), &s.dns)),
            )
            .child(note(t!("net-relay-note"), cx))
            .child(
                div()
                    .flex()
                    .gap(px(16.0))
                    .child(field(t!("net-pseudo"), &s.pseudo))
                    .child(div().flex_1()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        Button::new("net-apply")
                            .label(t!("net-apply"))
                            .loading(s.state == ServiceState::Starting)
                            .on_click(cx.listener(|this, _, _, cx| this.apply_network(cx))),
                    )
                    .children(s.message.clone().map(|(ok, text)| {
                        div()
                            .text_size(px(13.0))
                            .text_color(if ok { c.success.hsla() } else { c.danger.hsla() })
                            .child(text)
                    })),
            )
    }

    fn network_tab_profile(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        let has_photo = crate::avatars::mine().is_some();
        card(cx).child(heading(t!("profile-section"))).child(
            div()
                .flex()
                .items_center()
                .gap(px(16.0))
                .child(Avatar::new(self.me_peer()).diameter(64.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex()
                                .gap(px(8.0))
                                .child(
                                    Button::new("profile-photo-pick")
                                        .label(if has_photo {
                                            t!("profile-photo-change")
                                        } else {
                                            t!("profile-photo-pick")
                                        })
                                        .icon(IconName::Import)
                                        .size(ButtonSize::Small)
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.pick_avatar(cx)),
                                        ),
                                )
                                .when(has_photo, |d| {
                                    d.child(
                                        Button::new("profile-photo-remove")
                                            .label(t!("profile-photo-remove"))
                                            .size(ButtonSize::Small)
                                            .variant(ButtonVariant::Secondary)
                                            .on_click(
                                                cx.listener(|this, _, _, cx| {
                                                    this.remove_avatar(cx)
                                                }),
                                            ),
                                    )
                                }),
                        )
                        .child(note(t!("profile-photo-note"), cx)),
                ),
        )
    }
}
