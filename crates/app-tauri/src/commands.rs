//! Playback commands: each one passes to the controller.

use mixtape_engine::{Ask, Snapshot, TrackDto};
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
    let running = core.get()?;
    if let Some(picked) = tracks.get(index).and_then(TrackDto::to_ref)
        && running.intercepted(&Ask::Pick(picked))
    {
        return Ok(());
    }
    let session = &running.session;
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
    let running = core.get()?;
    if let Some(track) = track.to_ref()
        && !running.intercepted(&Ask::Add(track.clone()))
    {
        running.session.act(|c| c.enqueue(track));
    }
    Ok(())
}

#[tauri::command]
pub fn play_next(
    core: State<'_, Core>,
    track: TrackDto,
) -> Result<(), String> {
    let running = core.get()?;
    if let Some(track) = track.to_ref()
        && !running.intercepted(&Ask::Add(track.clone()))
    {
        running.session.act(|c| c.play_next(track));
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
    core.get()?.control(Ask::Next);
    Ok(())
}

#[tauri::command]
pub fn skip_previous(core: State<'_, Core>) -> Result<(), String> {
    core.get()?.control(Ask::Previous);
    Ok(())
}

#[tauri::command]
pub fn toggle(core: State<'_, Core>) -> Result<(), String> {
    core.get()?.control(Ask::Toggle);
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
    core.get()?.control(Ask::Seek(ms));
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
