//! Notification toasts and the notifications tab.

use super::*;

impl AppShell {
    /// Listen invitations, bottom right of the window.
    pub(in crate::shell) fn toast_layer(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.social.toasts.is_empty() {
            return None;
        }
        let theme = cx.theme();
        let c = theme.colors.clone();
        Some(
            div()
                .absolute()
                .right(px(24.0))
                .bottom(px(108.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .w(px(360.0))
                .children(self.social.toasts.iter().enumerate().map(|(i, inv)| {
                    let name = inv
                        .host_pseudo
                        .clone()
                        .unwrap_or_else(|| inv.host_user.fmt_short().to_string());
                    let join = inv.clone();
                    let decline = inv.clone();
                    let key = {
                        use std::hash::{Hash, Hasher};
                        let mut h = std::collections::hash_map::DefaultHasher::new();
                        format!("{:?}", inv.session).hash(&mut h);
                        h.finish()
                    };
                    let card = div()
                        .flex()
                        .gap(px(12.0))
                        .p(px(14.0))
                        .rounded(px(14.0))
                        .bg(c.surface_raised.hsla())
                        .border_1()
                        .border_color(c.text_primary.alpha(0.1))
                        .shadow_lg()
                        .child(
                            Avatar::new(peer_for(&name, &inv.host_user, Some(true))).diameter(36.0),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(t!("notif-listen-title", name = name)),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(c.text_secondary.hsla())
                                        .child(t!("notif-listen-body", title = inv.title.clone())),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(8.0))
                                        .pt(px(2.0))
                                        .child(
                                            Button::new(("toast-join", i))
                                                .label(t!("invite-join"))
                                                .size(ButtonSize::Small)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.join_listening(join.clone(), cx)
                                                })),
                                        )
                                        .child(
                                            Button::new(("toast-ignore", i))
                                                .label(t!("notif-ignore"))
                                                .size(ButtonSize::Small)
                                                .variant(ButtonVariant::Ghost)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.decline_listening(&decline, cx)
                                                })),
                                        ),
                                ),
                        )
                        .child(
                            IconButton::new(
                                ("toast-close", i),
                                IconName::Close,
                                t!("dialog-close"),
                            )
                            .size(px(24.0), px(12.0))
                            .on_click(cx.listener({
                                let session = inv.session;
                                move |this, _, _, cx| {
                                    this.social.toasts.retain(|t| t.session != session);
                                    cx.notify();
                                }
                            })),
                        );
                    // Slides in from the right on appearance, once per invitation.
                    mixtape_ui::motion::rise_with(
                        mixtape_ui::motion::RiseSpec {
                            base_ms: 0.0,
                            step_ms: 0.0,
                            duration_ms: 320.0,
                            distance: 28.0,
                        },
                        mixtape_ui::motion::Slot { scope: "toast", key, index: 0 },
                        card,
                        1.0,
                        cx,
                    )
                }))
                .into_any_element(),
        )
    }

    pub(in crate::shell) fn notifications_tab(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let c = cx.theme().colors.clone();
        let n = self.settings.notifications.clone();
        let row = |i: usize, on: bool, label: String, desc: String, cx: &mut Context<Self>| {
            Switch::new(("notif-pref", i), on)
                .label(label)
                .description(desc)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let p = &mut this.settings.notifications;
                    match i {
                        0 => p.friend_joined = !p.friend_joined,
                        1 => p.new_tracks = !p.new_tracks,
                        2 => p.listen_invites = !p.listen_invites,
                        3 => p.conflicts = !p.conflicts,
                        4 => p.connection_lost = !p.connection_lost,
                        _ => p.quiet_while_playing = !p.quiet_while_playing,
                    }
                    this.persist_settings();
                    cx.notify();
                }))
        };
        let prefs = card(cx)
            .flex_1()
            .min_w(px(340.0))
            .child(heading(t!("notif-when")))
            .child(row(
                0,
                n.friend_joined,
                t!("notif-pref-joined"),
                t!("notif-pref-joined-desc"),
                cx,
            ))
            .child(row(1, n.new_tracks, t!("notif-pref-added"), t!("notif-pref-added-desc"), cx))
            .child(row(
                2,
                n.listen_invites,
                t!("notif-pref-listen"),
                t!("notif-pref-listen-desc"),
                cx,
            ))
            .child(row(
                3,
                n.conflicts,
                t!("notif-pref-conflict"),
                t!("notif-pref-conflict-desc"),
                cx,
            ))
            .child(row(
                4,
                n.connection_lost,
                t!("notif-pref-offline"),
                t!("notif-pref-offline-desc"),
                cx,
            ))
            .child(row(
                5,
                n.quiet_while_playing,
                t!("notif-pref-quiet"),
                t!("notif-pref-quiet-desc"),
                cx,
            ));
        let recent = &self.social.recent;
        let preview = card(cx)
            .flex_1()
            .min_w(px(340.0))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(heading(t!("notif-preview")))
                    .child(note(t!("notif-preview-count", count = recent.len()), cx)),
            )
            .when(recent.is_empty(), |d| d.child(note(t!("notif-preview-empty"), cx)))
            .children(recent.iter().map(|s| {
                let avatar: AnyElement = match &s.who {
                    Some((name, key)) => {
                        Avatar::new(peer_for(name, key, None)).diameter(32.0).into_any_element()
                    }
                    None => div()
                        .size(px(32.0))
                        .rounded_full()
                        .bg(c.warning.alpha(0.15))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            mixtape_ui::components::Icon::new(IconName::Warning)
                                .size(px(16.0))
                                .color(c.warning.hsla()),
                        )
                        .into_any_element(),
                };
                div()
                    .flex()
                    .gap(px(12.0))
                    .p(px(12.0))
                    .rounded(px(12.0))
                    .bg(c.surface.alpha(0.6))
                    .child(avatar)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(s.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .text_size(px(11.0))
                                            .text_color(c.text_secondary.hsla())
                                            .child(crate::shell::widgets::ago(s.at_ms)),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(s.body.clone()),
                            ),
                    )
            }));
        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.text_secondary.hsla())
                            .child(t!("notif-eyebrow").to_uppercase()),
                    )
                    .child(
                        div()
                            .text_size(px(22.0))
                            .font_weight(FontWeight::BOLD)
                            .child(t!("notif-title")),
                    )
                    .child(div().max_w(px(620.0)).child(note(t!("notif-intro"), cx))),
            )
            .child(div().flex().flex_wrap().items_start().gap(px(20.0)).child(prefs).child(preview))
            .into_any_element()
    }
}
