//! Entry point shared by desktop and phones: a window showing `ui/`, and the commands it
//! calls. The behaviour is in `mixtape-engine`; this crate only connects the two.
//!
//! Tauri commands receive their arguments by value.
#![allow(clippy::needless_pass_by_value)]

mod account;
mod commands;
mod core;
mod data;
mod integrations;
// Only phones use it; the tests run it anywhere.
#[cfg(any(mobile, test))]
mod media;
mod profile;
mod update;

use tauri::Manager;

pub use tauri::Error;

#[cfg(mobile)]
#[tauri::mobile_entry_point]
fn mobile_start() {
    // Nothing to report an error to: the system shows the application as closed.
    let _ = run();
}

pub fn run() -> Result<(), Error> {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        // What the lock screen and headsets ask for reaches the player here.
        .plugin(tauri_plugin_media_controls::init(|app, command| {
            #[cfg(mobile)]
            media::obey(app, command);
            #[cfg(desktop)]
            let _ = (app, command);
        }))
        .setup(|app| {
            #[cfg(mobile)]
            mixtape_core::layout::set_base_dir(app.path().app_data_dir()?);
            let _ = core::APP.set(app.handle().clone());
            app.manage(core::Core::default());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            data::boot,
            data::open_profile,
            data::add_profile,
            data::rename_profile,
            data::switch_profile,
            commands::snapshot,
            commands::spectrum,
            commands::play_list,
            commands::enqueue,
            commands::play_next,
            commands::move_track,
            commands::clear_upcoming,
            commands::jump,
            commands::remove,
            commands::skip_next,
            commands::skip_previous,
            commands::toggle,
            commands::seek,
            commands::set_volume,
            commands::toggle_shuffle,
            commands::cycle_repeat,
            commands::choose,
            data::search,
            data::home,
            data::artist,
            data::album,
            data::account_library,
            data::artist_photo,
            data::sign_out,
            account::sign_in_youtube,
            account::youtube_cookies,
            update::check_update,
            update::open_release,
            data::set_soundcloud,
            data::likes,
            data::toggle_like,
            data::history,
            data::clear_history,
            data::settings,
            data::set_settings,
            data::outputs,
            data::playback_tools,
            data::install_playback_tools,
            data::lyrics,
            data::artwork_sample,
            data::about,
            data::local_files,
            data::playlists,
            data::playlist,
            data::recent_additions,
            data::create_playlist,
            data::leave_playlist,
            data::rename_playlist,
            data::add_to_playlist,
            data::remove_from_playlist,
            data::move_in_playlist,
            data::invite,
            data::join,
            data::set_role,
            data::diagnostics,
            data::equalizer_presets,
            data::apply_network,
            profile::export_profile,
            profile::import_profile,
            profile::remove_profile,
            profile::cloud_folders,
            profile::backup_now,
            profile::background_file,
            profile::photo,
            profile::set_photo,
            profile::remove_photo,
            profile::open_source,
            integrations::notify,
            integrations::discord_available,
            integrations::discord_presence,
        ])
        .run(tauri::generate_context!())
}
