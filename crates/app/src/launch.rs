//! Opens the application window or the workshop window.
//!
//! Shared by the desktop binary and, later, the web entry point: each prepares its
//! GPUI context (themes, fonts, platform), then calls here.

use std::path::PathBuf;
use std::rc::Rc;

use mixtape_core::layout;
use mixtape_ui::chrome;
use mixtape_ui::gpui::{self, App, AppContext, Bounds, WindowBounds, px, size};
use mixtape_ui::i18n::t;
use mixtape_userdata::profiles::Profiles;

use crate::profile_picker::ProfilePicker;
use crate::{shell, workshop};

/// What the application is asked to open at startup.
#[derive(Debug, Clone, Default)]
pub struct Launch {
    /// Files or folders to read ("Open with").
    pub files: Vec<PathBuf>,
    /// Invitation link (`mixtape://join/…`) opened by the system.
    pub invite: Option<String>,
    /// The component workshop instead of the application.
    pub workshop: bool,
    /// Profile to open without asking (`--profile <id>`).
    pub profile: Option<String>,
    /// Always show "Who is listening today?" (`--choose-profile`), even with a single profile.
    pub choose_profile: bool,
}

/// Launches the app again, asking who is listening: how "Switch profile" works. A profile's
/// data (settings, history, sessions, sharing node) is read once at launch, so switching
/// starts a fresh process rather than swapping everything under a running one.
pub fn relaunch_choosing_profile() -> std::io::Result<()> {
    std::process::Command::new(std::env::current_exe()?)
        .arg(CHOOSE_PROFILE_ARG)
        .spawn()
        .map(drop)
}

/// Command-line options handled by [`Launch`].
pub const CHOOSE_PROFILE_ARG: &str = "--choose-profile";
pub const PROFILE_ARG: &str = "--profile";

pub fn is_invite_link(arg: &str) -> bool {
    shell::is_invite_link(arg)
}

/// Opens the first window: the profile picker when several people share the device (or when
/// asked), otherwise the application itself. The error is a message ready to log.
pub fn open_window(
    launch: Launch,
    cx: &mut App,
) -> Result<(), String> {
    if launch.workshop {
        return open_app_window(launch, cx);
    }
    let profiles = Profiles::load();
    // `--profile <id>` skips the question, unless the picker was asked for.
    let chosen = launch
        .profile
        .clone()
        .filter(|id| profiles.get(id).is_some())
        .filter(|_| !launch.choose_profile);
    if let Some(id) = chosen {
        layout::set_active_profile(&id);
        return open_app_window(launch, cx);
    }
    if launch.choose_profile || profiles.needs_picker() {
        return open_picker_window(launch, profiles, cx);
    }
    // A single profile: no question, as before profiles existed.
    let id = profiles.list().first().map_or(layout::DEFAULT_PROFILE, |p| p.id.as_str());
    layout::set_active_profile(id);
    open_app_window(launch, cx)
}

fn window_options(cx: &App) -> gpui::WindowOptions {
    let mut options = chrome::window_options(t!("app-name"));
    options.window_bounds =
        Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1440.0), px(900.0)), cx)));
    options
}

/// The profile picker; choosing a profile opens the application and closes the picker.
fn open_picker_window(
    launch: Launch,
    profiles: Profiles,
    cx: &mut App,
) -> Result<(), String> {
    let mut options = window_options(cx);
    // The picker is a short question: smaller than the application.
    options.window_bounds =
        Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1000.0), px(700.0)), cx)));
    gpui::open_window(options, cx, move |window, cx| {
        let on_pick: crate::profile_picker::OnPick = Rc::new(move |id, window, cx| {
            layout::set_active_profile(id);
            // The new window opens before this one closes, so the app never has no window.
            match open_app_window(launch.clone(), cx) {
                Ok(()) => window.remove_window(),
                Err(e) => tracing::error!("could not open the window: {e}"),
            }
        });
        cx.new(|cx| ProfilePicker::new(profiles, on_pick, window, cx))
    })
    .map(|_| ())
    .map_err(|e| e.to_string())
}

/// Opens the application window (or the workshop) on the active profile.
fn open_app_window(
    launch: Launch,
    cx: &mut App,
) -> Result<(), String> {
    let options = window_options(cx);
    let opened = if launch.workshop {
        gpui::open_window(options, cx, |window, cx| {
            cx.new(|cx| workshop::Workshop::new(window, cx))
        })
        .map(|_| ())
    } else {
        let Launch { files, invite, .. } = launch;
        gpui::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut shell = shell::AppShell::new(window, cx);
                shell.add_paths(files.clone(), cx);
                if let Some(link) = invite.clone() {
                    shell.open_invite_link(link, cx);
                }
                shell
            })
        })
        .map(|_| ())
    };
    opened.map_err(|e| e.to_string())
}
