//! The commands, called by their name with JSON as the interface does, on a pretend window.
//! Nothing leaves this computer: sharing works offline, and what needs a service is not asked.

mod accounts;
mod library;
mod playback;
mod service;
mod sharing;
mod shell;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use mixtape_core::layout;
use mixtape_platform::Platform;
use mixtape_share::{DnsChoice, RelayChoice};
use mixtape_userdata::settings::{AudioSettings, NetworkSettings, Settings};
use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{INVOKE_KEY, get_ipc_response, mock_builder, mock_context, noop_assets};
use tauri::webview::InvokeRequest;
use tauri::{Manager, WebviewWindowBuilder};

use crate::WebviewWindow;
use crate::core::{Core, Running};

/// The application with a profile open. One for all the tests: the folders and the profile are
/// those of the process.
pub(crate) struct Bench {
    pub(crate) window: WebviewWindow,
    folder: PathBuf,
}

/// The tests take turns: they share one application.
pub(crate) fn bench() -> MutexGuard<'static, Bench> {
    static BENCH: OnceLock<Mutex<Bench>> = OnceLock::new();
    BENCH
        .get_or_init(|| Mutex::new(start()))
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// A window of the application, before any profile is open.
fn window() -> WebviewWindow {
    let app = crate::application(mock_builder()).build(mock_context(noop_assets())).unwrap();
    // Tauri does it when the application runs, which this one never does.
    crate::set_up(app.handle()).unwrap();
    let window = WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
        .build()
        .unwrap();
    // Lives as long as the tests, like the application it stands for.
    Box::leak(Box::new(app));
    window
}

/// Keeps every file and secret away from those of the person running the tests.
fn isolate() -> PathBuf {
    static FOLDER: OnceLock<PathBuf> = OnceLock::new();
    FOLDER
        .get_or_init(|| {
            let exe = std::env::current_exe().unwrap();
            let folder = exe.with_file_name("app-tauri-tests");
            // Left by the run before.
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder).unwrap();
            assert!(mixtape_platform::install(Platform::in_memory()).is_ok());
            layout::set_base_dir(folder.clone());
            folder
        })
        .clone()
}

fn start() -> Bench {
    let folder = isolate();
    // The radio would ask the real service what to play next.
    let audio = AudioSettings { radio: false, ..AudioSettings::default() };
    let settings = Settings {
        audio,
        network: NetworkSettings {
            relay: RelayChoice::Disabled,
            dns: DnsChoice::Disabled,
            pseudo: "Zoe".to_owned(),
            offline: true,
        },
        ..Settings::default()
    };
    settings.save().unwrap();
    let bench = Bench { window: window(), folder };
    let boot = bench.ok("boot", json!({}));
    assert_eq!(boot["active"], "default", "the only profile opens by itself");
    assert_eq!(boot["first_run"], false);
    bench.until("sharing", |b| b.ok("playlists", json!({}))["state"] == "ready");
    bench
}

/// Sends one command, as the interface does.
fn call(
    window: &WebviewWindow,
    command: &str,
    arguments: Value,
) -> Result<Value, Value> {
    let page = if cfg!(windows) { "http://tauri.localhost" } else { "tauri://localhost" };
    let request = InvokeRequest {
        cmd: command.to_owned(),
        callback: CallbackFn(0),
        error: CallbackFn(1),
        url: page.parse().unwrap(),
        body: InvokeBody::Json(arguments),
        headers: tauri::http::HeaderMap::default(),
        invoke_key: INVOKE_KEY.to_owned(),
    };
    get_ipc_response(window, request).map(|body| body.deserialize().unwrap())
}

impl Bench {
    fn ok(
        &self,
        command: &str,
        arguments: Value,
    ) -> Value {
        match call(&self.window, command, arguments) {
            Ok(answer) => answer,
            Err(e) => panic!("{command} was refused: {e}"),
        }
    }

    /// Why a command was refused.
    fn refused(
        &self,
        command: &str,
        arguments: Value,
    ) -> String {
        match call(&self.window, command, arguments) {
            Ok(answer) => panic!("{command} was accepted: {answer}"),
            Err(e) => e.as_str().unwrap_or_default().to_owned(),
        }
    }

    fn running(&self) -> Running {
        self.window.state::<Core>().get().unwrap().clone()
    }

    /// Waits for what the application does on its own threads.
    fn until(
        &self,
        what: &str,
        done: impl Fn(&Self) -> bool,
    ) {
        let end = Instant::now() + Duration::from_secs(30);
        while !done(self) {
            assert!(Instant::now() < end, "still waiting for {what}");
            thread::sleep(Duration::from_millis(50));
        }
    }

    /// A minute of silence, as a WAV file.
    fn silence(
        &self,
        name: &str,
    ) -> PathBuf {
        const RATE: u32 = 8_000;
        let size = RATE * 60;
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + size).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16_u32.to_le_bytes());
        // PCM, one channel.
        wav.extend([1, 0, 1, 0]);
        wav.extend(RATE.to_le_bytes());
        wav.extend(RATE.to_le_bytes());
        // One byte per sample.
        wav.extend([1, 0, 8, 0]);
        wav.extend(b"data");
        wav.extend(size.to_le_bytes());
        wav.resize(wav.len() + size as usize, 128);
        self.file(name, &wav)
    }

    fn file(
        &self,
        name: &str,
        content: &[u8],
    ) -> PathBuf {
        let path = self.folder.join(name);
        std::fs::write(&path, content).unwrap();
        path
    }
}

fn track(id: &str) -> Value {
    json!({ "provider": "ytmusic", "id": id, "title": id, "artist": "Artist" })
}

fn text(path: &Path) -> String {
    path.display().to_string()
}
