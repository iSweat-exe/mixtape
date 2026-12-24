//! Playback commands: each one passes to the controller.

use mixtape_engine::{Snapshot, TrackDto};
use tauri::State;

use crate::core::Core;

#[tauri::command]
pub fn snapshot(core: State<'_, Core>) -> Result<Snapshot, String> {
    Ok(core.get()?.session.snapshot())
}

/// Levels of what plays, for the visualizer.
#[tauri::command]
pub fn spectrum(core: State<'_, Core>) -> Result<Vec<f32>, String> {
    Ok(core.get()?.session.spectrum(BANDS))
}

/// Bars of the visualizer.
const BANDS: usize = 32;

#[tauri::command]
pub fn play_list(
    core: State<'_, Core>,
    tracks: Vec<TrackDto>,
    index: usize,
) -> Result<(), String> {
    let session = &core.get()?.session;
    // Unknown services are dropped: the wanted track keeps its place among the others.
    let first = tracks.iter().take(index).filter(|t| t.to_ref().is_some()).count();
    let refs = tracks.iter().filter_map(TrackDto::to_ref).collect();
    session.act(|c| c.play_list(refs, first));
    Ok(())
}

#[tauri::command]
pub fn enqueue(
    core: State<'_, Core>,
    track: TrackDto,
) -> Result<(), String> {
    let session = &core.get()?.session;
    if let Some(track) = track.to_ref() {
        session.act(|c| c.enqueue(track));
    }
    Ok(())
}

#[tauri::command]
pub fn play_next(
    core: State<'_, Core>,
    track: TrackDto,
) -> Result<(), String> {
    let session = &core.get()?.session;
    if let Some(track) = track.to_ref() {
        session.act(|c| c.play_next(track));
    }
    Ok(())
}

#[tauri::command]
pub fn jump(
    core: State<'_, Core>,
    index: usize,
) -> Result<(), String> {
    let session = &core.get()?.session;
    session.act(|c| c.jump(index));
    Ok(())
}

#[tauri::command]
pub fn remove(
    core: State<'_, Core>,
    index: usize,
) -> Result<(), String> {
    let session = &core.get()?.session;
    session.act(|c| c.remove(index));
    Ok(())
}

#[tauri::command]
pub fn skip_next(core: State<'_, Core>) -> Result<(), String> {
    let session = &core.get()?.session;
    session.act(|c| c.skip_next());
    Ok(())
}

#[tauri::command]
pub fn skip_previous(core: State<'_, Core>) -> Result<(), String> {
    let session = &core.get()?.session;
    session.act(|c| c.skip_previous());
    Ok(())
}

#[tauri::command]
pub fn toggle(core: State<'_, Core>) -> Result<(), String> {
    let session = &core.get()?.session;
    session.act(|c| c.toggle());
    Ok(())
}

#[tauri::command]
pub fn toggle_shuffle(core: State<'_, Core>) -> Result<(), String> {
    let session = &core.get()?.session;
    session.act(|c| {
        c.toggle_shuffle();
        None
    });
    Ok(())
}

#[tauri::command]
pub fn cycle_repeat(core: State<'_, Core>) -> Result<(), String> {
    let session = &core.get()?.session;
    session.act(|c| {
        c.cycle_repeat();
        None
    });
    Ok(())
}

#[tauri::command]
pub fn clear_upcoming(core: State<'_, Core>) -> Result<(), String> {
    let session = &core.get()?.session;
    session.act(|c| {
        c.clear_upcoming();
        None
    });
    Ok(())
}

#[tauri::command]
pub fn move_track(
    core: State<'_, Core>,
    from: usize,
    to: usize,
) -> Result<(), String> {
    let session = &core.get()?.session;
    session.act(|c| {
        c.move_track(from, to);
        None
    });
    Ok(())
}

#[tauri::command]
pub fn seek(
    core: State<'_, Core>,
    ms: u64,
) -> Result<(), String> {
    let session = &core.get()?.session;
    session.act(|c| {
        c.seek(ms);
        None
    });
    Ok(())
}

#[tauri::command]
pub fn set_volume(
    core: State<'_, Core>,
    volume: f32,
) -> Result<(), String> {
    let session = &core.get()?.session;
    session.act(|c| {
        c.set_volume(volume);
        None
    });
    Ok(())
}

#[tauri::command]
pub fn choose(
    core: State<'_, Core>,
    index: Option<usize>,
) -> Result<(), String> {
    let session = &core.get()?.session;
    session.act(|c| c.choose(index));
    Ok(())
}
