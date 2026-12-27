//! The mini player: a small window kept above the others, which drives the same player.

use tauri::{LogicalSize, Manager, WebviewUrl, WebviewWindowBuilder};

use crate::{AppHandle, WebviewWindow};

/// Label of the window; the interface draws the mini player in the window of this name.
pub const LABEL: &str = "mini";

const WIDTH: f64 = 380.0;
const COMPACT: f64 = 140.0;
const EXTENDED: f64 = 380.0;

fn open(app: &AppHandle) -> tauri::Result<()> {
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::default())
        .title("Mixtape")
        .inner_size(WIDTH, COMPACT)
        .resizable(false)
        .maximizable(false)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .build()
        .map(|_| ())
}

pub fn close(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(LABEL) {
        // Fails only when the window is already closing.
        let _ = window.destroy();
    }
}

/// Opens the mini player, or closes it. Asynchronous: creating a window from the main thread
/// blocks it on Windows.
#[tauri::command]
pub async fn toggle_mini(app: AppHandle) -> Result<(), String> {
    if app.get_webview_window(LABEL).is_some() {
        close(&app);
        return Ok(());
    }
    open(&app).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn resize_mini(
    window: WebviewWindow,
    extended: bool,
) -> Result<(), String> {
    let height = if extended { EXTENDED } else { COMPACT };
    window.set_size(LogicalSize::new(WIDTH, height)).map_err(|e| e.to_string())
}

/// Back to the main window.
#[tauri::command]
pub fn show_main(app: AppHandle) {
    crate::system::show_window(&app);
    close(&app);
}
