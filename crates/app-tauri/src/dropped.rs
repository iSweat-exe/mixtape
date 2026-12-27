//! Files dropped on the window: a `.m3u` list becomes a playlist, a Spotify data export is
//! imported, audio files (and folders) are given back to be queued.

use std::path::{Path, PathBuf};

use mixtape_engine::TrackDto;
use serde::Serialize;
use tauri::State;

use crate::core::{Core, Running};
use crate::data::{blocking, local_files};

#[derive(Debug, Default, Serialize)]
pub struct Dropped {
    /// Audio files, to be queued.
    tracks: Vec<TrackDto>,
    /// The playlist made from a list of links.
    playlist: Option<String>,
    /// A Spotify export was read: the import page has something to show.
    imported: bool,
}

pub fn has_extension(
    path: &Path,
    wanted: &[&str],
) -> bool {
    let found = path.extension().and_then(|e| e.to_str());
    found.is_some_and(|e| wanted.iter().any(|w| e.eq_ignore_ascii_case(w)))
}

/// Reads one list: its links make a playlist, its local files are returned.
fn read_list(
    running: &Running,
    path: &Path,
    dropped: &mut Dropped,
) -> Result<Vec<PathBuf>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let base = path.parent().map(PathBuf::from).unwrap_or_default();
    let (tracks, files) = mixtape_engine::parse_m3u(&text, &base);
    if !tracks.is_empty() {
        let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let items: Vec<_> = tracks.into_iter().map(|t| (t, None)).collect();
        dropped.playlist = Some(running.playlists()?.create_imported(&name, "m3u", &items)?);
    }
    Ok(files)
}

#[tauri::command]
pub async fn open_dropped(
    core: State<'_, Core>,
    paths: Vec<PathBuf>,
) -> Result<Dropped, String> {
    let running = core.get()?.clone();
    let (mut dropped, audio) = blocking(move || {
        let mut dropped = Dropped::default();
        let mut audio = Vec::new();
        for path in paths {
            if has_extension(&path, &["m3u", "m3u8"]) {
                audio.extend(read_list(&running, &path, &mut dropped)?);
            } else if has_extension(&path, &["json"]) {
                let json = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
                running.importer.add_export(&json)?;
                dropped.imported = true;
            } else {
                audio.push(path);
            }
        }
        Ok((dropped, audio))
    })
    .await?;
    dropped.tracks = local_files(audio).await?;
    Ok(dropped)
}
