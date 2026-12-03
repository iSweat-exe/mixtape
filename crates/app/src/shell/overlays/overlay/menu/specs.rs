//! Context menu content: item specs per target, submenus and keyboard.

use super::*;

impl AppShell {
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
}
