//! Side panels of the playlist page: members and history.

use super::*;

impl AppShell {
    pub(super) fn members_panel(
        &self,
        index: usize,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let members = self.lib.playlists[index].members.clone();
        let owner = self.lib.playlists[index].owner();
        let playlist_id = self.lib.playlists[index].id;
        let hover = c.text_primary.alpha(0.05);
        // Banned members (owner only): the ban can be lifted.
        let banned: Vec<mixtape_p2p::PublicKey> = if owner {
            self.sharing
                .service_handle()
                .map(|s| s.node().banned(&playlist_id))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let banned_block = (!banned.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .pt(px(10.0))
                .mt(px(4.0))
                .border_t_1()
                .border_color(c.text_primary.alpha(0.08))
                .child(
                    div()
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c.text_secondary.hsla())
                        .child(t!("pl-banned", count = banned.len())),
                )
                .children(banned.into_iter().enumerate().map(|(k, user)| {
                    let name = self
                        .social
                        .friends
                        .iter()
                        .find(|f| f.user == user)
                        .map(|f| crate::shell::widgets::person(f.pseudo.as_deref(), &user))
                        .unwrap_or_else(|| crate::shell::widgets::short(&user));
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            Avatar::new(crate::shell::widgets::peer_for(&name, &user, None))
                                .diameter(24.0),
                        )
                        .child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).child(name))
                        .child(
                            div()
                                .id(("unban", k))
                                .text_size(px(12.5))
                                .text_color(c.text_primary.alpha(0.8))
                                .underline()
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.shared_edit(cx, move |n| {
                                        n.unban(&playlist_id, user);
                                        Ok(())
                                    })
                                }))
                                .child(t!("pl-unban")),
                        )
                }))
        });
        // Flat, no frame: a subtle section title and tight rows.
        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .px(px(4.0))
            .child(section_title(t!("pl-members", count = members.len()), c.text_secondary.hsla()))
            .children(members.into_iter().enumerate().map(|(i, m)| {
                let peer = crate::shell::widgets::peer_for(&m.name, &m.user, None);
                let (ring, sub) = match m.link {
                    None if m.me => (c.success.hsla(), t!("pl-devices", count = m.devices.max(1))),
                    Some(LinkKind::Direct) => (c.success.hsla(), t!("peer-direct")),
                    Some(LinkKind::Relay) => (c.warning.hsla(), t!("peer-relay")),
                    _ => (c.text_secondary.alpha(0.5), t!("presence-offline")),
                };
                let role = role_label(m.role);
                let is_me = m.me;
                let user = m.user;
                // The owner manages members by clicking their role.
                let manage = owner && !is_me && m.role != mixtape_p2p::Role::Owner;
                div()
                    .id(("member", i))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .px(px(6.0))
                    .py(px(5.0))
                    .rounded(px(8.0))
                    .when(!is_me, |d| d.cursor_pointer().hover(move |s| s.bg(hover)))
                    .when(!is_me, |d| {
                        d.on_click(cx.listener(move |this, _, _, cx| {
                            this.navigate(crate::shell::Screen::Friend(user), cx)
                        }))
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                                this.open_menu(
                                    MenuTarget::Friend(i),
                                    ev.position,
                                    Anchor::TopRight,
                                    window,
                                    cx,
                                )
                            }),
                        )
                    })
                    .child(
                        // Presence is a small dot on the avatar.
                        div()
                            .relative()
                            .flex_none()
                            .size(px(30.0))
                            .child(Avatar::new(peer).diameter(30.0))
                            .child(
                                div()
                                    .absolute()
                                    .bottom(px(-1.0))
                                    .right(px(-1.0))
                                    .size(px(10.0))
                                    .rounded_full()
                                    .border_2()
                                    .border_color(c.surface_raised.hsla())
                                    .bg(ring),
                            ),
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
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(m.name.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.5))
                                    .text_color(c.text_secondary.hsla())
                                    .child(sub),
                            ),
                    )
                    .child(
                        div()
                            .id(("member-role", i))
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(3.0))
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded_full()
                            .text_size(px(11.5))
                            .text_color(c.text_secondary.hsla())
                            .when(manage, |d| {
                                d.cursor_pointer()
                                    .hover(move |s| s.bg(hover).text_color(white().opacity(0.9)))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(
                                            move |this, ev: &MouseDownEvent, window, cx| {
                                                cx.stop_propagation();
                                                this.open_menu(
                                                    MenuTarget::Friend(i),
                                                    ev.position + point(px(0.0), px(18.0)),
                                                    Anchor::TopRight,
                                                    window,
                                                    cx,
                                                )
                                            },
                                        ),
                                    )
                            })
                            .child(role)
                            .when(manage, |d| {
                                d.child(Icon::new(IconName::ChevronDown).size(px(11.0)))
                            }),
                    )
            }))
            .children(banned_block)
    }

    pub(super) fn history_panel(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let secondary = c.text_secondary.hsla();
        // Flat, no frame: a quiet feed. The remove button only appears on hover.
        div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .px(px(4.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(section_title(t!("pl-history"), secondary))
                    .when(!self.listens.history.is_empty(), |d| {
                        d.child(
                            div()
                                .id("history-clear")
                                .mb(px(6.0))
                                .px(px(6.0))
                                .rounded(px(6.0))
                                .text_size(px(11.5))
                                .text_color(secondary)
                                .cursor_pointer()
                                .hover(|s| s.text_color(white().opacity(0.9)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if let crate::shell::Screen::Shared(id) = this.screen {
                                        let now = std::time::SystemTime::now()
                                            .duration_since(std::time::UNIX_EPOCH)
                                            .map(|d| d.as_millis() as u64)
                                            .unwrap_or(0);
                                        this.listens.history_cleared.insert(id, now);
                                    }
                                    this.rebuild_rows();
                                    cx.notify();
                                }))
                                .child(t!("pl-history-clear")),
                        )
                    }),
            )
            .when(self.listens.history.is_empty(), |d| {
                d.child(
                    div()
                        .px(px(6.0))
                        .text_size(px(12.5))
                        .text_color(secondary)
                        .child(t!("pl-history-empty")),
                )
            })
            .children(self.listens.history.iter().enumerate().map(|(i, e)| {
                let peer = crate::shell::widgets::peer_for(&e.who, &e.who_key, None);
                let group = SharedString::from(format!("history-{i}"));
                // One row: avatar, then "name · when" and the action below, wrapping
                // within the remaining width.
                div()
                    .group(group.clone())
                    .flex()
                    .items_start()
                    .gap(px(10.0))
                    .w_full()
                    .min_w_0()
                    .px(px(6.0))
                    .py(px(6.0))
                    .rounded(px(8.0))
                    .child(div().flex_none().pt(px(1.0)).child(Avatar::new(peer).diameter(22.0)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .flex_1()
                            .min_w_0()
                            .line_height(relative(1.35))
                            .child(
                                div()
                                    .flex()
                                    .items_baseline()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(e.who.clone()),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .text_size(px(11.0))
                                            .text_color(secondary)
                                            .child(e.when.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .text_size(px(12.5))
                                    .text_color(c.text_primary.alpha(0.7))
                                    .child(e.action.clone()),
                            ),
                    )
                    .child(
                        div().flex_none().invisible().group_hover(group, |s| s.visible()).child(
                            IconButton::new(
                                ("history-remove", i),
                                IconName::Close,
                                t!("pl-history-remove"),
                            )
                            .size(px(22.0), px(12.0))
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if let Some(e) = this.listens.history.get(i) {
                                        this.listens.history_hidden.insert(e.activity.clone());
                                    }
                                    this.rebuild_rows();
                                    cx.notify();
                                },
                            )),
                        ),
                    )
            }))
    }
}
