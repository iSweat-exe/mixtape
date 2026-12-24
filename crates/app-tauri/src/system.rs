//! The computer's own controls: media keys and the system's now-playing panel, the
//! notification-area icon, and shortcuts that work from other windows. Everything here is
//! created and used on the main thread, as the systems require.

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use mixtape_desktop::system::media::Media;
use mixtape_desktop::system::shortcuts::Shortcuts;
use mixtape_desktop::system::{Command, NowPlaying, PlaybackState};
use mixtape_engine::{Ask, Snapshot};
use mixtape_userdata::settings::SystemSettings;
use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::core::Core;

const TRAY: &str = "main";

/// Text of the tray menu, translated by the interface.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrayLabels {
    show: String,
    play_pause: String,
    next: String,
    previous: String,
    quit: String,
}

/// What the system refused, for the settings screen to say.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemFailures {
    media_keys: Option<String>,
    tray_icon: Option<String>,
    global_shortcuts: Option<String>,
}

#[derive(Default)]
struct Controls {
    media: Option<(Media, Receiver<Command>)>,
    shortcuts: Option<Shortcuts>,
}

thread_local! {
    static CONTROLS: RefCell<Controls> = RefCell::default();
}

/// Set once something needs a look at every tick.
static ACTIVE: AtomicBool = AtomicBool::new(false);

pub(crate) fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        // Fails only when the window is closing.
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Does what was asked from outside the window.
fn obey(
    app: &AppHandle,
    command: Command,
) {
    let ask = match command {
        Command::PlayPause => Ask::Toggle,
        Command::Play => Ask::Play,
        Command::Pause | Command::Stop => Ask::Pause,
        Command::Next => Ask::Next,
        Command::Previous => Ask::Previous,
        Command::Show => return show_window(app),
        Command::Quit => return app.exit(0),
    };
    if let Ok(running) = app.state::<Core>().get().cloned() {
        // Off the main thread: it must not wait for the player.
        std::thread::spawn(move || running.control(ask));
    }
}

#[cfg(windows)]
fn window_handle(app: &AppHandle) -> Option<*mut std::ffi::c_void> {
    let handle = app.get_webview_window("main")?.hwnd().ok()?;
    Some(handle.0.cast())
}

#[cfg(not(windows))]
fn window_handle(_app: &AppHandle) -> Option<*mut std::ffi::c_void> {
    None
}

fn tray(
    app: &AppHandle,
    labels: &TrayLabels,
) -> tauri::Result<()> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let show = item("show", &labels.show)?;
    let play = item("play", &labels.play_pause)?;
    let next = item("next", &labels.next)?;
    let previous = item("previous", &labels.previous)?;
    let quit = item("quit", &labels.quit)?;
    let menu = Menu::with_items(
        app,
        &[
            &show,
            &PredefinedMenuItem::separator(app)?,
            &play,
            &next,
            &previous,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;
    // Already there: only its language may have changed.
    if let Some(icon) = app.tray_by_id(TRAY) {
        return icon.set_menu(Some(menu));
    }
    let mut builder = TrayIconBuilder::with_id(TRAY)
        .tooltip("Mixtape")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let command = match event.id().as_ref() {
                "show" => Command::Show,
                "play" => Command::PlayPause,
                "next" => Command::Next,
                "previous" => Command::Previous,
                "quit" => Command::Quit,
                _ => return,
            };
            obey(app, command);
        })
        .on_tray_icon_event(|icon, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(icon.app_handle());
            }
        });
    if let Some(image) = app.default_window_icon() {
        builder = builder.icon(image.clone());
    }
    builder.build(app).map(|_| ())
}

/// On the main thread.
fn apply(
    app: &AppHandle,
    wanted: &SystemSettings,
    labels: &TrayLabels,
) -> SystemFailures {
    let mut failures = SystemFailures::default();
    CONTROLS.with_borrow_mut(|controls| {
        if !wanted.media_keys {
            controls.media = None;
        } else if controls.media.is_none() {
            let (sender, receiver) = channel();
            match Media::start(window_handle(app), sender) {
                Ok(media) => controls.media = Some((media, receiver)),
                Err(e) => failures.media_keys = Some(e),
            }
        }
        if !wanted.global_shortcuts {
            controls.shortcuts = None;
        } else if controls.shortcuts.is_none() {
            match Shortcuts::start() {
                Ok(shortcuts) => controls.shortcuts = Some(shortcuts),
                Err(e) => failures.global_shortcuts = Some(e),
            }
        }
        ACTIVE.store(controls.media.is_some() || controls.shortcuts.is_some(), Ordering::Relaxed);
    });
    if wanted.tray_icon {
        failures.tray_icon = tray(app, labels).err().map(|e| e.to_string());
    } else {
        app.remove_tray_by_id(TRAY);
    }
    failures
}

/// Applies the settings. Called at launch, when they change and when the language does.
#[tauri::command]
pub async fn apply_system(
    app: AppHandle,
    wanted: SystemSettings,
    labels: TrayLabels,
) -> Result<SystemFailures, String> {
    let (sender, receiver) = channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = sender.send(apply(&handle, &wanted, &labels));
    })
    .map_err(|e| e.to_string())?;
    crate::data::blocking(move || receiver.recv().map_err(|e| e.to_string())).await
}

fn now_playing(state: &Snapshot) -> (NowPlaying, PlaybackState) {
    let Some(track) = state.current.and_then(|i| state.queue.get(i)) else {
        return (NowPlaying::default(), PlaybackState::Stopped);
    };
    let position = Some(Duration::from_millis(state.position_ms));
    let playback = if state.playing {
        PlaybackState::Playing(position)
    } else {
        PlaybackState::Paused(position)
    };
    let shown = NowPlaying {
        title: track.title.clone(),
        artist: track.artist.clone(),
        album: None,
        cover_url: track.artwork_url.clone().filter(|u| u.starts_with("https://")),
        duration: state.duration_ms.map(Duration::from_millis),
    };
    (shown, playback)
}

/// Called at every tick: tells the system what plays, and reads what it asks for.
pub fn follow(
    app: &AppHandle,
    state: Snapshot,
) {
    if !ACTIVE.load(Ordering::Relaxed) {
        return;
    }
    let handle = app.clone();
    // Fails only when the application is closing.
    let _ = app.run_on_main_thread(move || {
        let mut commands = Vec::new();
        CONTROLS.with_borrow_mut(|controls| {
            if let Some((media, receiver)) = &mut controls.media {
                let (track, playback) = now_playing(&state);
                media.update(&track, playback);
                commands.extend(receiver.try_iter());
            }
            if let Some(shortcuts) = &controls.shortcuts {
                commands.extend(shortcuts.poll());
            }
        });
        for command in commands {
            obey(&handle, command);
        }
    });
}
