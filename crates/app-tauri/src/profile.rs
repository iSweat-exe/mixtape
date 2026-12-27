//! Settings › Profile and the profile screen: export, import, backup to a synchronized
//! folder, photo, and the files the interface displays.

use std::collections::HashMap;
use std::path::PathBuf;

use mixtape_core::layout;
use mixtape_userdata::backup::{self, Archive};
use mixtape_userdata::profiles::{Profile, Profiles};
use mixtape_userdata::settings::AppearanceSettings;
use mixtape_userdata::{avatars, cloud};
use serde::Serialize;
use tauri::{Manager, State};

use crate::AppHandle;
use crate::core::{Core, Running};
use crate::data::{ProfileDto, blocking, profile_list};
use crate::dropped::has_extension;

fn active() -> Result<Profile, String> {
    Profiles::load()
        .get(&layout::active_profile())
        .cloned()
        .ok_or_else(|| "unknown profile".to_owned())
}

fn archive() -> Result<Archive, String> {
    Archive::capture_profile(&active()?).ok_or_else(|| "profile folder not found".to_owned())
}

#[tauri::command]
pub async fn export_profile(path: PathBuf) -> Result<(), String> {
    blocking(move || {
        let mut path = path;
        if path.extension().is_none() {
            path.set_extension(backup::EXTENSION);
        }
        archive()?.write(&path).map_err(|e| e.to_string())
    })
    .await
}

/// Adds the profile of a backup file; the one in use is never overwritten.
#[tauri::command]
pub async fn import_profile(path: PathBuf) -> Result<Vec<ProfileDto>, String> {
    blocking(move || {
        let archive = Archive::read(&path).map_err(|e| e.to_string())?;
        let mut profiles = Profiles::load();
        let fallback = path.file_stem().and_then(|n| n.to_str()).unwrap_or("Mixtape");
        backup::import(&mut profiles, &archive, fallback).map_err(|e| e.to_string())?;
        Ok(profile_list(&profiles))
    })
    .await
}

/// Deletes a profile and its files. The open one and the last one are kept.
#[tauri::command]
pub fn remove_profile(
    core: State<'_, Core>,
    id: String,
) -> Result<Vec<ProfileDto>, String> {
    if core.get().is_ok() && id == layout::active_profile() {
        return Err("this profile is in use".into());
    }
    let mut profiles = Profiles::load();
    profiles.remove(&id).map_err(|e| e.to_string())?;
    Ok(profile_list(&profiles))
}

#[derive(Serialize)]
pub struct CloudFolder {
    service: String,
    path: String,
}

/// The synchronized folders of the cloud services installed on this computer.
#[tauri::command]
pub async fn cloud_folders() -> Result<Vec<CloudFolder>, String> {
    blocking(|| {
        Ok(cloud::detect()
            .into_iter()
            .map(|d| CloudFolder {
                service: match d.service {
                    cloud::Service::GoogleDrive => "Google Drive",
                    cloud::Service::OneDrive => "OneDrive",
                    cloud::Service::Dropbox => "Dropbox",
                    _ => "Cloud",
                }
                .to_owned(),
                path: d.path.display().to_string(),
            })
            .collect())
    })
    .await
}

/// Writes the profile into the chosen folder. Returns the file written.
pub fn write_backup(running: &Running) -> Result<String, String> {
    let folder = running.desk.settings().backup.folder.ok_or("no folder chosen")?;
    let path = cloud::write(&folder, &archive()?).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

#[tauri::command]
pub async fn backup_now(core: State<'_, Core>) -> Result<String, String> {
    let running = core.get()?.clone();
    blocking(move || write_backup(&running)).await
}

/// Lets the interface display one file of the user's, and returns its path.
fn shown(
    app: &AppHandle,
    path: Option<PathBuf>,
) -> Result<Option<String>, String> {
    let Some(path) = path.filter(|p| p.is_file()) else {
        return Ok(None);
    };
    app.asset_protocol_scope().allow_file(&path).map_err(|e| e.to_string())?;
    Ok(Some(path.display().to_string()))
}

/// What the interface offers to choose (`PICTURES` and `VIDEOS` of `ui/src/api/tauri.ts`).
const PICTURES: [&str; 4] = ["jpg", "jpeg", "png", "webp"];
const VIDEOS: [&str; 2] = ["mp4", "webm"];

/// The settings are a file anything may have written: only a picture or a video is shown.
fn background_of(
    appearance: AppearanceSettings,
    video: bool,
) -> Option<PathBuf> {
    let (path, wanted) = if video {
        (appearance.video_path, &VIDEOS[..])
    } else {
        (appearance.image_path, &PICTURES[..])
    };
    path.filter(|p| has_extension(p, wanted))
}

/// The chosen background picture or video.
#[tauri::command]
pub fn background_file(
    app: AppHandle,
    core: State<'_, Core>,
    video: bool,
) -> Result<Option<String>, String> {
    let appearance = core.get()?.desk.settings().appearance;
    shown(&app, background_of(appearance, video))
}

fn publish_photo(
    core: &State<'_, Core>,
    bytes: Option<Vec<u8>>,
) {
    if let Ok(playlists) = core.get().and_then(Running::playlists) {
        playlists.set_avatar(bytes);
    }
}

#[tauri::command]
pub fn photo(app: AppHandle) -> Result<Option<String>, String> {
    let _ = avatars::load_mine();
    shown(&app, avatars::mine())
}

/// The photos of the members and friends, by user.
#[tauri::command]
pub async fn member_photos(
    app: AppHandle,
    core: State<'_, Core>,
) -> Result<HashMap<String, String>, String> {
    let playlists = core.get()?.playlists()?;
    blocking(move || {
        let mut found = HashMap::new();
        for (user, path) in playlists.photos() {
            if let Some(path) = shown(&app, Some(path))? {
                found.insert(user, path);
            }
        }
        Ok(found)
    })
    .await
}

/// Takes a picture as the profile photo, cropped to a square, and sends it to friends.
#[tauri::command]
pub async fn set_photo(
    app: AppHandle,
    core: State<'_, Core>,
    path: PathBuf,
) -> Result<Option<String>, String> {
    let bytes = blocking(move || avatars::set_mine(&path)).await?;
    publish_photo(&core, Some(bytes));
    shown(&app, avatars::mine())
}

#[tauri::command]
pub fn remove_photo(core: State<'_, Core>) {
    avatars::remove_mine();
    publish_photo(&core, None);
}

const SOURCE: &str = "https://github.com/iSweat-exe/mixtape";

/// Opens the project's page in the browser.
#[tauri::command]
pub fn open_source(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener().open_url(SOURCE, None::<&str>).map_err(|e| e.to_string())
}
