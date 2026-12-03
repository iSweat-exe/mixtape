//! Playlist edit page.

use super::*;

/// What the cards of the edit page share: the playlist, the colors and who is looking.
struct EditCtx<'a> {
    view: &'a mixtape_p2p::PlaylistView,
    c: &'a mixtape_theme::tokens::Colors,
    me: Option<mixtape_p2p::PublicKey>,
    owner: bool,
    id: PlaylistId,
}

impl AppShell {
    pub(in crate::shell) fn playlist_edit_page(
        &self,
        id: PlaylistId,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(view) = self.sharing.playlists().iter().find(|p| p.id == id).cloned() else {
            return note(t!("shared-missing"), cx).into_any_element();
        };
        let theme = cx.theme();
        let c = theme.colors.clone();
        let me = self.sharing.me_key();
        let owner = view.my_role == Some(Role::Owner);
        let editor = view.my_role.is_some_and(Role::can_edit);
        let (title_in, desc_in) = self.sharing.edit_inputs();
        let title_v = title_in.read(cx).value().to_string();
        let desc_v = desc_in.read(cx).value().to_string();
        let s = &self.edit.settings;
        let lib = self.lib.playlists.iter().find(|p| p.id == id).cloned();
        let e = EditCtx { view: &view, c: &c, me, owner, id };
        let details = self.edit_details_card(&e, cx);
        let participants = self.edit_participants_card(&e, &lib, cx);

        let switch = |idv: &'static str,
                      on: bool,
                      label: String,
                      desc: Option<String>,
                      which: u8,
                      cx: &mut Context<Self>| {
            let mut sw = Switch::new(idv, on).label(label).disabled(!owner && which != 1);
            if let Some(d) = desc {
                sw = sw.description(d);
            }
            sw.on_click(cx.listener(move |this, _, _, cx| {
                match which {
                    0 => this.edit.settings.editors_can_add = !this.edit.settings.editors_can_add,
                    1 => {
                        let key = id.to_string();
                        let n = &mut this.settings.notifications;
                        if !n.muted_playlists.remove(&key) {
                            n.muted_playlists.insert(key);
                        }
                        this.persist_settings();
                    }
                    _ => this.edit.settings.allow_duplicates = !this.edit.settings.allow_duplicates,
                }
                cx.notify();
            }))
        };
        let notify_on = !self.settings.notifications.muted_playlists.contains(&id.to_string());
        let rights = card(cx)
            .child(heading(t!("pe-rights")))
            .child(note(t!("pe-rights-note"), cx))
            .child(switch(
                "pe-can-add",
                s.editors_can_add,
                t!("pe-editors-add"),
                Some(t!("pe-editors-add-note")),
                0,
                cx,
            ))
            .child(switch("pe-notify", notify_on, t!("pe-notify"), None, 1, cx))
            .child(switch(
                "pe-dupes",
                s.allow_duplicates,
                t!("pe-duplicates"),
                Some(t!("pe-duplicates-note")),
                2,
                cx,
            ));

        let danger = self.edit_danger_card(&e, cx);

        let mut dirty = Vec::new();
        if title_v.trim() != view.title {
            dirty.push(t!("np-name").to_lowercase());
        }
        if desc_v.trim() != view.description {
            dirty.push(t!("np-desc").to_lowercase());
        }
        if s.visibility != view.settings.visibility {
            dirty.push(t!("np-visibility").to_lowercase());
        }
        if s.color != view.settings.color || s.cover != view.settings.cover {
            dirty.push(t!("np-color").to_lowercase());
        }
        if s.editors_can_add != view.settings.editors_can_add
            || s.allow_duplicates != view.settings.allow_duplicates
        {
            dirty.push(t!("pe-rights").to_lowercase());
        }
        let bar = div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .p(px(14.0))
            .rounded(px(12.0))
            .bg(c.surface_raised.hsla())
            .border_1()
            .border_color(c.accent.alpha(0.3))
            .child(
                div()
                    .flex_1()
                    .text_size(px(13.0))
                    .child(t!("pe-unsaved", fields = dirty.join(", "))),
            )
            .child(
                Button::new("pe-cancel")
                    .label(t!("dialog-cancel"))
                    .variant(ButtonVariant::Secondary)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_playlist_edit(id, window, cx)
                    })),
            )
            .child(
                Button::new("pe-save")
                    .label(t!("edit-save"))
                    .on_click(cx.listener(move |this, _, _, cx| this.save_playlist_edit(id, cx))),
            );
        let _ = editor;
        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .max_w(px(900.0))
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
                            .child(t!("pe-eyebrow").to_uppercase()),
                    )
                    .child(
                        div()
                            .text_size(px(28.0))
                            .font_weight(FontWeight::BOLD)
                            .child(t!("edit-title")),
                    )
                    .child(note(t!("pe-intro"), cx)),
            )
            .children(
                self.edit.message.clone().map(|(ok, text)| {
                    Banner::new(if ok { Tone::Success } else { Tone::Danger }, text)
                }),
            )
            .child(details)
            .child(participants)
            .child(rights)
            .child(danger)
            .when(!dirty.is_empty() && owner, |d| d.child(bar))
            .into_any_element()
    }

    /// "Details" card: cover, title, description and visibility.
    fn edit_details_card(
        &self,
        e: &EditCtx<'_>,
        cx: &mut Context<Self>,
    ) -> Div {
        let &EditCtx { view, c, owner, .. } = e;
        let (title_in, desc_in) = self.sharing.edit_inputs();
        let title_v = title_in.read(cx).value().to_string();
        let desc_v = desc_in.read(cx).value().to_string();
        let s = &self.edit.settings;
        let lib = self.lib.playlists.iter().find(|p| p.id == view.id).cloned();
        let (monogram, color) = lib
            .as_ref()
            .map(|p| (p.monogram.clone(), p.color))
            .unwrap_or_else(|| crate::shell::widgets::playlist_cover(view));
        let cover = s.cover.as_deref().and_then(cover_path);
        let entity = cx.entity().downgrade();

        let pick_vis = {
            let entity = entity.clone();
            move |v: Visibility, _: &mut Window, cx: &mut App| {
                let _ = entity.update(cx, |s, cx| {
                    s.edit.settings.visibility = v;
                    cx.notify();
                });
            }
        };
        card(cx)
            .child(heading(t!("pe-details")))
            .child(note(t!("pe-details-note"), cx))
            .when(!owner, |d| d.child(Banner::new(Tone::Info, t!("pe-read-only"))))
            .child(
                div()
                    .flex()
                    .gap(px(18.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .child(
                                Cover::new(monogram, color)
                                    .size(px(120.0))
                                    .radius(px(12.0))
                                    .image(cover),
                            )
                            .when(owner, |d| {
                                d.child(
                                    Button::new("pe-cover")
                                        .label(t!("np-cover-import"))
                                        .icon(IconName::Image)
                                        .size(ButtonSize::Small)
                                        .variant(ButtonVariant::Secondary)
                                        .on_click(
                                            cx.listener(|this, _, _, cx| this.pick_cover(true, cx)),
                                        ),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.0))
                            .flex_1()
                            .child(label_row(
                                t!("np-name"),
                                Some(counter(title_v.chars().count(), NAME_MAX, cx)),
                                cx,
                            ))
                            .child(TextField::new(title_in))
                            .child(label_row(
                                t!("np-desc"),
                                Some(counter(desc_v.chars().count(), DESC_MAX, cx)),
                                cx,
                            ))
                            .child(TextField::new(desc_in))
                            .child(label_row(t!("np-visibility"), None, cx))
                            .child(visibility_picker(s.visibility, pick_vis, cx))
                            .child(label_row(t!("np-color"), None, cx))
                            .child(div().flex().gap(px(8.0)).children(
                                dialogs::SWATCHES.iter().enumerate().map(|(i, sw)| {
                                    let rgb = sw.to_rgb_u32();
                                    let on_it = s.color == Some(rgb);
                                    div()
                                        .id(("pe-swatch", i))
                                        .size(px(26.0))
                                        .rounded_full()
                                        .bg(sw.hsla())
                                        .cursor_pointer()
                                        .when(on_it, |d| {
                                            d.border_2().border_color(c.text_primary.hsla())
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.edit.settings.color = Some(rgb);
                                            this.edit.settings.cover = None;
                                            cx.notify();
                                        }))
                                }),
                            )),
                    ),
            )
    }

    /// "Participants" card: members with their role and link status.
    fn edit_participants_card(
        &self,
        e: &EditCtx<'_>,
        lib: &Option<crate::shell::LibPlaylist>,
        cx: &mut Context<Self>,
    ) -> Div {
        let &EditCtx { view, c, me, owner, id } = e;
        let online = lib.as_ref().map(|p| p.online).unwrap_or(0);
        let rows = view.members.iter().enumerate().map(|(i, m)| {
            let name = person(m.pseudo.as_deref(), &m.user);
            let mine = Some(m.user) == me;
            let lm =
                lib.as_ref().and_then(|p| p.members.iter().find(|x| x.user == m.user)).cloned();
            let status = if mine || lm.as_ref().is_some_and(|x| x.online()) {
                t!("net-online")
            } else {
                t!("net-offline")
            };
            let friend = self.social.friends.iter().find(|f| f.user == m.user);
            let service = friend
                .and_then(|f| f.providers.first())
                .and_then(|p| p.parse::<mixtape_core::ProviderId>().ok());
            let user = m.user;
            let role = m.role;
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .py(px(8.0))
                .border_t_1()
                .border_color(c.text_primary.alpha(0.05))
                .child(Avatar::new(peer_for(&name, &m.user, None)).diameter(32.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .child(if mine {
                            t!("share-you", name = name.clone())
                        } else {
                            name.clone()
                        }),
                )
                .child(div().w(px(150.0)).child(if owner && role != Role::Owner {
                    div()
                        .flex()
                        .gap(px(4.0))
                        .child(
                            Button::new(("pe-role-ed", i))
                                .label(role_name(Role::Editor))
                                .size(ButtonSize::Small)
                                .variant(if role == Role::Editor {
                                    ButtonVariant::Primary
                                } else {
                                    ButtonVariant::Ghost
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.shared_edit(cx, |n| {
                                        n.set_role(&id, user, Some(Role::Editor))
                                    });
                                })),
                        )
                        .child(
                            Button::new(("pe-role-rd", i))
                                .label(role_name(Role::Reader))
                                .size(ButtonSize::Small)
                                .variant(if role == Role::Reader {
                                    ButtonVariant::Primary
                                } else {
                                    ButtonVariant::Ghost
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.shared_edit(cx, |n| {
                                        n.set_role(&id, user, Some(Role::Reader))
                                    });
                                })),
                        )
                        .into_any_element()
                } else {
                    div().text_size(px(12.0)).child(role_name(role)).into_any_element()
                }))
                .child(
                    div()
                        .w(px(80.0))
                        .text_size(px(12.0))
                        .text_color(c.text_secondary.hsla())
                        .child(status),
                )
                .child(
                    div()
                        .w(px(110.0))
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .text_size(px(12.0))
                        .text_color(c.text_secondary.hsla())
                        .children(service.map(mixtape_ui::icons::service_icon))
                        .child(
                            service
                                .map(crate::shell::player_bar::provider_name)
                                .unwrap_or_default(),
                        ),
                )
                .when(owner && !mine, |d| {
                    d.child(
                        Button::new(("pe-remove", i))
                            .icon(IconName::Close)
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Ghost)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.shared_edit(cx, |n| n.set_role(&id, user, None));
                            })),
                    )
                })
        });
        card(cx)
            .child(heading(t!("pe-participants")))
            .child(note(
                t!("pe-participants-note", count = view.members.len(), online = online),
                cx,
            ))
            .children(rows)
            .when(owner, |d| {
                d.child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .pt(px(6.0))
                        .child(
                            Button::new("pe-copy-link")
                                .label(t!("share-copy"))
                                .icon(IconName::Copy)
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Secondary)
                                .on_click(
                                    cx.listener(move |this, _, _, cx| this.copy_invite_id(id, cx)),
                                ),
                        )
                        .child(
                            Button::new("pe-invite")
                                .label(t!("pl-invite"))
                                .icon(IconName::UserPlus)
                                .size(ButtonSize::Small)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_share_link(id, window, cx)
                                })),
                        ),
                )
            })
    }

    /// "Danger zone" card: transfer ownership, leave, delete.
    fn edit_danger_card(
        &self,
        e: &EditCtx<'_>,
        cx: &mut Context<Self>,
    ) -> Div {
        let &EditCtx { view, c, me, owner, id } = e;
        let confirm_ok = self.edit.confirm.read(cx).value().trim() == view.title;
        let candidates: Vec<_> =
            view.members.iter().filter(|m| Some(m.user) != me).cloned().collect();
        card(cx)
            .border_color(c.danger.alpha(0.3))
            .child(heading(t!("pe-danger")))
            .child(note(t!("pe-danger-note"), cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(t!("pe-transfer")),
                            )
                            .child(note(t!("pe-transfer-note"), cx)),
                    )
                    .child(
                        Button::new("pe-transfer-pick")
                            .label(t!("pe-transfer-choose"))
                            .variant(ButtonVariant::Secondary)
                            .disabled(!owner || candidates.is_empty())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.edit.picking_owner = !this.edit.picking_owner;
                                cx.notify();
                            })),
                    ),
            )
            .when(self.edit.picking_owner, |d| {
                d.child(div().flex().flex_wrap().gap(px(8.0)).children(
                    candidates.iter().enumerate().map(|(i, m)| {
                        let name = person(m.pseudo.as_deref(), &m.user);
                        let user = m.user;
                        Button::new(("pe-transfer-to", i))
                            .label(t!("pe-transfer-to", name = name))
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Danger)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.edit.picking_owner = false;
                                this.shared_edit(cx, |n| n.transfer(&id, user));
                            }))
                    }),
                ))
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap(px(12.0))
                    .pt(px(10.0))
                    .border_t_1()
                    .border_color(c.text_primary.alpha(0.06))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w(px(240.0))
                            .child(
                                div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child(
                                    if owner {
                                        t!("menu-delete-playlist")
                                    } else {
                                        t!("menu-leave")
                                    },
                                ),
                            )
                            .child(note(
                                if owner {
                                    t!("pe-delete-note", count = view.members.len())
                                } else {
                                    t!("pe-leave-note")
                                },
                                cx,
                            )),
                    )
                    .child(div().w(px(220.0)).child(TextField::new(&self.edit.confirm)))
                    .child(
                        Button::new("pe-delete")
                            .label(if owner { t!("pe-delete") } else { t!("menu-leave") })
                            .variant(ButtonVariant::Danger)
                            .disabled(!confirm_ok)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(i) = this.lib.playlists.iter().position(|p| p.id == id)
                                {
                                    this.delete_playlist(i, true, cx);
                                }
                                this.navigate(Screen::Library, cx);
                            })),
                    ),
            )
    }
}
