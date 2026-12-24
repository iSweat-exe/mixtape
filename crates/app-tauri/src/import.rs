//! Commands of the Spotify import. The matching runs on a thread of its own, which tells the
//! interface where it is after each track.

use std::thread;

use mixtape_engine::{ImportDto, ImportNames};
use tauri::{Emitter, State};

use crate::core::{APP, Core, Running};
use crate::data::blocking;

/// Event carrying the state of the import.
const IMPORT_EVENT: &str = "import";

fn publish(running: &Running) {
    if let Some(app) = APP.get() {
        // Fails only when the window is closing.
        let _ = app.emit(IMPORT_EVENT, running.importer.view());
    }
}

/// Goes on matching, unless a thread already does.
pub fn resume(running: &Running) {
    if !running.importer.claim() {
        return;
    }
    let running = running.clone();
    thread::spawn(move || {
        while let Some(wait) = running.importer.step(running.services().as_ref()) {
            publish(&running);
            thread::sleep(wait);
        }
        publish(&running);
    });
}

#[tauri::command]
pub fn import_state(core: State<'_, Core>) -> Result<ImportDto, String> {
    Ok(core.get()?.importer.view())
}

/// The content of one file of a Spotify data export, read by the interface.
#[tauri::command]
pub async fn import_export(
    core: State<'_, Core>,
    json: String,
) -> Result<(), String> {
    let running = core.get()?.clone();
    blocking(move || running.importer.add_export(&json)).await
}

#[tauri::command]
pub async fn import_link(
    core: State<'_, Core>,
    link: String,
) -> Result<(), String> {
    let running = core.get()?.clone();
    blocking(move || running.importer.add_link(&link)).await
}

#[tauri::command]
pub fn import_select(
    core: State<'_, Core>,
    playlist: usize,
    selected: bool,
) -> Result<(), String> {
    core.get()?.importer.select(playlist, selected);
    Ok(())
}

#[tauri::command]
pub fn import_start(core: State<'_, Core>) -> Result<(), String> {
    let running = core.get()?;
    running.importer.start();
    resume(running);
    Ok(())
}

#[tauri::command]
pub fn import_choose(
    core: State<'_, Core>,
    playlist: usize,
    item: usize,
    option: usize,
) -> Result<(), String> {
    core.get()?.importer.choose(playlist, item, option);
    Ok(())
}

#[tauri::command]
pub fn import_confirm(
    core: State<'_, Core>,
    playlist: usize,
    item: usize,
) -> Result<(), String> {
    core.get()?.importer.confirm(playlist, item);
    Ok(())
}

#[tauri::command]
pub fn import_skip(
    core: State<'_, Core>,
    playlist: usize,
    item: usize,
) -> Result<(), String> {
    core.get()?.importer.skip(playlist, item);
    Ok(())
}

#[tauri::command]
pub async fn import_search(
    core: State<'_, Core>,
    playlist: usize,
    item: usize,
    query: String,
) -> Result<(), String> {
    let running = core.get()?.clone();
    blocking(move || {
        running
            .importer
            .search_again(playlist, item, &query, running.services().as_ref())
    })
    .await
}

#[tauri::command]
pub async fn import_finish(
    core: State<'_, Core>,
    names: ImportNames,
    youtube: bool,
) -> Result<(), String> {
    let running = core.get()?.clone();
    blocking(move || {
        let playlists = running.playlists()?;
        let services = running.services();
        running
            .importer
            .finish(&names, &playlists, youtube.then_some(services.as_ref()))
    })
    .await
}

#[tauri::command]
pub fn import_reset(core: State<'_, Core>) -> Result<(), String> {
    core.get()?.importer.reset();
    Ok(())
}
