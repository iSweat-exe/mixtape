// No console window next to the application on Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> Result<(), mixtape_app_tauri_lib::Error> {
    mixtape_app_tauri_lib::run()
}
