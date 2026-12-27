//! Updates. A released computer build downloads the newer version by itself, checks its
//! SHA-256 against the update feed, and installs it when asked. Phones, and builds without a
//! feed, only say that a newer version was published and open its page.

use serde::Serialize;
use tauri_plugin_opener::OpenerExt;

use crate::AppHandle;
use crate::data::blocking;

const PROJECT: &str = "https://github.com/iSweat-exe/mixtape/";

#[derive(Serialize)]
pub struct Update {
    version: String,
    /// The page of the release.
    url: String,
    /// Downloaded and verified: restarting installs it.
    ready: bool,
}

#[cfg(desktop)]
mod desktop {
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    pub use mixtape_desktop::update::feed_url as feed;
    use mixtape_desktop::update::{Progress, Release, check, download};

    use super::{PROJECT, Update};

    static DOWNLOADED: Mutex<Option<PathBuf>> = Mutex::new(None);

    fn fetch(release: &Release) -> Result<(), String> {
        let path = download(release, Arc::new(Progress::default()))?;
        *DOWNLOADED.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
        Ok(())
    }

    pub fn latest(feed: &str) -> Result<Option<Update>, String> {
        let Some(release) = check(feed)? else {
            return Ok(None);
        };
        Ok(Some(Update {
            url: format!("{PROJECT}releases/tag/v{}", release.version),
            // A failed download still leaves the page to get it from.
            ready: fetch(&release).is_ok(),
            version: release.version,
        }))
    }

    pub fn downloaded() -> Option<PathBuf> {
        DOWNLOADED.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<Update>, String> {
    let current = app.package_info().version.to_string();
    blocking(move || {
        #[cfg(desktop)]
        if let Some(feed) = desktop::feed() {
            return desktop::latest(feed);
        }
        Ok(mixtape_engine::check_update(&current)?.map(|new| Update {
            version: new.version,
            url: new.url,
            ready: false,
        }))
    })
    .await
}

/// Runs the downloaded installer and closes the application.
#[tauri::command]
pub fn install_update(app: AppHandle) -> Result<(), String> {
    #[cfg(desktop)]
    {
        let path = desktop::downloaded().ok_or("no update was downloaded")?;
        // The NSIS installer of Tauri: unattended, then starts the application again.
        #[cfg(windows)]
        std::process::Command::new(path)
            .args(["/P", "/R"])
            .spawn()
            .map_err(|e| e.to_string())?;
        #[cfg(not(windows))]
        mixtape_desktop::update::install(&path)?;
        app.exit(0);
        Ok(())
    }
    #[cfg(mobile)]
    {
        let _ = app;
        Err("phones are updated by installing the new package".to_owned())
    }
}

/// Only pages of the project: the interface cannot have any address opened.
#[tauri::command]
pub fn open_release(
    app: AppHandle,
    url: String,
) -> Result<(), String> {
    if !url.starts_with(PROJECT) {
        return Err("not a page of the project".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| e.to_string())
}

#[cfg(all(test, desktop))]
mod tests {
    use super::desktop;

    #[test]
    fn a_feed_that_cannot_be_read_offers_nothing() {
        // Nobody listens on this port.
        assert!(desktop::latest("http://127.0.0.1:1/update.signed.json").is_err());
        assert_eq!(desktop::downloaded(), None);
    }
}
