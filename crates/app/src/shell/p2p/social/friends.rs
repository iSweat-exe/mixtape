//! Friends list, friend card and removal.

use super::*;

impl AppShell {
    pub(in crate::shell) fn remove_friend(
        &mut self,
        user: PublicKey,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.node_service() else { return };
        match s.node().remove_friend(user) {
            Ok(()) => {
                self.social.friends = s.node().friends();
                self.navigate(Screen::Friends, cx);
            }
            Err(e) => self.social.message = Some((false, e.to_string())),
        }
        cx.notify();
    }

    pub(in crate::shell) fn friends_page(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let c = cx.theme().colors.clone();
        let friends = self.social.friends.clone();
        let list: AnyElement = if friends.is_empty() {
            EmptyState::new(IconName::Friends, t!("friends-empty-title"))
                .body(t!("friends-empty-body"))
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_wrap()
                .gap(px(14.0))
                .children(friends.iter().enumerate().map(|(i, f)| {
                    let name = person(f.pseudo.as_deref(), &f.user);
                    let user = f.user;
                    let status = match &f.listening {
                        Some(t) if f.online() => t!("friend-listening", title = track_title(t)),
                        _ if f.online() => t!("net-online"),
                        _ => t!("net-offline"),
                    };
                    let hover = c.text_primary.alpha(0.04);
                    card(cx)
                        .id(("friend-card", i))
                        .w(px(260.0))
                        .flex_row()
                        .items_center()
                        .gap(px(12.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.navigate(Screen::Friend(user), cx)
                        }))
                        .child(
                            Avatar::new(peer_for(&name, &f.user, Some(f.online()))).diameter(40.0),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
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
                                        .truncate()
                                        .text_size(px(12.0))
                                        .text_color(c.text_secondary.hsla())
                                        .child(status),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(c.text_secondary.hsla())
                                        .child(t!("friend-common", count = f.playlists.len())),
                                ),
                        )
                }))
                .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(div().text_size(px(28.0)).font_weight(FontWeight::BOLD).child(t!("nav-friends")))
            .child(note(t!("friends-intro"), cx))
            .child(list)
            .into_any_element()
    }

    pub(in crate::shell) fn friend_page(
        &self,
        user: PublicKey,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(f) = self.social.friends.iter().find(|f| f.user == user).cloned() else {
            return div()
                .flex()
                .flex_col()
                .gap(px(16.0))
                .child(crumbs(vec![t!("nav-friends")], cx))
                .child(EmptyState::new(IconName::Friends, t!("friend-missing")))
                .into_any_element();
        };
        let name = person(f.pseudo.as_deref(), &f.user);
        let me = self.node_service().map(|s| s.node().identity().user());
        let online = f.online();
        let week_ms = 7 * 24 * 3600 * 1000;
        let now = now_ms();
        // Common tracks: its adds that I also added somewhere.
        let mine: HashSet<String> = self
            .sharing
            .playlists()
            .iter()
            .flat_map(|p| p.tracks.iter())
            .filter(|t| t.added_by.is_some() && t.added_by == me)
            .map(|t| track_key(&t.track))
            .collect();
        let theirs: HashSet<String> = f.added.iter().map(|a| track_key(&a.track)).collect();
        let common_pct = if theirs.is_empty() {
            0
        } else {
            theirs.intersection(&mine).count() * 100 / theirs.len()
        };

        let header = self.friend_page_header(&f, &name, online, user, cx);

        let stat = |value: String, label: String, cx: &App| {
            card(cx)
                .gap(px(4.0))
                .p(px(18.0))
                .flex_1()
                .min_w(px(160.0))
                .child(div().text_size(px(26.0)).font_weight(FontWeight::BOLD).child(value))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(cx.theme().colors.text_secondary.hsla())
                        .child(label),
                )
        };
        let stats = div()
            .flex()
            .flex_wrap()
            .gap(px(14.0))
            .child(stat(f.playlists.len().to_string(), t!("friend-stat-playlists"), cx))
            .child(stat(
                f.added.len().to_string(),
                t!("friend-stat-added", name = name.clone()),
                cx,
            ))
            .child(stat(format!("{common_pct} %"), t!("friend-stat-common"), cx))
            .child(stat(f.listens_this_week.to_string(), t!("friend-stat-listens"), cx));

        let playlists = self.friend_page_playlists(&f, cx);

        let recent: Vec<_> = f
            .added
            .iter()
            .filter(|a| now.saturating_sub(a.at_ms) < week_ms)
            .take(8)
            .cloned()
            .collect();
        let adds = self.friend_page_adds(&name, &recent, cx);

        let danger = self.friend_page_danger(&name, user, cx);

        div()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(crumbs(vec![t!("nav-friends"), name], cx))
            .children(
                self.social.message.clone().map(|(ok, text)| {
                    Banner::new(if ok { Tone::Success } else { Tone::Danger }, text)
                }),
            )
            .child(header)
            .child(stats)
            .child(playlists)
            .child(adds)
            .child(danger)
            .into_any_element()
    }

    fn friend_page_header(
        &self,
        f: &Friend,
        name: &str,
        online: bool,
        user: PublicKey,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let c = theme.colors.clone();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(24.0))
            .child(Avatar::new(peer_for(name, &f.user, Some(online))).diameter(112.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .flex_1()
                    .min_w(px(260.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .child(
                                div()
                                    .text_size(px(30.0))
                                    .font_weight(FontWeight::BOLD)
                                    .child(name.to_owned()),
                            )
                            .child(dot_label(
                                if online { t!("net-online") } else { t!("net-offline") },
                                if online { Tone::Success } else { Tone::Neutral },
                                cx,
                            )),
                    )
                    .children(f.listening.as_ref().filter(|_| online).map(|t| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .text_size(px(13.0))
                            .text_color(c.text_secondary.hsla())
                            .child(
                                mixtape_ui::components::Icon::new(IconName::Headphones)
                                    .size(px(14.0))
                                    .color(c.accent.hsla()),
                            )
                            .child(t!(
                                "friend-now",
                                title = track_title(t),
                                artist = t.artist.clone().unwrap_or_default()
                            ))
                    }))
                    .child(div().flex().gap(px(8.0)).children(
                        f.providers.iter().filter_map(|p| provider_of(p)).map(|p| {
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .h(px(26.0))
                                .px(px(10.0))
                                .rounded(px(13.0))
                                .bg(c.text_primary.alpha(0.06))
                                .text_size(px(12.0))
                                .child(icons::service_icon(p))
                                .child(provider_name(p))
                        }),
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(10.0))
                            .pt(px(4.0))
                            .child(
                                Button::new("friend-listen")
                                    .label(t!("friend-listen-with", name = name.to_owned()))
                                    .icon(IconName::Headphones)
                                    .disabled(!online)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_start_listen(Some(user), None, window, cx)
                                    })),
                            )
                            .child(
                                Button::new("friend-invite")
                                    .label(t!("friend-invite-playlist"))
                                    .icon(IconName::UserPlus)
                                    .variant(ButtonVariant::Secondary)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_modal(
                                            Modal::InviteToPlaylist { user },
                                            window,
                                            cx,
                                        )
                                    })),
                            ),
                    ),
            )
    }

    fn friend_page_playlists(
        &self,
        f: &Friend,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let c = theme.colors.clone();
        card(cx)
            .gap(px(12.0))
            .p(px(18.0))
            .child(heading(t!("friend-playlists")).text_size(px(14.0)))
            .child(div().flex().flex_wrap().gap(px(12.0)).children(
                f.playlists.iter().enumerate().map(|(i, p)| {
                    let id = p.id;
                    let (mono_text, color) =
                        crate::library::placeholder(&p.title, &p.id.to_string());
                    let peers: Vec<Peer> = p
                        .members
                        .iter()
                        .map(|(u, ps)| peer_for(&person(ps.as_deref(), u), u, None))
                        .collect();
                    let hover = c.text_primary.alpha(0.05);
                    div()
                        .id(("friend-pl", i))
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .w(px(250.0))
                        .p(px(10.0))
                        .rounded(px(12.0))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.navigate(Screen::Shared(id), cx)
                            }),
                        )
                        .child(
                            Cover::new(mono_text, color)
                                .size(px(48.0))
                                .radius(px(8.0))
                                .image(self.playlist_cover_image(&id)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(4.0))
                                .min_w_0()
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(p.title.clone()),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .text_size(px(11.0))
                                                .text_color(c.text_secondary.hsla())
                                                .child(t!("friend-tracks", count = p.track_count)),
                                        )
                                        .child(
                                            mixtape_ui::components::PresenceStack::new(peers)
                                                .max(4),
                                        ),
                                ),
                        )
                }),
            ))
    }

    fn friend_page_adds(
        &self,
        name: &str,
        recent: &[mixtape_p2p::AddedTrack],
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let c = theme.colors.clone();
        card(cx)
            .gap(px(4.0))
            .p(px(18.0))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .pb(px(6.0))
                    .child(heading(t!("friend-recent", name = name.to_owned())).text_size(px(14.0)))
                    .child(note(t!("friend-recent-window"), cx)),
            )
            .when(recent.is_empty(), |d| d.child(note(t!("friend-recent-empty"), cx)))
            .children(recent.iter().enumerate().map(|(i, a)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .h(px(52.0))
                    .child(
                        div()
                            .w(px(20.0))
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child((i + 1).to_string()),
                    )
                    .child(self.track_cover(&a.track, 36.0, 6.0))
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
                                    .child(track_title(&a.track)),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(format!(
                                        "{} · {}",
                                        a.track.artist.clone().unwrap_or_default(),
                                        a.playlist_title
                                    )),
                            ),
                    )
                    .child(mono(
                        a.track
                            .duration_ms
                            .map(|d| format_duration(u64::from(d)))
                            .unwrap_or_default(),
                        cx,
                    ))
            }))
    }

    fn friend_page_danger(
        &self,
        name: &str,
        user: PublicKey,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let c = theme.colors.clone();
        card(cx)
            .flex_row()
            .flex_wrap()
            .items_center()
            .gap(px(16.0))
            .p(px(18.0))
            .border_color(c.danger.alpha(0.25))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .flex_1()
                    .min_w(px(240.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t!("friend-remove-title", name = name.to_owned())),
                    )
                    .child(note(t!("friend-remove-body"), cx)),
            )
            .child(
                Button::new("friend-remove")
                    .label(t!("friend-remove"))
                    .variant(ButtonVariant::Danger)
                    .on_click(cx.listener(move |this, _, _, cx| this.remove_friend(user, cx))),
            )
    }
}
