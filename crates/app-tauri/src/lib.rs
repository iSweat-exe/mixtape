//! Entry point shared by desktop and phones: a window showing `ui/`, and the commands it
//! calls. The behaviour is in `mixtape-engine`; this crate only connects the two.
//!
//! Tauri commands receive their arguments by value.
#![allow(clippy::needless_pass_by_value)]

mod account;
mod commands;
mod core;
mod data;
mod dropped;
mod import;
mod integrations;
mod lastfm;
mod listen;
// Only phones use it; the tests run it anywhere.
#[cfg(any(mobile, test))]
mod media;
#[cfg(desktop)]
mod mini;
mod pairing;
mod profile;
#[cfg(mobile)]
mod script;
mod spotify;
#[cfg(desktop)]
mod system;
#[cfg(test)]
mod tests;
mod update;

use tauri::Manager;

pub use tauri::Error;

/// What draws the windows. The tests put Tauri's pretend one in its place, and call the same
/// commands without a screen.
#[cfg(not(test))]
type Runtime = tauri::Wry;
#[cfg(test)]
type Runtime = tauri::test::MockRuntime;

type AppHandle = tauri::AppHandle<Runtime>;
#[cfg(desktop)]
type WebviewWindow = tauri::WebviewWindow<Runtime>;

#[cfg(desktop)]
pub use mixtape_provider_spotify::{
    LOGIN_ARG as SPOTIFY_LOGIN_ARG, run_login_child as spotify_login_process,
};

#[cfg(mobile)]
#[tauri::mobile_entry_point]
fn mobile_start() {
    // Nothing to report an error to: the system shows the application as closed.
    let _ = run();
}

pub fn run() -> Result<(), Error> {
    application(tauri::Builder::new()).run(tauri::generate_context!())
}

/// Before the interface sends its first command.
#[cfg_attr(desktop, allow(clippy::unnecessary_wraps, reason = "phones can fail"))]
fn set_up(app: &AppHandle) -> Result<(), Error> {
    #[cfg(mobile)]
    {
        app.plugin(tauri_plugin_barcode_scanner::init())?;
        mixtape_core::layout::set_base_dir(app.path().app_data_dir()?);
        // Before any profile is opened: playback may start with it.
        mixtape_engine::set_script_runner(std::sync::Arc::new(script::Page(app.clone())));
    }
    // Set once: there is one application in a process.
    let _ = core::APP.set(app.clone());
    app.manage(core::Core::default());
    Ok(())
}

/// Plugins and commands of the application.
#[allow(clippy::too_many_lines, reason = "the list of the commands")]
fn application(builder: tauri::Builder<Runtime>) -> tauri::Builder<Runtime> {
    builder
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
        // The mini player goes with the main window: alone, it would keep the application open.
        .on_window_event(|window, event| {
            #[cfg(desktop)]
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                mini::close(window.app_handle());
            }
            #[cfg(mobile)]
            let _ = (window, event);
        })
        .setup(|app| Ok(set_up(app.handle())?))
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
            update::install_update,
            update::open_release,
            data::set_soundcloud,
            data::likes,
            data::toggle_like,
            data::podcasts,
            data::episodes,
            data::toggle_podcast,
            data::podcast,
            data::podcast_more,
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
            dropped::open_dropped,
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
            data::set_playlist_cover,
            data::set_playlist_visibility,
            data::playlist_offers,
            data::accept_offer,
            data::decline_offer,
            data::playlist_activity,
            data::undo_activity,
            data::diagnostics,
            data::peers,
            data::own_devices,
            data::sync_own_devices,
            data::equalizer_presets,
            data::apply_network,
            pairing::pairing_start,
            pairing::pairing_state,
            pairing::pairing_answer,
            pairing::pairing_stop,
            pairing::pairing_receive,
            profile::export_profile,
            profile::import_profile,
            profile::remove_profile,
            profile::cloud_folders,
            profile::backup_now,
            profile::background_file,
            profile::photo,
            profile::member_photos,
            profile::set_photo,
            profile::remove_photo,
            profile::open_source,
            integrations::notify,
            integrations::discord_available,
            integrations::discord_presence,
            spotify::spotify_status,
            spotify::spotify_sign_in,
            spotify::spotify_cancel_sign_in,
            spotify::spotify_sign_out,
            spotify::spotify_library,
            spotify::spotify_playlist,
            import::import_state,
            import::import_export,
            import::import_link,
            import::import_select,
            import::import_start,
            import::import_choose,
            import::import_confirm,
            import::import_skip,
            import::import_search,
            import::import_finish,
            import::import_reset,
            listen::listen_state,
            listen::listen_start,
            listen::listen_join,
            listen::listen_accept,
            listen::listen_decline,
            listen::listen_leave,
            listen::listen_link,
            listen::listen_set_shared,
            listen::listen_transfer,
            listen::listen_group_radio,
            listen::listen_vote,
            lastfm::lastfm_status,
            lastfm::lastfm_connect,
            lastfm::lastfm_disconnect,
            #[cfg(desktop)]
            system::apply_system,
            #[cfg(desktop)]
            mini::toggle_mini,
            #[cfg(desktop)]
            mini::resize_mini,
            #[cfg(desktop)]
            mini::show_main,
        ])
}
