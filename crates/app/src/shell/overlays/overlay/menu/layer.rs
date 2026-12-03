//! Context menu drawing: the layer and its submenu panel.

use super::*;

impl AppShell {
    /// Renders the open menu (and its submenu), anchored to the cursor or the button.
    pub(in crate::shell) fn menu_layer(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let state = self.layer.menu.clone()?;
        let specs = self.menu_specs(state.target);
        let theme = cx.theme();
        let c = &theme.colors;
        let max_h = f32::from(window.viewport_size().height) * 0.7;
        let mut menu = Menu::new("context-menu").width(260.0).max_height(max_h);
        let mut index = 0;
        let mut sub_offset: f32 = 0.0;
        let mut y = 6.0;
        for spec in specs {
            match spec {
                Spec::Item {
                    icon,
                    label,
                    detail,
                    shortcut,
                    checked,
                    disabled,
                    danger,
                    action,
                } => {
                    let open = matches!(action, MenuAction::Open(s) if Some(s) == state.submenu);
                    if open {
                        sub_offset = y;
                    }
                    y += if detail.is_some() { 44.0 } else { 33.0 };
                    let mut it = MenuItem::new(("menu-item", index), label)
                        .icon(icon)
                        .checked(checked)
                        .disabled(disabled)
                        .danger(danger)
                        .open(open)
                        .submenu(matches!(action, MenuAction::Open(_)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.run_menu(action, window, cx)
                        }));
                    if let MenuAction::Open(sub) = action {
                        it = it.on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                            if *hovered
                                && this.layer.menu.as_ref().is_some_and(|m| m.submenu != Some(sub))
                            {
                                this.run_menu(MenuAction::Open(sub), window, cx);
                            }
                        }));
                    }
                    if state.focused == Some(index) {
                        it = it.forced(mixtape_ui::components::ForcedState::Focus);
                    }
                    if let Some(d) = detail {
                        it = it.detail(d);
                    }
                    if let Some(s) = shortcut {
                        it = it.shortcut(s);
                    }
                    menu = menu.item(it);
                    index += 1;
                }
                Spec::Separator => {
                    y += 11.0;
                    menu = menu.separator();
                }
                Spec::Header(text) => {
                    y += 26.0;
                    menu = menu.header(text);
                }
                Spec::Notice(text) => {
                    y += 58.0;
                    menu = menu.notice(text);
                }
                Spec::Identity(peer, status) => {
                    y += 56.0;
                    let name = peer.name.clone();
                    menu = menu.element(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .px(px(8.0))
                            .pt(px(4.0))
                            .pb(px(10.0))
                            .mb(px(4.0))
                            .border_b_1()
                            .border_color(c.text_primary.alpha(0.08))
                            .child(Avatar::new(Peer { online: None, ..peer }).diameter(30.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(name),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(c.success.hsla())
                                            .child(status),
                                    ),
                            ),
                    );
                }
            }
        }
        // The menu is anchored on its own: its position must not depend on the submenu.
        // With the submenu in the same block, opening it widened the block and the
        // window pushed it left, making the menu jump.
        const MENU_W: f32 = 260.0;
        const MARGIN: f32 = 8.0;
        const GAP: f32 = 4.0;
        let (vw, vh) = {
            let v = window.viewport_size();
            (f32::from(v.width), f32::from(v.height))
        };
        let menu_h = (y + 7.0).min(max_h);
        let right_aligned = matches!(state.corner, Anchor::TopRight | Anchor::BottomRight);
        let bottom_aligned = matches!(state.corner, Anchor::BottomLeft | Anchor::BottomRight);
        // Top-left corner of the menu, as the window will place it.
        let left = (f32::from(state.position.x) - if right_aligned { MENU_W } else { 0.0 })
            .clamp(MARGIN, (vw - MENU_W - MARGIN).max(MARGIN));
        let top = (f32::from(state.position.y) - if bottom_aligned { menu_h } else { 0.0 })
            .clamp(MARGIN, (vh - menu_h - MARGIN).max(MARGIN));
        let sub = state.submenu.map(|s| {
            let (width, height) = match s {
                Submenu::Playlists => {
                    (240.0, (self.playlist_choices().len() as f32 * 40.0).min(220.0) + 130.0)
                }
                _ => (230.0, 12.0 + 33.0 * self.submenu_specs(s).len() as f32),
            };
            // On the right if there is room, otherwise on the left of the menu.
            let on_right = left + MENU_W + GAP + width + MARGIN <= vw;
            // Aligned with the entry that opens it, without leaving the window.
            let offset = (sub_offset - 6.0).min(vh - MARGIN - top - height).max(MARGIN - top);
            div()
                .absolute()
                .top(px(offset))
                .when(on_right, |d| d.left(px(MENU_W + GAP)))
                .when(!on_right, |d| d.right(px(MENU_W + GAP)))
                .occlude()
                .child(self.submenu_panel(s, cx))
        });
        let reduced_menu = cx.reduce_motion();
        let panel = div()
            .id("menu-layer")
            .relative()
            .w(px(MENU_W))
            .occlude()
            .track_focus(&self.layer.overlay_focus)
            .on_key_down(
                cx.listener(|this, ev: &KeyDownEvent, window, cx| this.menu_key(ev, window, cx)),
            )
            .child(menu)
            .children(sub);
        Some(
            deferred(
                // The submenu overflows the menu, so an outside click is detected on a
                // full-screen layer that the menu and submenu cover.
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .on_any_mouse_down(cx.listener(|this, _, _, cx| {
                        this.layer.menu = None;
                        cx.notify();
                    }))
                    .child(
                        anchored()
                            .position(state.position)
                            .anchor(state.corner)
                            .snap_to_window_with_margin(px(MARGIN))
                            .child(panel.with_animation(
                                ("menu-in", self.layer.overlay.menu_gen),
                                Animation::new(Duration::from_millis(if cx.reduce_motion() {
                                    100
                                } else {
                                    MENU_IN_MS
                                })),
                                move |el, t| {
                                    let p = out_quint(t);
                                    el.opacity(p).top(px(if reduced_menu {
                                        0.0
                                    } else {
                                        (1.0 - p) * 6.0
                                    }))
                                },
                            )),
                    ),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }

    /// Submenu: pick a playlist (with search) or a simple list.
    pub(super) fn submenu_panel(
        &self,
        sub: Submenu,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if sub != Submenu::Playlists {
            let mut menu = Menu::new("submenu").width(230.0);
            for (i, spec) in self.submenu_specs(sub).into_iter().enumerate() {
                menu = match spec {
                    Spec::Item { icon, label, action, .. } => menu.item(
                        MenuItem::new(("submenu-item", i), label).icon(icon).on_click(cx.listener(
                            move |this, _, window, cx| this.run_menu(action, window, cx),
                        )),
                    ),
                    _ => menu.separator(),
                };
            }
            return menu.into_any_element();
        }
        let theme = cx.theme();
        let c = &theme.colors;
        let q = self.inputs.picker.read(cx).value().to_lowercase();
        let choices = self.playlist_choices();
        let hover = c.text_primary.alpha(0.06);
        let rows = choices
            .iter()
            .filter(|(_, p)| q.is_empty() || p.title.to_lowercase().contains(&q))
            .map(|(index, p)| {
                let index = *index;
                div()
                    .id(("picker-row", index))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .px(px(8.0))
                    .py(px(5.0))
                    .rounded(px(7.0))
                    .cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.run_menu(MenuAction::AddTo(index), window, cx)
                    }))
                    .child(
                        Cover::new(p.monogram.clone(), p.color)
                            .image(p.image.clone())
                            .size(px(26.0))
                            .radius(px(5.0)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(p.title.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(p.meta.clone()),
                            ),
                    )
            })
            .collect::<Vec<_>>();
        menu_surface(cx)
            .w(px(240.0))
            .gap(px(4.0))
            .child(TextField::new(&self.inputs.picker).icon(IconName::Search))
            .child(
                div()
                    .id("picker-list")
                    .flex()
                    .flex_col()
                    .max_h(px(220.0))
                    .overflow_y_scroll()
                    .children(rows),
            )
            .child(div().my(px(3.0)).mx(px(6.0)).h(px(1.0)).bg(c.text_primary.alpha(0.08)))
            .child(
                MenuItem::new("picker-new", t!("menu-new-playlist"))
                    .icon(IconName::Plus)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.run_menu(MenuAction::NewPlaylist, window, cx)
                    })),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .px(px(10.0))
                    .pt(px(2.0))
                    .pb(px(4.0))
                    .text_size(px(11.0))
                    .text_color(c.text_secondary.hsla())
                    .child(t!("menu-already-in", count = 2))
                    .child(
                        div()
                            .id("picker-manage")
                            .cursor_pointer()
                            .underline()
                            .hover(|s| s.text_color(white()))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.run_menu(MenuAction::ManagePlaylists, window, cx)
                            }))
                            .child(t!("menu-manage")),
                    ),
            )
            .into_any_element()
    }
}
