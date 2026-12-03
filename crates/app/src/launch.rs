//! Opens the application window or the workshop window.
//!
//! Shared by the desktop binary and, later, the web entry point: each prepares its
//! GPUI context (themes, fonts, platform), then calls here.

use std::path::PathBuf;

use mixtape_ui::chrome;
use mixtape_ui::gpui::{self, App, AppContext, Bounds, WindowBounds, px, size};
use mixtape_ui::i18n::t;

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
}

pub fn is_invite_link(arg: &str) -> bool {
    shell::is_invite_link(arg)
}

/// Opens the main window. The error is a message ready to log.
pub fn open_window(
    launch: Launch,
    cx: &mut App,
) -> Result<(), String> {
    let mut options = chrome::window_options(t!("app-name"));
    options.window_bounds =
        Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1440.0), px(900.0)), cx)));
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
