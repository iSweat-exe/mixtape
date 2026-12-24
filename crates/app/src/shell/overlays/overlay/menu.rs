//! Context menus: specs, keyboard, actions, layer and submenus.

use super::*;

mod layer;
mod specs;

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
            (MenuTarget::PlaylistRow(row), PlayOn(ProviderId::Deezer)) => {
                if let Some(r) = self.lib.playlist_rows.get(row) {
                    cx.open_url(&deezer_page(&r.track, &r.artist, &r.title));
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
}

/// The track's page on Deezer's website, or a search for it if it comes from elsewhere.
fn deezer_page(
    track: &mixtape_core::TrackRef,
    artist: &str,
    title: &str,
) -> String {
    if track.provider == ProviderId::Deezer {
        format!("https://www.deezer.com/track/{}", track.id)
    } else {
        let query = mixtape_provider::percent_encode(&format!("{artist} {title}"));
        format!("https://www.deezer.com/search/{query}")
    }
}

#[cfg(test)]
mod deezer_tests {
    use mixtape_core::{ProviderId, TrackRef};

    use super::deezer_page;

    #[test]
    fn the_deezer_page_is_the_track_or_a_search() {
        let own = TrackRef::new(ProviderId::Deezer, "3135556");
        assert_eq!(deezer_page(&own, "A", "B"), "https://www.deezer.com/track/3135556");
        let other = TrackRef::new(ProviderId::Spotify, "x");
        let url = deezer_page(&other, "AC/DC", "T N T");
        assert!(url.starts_with("https://www.deezer.com/search/AC%2FDC"), "{url}");
    }
}
