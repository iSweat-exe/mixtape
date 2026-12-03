//! Current theme as GPUI global state, with hot reloading.

use std::path::PathBuf;
use std::sync::Arc;

use futures::StreamExt;
use futures::channel::mpsc;
use gpui::{App, Context, Global, Subscription, WindowAppearance};
use mixtape_theme::{Appearance, Color, Theme, ThemeChoice, ThemeManager, ThemeWatcher};

#[derive(Debug)]
struct ThemeState {
    manager: ThemeManager,
    _watcher: Option<ThemeWatcher>,
    /// Imposed accent (taken from the cover art): (accent, text placed on it).
    accent: Option<(Color, Color)>,
    /// Manager's theme with the imposed accent, recomputed on each change.
    effective: Arc<Theme>,
}

impl ThemeState {
    fn refresh(&mut self) {
        let base = self.manager.current();
        self.effective = match self.accent {
            None => base,
            Some((accent, on_accent)) => {
                let mut t = (*base).clone();
                t.colors.accent = accent;
                t.colors.on_accent = on_accent;
                t.colors.focus_ring = accent.mix(Color::WHITE, 0.25);
                t.colors.now_playing = accent.mix(Color::WHITE, 0.3);
                Arc::new(t)
            }
        };
    }
}

impl Global for ThemeState {}

/// Access to the current theme from any GPUI context.
pub trait ActiveTheme {
    fn theme(&self) -> Arc<Theme>;
}

impl ActiveTheme for App {
    fn theme(&self) -> Arc<Theme> {
        Arc::clone(&self.global::<ThemeState>().effective)
    }
}

pub fn appearance_of(appearance: WindowAppearance) -> Appearance {
    match appearance {
        WindowAppearance::Light | WindowAppearance::VibrantLight => Appearance::Light,
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Appearance::Dark,
    }
}

/// Installs the theme and, if possible, watches the user directory. Returns the
/// watch error, if any (the theme still works).
pub(crate) fn init(
    user_dir: Option<PathBuf>,
    choice: ThemeChoice,
    cx: &mut App,
) -> Option<String> {
    let appearance = appearance_of(cx.window_appearance());
    let manager = ThemeManager::new(user_dir.clone(), choice, appearance);

    let mut watch_error = None;
    let watcher = user_dir.and_then(|dir| {
        // The watcher calls from its own thread; hop back onto the GPUI thread via a channel.
        let (tx, mut rx) = mpsc::unbounded::<()>();
        match ThemeWatcher::spawn(&dir, move || {
            let _ = tx.unbounded_send(());
        }) {
            Ok(watcher) => {
                cx.spawn(async move |cx| {
                    while rx.next().await.is_some() {
                        cx.update(reload);
                    }
                })
                .detach();
                Some(watcher)
            }
            Err(e) => {
                watch_error = Some(e.to_string());
                None
            }
        }
    });

    let effective = manager.current();
    cx.set_global(ThemeState { manager, _watcher: watcher, accent: None, effective });
    sync_base_theme(cx);
    watch_error
}

/// Redraws the view on each theme change (choice, appearance, file).
///
/// `refresh_windows()` is not enough: a GPUI view only re-renders when it is
/// notified. Each root view keeps the returned subscription.
pub fn observe<V: 'static>(cx: &mut Context<V>) -> Subscription {
    cx.observe_global::<ThemeState>(|_, cx| cx.notify())
}

/// Theme manager, for settings (list, errors, warnings).
pub fn manager(cx: &App) -> &ThemeManager {
    &cx.global::<ThemeState>().manager
}

/// Rereads the user's themes and redraws all windows.
pub fn reload(cx: &mut App) {
    let state = cx.global_mut::<ThemeState>();
    state.manager.reload();
    state.refresh();
    sync_base_theme(cx);
    cx.refresh_windows();
}

pub fn set_choice(
    choice: ThemeChoice,
    cx: &mut App,
) {
    let state = cx.global_mut::<ThemeState>();
    state.manager.set_choice(choice);
    state.refresh();
    sync_base_theme(cx);
    cx.refresh_windows();
}

/// Call when the system switches between light and dark (or back).
pub fn set_appearance(
    appearance: Appearance,
    cx: &mut App,
) {
    let state = cx.global_mut::<ThemeState>();
    if state.manager.set_appearance(appearance) {
        state.refresh();
        sync_base_theme(cx);
        cx.refresh_windows();
    }
}

/// Imposes an accent (taken from the cover art), or restores the theme's own with
/// `None`. Only redraws if the accent changes.
pub fn set_accent_override(
    accent: Option<(Color, Color)>,
    cx: &mut App,
) {
    let state = cx.global_mut::<ThemeState>();
    if state.accent == accent {
        return;
    }
    state.accent = accent;
    state.refresh();
    sync_base_theme(cx);
    cx.refresh_windows();
}

/// Theme of the manager, without the imposed accent (theme cards in settings).
pub fn base_theme(cx: &App) -> Arc<Theme> {
    cx.global::<ThemeState>().manager.current()
}

/// Copies the current theme onto gpui-base's, which draws the input field (text,
/// selection, cursor). Called on each theme change.
fn sync_base_theme(cx: &mut App) {
    use mixtape_theme::ThemeKind;

    use crate::ToHsla;

    let theme = cx.theme();
    let c = &theme.colors;
    let base = gpui_kit::base::Theme::global_mut(cx);
    base.appearance = match theme.kind {
        ThemeKind::Dark => gpui_kit::base::ThemeAppearance::Dark,
        ThemeKind::Light => gpui_kit::base::ThemeAppearance::Light,
    };
    let t = &mut base.tokens.colors;
    t.background = c.surface.hsla();
    t.foreground = c.text_primary.hsla();
    t.surface = c.surface_raised.hsla();
    t.surface_foreground = c.text_primary.hsla();
    t.primary = c.accent.hsla();
    t.primary_foreground = c.on_accent.hsla();
    t.accent = c.accent.hsla();
    t.accent_foreground = c.on_accent.hsla();
    t.muted = c.surface_raised.hsla();
    t.muted_foreground = c.text_secondary.hsla();
    t.destructive = c.danger.hsla();
    t.border = c.border.hsla();
    t.input = c.border.hsla();
    t.ring = c.focus_ring.hsla();
    t.selection = c.accent.alpha(0.32);
    base.tokens.typography.sans = theme.typography.font_ui.clone().into();
    base.tokens.typography.mono = theme.typography.font_mono.clone().into();
}
