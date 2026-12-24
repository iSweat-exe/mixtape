//! Synchronized listening page.

use super::*;

impl AppShell {
    pub(in crate::shell) fn listen_page(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let message = self
            .social
            .message
            .clone()
            .map(|(ok, text)| Banner::new(if ok { Tone::Success } else { Tone::Danger }, text));
        let Some(view) = self.social.listen.clone() else {
            return self.listen_empty(message, cx);
        };
        let theme = cx.theme();
        let c = theme.colors.clone();
        let playlist_title = view
            .playlist
            .and_then(|id| self.sharing.playlists().iter().find(|p| p.id == id))
            .map(|p| p.title.clone())
            .unwrap_or_else(|| view.title.clone());
        let drift = view.max_drift_ms().unwrap_or(0);
        let (sync_text, sync_tone) = if !view.connected {
            (t!("listen-connecting"), Tone::Warning)
        } else if drift as i64 > DRIFT_BAD_MS {
            (t!("listen-drifting", ms = drift), Tone::Warning)
        } else {
            (t!("listen-synced", ms = drift), Tone::Success)
        };
        let track = view.now.as_ref().map(|s| s.track.0.clone());
        let expected = view.expected_position_ms().unwrap_or(0);
        let duration = track.as_ref().and_then(|t| t.duration_ms).map(u64::from).unwrap_or(0);
        let ratio =
            if duration > 0 { (expected as f32 / duration as f32).clamp(0.0, 1.0) } else { 0.0 };
        let playing = view.now.as_ref().is_some_and(|s| s.playing);
        let can_pause = view.am_host || view.my_rights.pause;
        let can_skip = view.am_host || view.my_rights.skip;

        let cover: AnyElement = match &track {
            Some(t) => self.track_cover(t, 200.0, 16.0).into_any_element(),
            None => Cover::new("♪", c.accent).size(px(200.0)).radius(px(16.0)).into_any_element(),
        };
        let progress = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .child(mono(format_duration(expected), cx))
            .child(
                div()
                    .flex_1()
                    .h(px(5.0))
                    .rounded(px(3.0))
                    .bg(c.text_primary.alpha(0.12))
                    .child(div().h_full().rounded(px(3.0)).bg(c.accent.hsla()).w(relative(ratio))),
            )
            .child(mono(format_duration(duration), cx));
        let controls = self.listen_page_controls(can_pause, can_skip, playing, &view, cx);
        let hero = card(cx)
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(28.0))
            .p(px(28.0))
            .child(cover)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .flex_1()
                    .min_w(px(280.0))
                    .child(
                        div().flex().child(
                            div()
                                .flex()
                                .items_center()
                                .h(px(26.0))
                                .px(px(10.0))
                                .rounded(px(13.0))
                                .bg(tone_color(sync_tone, cx).opacity(0.1))
                                .child(
                                    dot_label(sync_text, sync_tone, cx)
                                        .font_weight(FontWeight::MEDIUM),
                                ),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(30.0))
                                    .font_weight(FontWeight::BOLD)
                                    .truncate()
                                    .child(
                                        track
                                            .as_ref()
                                            .map(track_title)
                                            .unwrap_or_else(|| t!("listen-waiting")),
                                    ),
                            )
                            .child(
                                div()
                                    .text_size(px(15.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(
                                        track
                                            .as_ref()
                                            .and_then(|t| t.artist.clone())
                                            .unwrap_or_default(),
                                    ),
                            ),
                    )
                    .child(progress)
                    .child(controls),
            );

        let participants = self.listen_page_participants(&view, cx);
        // Someone runs another version of the app: playback may not follow, so say why.
        let version_banner = (view.unreadable || view.participants.iter().any(|p| p.compat.is_mismatch()))
            .then(|| Banner::new(Tone::Warning, t!("listen-version-mismatch")));

        let can_vote = view.am_host || view.my_rights.add;
        let upcoming = self.listen_page_upcoming(can_vote, &view, cx);

        let setting_row = |label: String, value: String, cx: &App| {
            div()
                .flex()
                .justify_between()
                .text_size(px(13.0))
                .text_color(cx.theme().colors.text_secondary.hsla())
                .child(label)
                .child(div().text_color(cx.theme().colors.text_secondary.hsla()).child(value))
        };
        let shared = view.rights.pause && view.rights.skip;
        let settings_card = card(cx)
            .gap(px(10.0))
            .p(px(18.0))
            .child(heading(t!("listen-settings")).text_size(px(14.0)))
            .child(if view.am_host {
                div()
                    .id("listen-control")
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(s) = this.node_service() {
                            s.node().set_listen_rights(if shared {
                                GuestRights::HOST_ONLY
                            } else {
                                GuestRights::ALL
                            });
                        }
                        cx.notify();
                    }))
                    .child(setting_row(
                        t!("listen-who-controls"),
                        if shared { t!("listen-control-all") } else { t!("listen-control-host") },
                        cx,
                    ))
                    .into_any_element()
            } else {
                setting_row(
                    t!("listen-who-controls"),
                    if shared { t!("listen-control-all") } else { t!("listen-control-host") },
                    cx,
                )
                .into_any_element()
            })
            .children(view.am_host.then(|| {
                let on = self.social.group_radio.on;
                div()
                    .id("listen-group-radio")
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.social.group_radio.on = !on;
                        cx.notify();
                    }))
                    .child(setting_row(
                        t!("listen-group-radio"),
                        if on { t!("listen-group-radio-on") } else { t!("listen-group-radio-off") },
                        cx,
                    ))
            }))
            .child(setting_row(t!("listen-missing"), t!("listen-missing-equivalent"), cx))
            .child(
                Button::new("listen-leave")
                    .label(if view.am_host { t!("listen-end") } else { t!("listen-leave") })
                    .variant(ButtonVariant::Danger)
                    .full_width()
                    .on_click(cx.listener(|this, _, _, cx| this.leave_listening(cx))),
            );

        div()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(crumbs(vec![t!("crumb-playlists"), playlist_title, t!("listen-title")], cx))
            .children(message)
            .children(version_banner)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(20.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(20.0))
                            .flex_grow(1.0)
                            .flex_basis(px(520.0))
                            .min_w_0()
                            .child(hero)
                            .child(participants),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(16.0))
                            .flex_basis(px(300.0))
                            .min_w(px(280.0))
                            .child(upcoming)
                            .child(settings_card),
                    ),
            )
            .into_any_element()
    }

    fn listen_page_controls(
        &self,
        can_pause: bool,
        can_skip: bool,
        playing: bool,
        view: &ListenView,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let c = theme.colors.clone();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .id("listen-play")
                    .size(px(52.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .bg(c.text_primary.hsla())
                    .text_color(c.surface.hsla())
                    .when(!can_pause, |d| d.opacity(0.4))
                    .when(can_pause, |d| d.cursor_pointer())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.social.listen.as_ref().is_some_and(|v| v.am_host) {
                            this.toggle_play(cx);
                        } else {
                            let cmd = if playing { Command::Pause } else { Command::Resume };
                            this.listen_intercept(cmd, cx);
                        }
                    }))
                    .child(
                        mixtape_ui::components::Icon::new(if playing {
                            IconName::Pause
                        } else {
                            IconName::Play
                        })
                        .size(px(22.0))
                        .color(c.surface.hsla()),
                    ),
            )
            .child(
                div()
                    .id("listen-skip")
                    .size(px(40.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .border_1()
                    .border_color(c.text_primary.alpha(0.12))
                    .when(!can_skip, |d| d.opacity(0.4))
                    .when(can_skip, |d| d.cursor_pointer())
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.social.listen.as_ref().is_some_and(|v| v.am_host) {
                            this.next(cx);
                        } else {
                            this.listen_intercept(Command::Skip, cx);
                        }
                    }))
                    .child(
                        mixtape_ui::components::Icon::new(IconName::Next)
                            .size(px(16.0))
                            .color(c.text_primary.hsla()),
                    ),
            )
            .child(div().ml(px(6.0)).text_size(px(12.0)).text_color(c.text_secondary.hsla()).child(
                if view.am_host {
                    t!("listen-you-host")
                } else if view.my_rights.pause || view.my_rights.skip {
                    t!("listen-shared-control")
                } else {
                    t!("listen-host-drives")
                },
            ))
    }

    fn listen_page_participants(
        &self,
        view: &ListenView,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let c = theme.colors.clone();
        let rows = view.participants.iter().map(|p| {
            let name = person(p.pseudo.as_deref(), &p.user);
            let (status, tone) = status_text(p.status);
            let service = p.provider.as_deref().and_then(provider_of);
            let service_line = match service {
                Some(s) if p.substitute => t!("listen-substitute", service = provider_name(s)),
                Some(s) => provider_name(s),
                None => String::new(),
            };
            let version_note = match p.compat {
                Compat::Compatible => None,
                Compat::PeerOlder => Some(t!("peer-version-older")),
                Compat::PeerNewer => Some(t!("peer-version-newer")),
            };
            let user = p.user;
            let drifted = p.status == ListenStatus::Drifted
                || p.offset_ms.is_some_and(|o| o.abs() > DRIFT_BAD_MS);
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .px(px(14.0))
                .py(px(12.0))
                .rounded(px(12.0))
                .bg(c.surface.alpha(0.6))
                .child(Avatar::new(peer_for(&name, &p.user, None)).diameter(36.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(
                                    div().min_w_0().truncate().whitespace_nowrap().child(
                                        if p.is_me {
                                            t!("share-you", name = name.clone())
                                        } else {
                                            name.clone()
                                        },
                                    ),
                                )
                                .when(p.is_host, |d| {
                                    d.child(
                                        div()
                                            .flex_none()
                                            .child(Badge::new(t!("listen-host")).tone(Tone::Info)),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .text_size(px(11.0))
                                .text_color(c.text_secondary.hsla())
                                .children(service.map(icons::service_icon))
                                .child(service_line),
                        )
                        .children(version_note.map(|note| {
                            div()
                                .min_w_0()
                                .truncate()
                                .whitespace_nowrap()
                                .text_size(px(11.0))
                                .text_color(c.warning.hsla())
                                .child(note)
                        })),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .when(view.am_host && drifted && !p.is_me, |d| {
                            d.child(
                                Button::new(SharedString::from(format!("resync-{}", p.user)))
                                    .label(t!("listen-resync"))
                                    .icon(IconName::Resync)
                                    .size(ButtonSize::Small)
                                    .variant(ButtonVariant::Secondary)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(s) = this.node_service() {
                                            s.node().resync(user);
                                        }
                                        cx.notify();
                                    })),
                            )
                        })
                        // One-click host handover: the guest becomes the host.
                        .when(view.am_host && !p.is_me, |d| {
                            let label_name = name.clone();
                            d.child(
                                Button::new(SharedString::from(format!("make-host-{}", p.user)))
                                    .label(t!("listen-make-host"))
                                    .size(ButtonSize::Small)
                                    .variant(ButtonVariant::Secondary)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.transfer_host(user, label_name.clone(), cx);
                                    })),
                            )
                        })
                        .child(dot_label(status, tone, cx))
                        .child(mono(offset_text(p.offset_ms), cx).w(px(56.0)).text_right()),
                )
        });
        card(cx)
            .gap(px(10.0))
            .p(px(18.0))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(
                        heading(t!("listen-participants", count = view.participants.len()))
                            .text_size(px(14.0)),
                    )
                    .when(view.am_host, |d| {
                        d.child(
                            Button::new("listen-invite")
                                .label(t!("listen-invite"))
                                .icon(IconName::Link)
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Secondary)
                                .on_click(cx.listener(|this, _, _, cx| this.copy_listen_link(cx))),
                        )
                    }),
            )
            .children(rows)
    }

    fn listen_page_upcoming(
        &self,
        can_vote: bool,
        view: &ListenView,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let c = theme.colors.clone();
        card(cx)
            .gap(px(6.0))
            .p(px(18.0))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .pb(px(6.0))
                    .child(heading(t!("listen-upcoming")).text_size(px(14.0)))
                    .child(note(t!("listen-vote"), cx)),
            )
            .when(view.upcoming.is_empty(), |d| d.child(note(t!("listen-upcoming-empty"), cx)))
            .children(view.upcoming.iter().enumerate().map(|(i, u)| {
                let t = u.track.clone();
                let active = u.voted_by_me;
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .h(px(48.0))
                    .child(self.track_cover(&u.track, 36.0, 6.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(track_title(&u.track)),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(u.track.artist.clone().unwrap_or_default()),
                            ),
                    )
                    .child(
                        div()
                            .id(("listen-vote", i))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .h(px(28.0))
                            .px(px(10.0))
                            .rounded(px(14.0))
                            .text_size(px(12.0))
                            .bg(if active {
                                c.accent.alpha(0.12)
                            } else {
                                c.text_primary.alpha(0.06)
                            })
                            .text_color(if active {
                                c.accent.hsla()
                            } else {
                                c.text_secondary.hsla()
                            })
                            .when(can_vote, |d| d.cursor_pointer())
                            .on_click(cx.listener(move |this, _, _, cx| this.vote(&t, cx)))
                            .child(
                                mixtape_ui::components::Icon::new(IconName::Heart)
                                    .size(px(12.0))
                                    .color(if active {
                                        c.accent.hsla()
                                    } else {
                                        c.text_secondary.hsla()
                                    }),
                            )
                            .child(u.votes.to_string()),
                    )
            }))
    }

    pub(super) fn listen_empty(
        &self,
        message: Option<Banner>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let invites = self.node_service().map(|s| s.node().listen_invites()).unwrap_or_default();
        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .max_w(px(760.0))
            .child(crumbs(vec![t!("listen-title")], cx))
            .children(message)
            .child(
                EmptyState::new(IconName::Headphones, t!("listen-none-title"))
                    .body(t!("listen-none-body"))
                    .action(
                        Button::new("listen-start")
                            .label(t!("listen-start"))
                            .icon(IconName::Users)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_start_listen(None, None, window, cx)
                            })),
                    ),
            )
            .children(invites.into_iter().enumerate().map(|(i, inv)| {
                let name = inv
                    .host_pseudo
                    .clone()
                    .unwrap_or_else(|| inv.host_user.fmt_short().to_string());
                let join = inv.clone();
                let decline = inv.clone();
                card(cx)
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .child(Avatar::new(peer_for(&name, &inv.host_user, Some(true))).diameter(36.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .child(
                                div()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(t!("notif-listen-title", name = name)),
                            )
                            .child(note(t!("notif-listen-body", title = inv.title.clone()), cx)),
                    )
                    .child(
                        Button::new(("inv-join", i))
                            .label(t!("invite-join"))
                            .size(ButtonSize::Small)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.join_listening(join.clone(), cx)
                            })),
                    )
                    .child(
                        Button::new(("inv-ignore", i))
                            .label(t!("notif-ignore"))
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Ghost)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.decline_listening(&decline, cx)
                            })),
                    )
            }))
            .into_any_element()
    }

    /// Playback-bar button: the current session, or online friends.
    pub(in crate::shell) fn listen_participants(&self) -> Option<Vec<Peer>> {
        let view = self.social.listen.as_ref()?;
        Some(
            view.participants
                .iter()
                .filter(|p| !p.is_me)
                .map(|p| peer_for(&person(p.pseudo.as_deref(), &p.user), &p.user, Some(true)))
                .collect(),
        )
    }
}
