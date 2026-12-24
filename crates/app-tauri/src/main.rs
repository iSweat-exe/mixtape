// No console window next to the application on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> Result<(), mixtape_app_tauri_lib::Error> {
    // librespot's sign-in runs in a process of its own: it exits on free accounts.
    #[cfg(desktop)]
    if std::env::args().any(|a| a == mixtape_app_tauri_lib::SPOTIFY_LOGIN_ARG) {
        mixtape_app_tauri_lib::spotify_login_process();
        return Ok(());
    }
    mixtape_app_tauri_lib::run()
}
