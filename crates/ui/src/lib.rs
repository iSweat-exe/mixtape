//! Mixtape design system, built on GPUI.
//!
//! This is the only crate that depends on GPUI: the binary goes through [`gpui`],
//! re-exported here so that a GPUI upgrade stays a localized change. Components only
//! read the current theme ([`ActiveTheme`]) and only display translated text.

// The `gpui` alias lets GPUI macros (`#[derive(IntoElement)]`…) resolve their paths
// through gpui-kit, and doubles as the re-export for the binary.
pub extern crate gpui_kit as gpui;

pub mod components;
mod foundation;
mod render;

use foundation::color;
pub use foundation::{assets, fonts, i18n, icons, theme};
/// Shared motion (curves, entrances, durations), re-exported for the app.
pub use mixtape_motion as motion;
pub use render::{backdrop, chrome, glow, scrim};

gpui::actions!(
    mixtape,
    [
        /// Focus the next interactive element (Tab).
        FocusNext,
        /// Focus the previous interactive element (Shift+Tab).
        FocusPrevious,
    ]
);

use std::path::PathBuf;

pub use assets::{Assets, IconName};
pub use color::ToHsla;
pub use gpui_kit::base::input::{InputEvent, InputState};
pub use mixtape_theme::ThemeChoice;
pub use theme::ActiveTheme;

#[derive(Debug, Clone, Default)]
pub struct InitOptions {
    /// User themes directory, watched for hot reloading.
    pub user_themes_dir: Option<PathBuf>,
    /// Extra fonts directory (Inter and JetBrains Mono are embedded).
    pub fonts_dir: Option<PathBuf>,
    pub theme: ThemeChoice,
}

#[derive(Debug, Clone, Default)]
pub struct InitReport {
    pub fonts_loaded: usize,
    pub fonts_error: Option<String>,
    pub watch_error: Option<String>,
}

/// Subscribes a root view to theme and language changes so it redraws. Keep the
/// returned subscriptions alive as long as the view.
pub fn observe_design<V: 'static>(cx: &mut gpui::Context<V>) -> [gpui::Subscription; 2] {
    [theme::observe(cx), i18n::observe(cx)]
}

/// Keyboard navigation (Tab, Shift+Tab) to attach to a window's root element.
pub fn keyboard_navigation(root: gpui::Div) -> gpui::Div {
    use gpui::InteractiveElement;
    root.on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
        .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
}

/// Initializes fonts and theme. Call once, before opening a window.
pub fn init(
    options: InitOptions,
    cx: &mut gpui::App,
) -> InitReport {
    let mut report = InitReport::default();
    match fonts::load_embedded(cx) {
        Ok(n) => report.fonts_loaded = n,
        Err(e) => report.fonts_error = Some(e),
    }
    if let Some(dir) = &options.fonts_dir {
        match fonts::load_dir(dir, cx) {
            Ok(n) => report.fonts_loaded += n,
            Err(e) => report.fonts_error = Some(e),
        }
    }
    i18n::init(cx);
    cx.bind_keys([
        gpui::KeyBinding::new("tab", FocusNext, None),
        gpui::KeyBinding::new("shift-tab", FocusPrevious, None),
    ]);
    report.watch_error = theme::init(options.user_themes_dir, options.theme, cx);
    report
}
