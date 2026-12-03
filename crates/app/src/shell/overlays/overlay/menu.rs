//! Context menus: specs, keyboard, actions, layer and submenus.

use super::*;

impl AppShell {
    pub(in crate::shell) fn open_menu(
        &mut self,
        target: MenuTarget,
        position: Point<Pixels>,
        corner: Anchor,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.layer.overlay.menu_gen = self.layer.overlay.menu_gen.wrapping_add(1);
        self.layer.menu =
            Some(MenuState { target, position, corner, submenu: None, focused: None });
        self.inputs.picker.update(cx, |i, cx| i.set_value("", window, cx));
        window.focus(&self.layer.overlay_focus, cx);
        cx.notify();
    }

    /// Context menu of a service track (result row).
    pub(in crate::shell) fn open_remote_menu(
        &mut self,
        id: String,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.layer.menu_remote = Some(id);
        self.open_menu(MenuTarget::Remote, position, Anchor::TopLeft, window, cx);
    }

    /// Track targeted by the `Remote` menu, if it is still in the catalog.
    pub(super) fn menu_remote_track(&self) -> Option<&crate::shell::search::RemoteTrack> {
        self.layer.menu_remote.as_ref().and_then(|id| self.services.catalog.get(id))
    }

    pub(super) fn menu_specs(
        &self,
        target: MenuTarget,
    ) -> Vec<Spec> {
        use MenuAction::*;
        let can_edit = self
            .open_playlist_index()
            .and_then(|i| self.lib.playlists.get(i))
            .is_some_and(|p| p.can_edit());
        match target {
            MenuTarget::PlaylistRow(row) => {
                let Some(r) = self.lib.playlist_rows.get(row) else {
                    return Vec::new();
                };
                if matches!(r.state, RowState::NeedsPremium { .. })
                    && !self.services.spotify.can_stream()
                {
                    let adder = r.added_by.clone().unwrap_or_else(|| t!("you"));
                    return vec![
                        Spec::Notice(t!("menu-unavailable-notice")),
                        item(
                            IconName::Play,
                            t!("menu-play-on", service = "YouTube Music"),
                            PlayOn(ProviderId::YtMusic),
                        )
                        .shortcut(t!("key-enter")),
                        item(
                            IconName::Play,
                            t!("menu-play-on", service = "SoundCloud"),
                            PlayOn(ProviderId::SoundCloud),
                        ),
                        item(IconName::PlayNext, t!("menu-add-queue"), AddToQueue).disabled(true),
                        Spec::Separator,
                        item(IconName::Search, t!("menu-find-equivalent"), SearchEquivalent),
                        item(IconName::Bell, t!("menu-notify", name = adder), Notify),
                        item(IconName::Link, t!("menu-copy-link"), CopyLink)
                            .shortcut(t!("key-ctrl-c")),
                        Spec::Separator,
                        item(IconName::Trash, t!("menu-remove-playlist"), Remove)
                            .shortcut(t!("key-delete"))
                            .danger()
                            .disabled(!can_edit),
                    ];
                }
                let mut v = vec![
                    item(IconName::Play, t!("menu-play-now"), PlayNow).shortcut(t!("key-enter")),
                    item(IconName::PlayNext, t!("menu-play-next"), PlayNext)
                        .shortcut(t!("key-alt-enter")),
                    item(IconName::Queue, t!("menu-add-queue"), AddToQueue).shortcut("Q".into()),
                    Spec::Separator,
                    item(IconName::Plus, t!("menu-add-playlist"), Open(Submenu::Playlists)),
                ];
                if r.provider == ProviderId::Spotify {
                    v.push(
                        item(IconName::Heart, t!("menu-save-spotify"), SaveSpotify)
                            .detail(t!("menu-save-spotify-detail")),
                    );
                }
                v.extend([
                    Spec::Separator,
                    item(IconName::External, t!("menu-listen-on"), Open(Submenu::Services)),
                    item(IconName::User, t!("menu-view-artist"), ViewArtist),
                    item(IconName::Album, t!("menu-view-album"), ViewAlbum),
                    Spec::Separator,
                    item(IconName::Share, t!("menu-share"), Open(Submenu::Share)),
                    item(IconName::Link, t!("menu-copy-link"), CopyLink).shortcut(t!("key-ctrl-c")),
                    Spec::Separator,
                    item(IconName::Trash, t!("menu-remove-playlist"), Remove)
                        .shortcut(t!("key-delete"))
                        .danger()
                        .disabled(!can_edit),
                ]);
                v
            }
            MenuTarget::Selection => {
                let n = self.lib.selected_rows.len();
                vec![
                    Spec::Header(t!("menu-selected", count = n)),
                    item(IconName::PlayNext, t!("menu-play-next"), PlayNext),
                    item(IconName::Queue, t!("menu-add-queue"), AddToQueue).shortcut("Q".into()),
                    item(IconName::Plus, t!("menu-add-playlist"), Open(Submenu::Playlists)),
                    Spec::Separator,
                    item(IconName::ArrowUp, t!("menu-move-up"), MoveUp).shortcut(t!("key-alt-up")),
                    item(IconName::ArrowDown, t!("menu-move-down"), MoveDown)
                        .shortcut(t!("key-alt-down")),
                    Spec::Separator,
                    item(IconName::Trash, t!("menu-remove-n", count = n), Remove)
                        .shortcut(t!("key-delete"))
                        .danger(),
                ]
            }
            MenuTarget::Remote => {
                let Some(t) = self.menu_remote_track() else {
                    return Vec::new();
                };
                let mut v = vec![
                    item(IconName::Play, t!("menu-play-now"), PlayNow)
                        .shortcut(t!("key-enter"))
                        .disabled(!t.playable),
                    item(IconName::PlayNext, t!("menu-play-next"), PlayNext).disabled(!t.playable),
                    item(IconName::Queue, t!("menu-add-queue"), AddToQueue).disabled(!t.playable),
                    Spec::Separator,
                    item(IconName::Plus, t!("menu-add-playlist"), Open(Submenu::Playlists)),
                ];
                if t.artist_id.is_some() || t.album_id.is_some() {
                    v.push(Spec::Separator);
                }
                if t.artist_id.is_some() {
                    v.push(item(IconName::User, t!("menu-view-artist"), ViewArtist));
                }
                if t.album_id.is_some() {
                    v.push(item(IconName::Album, t!("menu-view-album"), ViewAlbum));
                }
                v
            }
            MenuTarget::QueueRow(_) => vec![
                item(IconName::Play, t!("menu-play-now"), PlayNow).shortcut(t!("key-enter")),
                item(IconName::ArrowUp, t!("menu-move-first"), MoveFirst)
                    .shortcut(t!("key-alt-up")),
                item(IconName::ArrowDown, t!("menu-move-last"), MoveLast)
                    .shortcut(t!("key-alt-down")),
                Spec::Separator,
                item(IconName::Plus, t!("menu-add-playlist"), Open(Submenu::Playlists)),
                Spec::Separator,
                item(IconName::Close, t!("menu-remove-queue"), Remove)
                    .shortcut(t!("key-delete"))
                    .danger(),
            ],
            MenuTarget::Playlist(index) => {
                let Some(p) = self.lib.playlists.get(index) else {
                    return Vec::new();
                };
                let owner = p.owner();
                let online: Vec<&str> = p
                    .members
                    .iter()
                    .filter(|m| !m.me && m.online())
                    .map(|m| m.name.as_str())
                    .collect();
                let mut v = vec![
                    item(IconName::Play, t!("menu-play"), Play),
                    item(IconName::Shuffle, t!("menu-shuffle"), Shuffle),
                ];
                if p.kind == PlaylistKind::Shared {
                    let sync = item(IconName::Sync, t!("menu-sync"), SyncListen);
                    v.push(if online.is_empty() {
                        sync
                    } else {
                        sync.detail(t!("menu-sync-with", names = online.join(", ")))
                    });
                }
                v.push(Spec::Separator);
                if owner {
                    v.push(item(IconName::Edit, t!("menu-edit"), EditDetails));
                    v.push(item(IconName::UserPlus, t!("menu-invite"), Invite));
                    v.push(item(IconName::Link, t!("menu-copy-invite"), CopyInvite));
                } else {
                    v.push(item(IconName::Users, t!("menu-members"), ViewMembers));
                    v.push(
                        item(IconName::Link, t!("menu-copy-invite"), CopyInvite)
                            .detail(t!("menu-owner-only"))
                            .disabled(true),
                    );
                }
                v.push(item(IconName::List, t!("activity-title"), Activity));
                let conflicts = self
                    .sharing
                    .playlists()
                    .iter()
                    .find(|v| v.id == p.id)
                    .map_or(0, |v| v.rejections.len());
                v.push(item(
                    if conflicts > 0 { IconName::Warning } else { IconName::Check },
                    t!("conflicts-button", count = conflicts),
                    Conflicts,
                ));
                v.push(Spec::Separator);
                v.push(
                    item(IconName::Pin, t!("menu-pin"), Pin)
                        .checked(self.lib.pinned.contains(&index)),
                );
                v.push(Spec::Separator);
                v.push(if owner {
                    item(IconName::Trash, t!("menu-delete-playlist"), Delete)
                        .shortcut(t!("key-delete"))
                        .danger()
                } else {
                    item(IconName::LogOut, t!("menu-leave"), Leave).danger()
                });
                v
            }
            MenuTarget::Friend(index) => {
                let Some(m) = self
                    .open_playlist_index()
                    .and_then(|i| self.lib.playlists.get(i))
                    .and_then(|p| p.members.get(index))
                    .cloned()
                else {
                    return Vec::new();
                };
                let peer = crate::shell::widgets::peer_for(&m.name, &m.user, None);
                let name = m.name.clone();
                let online = m.online();
                let friend = self.social.friends.iter().find(|f| f.user == m.user);
                let service = friend
                    .and_then(|f| f.providers.first())
                    .and_then(|p| p.parse::<ProviderId>().ok())
                    .map(crate::shell::player_bar::provider_name);
                let status = match (online, service) {
                    (true, Some(s)) => t!("friend-online-on", service = s),
                    (true, None) => t!("net-online"),
                    _ => t!("presence-offline"),
                };
                let playlist = self
                    .open_playlist_index()
                    .and_then(|i| self.lib.playlists.get(i))
                    .map(|p| p.title.clone())
                    .unwrap_or_default();
                let muted = self.social.muted.contains(&m.user);
                // The owner manages the members of their playlist (not themselves).
                let manage = self
                    .open_playlist_index()
                    .and_then(|i| self.lib.playlists.get(i))
                    .is_some_and(|p| p.owner())
                    && !m.me
                    && m.role != mixtape_p2p::Role::Owner;
                let mut v = vec![
                    Spec::Identity(peer.online(online), status),
                    item(IconName::User, t!("menu-profile"), ViewProfile),
                    item(IconName::Sync, t!("menu-listen-with", name = name.clone()), SyncListen)
                        .detail(t!("menu-listen-with-detail", playlist = playlist))
                        .disabled(!online),
                    item(IconName::Mail, t!("menu-send-playlist"), SendPlaylist),
                    item(IconName::Plus, t!("menu-invite-to"), Open(Submenu::Playlists)),
                    Spec::Separator,
                ];
                if manage {
                    v.push(Spec::Header(t!("menu-role-header")));
                    v.push(
                        item(
                            IconName::Edit,
                            crate::shell::widgets::role_name(mixtape_p2p::Role::Editor),
                            SetEditor,
                        )
                        .detail(t!("invite-role-editor"))
                        .checked(m.role == mixtape_p2p::Role::Editor),
                    );
                    v.push(
                        item(
                            IconName::Headphones,
                            crate::shell::widgets::role_name(mixtape_p2p::Role::Reader),
                            SetReader,
                        )
                        .detail(t!("invite-role-reader"))
                        .checked(m.role == mixtape_p2p::Role::Reader),
                    );
                    v.push(Spec::Separator);
                    v.push(item(IconName::LogOut, t!("menu-kick"), Kick).danger());
                    v.push(
                        item(IconName::Ban, t!("menu-ban"), Ban)
                            .detail(t!("menu-ban-detail"))
                            .danger(),
                    );
                    v.push(Spec::Separator);
                }
                v.push(item(IconName::Mute, t!("menu-mute"), Mute).checked(muted));
                v.push(Spec::Separator);
                v.push(item(IconName::Close, t!("menu-unfriend"), Unfriend).danger());
                v.push(item(IconName::Ban, t!("menu-block"), Block).danger());
                v
            }
        }
    }

    pub(super) fn submenu_specs(
        &self,
        sub: Submenu,
    ) -> Vec<Spec> {
        use MenuAction::*;
        match sub {
            Submenu::Playlists => Vec::new(),
            Submenu::Services => [ProviderId::Spotify, ProviderId::YtMusic, ProviderId::SoundCloud]
                .into_iter()
                .map(|p| item(IconName::External, crate::shell::provider_label(p), PlayOn(p)))
                .collect(),
            Submenu::Share => {
                vec![item(IconName::Link, t!("menu-copy-link"), CopyLink)]
            }
        }
    }

    #[allow(clippy::expect_used, reason = "the menu is open when a key reaches it")]
    pub(super) fn menu_key(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(state) = self.layer.menu.clone() else {
            return;
        };
        // The submenu search field keeps its keys.
        if state.submenu == Some(Submenu::Playlists)
            && self.inputs.picker.read(cx).focus_handle(cx).is_focused(window)
            && ev.keystroke.key != "escape"
        {
            return;
        }
        let actions = Self::actions_of(&self.menu_specs(state.target));
        let enabled: Vec<usize> = (0..actions.len()).filter(|&i| !actions[i].1).collect();
        let key = ev.keystroke.key.as_str();
        let step = |dir: isize| -> Option<usize> {
            let pos = state.focused.and_then(|f| enabled.iter().position(|&i| i == f));
            let n = enabled.len() as isize;
            if n == 0 {
                return None;
            }
            let next = match pos {
                Some(p) => (p as isize + dir).rem_euclid(n),
                None if dir > 0 => 0,
                None => n - 1,
            };
            Some(enabled[next as usize])
        };
        let menu = self.layer.menu.as_mut().expect("menu is open");
        match key {
            "escape" => {
                if menu.submenu.is_some() {
                    menu.submenu = None;
                } else {
                    self.layer.menu = None;
                }
            }
            "down" => menu.focused = step(1),
            "up" => menu.focused = step(-1),
            "left" => menu.submenu = None,
            "right" | "enter" => {
                // Focus may point to an entry that disappeared if the menu changed.
                if let Some(action) = menu.focused.and_then(|f| actions.get(f)).map(|a| a.0)
                    && (key == "enter" || matches!(action, MenuAction::Open(_)))
                {
                    self.run_menu(action, window, cx);
                }
            }
            k if k.chars().count() == 1 && k.chars().all(char::is_alphabetic) => {
                // Jump to the next entry starting with this letter.
                let letter = k.to_lowercase();
                let start = menu.focused.map_or(0, |f| f + 1);
                let found = (0..actions.len())
                    .map(|i| (start + i) % actions.len())
                    .find(|&i| !actions[i].1 && actions[i].2.to_lowercase().starts_with(&letter));
                if found.is_some() {
                    menu.focused = found;
                }
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn row_title(
        &self,
        row: usize,
    ) -> String {
        self.lib
            .playlist_rows
            .get(row)
            .map(|r| format!("{} · {}", r.title, r.artist))
            .unwrap_or_default()
    }

    #[allow(clippy::cognitive_complexity, reason = "key handling: a single dispatch")]
    pub(in crate::shell) fn run_menu(
        &mut self,
        action: MenuAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use MenuAction::*;
        let Some(state) = self.layer.menu.clone() else {
            return;
        };
        if let Open(sub) = action {
            if let Some(m) = self.layer.menu.as_mut() {
                m.submenu = Some(sub);
            }
            if sub == Submenu::Playlists {
                self.inputs.picker.update(cx, |i, cx| i.focus(window, cx));
            }
            cx.notify();
            return;
        }
        self.layer.menu = None;
        match (state.target, action) {
            (MenuTarget::QueueRow(i), PlayNow) => self.play_queue_index(i, cx),
            (MenuTarget::PlaylistRow(row), PlayNow) => {
                if let Screen::Shared(id) = self.screen {
                    self.play_shared(id, row, cx);
                }
            }
            (
                target @ (MenuTarget::PlaylistRow(_) | MenuTarget::Selection | MenuTarget::Remote),
                PlayNext | AddToQueue,
            ) => {
                let tracks = self.target_tracks(target);
                self.queue_tracks(tracks, action == PlayNext, cx);
            }
            (MenuTarget::Remote, PlayNow | ViewArtist | ViewAlbum) => {
                let Some(t) = self.menu_remote_track().cloned() else {
                    return;
                };
                match action {
                    PlayNow => self.play_remote(&t.id, cx),
                    ViewArtist => {
                        if let Some(id) = t.artist_id {
                            self.open_artist(id, cx);
                        }
                    }
                    _ => {
                        if let Some(id) = t.album_id {
                            self.open_album(id, cx);
                        }
                    }
                }
            }
            (MenuTarget::QueueRow(i), MoveFirst) => {
                let to = self.queue.current_index().map_or(0, |c| c + 1);
                self.move_in_queue(i, to.min(self.queue.len().saturating_sub(1)), cx)
            }
            (MenuTarget::QueueRow(i), MoveLast) => {
                self.move_in_queue(i, self.queue.len().saturating_sub(1), cx)
            }
            (MenuTarget::QueueRow(i), Remove) => self.remove_from_queue(i, cx),
            (MenuTarget::PlaylistRow(row), Remove) => {
                self.remove_rows(vec![row], cx);
                self.lib.selected_rows.clear();
            }
            (MenuTarget::Selection, Remove) => {
                let rows: Vec<usize> = self.lib.selected_rows.iter().copied().collect();
                self.remove_rows(rows, cx);
                self.lib.selected_rows.clear();
            }
            (MenuTarget::Selection, MoveUp | MoveDown) => {
                let mut rows: Vec<usize> = self.lib.selected_rows.iter().copied().collect();
                rows.sort_unstable();
                let up = action == MoveUp;
                if up && rows.first() == Some(&0)
                    || !up && rows.last().map(|r| r + 1) >= Some(self.lib.playlist_rows.len())
                {
                    // Already at the edge of the list.
                } else {
                    if !up {
                        rows.reverse();
                    }
                    for r in &rows {
                        let to = if up { r - 1 } else { r + 1 };
                        self.move_row(*r, to, cx);
                    }
                    self.lib.selected_rows =
                        rows.iter().map(|r| if up { r - 1 } else { r + 1 }).collect();
                }
            }
            (MenuTarget::PlaylistRow(row), CopyLink) => {
                if let Some(r) = self.lib.playlist_rows.get(row) {
                    cx.write_to_clipboard(ClipboardItem::new_string(track_link(&r.track)));
                }
            }
            (MenuTarget::PlaylistRow(row), SearchEquivalent | PlayOn(_)) => {
                self.open_modal(Modal::Replace { row, remember: true }, window, cx);
            }
            (MenuTarget::PlaylistRow(row), ViewArtist) => {
                let artist =
                    self.lib.playlist_rows.get(row).map(|r| r.artist.clone()).unwrap_or_default();
                self.open_search(window, cx);
                self.search.input.update(cx, |i, cx| i.set_value(artist, window, cx));
            }
            (target, AddTo(index)) => {
                let tracks = self.target_tracks(target);
                self.add_tracks_to(index, &tracks, cx);
            }
            (
                MenuTarget::PlaylistRow(_)
                | MenuTarget::Selection
                | MenuTarget::QueueRow(_)
                | MenuTarget::Remote,
                NewPlaylist,
            ) => {
                self.open_modal(Modal::NewPlaylist { color: 3, shared: true }, window, cx);
            }
            (target, ManagePlaylists) => {
                let label = match target {
                    MenuTarget::PlaylistRow(row) => self.row_title(row),
                    MenuTarget::QueueRow(i) => self
                        .queue
                        .tracks()
                        .get(i)
                        .and_then(|t| self.display(t))
                        .map(|d| format!("{} · {}", d.title, d.artist))
                        .unwrap_or_default(),
                    MenuTarget::Remote => self
                        .menu_remote_track()
                        .map(|t| format!("{} · {}", t.title, t.artist))
                        .unwrap_or_default(),
                    _ => t!("menu-selected", count = self.lib.selected_rows.len()),
                };
                let tracks = self.target_tracks(target);
                self.add_to_playlist_dialog(label, tracks, window, cx);
            }
            (MenuTarget::Playlist(i), Invite) => {
                if let Some(id) = self.lib.playlists.get(i).map(|p| p.id) {
                    self.open_share_link(id, window, cx);
                }
            }
            (MenuTarget::Playlist(i), CopyInvite) => self.copy_invite(i, cx),
            (MenuTarget::Playlist(i), Pin) => {
                if !self.lib.pinned.remove(&i) {
                    self.lib.pinned.insert(i);
                }
            }
            (MenuTarget::Playlist(i), Delete) => {
                self.open_modal(Modal::Delete { playlist: i, for_all: true }, window, cx);
            }
            (MenuTarget::Playlist(i), Leave) => {
                self.open_modal(Modal::Delete { playlist: i, for_all: false }, window, cx);
            }
            (MenuTarget::Friend(i), SyncListen) => {
                let user = self.member_key(i);
                let playlist = self
                    .open_playlist_index()
                    .and_then(|i| self.lib.playlists.get(i))
                    .map(|p| p.id);
                self.open_start_listen(user, playlist, window, cx);
            }
            (MenuTarget::Playlist(i), SyncListen) => {
                let playlist = self.lib.playlists.get(i).map(|p| p.id);
                self.open_start_listen(None, playlist, window, cx);
            }
            (MenuTarget::Playlist(i), Play) => {
                if let Some(id) = self.lib.playlists.get(i).map(|p| p.id) {
                    self.play_shared(id, 0, cx);
                }
            }
            (MenuTarget::Playlist(i), ViewMembers) => self.open_lib_playlist(i, cx),
            (MenuTarget::Playlist(i), Activity) => {
                if let Some(id) = self.lib.playlists.get(i).map(|p| p.id) {
                    self.open_activity(id, cx);
                }
            }
            (MenuTarget::Playlist(i), Conflicts) => {
                if let Some(id) = self.lib.playlists.get(i).map(|p| p.id) {
                    self.navigate(Screen::SharedConflicts(id), cx);
                }
            }
            (MenuTarget::Playlist(i), EditDetails) => {
                if let Some(id) = self.lib.playlists.get(i).map(|p| p.id) {
                    self.open_playlist_edit(id, window, cx);
                }
            }
            (MenuTarget::Friend(i), ViewProfile) => {
                if let Some(user) = self.member_key(i) {
                    self.navigate(Screen::Friend(user), cx);
                }
            }
            (MenuTarget::Friend(i), SendPlaylist) => {
                if let Some(user) = self.member_key(i) {
                    self.open_modal(Modal::InviteToPlaylist { user }, window, cx);
                }
            }
            (MenuTarget::Friend(i), Mute) => {
                if let Some(user) = self.member_key(i)
                    && !self.social.muted.remove(&user)
                {
                    self.social.muted.insert(user);
                }
            }
            (MenuTarget::Friend(i), SetEditor | SetReader | Kick | Ban) => {
                let id = self
                    .open_playlist_index()
                    .and_then(|p| self.lib.playlists.get(p))
                    .map(|p| p.id);
                if let (Some(id), Some(user)) = (id, self.member_key(i)) {
                    self.layer.menu = None;
                    self.shared_edit(cx, move |n| match action {
                        SetEditor => n.set_role(&id, user, Some(mixtape_p2p::Role::Editor)),
                        SetReader => n.set_role(&id, user, Some(mixtape_p2p::Role::Reader)),
                        Kick => n.set_role(&id, user, None),
                        _ => n.ban(&id, user),
                    });
                }
            }
            (MenuTarget::Friend(i), Unfriend | Block) => {
                if let Some(user) = self.member_key(i) {
                    if action == Block {
                        self.social.muted.insert(user);
                    }
                    self.remove_friend(user, cx);
                }
            }
            (MenuTarget::Playlist(_), Shuffle) => self.toggle_shuffle(cx),
            _ => {}
        }
        cx.notify();
    }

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
                            .image(None)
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
