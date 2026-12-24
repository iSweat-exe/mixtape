//! Commands to listen together.

use mixtape_engine::{FriendDto, ListenDto, ListenInviteDto, Listener, Playlists};
use serde::Serialize;
use tauri::State;

use crate::core::Core;
use crate::data::blocking;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct ListenState {
    session: Option<ListenDto>,
    invites: Vec<ListenInviteDto>,
    friends: Vec<FriendDto>,
    /// The host refills the queue from everyone's tastes.
    group_radio: bool,
}

impl ListenState {
    pub fn is_guest(&self) -> bool {
        self.session.as_ref().is_some_and(|s| !s.am_host)
    }
}

pub fn state_of(
    playlists: &Playlists,
    listener: &Listener,
) -> ListenState {
    ListenState {
        group_radio: listener.group_radio(),
        session: playlists.listen_view(),
        invites: playlists.listen_invites(),
        friends: playlists.friends(),
    }
}

async fn sharing<T: Send + 'static>(
    core: State<'_, Core>,
    work: impl FnOnce(&Playlists) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let playlists = core.get()?.playlists()?;
    blocking(move || work(&playlists)).await
}

#[tauri::command]
pub async fn listen_state(core: State<'_, Core>) -> Result<ListenState, String> {
    let listener = core.get()?.listener.clone();
    sharing(core, move |p| Ok(state_of(p, &listener))).await
}

#[tauri::command]
pub async fn listen_start(
    core: State<'_, Core>,
    title: String,
    shared_control: bool,
    friends: Vec<String>,
) -> Result<(), String> {
    sharing(core, move |p| p.listen_start(&title, shared_control, &friends)).await
}

#[tauri::command]
pub async fn listen_join(
    core: State<'_, Core>,
    link: String,
) -> Result<(), String> {
    sharing(core, move |p| p.listen_join(&link)).await
}

#[tauri::command]
pub async fn listen_accept(
    core: State<'_, Core>,
    session: String,
) -> Result<(), String> {
    sharing(core, move |p| p.listen_accept(&session)).await
}

#[tauri::command]
pub async fn listen_decline(
    core: State<'_, Core>,
    session: String,
) -> Result<(), String> {
    sharing(core, move |p| {
        p.listen_decline(&session);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn listen_leave(core: State<'_, Core>) -> Result<(), String> {
    sharing(core, |p| {
        p.listen_leave();
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn listen_link(core: State<'_, Core>) -> Result<String, String> {
    sharing(core, Playlists::listen_link).await
}

#[tauri::command]
pub async fn listen_set_shared(
    core: State<'_, Core>,
    shared_control: bool,
) -> Result<(), String> {
    sharing(core, move |p| {
        p.listen_set_shared(shared_control);
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn listen_group_radio(
    core: State<'_, Core>,
    on: bool,
) -> Result<(), String> {
    core.get()?.listener.set_group_radio(on);
    Ok(())
}

#[tauri::command]
pub async fn listen_transfer(
    core: State<'_, Core>,
    user: String,
) -> Result<(), String> {
    sharing(core, move |p| p.listen_transfer(&user)).await
}

#[tauri::command]
pub async fn listen_vote(
    core: State<'_, Core>,
    key: String,
) -> Result<(), String> {
    sharing(core, move |p| p.listen_vote(&key)).await
}
