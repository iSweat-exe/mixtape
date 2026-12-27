//! Commands for the Spotify account.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mixtape_engine::{Page, Services, SpotifyLibrary, SpotifyStatus};
use mixtape_userdata::settings::{SpotifyMode, SpotifySettings};
use tauri::State;
use tauri_plugin_opener::OpenerExt;

use crate::AppHandle;
use crate::core::{Core, Running};
use crate::data::blocking;

/// Opens the services again, with what is now in the settings and the vault.
fn reload(running: &Running) {
    let services = Arc::new(Services::from_saved_session());
    *running.services.lock().unwrap_or_else(|e| e.into_inner()) = services;
}

async fn with_services<T: Send + 'static>(
    core: State<'_, Core>,
    work: impl FnOnce(&Services) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let services = core.get()?.services();
    blocking(move || work(&services)).await
}

#[tauri::command]
pub async fn spotify_status(core: State<'_, Core>) -> Result<SpotifyStatus, String> {
    with_services(core, |s| Ok(s.spotify_status())).await
}

/// Opens Spotify's page in the browser and waits for the answer (or a cancellation).
#[tauri::command]
pub async fn spotify_sign_in(
    app: AppHandle,
    core: State<'_, Core>,
    mode: SpotifyMode,
    client_id: String,
) -> Result<(), String> {
    let running = core.get()?.clone();
    let cancel = Arc::new(AtomicBool::new(false));
    // A sign-in left waiting gives its port back to the new one.
    if let Some(old) = running
        .spotify_sign_in
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .replace(cancel.clone())
    {
        old.store(true, Ordering::Relaxed);
    }
    blocking(move || {
        let client_id = client_id.trim().to_owned();
        running.desk.update_settings(|s| {
            s.spotify = SpotifySettings { mode, client_id: client_id.clone() };
        })?;
        mixtape_engine::spotify_sign_in(mode, &client_id, &cancel, &|url| {
            app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
        })?;
        reload(&running);
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn spotify_cancel_sign_in(core: State<'_, Core>) -> Result<(), String> {
    let running = core.get()?;
    if let Some(cancel) = running.spotify_sign_in.lock().unwrap_or_else(|e| e.into_inner()).take() {
        cancel.store(true, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
pub async fn spotify_sign_out(core: State<'_, Core>) -> Result<(), String> {
    let running = core.get()?.clone();
    blocking(move || {
        mixtape_engine::spotify_sign_out()?;
        reload(&running);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn spotify_library(core: State<'_, Core>) -> Result<SpotifyLibrary, String> {
    with_services(core, Services::spotify_library).await
}

#[tauri::command]
pub async fn spotify_playlist(
    core: State<'_, Core>,
    id: String,
) -> Result<Page, String> {
    with_services(core, move |s| s.spotify_playlist(&id)).await
}
