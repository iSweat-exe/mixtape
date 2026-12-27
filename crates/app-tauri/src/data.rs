//! Everything that is not playback: profiles, pages, likes, history, settings, playlists.

use std::path::PathBuf;
use std::sync::Arc;

use mixtape_core::{ProviderId, TrackRef, layout};
use mixtape_engine::{
    AccountLibrary, ActivityDto, AdditionDto, EpisodeDto, EpisodesDto, HistoryPage, LyricsDto,
    OfferDto, OwnDeviceDto, Page, PeerDto, PlaybackTools, PlaylistDto, PlaylistSummaryDto,
    Playlists, PodcastDto, SearchPage, Services, Shelves, Show, Tile, TrackDto, is_podcast,
    provider_from_str,
};
use mixtape_userdata::profiles::Profiles;
use mixtape_userdata::settings::{
    self, NetworkSettings, Settings, SoundCloudMode, SoundCloudSettings,
};
use serde::Serialize;
use tauri::State;

use crate::AppHandle;
use crate::core::{Core, Running, Sharing, open_output};

/// Command-line option asking "Who is listening today?".
const CHOOSE: &str = "--choose-profile";

pub async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work).await.map_err(|e| e.to_string())?
}

fn running(core: &State<'_, Core>) -> Result<Running, String> {
    core.get().cloned()
}

#[derive(Serialize)]
pub struct ProfileDto {
    id: String,
    name: String,
}

#[derive(Serialize)]
pub struct Boot {
    profiles: Vec<ProfileDto>,
    /// The profile already open, if any.
    active: Option<String>,
    /// Nothing was ever set up: the welcome screens are shown.
    first_run: bool,
}

pub fn profile_list(profiles: &Profiles) -> Vec<ProfileDto> {
    let fallback = mixtape_userdata::profiles::system_user_name().unwrap_or_default();
    profiles
        .list()
        .iter()
        .map(|p| ProfileDto { id: p.id.clone(), name: p.display_name(&fallback).to_owned() })
        .collect()
}

/// Opens the only profile directly, as the desktop application does.
#[tauri::command]
pub fn boot(
    app: AppHandle,
    core: State<'_, Core>,
) -> Boot {
    let profiles = Profiles::load();
    let first_run = profiles.list().len() == 1 && !Settings::saved();
    let ask = std::env::args().any(|a| a == CHOOSE) || profiles.needs_picker();
    if core.get().is_err() && !ask {
        let id = profiles.list().first().map_or(layout::DEFAULT_PROFILE, |p| p.id.as_str());
        core.open(&app, id);
    }
    let active = core.get().is_ok().then(layout::active_profile);
    Boot { profiles: profile_list(&profiles), active, first_run }
}

#[tauri::command]
pub fn open_profile(
    app: AppHandle,
    core: State<'_, Core>,
    id: String,
) -> Result<(), String> {
    let mut profiles = Profiles::load();
    if profiles.get(&id).is_none() && id != layout::DEFAULT_PROFILE {
        return Err("unknown profile".into());
    }
    // Only remembers the choice for next time.
    profiles.set_last(&id);
    core.open(&app, &id);
    Ok(())
}

#[tauri::command]
pub fn add_profile(name: String) -> Result<Vec<ProfileDto>, String> {
    let mut profiles = Profiles::load();
    profiles.add(&name, None).map_err(|e| e.to_string())?;
    Ok(profile_list(&profiles))
}

#[tauri::command]
pub fn rename_profile(
    core: State<'_, Core>,
    name: String,
) -> Result<(), String> {
    let mut profiles = Profiles::load();
    profiles.rename(&layout::active_profile(), &name).map_err(|e| e.to_string())?;
    // No profile open yet: the name is read when it opens.
    if let Ok(running) = core.get() {
        running.publish_name();
    }
    Ok(())
}

/// Computers only: a phone cannot start itself again.
#[tauri::command]
pub fn switch_profile(app: AppHandle) -> Result<(), String> {
    if cfg!(mobile) {
        return Err("switching profile is not possible on a phone".to_owned());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    std::process::Command::new(exe).arg(CHOOSE).spawn().map_err(|e| e.to_string())?;
    app.exit(0);
    Ok(())
}

fn service(name: &str) -> Result<ProviderId, String> {
    provider_from_str(name).ok_or_else(|| format!("unknown service: {name}"))
}

async fn catalog<T: Send + 'static>(
    core: State<'_, Core>,
    work: impl FnOnce(&Services) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let services = running(&core)?.services();
    blocking(move || work(&services)).await
}

#[tauri::command]
pub async fn search(
    core: State<'_, Core>,
    provider: String,
    query: String,
) -> Result<SearchPage, String> {
    let provider = service(&provider)?;
    let desk = running(&core)?.desk;
    catalog(core, move |s| {
        let page = s.search_page(provider, query.trim())?;
        desk.saw_episodes(&page.episodes);
        Ok(page)
    })
    .await
}

#[tauri::command]
pub async fn home(
    core: State<'_, Core>,
    next: Option<String>,
) -> Result<Shelves, String> {
    catalog(core, move |s| s.home(next.as_deref())).await
}

#[tauri::command]
pub async fn artist(
    core: State<'_, Core>,
    id: String,
) -> Result<Page, String> {
    catalog(core, move |s| s.artist(&id)).await
}

#[tauri::command]
pub async fn album(
    core: State<'_, Core>,
    id: String,
) -> Result<Page, String> {
    let desk = running(&core)?.desk;
    catalog(core, move |s| {
        let page = s.album(&id)?;
        if is_podcast(&id) {
            desk.saw_episodes(&page.tracks);
        }
        Ok(page)
    })
    .await
}

#[tauri::command]
pub async fn podcast(
    core: State<'_, Core>,
    id: String,
) -> Result<PodcastDto, String> {
    let desk = running(&core)?.desk;
    catalog(core, move |s| {
        let page = s.podcast(&id)?;
        desk.saw_episodes(&page.latest.tracks);
        Ok(page)
    })
    .await
}

#[tauri::command]
pub async fn podcast_more(
    core: State<'_, Core>,
    show: String,
    next: String,
) -> Result<EpisodesDto, String> {
    let desk = running(&core)?.desk;
    catalog(core, move |s| {
        let more = s.podcast_more(&show, &next)?;
        desk.saw_episodes(&more.tracks);
        Ok(more)
    })
    .await
}

#[tauri::command]
pub async fn account_library(core: State<'_, Core>) -> Result<AccountLibrary, String> {
    catalog(core, Services::account_library).await
}

#[tauri::command]
pub async fn artist_photo(
    core: State<'_, Core>,
    name: String,
) -> Result<Option<Tile>, String> {
    catalog(core, move |s| s.find_artist(&name)).await
}

#[tauri::command]
pub fn sign_out(core: State<'_, Core>) -> Result<(), String> {
    let running = running(&core)?;
    settings::store_chunked(settings::YTMUSIC_COOKIES, None)?;
    let mut services = running.services.lock().unwrap_or_else(|e| e.into_inner());
    *services = Arc::new(Services::from_saved_session());
    Ok(())
}

#[tauri::command]
pub fn likes(core: State<'_, Core>) -> Result<Vec<TrackDto>, String> {
    Ok(core.get()?.desk.likes())
}

#[tauri::command]
pub fn toggle_like(
    core: State<'_, Core>,
    track: TrackDto,
) -> Result<bool, String> {
    core.get()?.desk.toggle_like(&track)
}

#[tauri::command]
pub fn podcasts(core: State<'_, Core>) -> Result<Vec<Tile>, String> {
    Ok(core.get()?.desk.podcasts())
}

/// Where each podcast episode was left.
#[tauri::command]
pub fn episodes(core: State<'_, Core>) -> Result<Vec<EpisodeDto>, String> {
    Ok(core.get()?.desk.episodes())
}

#[tauri::command]
pub fn toggle_podcast(
    core: State<'_, Core>,
    show: Show,
) -> Result<bool, String> {
    core.get()?.desk.toggle_podcast(show)
}

#[tauri::command]
pub fn history(
    core: State<'_, Core>,
    period: String,
) -> Result<HistoryPage, String> {
    Ok(core.get()?.desk.history(&period))
}

#[tauri::command]
pub fn clear_history(core: State<'_, Core>) -> Result<(), String> {
    core.get()?.desk.clear_history()
}

#[derive(Serialize)]
pub struct SettingsDto {
    settings: Settings,
    signed_in: bool,
}

#[tauri::command]
pub fn settings(core: State<'_, Core>) -> Result<SettingsDto, String> {
    let running = core.get()?;
    Ok(SettingsDto {
        settings: running.desk.settings(),
        signed_in: running.services().signed_in(),
    })
}

/// Saves the settings and applies what takes effect at once.
#[tauri::command]
pub async fn set_settings(
    core: State<'_, Core>,
    settings: Settings,
) -> Result<(), String> {
    let running = running(&core)?;
    blocking(move || {
        let before = running.desk.settings();
        let after = running.desk.update_settings(|s| *s = settings)?;
        if before.audio.output != after.audio.output {
            running
                .session
                .act(|c| c.set_output(open_output(after.audio.output.as_deref())));
        }
        running.session.act(|c| {
            c.configure(after.audio.clone());
            None
        });
        if before.network.offline != after.network.offline
            && let Ok(playlists) = running.playlists()
        {
            playlists.set_online(!after.network.offline);
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn outputs() -> Vec<String> {
    mixtape_audio::output_devices().into_iter().map(|d| d.name).collect()
}

#[tauri::command]
pub async fn playback_tools() -> Result<PlaybackTools, String> {
    blocking(|| Ok(mixtape_engine::playback_tools())).await
}

#[tauri::command]
pub async fn install_playback_tools() -> Result<PlaybackTools, String> {
    blocking(mixtape_engine::install_playback_tools).await
}

/// Pixels of a cover, to take the interface's colour from: the page is not allowed to read
/// the pictures of every image server itself.
#[tauri::command]
pub async fn artwork_sample(url: String) -> Result<Vec<u8>, String> {
    blocking(move || {
        use mixtape_userdata::artwork;
        artwork::sample(&artwork::fetch_bytes(&url)?)
    })
    .await
}

#[tauri::command]
pub async fn lyrics(
    core: State<'_, Core>,
    track: TrackDto,
) -> Result<Option<LyricsDto>, String> {
    let offline = running(&core)?.desk.settings().network.offline;
    blocking(move || mixtape_engine::lyrics(&track, offline)).await
}

#[derive(Serialize)]
pub struct About {
    version: &'static str,
    channel: &'static str,
    platform: String,
    folders: Vec<(&'static str, String)>,
}

#[tauri::command]
pub fn about() -> About {
    let shown = |p: Option<PathBuf>| p.map(|p| p.display().to_string()).unwrap_or_default();
    About {
        version: env!("CARGO_PKG_VERSION"),
        channel: env!("CARGO_PKG_VERSION")
            .split_once('-')
            .map_or("stable", |(_, pre)| pre.split('.').next().unwrap_or(pre)),
        platform: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        folders: vec![
            ("settings", shown(layout::config_dir())),
            ("data", shown(layout::data_dir())),
            ("cache", shown(layout::cache_dir())),
            ("logs", shown(layout::logs_dir())),
        ],
    }
}

/// The chosen audio files (folders are walked), with their tags.
#[tauri::command]
pub async fn local_files(paths: Vec<PathBuf>) -> Result<Vec<TrackDto>, String> {
    blocking(move || {
        Ok(mixtape_userdata::library::collect_audio_files(&paths)
            .into_iter()
            .map(|path| {
                let info = mixtape_audio::probe(&mixtape_audio::SourceSpec::File(path.clone()))
                    .unwrap_or_default();
                let mut track = TrackRef::new(ProviderId::Local, path.display().to_string());
                track.title = info
                    .title
                    .or_else(|| path.file_stem().map(|s| s.to_string_lossy().into_owned()));
                track.artist = info.artist;
                track.duration_ms = info.duration.map(|d| d.as_millis() as u32);
                TrackDto::from(&track)
            })
            .collect())
    })
    .await
}

#[derive(Serialize)]
pub struct PlaylistList {
    /// `starting`, `ready` or the reason it failed.
    state: String,
    items: Vec<PlaylistSummaryDto>,
}

#[tauri::command]
pub fn playlists(core: State<'_, Core>) -> Result<PlaylistList, String> {
    let sharing = core.get()?.sharing.lock().unwrap_or_else(|e| e.into_inner()).clone();
    Ok(match sharing {
        Sharing::Starting => PlaylistList { state: "starting".into(), items: Vec::new() },
        Sharing::Ready(p) => PlaylistList { state: "ready".into(), items: p.list() },
        Sharing::Failed(e) => PlaylistList { state: e, items: Vec::new() },
    })
}

async fn sharing<T: Send + 'static>(
    core: State<'_, Core>,
    work: impl FnOnce(&Playlists) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    let playlists = running(&core)?.playlists()?;
    blocking(move || work(&playlists)).await
}

macro_rules! playlist_command {
    ($name:ident($($arg:ident: $ty:ty),*) -> $out:ty, |$p:ident| $body:expr) => {
        #[tauri::command]
        pub async fn $name(core: State<'_, Core>, $($arg: $ty),*) -> Result<$out, String> {
            sharing(core, move |$p| $body).await
        }
    };
}

playlist_command!(recent_additions() -> Vec<AdditionDto>, |p| Ok(p.recent_additions(12)));
playlist_command!(playlist(id: String) -> PlaylistDto, |p| p.get(&id));
playlist_command!(create_playlist(title: String) -> String, |p| p.create(&title));
playlist_command!(leave_playlist(id: String) -> (), |p| p.leave(&id));
playlist_command!(rename_playlist(id: String, title: String, description: String) -> (), |p| p
    .rename(&id, &title, &description));
playlist_command!(add_to_playlist(id: String, track: TrackDto) -> (), |p| p.add(&id, &track));
playlist_command!(remove_from_playlist(id: String, index: usize) -> (), |p| p.remove(&id, index));
playlist_command!(move_in_playlist(id: String, from: usize, to: usize) -> (), |p| p
    .move_track(&id, from, to));
playlist_command!(invite(id: String, role: String) -> String, |p| p.invite(&id, &role));
playlist_command!(join(link: String) -> String, |p| p.join(&link));
playlist_command!(set_role(id: String, user: String, role: String) -> (), |p| p
    .set_role(&id, &user, &role));
playlist_command!(set_playlist_cover(id: String, picture: Option<String>) -> (), |p| p
    .set_cover(&id, picture.as_deref()));
playlist_command!(set_playlist_visibility(id: String, visibility: String) -> (), |p| p
    .set_visibility(&id, &visibility));
playlist_command!(playlist_offers() -> Vec<OfferDto>, |p| Ok(p.offers()));
playlist_command!(accept_offer(id: String) -> String, |p| p.accept_offer(&id));
playlist_command!(decline_offer(id: String) -> (), |p| p.decline_offer(&id));
playlist_command!(playlist_activity(id: String) -> Vec<ActivityDto>, |p| p.changes(&id));
playlist_command!(undo_activity(id: String, activity: String) -> (), |p| p.undo(&id, &activity));
playlist_command!(diagnostics() -> Vec<(String, String)>, |p| Ok(p.diagnostics()));
playlist_command!(own_devices() -> Vec<OwnDeviceDto>, |p| Ok(p.own_devices()));
playlist_command!(sync_own_devices() -> usize, |p| Ok(p.sync_own_devices(true)));
playlist_command!(peers() -> Vec<PeerDto>, |p| Ok(p.peers()));

#[derive(Serialize)]
pub struct Preset {
    id: &'static str,
    gains_db: [f32; mixtape_audio::EQ_BANDS],
    preamp_db: f32,
}

#[tauri::command]
pub fn equalizer_presets() -> Vec<Preset> {
    mixtape_audio::EqPreset::ALL
        .into_iter()
        .map(|p| {
            let s = p.settings();
            Preset { id: p.id(), gains_db: s.gains_db, preamp_db: s.preamp_db }
        })
        .collect()
}

/// Saves the network settings as typed, then restarts sharing with them.
#[tauri::command]
pub async fn apply_network(
    core: State<'_, Core>,
    relays: String,
    dns: String,
    pseudo: String,
) -> Result<(), String> {
    let running = running(&core)?;
    blocking(move || {
        let network = mixtape_engine::network_from_input(&relays, &dns, &pseudo)?;
        let offline = running.desk.settings().network.offline;
        running
            .desk
            .update_settings(|s| s.network = NetworkSettings { offline, ..network })?;
        running.restart_sharing();
        Ok(())
    })
    .await
}

/// Saves what was typed for SoundCloud, then tries it: the number of tracks a search found,
/// or `None` when SoundCloud is now off.
#[tauri::command]
pub async fn set_soundcloud(
    core: State<'_, Core>,
    account: SoundCloudSettings,
    secret: String,
) -> Result<Option<usize>, String> {
    let running = running(&core)?;
    blocking(move || {
        // An empty field keeps the secret already in the system vault.
        if !secret.is_empty() {
            settings::store_secret(&secret)?;
        }
        let off = account.mode == SoundCloudMode::Off;
        running.desk.update_settings(|s| s.soundcloud = account)?;
        let services = Arc::new(Services::from_saved_session());
        *running.services.lock().unwrap_or_else(|e| e.into_inner()) = services.clone();
        if off { Ok(None) } else { services.try_soundcloud().map(Some) }
    })
    .await
}
