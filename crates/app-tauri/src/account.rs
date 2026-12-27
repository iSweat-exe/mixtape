//! Signing in to YouTube Music: Google's page in a web view of its own, whose cookies are
//! then kept. The interface never sees them, and the page cannot call the application.

use std::sync::Arc;

use mixtape_engine::{Services, save_youtube_session};
use tauri::State;

use crate::AppHandle;
use crate::core::{Core, Running};
use crate::data::blocking;

/// Keeps the session and opens the services again with it.
fn keep(
    running: &Running,
    header: &str,
) -> Result<(), String> {
    save_youtube_session(header)?;
    let mut services = running.services.lock().unwrap_or_else(|e| e.into_inner());
    *services = Arc::new(Services::from_saved_session());
    Ok(())
}

/// Opens the sign-in page. `false` when the user closed it without signing in.
#[tauri::command]
pub async fn sign_in_youtube(
    app: AppHandle,
    core: State<'_, Core>,
    title: String,
) -> Result<bool, String> {
    let running = core.get()?.clone();
    blocking(move || match window::cookies(&app, &title)? {
        Some(header) => keep(&running, &header).map(|()| true),
        None => Ok(false),
    })
    .await
}

/// The other way in: the `Cookie` header copied from a browser already signed in.
#[tauri::command]
pub async fn youtube_cookies(
    core: State<'_, Core>,
    header: String,
) -> Result<(), String> {
    let running = core.get()?.clone();
    blocking(move || keep(&running, &header)).await
}

#[cfg(mobile)]
mod window {
    use crate::AppHandle;
    use mixtape_engine::{YOUTUBE_MUSIC_URL, YOUTUBE_SIGN_IN_URL};

    /// Phones have one window: the plugin lays a web view over it.
    pub fn cookies(
        app: &AppHandle,
        _title: &str,
    ) -> Result<Option<String>, String> {
        tauri_plugin_media_controls::sign_in(app, YOUTUBE_SIGN_IN_URL, YOUTUBE_MUSIC_URL)
    }
}

#[cfg(desktop)]
mod window {
    use std::thread;
    use std::time::Duration;

    use mixtape_engine::{YOUTUBE_MUSIC_URL, YOUTUBE_SIGN_IN_URL, is_youtube_session};
    use tauri::{Manager, Url, WebviewUrl, WebviewWindowBuilder};

    use crate::{AppHandle, WebviewWindow};

    const LABEL: &str = "google-sign-in";
    const POLL: Duration = Duration::from_millis(500);

    /// Not to be called on the main thread: reading cookies would then never answer.
    pub fn cookies(
        app: &AppHandle,
        title: &str,
    ) -> Result<Option<String>, String> {
        if app.get_webview_window(LABEL).is_some() {
            return Err("the sign-in window is already open".into());
        }
        let start = Url::parse(YOUTUBE_SIGN_IN_URL).map_err(|e| e.to_string())?;
        // A browser profile of its own, removed afterwards: only the keystore remembers.
        // Other users of the computer can neither read it nor prepare it.
        let profile = tempfile::Builder::new()
            .prefix("mixtape-login-")
            .tempdir()
            .map_err(|e| e.to_string())?;
        let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::External(start))
            .title(title)
            .inner_size(480.0, 720.0)
            .data_directory(profile.path().to_path_buf())
            .build()
            .map_err(|e| e.to_string())?;
        let found = wait(app, &window);
        // Already gone when the user closed it.
        let _ = window.destroy();
        // Best effort: the web view may still hold a few files.
        let _ = profile.close();
        found
    }

    fn wait(
        app: &AppHandle,
        window: &WebviewWindow,
    ) -> Result<Option<String>, String> {
        let music = Url::parse(YOUTUBE_MUSIC_URL).map_err(|e| e.to_string())?;
        loop {
            thread::sleep(POLL);
            if app.get_webview_window(LABEL).is_none() {
                return Ok(None);
            }
            if !window.url().is_ok_and(|url| url.host_str() == music.host_str()) {
                continue;
            }
            let header = window
                .cookies_for_url(music.clone())
                .map_err(|e| e.to_string())?
                .iter()
                .map(|c| format!("{}={}", c.name(), c.value()))
                .collect::<Vec<_>>()
                .join("; ");
            if is_youtube_session(&header) {
                return Ok(Some(header));
            }
        }
    }
}
