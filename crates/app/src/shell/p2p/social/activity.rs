//! Playlist activity feed: page, rows, votes and undo.

use super::*;

impl AppShell {
    pub(super) fn vote(
        &mut self,
        track: &TrackRef,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.node_service() else { return };
        if let Err(e) = s.node().listen_command(Command::Vote(track_key(track))) {
            self.social.message = Some((false, e.to_string()));
        }
        self.social.listen = s.node().listening();
        cx.notify();
    }

    pub(super) fn undo_activity(
        &mut self,
        id: PlaylistId,
        activity: String,
        cx: &mut Context<Self>,
    ) {
        let Some(s) = self.node_service() else { return };
        match s.node().undo(&id, &activity) {
            Ok(()) => {
                self.social.activity.insert(id, s.node().activity(&id));
            }
            Err(e) => self.social.message = Some((false, e.to_string())),
        }
        cx.notify();
    }

    pub(in crate::shell) fn open_activity(
        &mut self,
        id: PlaylistId,
        cx: &mut Context<Self>,
    ) {
        if let Some(s) = self.node_service() {
            self.social.activity.insert(id, s.node().activity(&id));
        }
        self.social.filter = ActivityFilter::All;
        self.navigate(Screen::SharedActivity(id), cx);
    }

    pub(in crate::shell) fn activity_page(
        &self,
        id: PlaylistId,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(view) = self.sharing.playlists().iter().find(|p| p.id == id).cloned() else {
            return EmptyState::new(IconName::Users, t!("shared-missing")).into_any_element();
        };
        let theme = cx.theme();
        let c = theme.colors.clone();
        let me = self.node_service().map(|s| s.node().identity().user());
        let can_edit = view.my_role.is_some_and(Role::can_edit);
        let items: Vec<Activity> = self
            .social
            .activity
            .get(&id)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .filter(|a| match self.social.filter {
                ActivityFilter::All => true,
                ActivityFilter::Adds => matches!(a.kind, ActivityKind::Added(_)),
                ActivityFilter::Removes => matches!(a.kind, ActivityKind::Removed(_)),
                ActivityFilter::Listens => matches!(a.kind, ActivityKind::ListenedTogether { .. }),
                ActivityFilter::Members => matches!(
                    a.kind,
                    ActivityKind::Joined
                        | ActivityKind::RoleChanged { .. }
                        | ActivityKind::Created
                        | ActivityKind::OwnerChanged { .. }
                        | ActivityKind::LinksRevoked
                ),
            })
            .collect();

        let chip = |i: usize, label: String, f: ActivityFilter, cx: &mut Context<Self>| {
            let on = self.social.filter == f;
            let c = cx.theme().colors.clone();
            div()
                .id(("act-filter", i))
                .h(px(30.0))
                .px(px(12.0))
                .flex()
                .items_center()
                .rounded(px(15.0))
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .border_1()
                .cursor_pointer()
                .when(on, |d| {
                    d.border_color(c.accent.alpha(0.4))
                        .bg(c.accent.alpha(0.1))
                        .text_color(c.accent.hsla())
                })
                .when(!on, |d| {
                    d.border_color(c.text_primary.alpha(0.1)).text_color(c.text_secondary.hsla())
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.social.filter = f;
                    cx.notify();
                }))
                .child(label)
        };
        let chips = div()
            .flex()
            .flex_wrap()
            .gap(px(6.0))
            .pb(px(16.0))
            .child(chip(0, t!("activity-all"), ActivityFilter::All, cx))
            .child(chip(1, t!("activity-adds"), ActivityFilter::Adds, cx))
            .child(chip(2, t!("activity-removes"), ActivityFilter::Removes, cx))
            .child(chip(3, t!("activity-listens"), ActivityFilter::Listens, cx))
            .child(chip(4, t!("activity-members"), ActivityFilter::Members, cx));

        let mut feed = card(cx).gap(px(0.0)).px(px(22.0)).py(px(18.0)).child(chips);
        if items.is_empty() {
            feed = feed.child(note(t!("activity-empty"), cx));
        }
        let mut last_day = String::new();
        for (n, a) in items.iter().enumerate() {
            let day = day_label(a.at_ms);
            if day != last_day {
                feed = feed.child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c.text_secondary.hsla())
                        .pt(px(if n == 0 { 0.0 } else { 22.0 }))
                        .pb(px(8.0))
                        .child(day.to_uppercase()),
                );
                last_day = day;
            }
            feed = feed.child(self.activity_row(id, a, me, can_edit, n, cx));
        }

        let counts = {
            let mut m: HashMap<[u8; 32], usize> = HashMap::new();
            for t in &view.tracks {
                if let Some(u) = t.added_by {
                    *m.entry(*u.as_bytes()).or_default() += 1;
                }
            }
            m
        };
        let friends = &self.social.friends;
        let members = view.members.iter().map(|m| {
            let name = person(m.pseudo.as_deref(), &m.user);
            let mine = Some(m.user) == me;
            let friend = friends.iter().find(|f| f.user == m.user);
            let status = if mine || m.role == Role::Owner {
                crate::shell::widgets::role_name(m.role)
            } else if friend.is_some_and(Friend::online) {
                t!("net-online")
            } else {
                t!("net-offline")
            };
            div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .child(Avatar::new(peer_for(&name, &m.user, None)).diameter(32.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_size(px(13.0)).font_weight(FontWeight::MEDIUM).child(
                            if mine {
                                t!("activity-you-suffix", name = name.clone())
                            } else {
                                name.clone()
                            },
                        ))
                        .child(
                            div()
                                .text_size(px(11.0))
                                .text_color(c.text_secondary.hsla())
                                .child(status),
                        ),
                )
                .child(
                    mono(counts.get(m.user.as_bytes()).copied().unwrap_or(0).to_string(), cx)
                        .text_size(px(12.0)),
                )
        });
        let aside = card(cx)
            .gap(px(14.0))
            .p(px(18.0))
            .child(heading(t!("share-members", count = view.members.len())).text_size(px(14.0)))
            .children(members)
            .child(
                div()
                    .text_size(px(11.0))
                    .text_color(c.text_secondary.hsla())
                    .child(t!("activity-adds-by")),
            );

        div()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(crumbs(
                vec![t!("crumb-playlists"), view.title.clone(), t!("activity-title")],
                cx,
            ))
            .children(
                self.social.message.clone().map(|(ok, text)| {
                    Banner::new(if ok { Tone::Success } else { Tone::Danger }, text)
                }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(28.0))
                            .font_weight(FontWeight::BOLD)
                            .child(t!("activity-title")),
                    )
                    .child(
                        div()
                            .max_w(px(620.0))
                            .text_size(px(14.0))
                            .line_height(relative(1.55))
                            .text_color(c.text_secondary.hsla())
                            .child(t!("activity-intro")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(20.0))
                    .child(feed.flex_grow(1.0).flex_basis(px(560.0)).min_w_0())
                    .child(aside.flex_basis(px(280.0)).min_w(px(260.0))),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments, reason = "internal rendering helper")]
    pub(super) fn activity_row(
        &self,
        id: PlaylistId,
        a: &Activity,
        me: Option<PublicKey>,
        can_edit: bool,
        n: usize,
        cx: &mut Context<Self>,
    ) -> Div {
        let c = cx.theme().colors.clone();
        let mine = Some(a.author) == me;
        let name =
            if mine { t!("activity-you") } else { person(a.author_pseudo.as_deref(), &a.author) };
        let bold = |s: String| div().font_weight(FontWeight::SEMIBOLD).child(s);
        let plain = |s: String| div().child(s);
        let mut sentence = div()
            .flex()
            .flex_wrap()
            .gap(px(4.0))
            .text_size(px(13.0))
            .line_height(relative(1.5))
            .child(bold(name.clone()));
        let mut detail: Option<AnyElement> = None;
        let mut chips: Vec<AnyElement> = Vec::new();
        match &a.kind {
            ActivityKind::Created => {
                sentence = sentence.child(plain(t!("activity-created", you = mine.to_string())))
            }
            ActivityKind::Joined => {
                sentence = sentence.child(plain(t!("activity-joined", you = mine.to_string())))
            }
            ActivityKind::RoleChanged { user, pseudo, role } => {
                let target = person(pseudo.as_deref(), user);
                sentence = sentence.child(plain(match role {
                    Some(r) => t!(
                        "activity-role",
                        name = target,
                        role = crate::shell::widgets::role_name(*r)
                    ),
                    None => t!("activity-revoked", name = target),
                }));
            }
            ActivityKind::Added(tracks) => {
                sentence = sentence.child(plain(if tracks.len() == 1 {
                    t!("activity-added-one", you = mine.to_string())
                } else {
                    t!("activity-added", count = tracks.len(), you = mine.to_string())
                }));
                chips = tracks
                    .iter()
                    .take(4)
                    .map(|t| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .pl(px(6.0))
                            .pr(px(12.0))
                            .py(px(6.0))
                            .rounded(px(10.0))
                            .bg(c.surface.alpha(0.6))
                            .child(self.track_cover(t, 32.0, 6.0))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .text_size(px(12.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(track_title(t)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.0))
                                            .text_color(c.text_secondary.hsla())
                                            .child(t.artist.clone().unwrap_or_default()),
                                    ),
                            )
                            .into_any_element()
                    })
                    .collect();
            }
            ActivityKind::Removed(tracks) => {
                sentence = sentence
                    .child(plain(t!("activity-removed", you = mine.to_string())))
                    .child(bold(tracks.iter().map(track_title).collect::<Vec<_>>().join(", ")));
            }
            ActivityKind::Moved { track, to, .. } => {
                sentence = sentence
                    .child(plain(t!("activity-moved", you = mine.to_string())))
                    .child(bold(track_title(track)))
                    .child(plain(if *to == 0 {
                        t!("activity-moved-first")
                    } else {
                        t!("activity-moved-to", position = to + 1)
                    }));
            }
            ActivityKind::Renamed { old, new } => {
                sentence = sentence
                    .child(plain(t!("activity-renamed", you = mine.to_string())))
                    .child(bold(new.clone()));
                detail =
                    Some(note(t!("activity-old-name", name = old.clone()), cx).into_any_element());
            }
            ActivityKind::DescriptionChanged => {
                sentence = sentence.child(plain(t!("activity-description", you = mine.to_string())))
            }
            ActivityKind::OwnerChanged { to, pseudo } => {
                sentence = sentence
                    .child(plain(t!("activity-owner", name = person(pseudo.as_deref(), to))))
            }
            ActivityKind::LinksRevoked => {
                sentence = sentence.child(plain(t!("activity-links-revoked")))
            }
            ActivityKind::ListenedTogether { title, minutes } => {
                sentence = sentence
                    .child(plain(t!("activity-listened")))
                    .child(bold(title.clone()))
                    .child(plain(t!("activity-with-you")));
                detail = Some(
                    note(t!("activity-listen-detail", minutes = *minutes), cx).into_any_element(),
                );
            }
        }
        let undo = a.undo.is_some() && can_edit;
        let activity_id = a.id.clone();
        div()
            .flex()
            .gap(px(14.0))
            .py(px(14.0))
            .border_t_1()
            .border_color(c.text_primary.alpha(0.05))
            .child(
                Avatar::new(peer_for(
                    &person(a.author_pseudo.as_deref(), &a.author),
                    &a.author,
                    None,
                ))
                .diameter(32.0),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .flex_1()
                    .min_w_0()
                    .child(
                        div().flex().justify_between().gap(px(12.0)).child(sentence).child(
                            div()
                                .flex_none()
                                .text_size(px(12.0))
                                .text_color(c.text_secondary.hsla())
                                .child(clock(a.at_ms)),
                        ),
                    )
                    .children(chips)
                    .children(detail),
            )
            .when(undo, |d| {
                d.child(
                    Button::new(("act-undo", n))
                        .label(t!("activity-undo"))
                        .icon(IconName::Undo)
                        .size(ButtonSize::Small)
                        .variant(ButtonVariant::Secondary)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.undo_activity(id, activity_id.clone(), cx)
                        })),
                )
            })
    }
}
