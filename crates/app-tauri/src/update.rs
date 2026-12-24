//! Says when a newer version was published, and opens its page.

use mixtape_engine::{COMPUTER_TAG, NewVersion, PHONE_TAG};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::data::blocking;

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<NewVersion>, String> {
    let current = app.package_info().version.to_string();
    let prefix = if cfg!(mobile) { PHONE_TAG } else { COMPUTER_TAG };
    blocking(move || mixtape_engine::check_update(&current, prefix)).await
}

/// Only pages of the project: the interface cannot have any address opened.
#[tauri::command]
pub fn open_release(
    app: AppHandle,
    url: String,
) -> Result<(), String> {
    if !url.starts_with("https://github.com/iSweat-exe/mixtape/") {
        return Err("not a page of the project".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}
