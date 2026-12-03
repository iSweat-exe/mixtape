//! Design system de Mixtape, construit sur GPUI.
//!
//! C'est le seul crate qui dépend de GPUI : le binaire passe par [`gpui`], réexporté
//! ici, pour qu'une mise à jour de GPUI reste un travail localisé. Les composants ne
//! lisent que le thème courant ([`ActiveTheme`]) et n'affichent que du texte traduit.

// L'alias `gpui` permet aux macros de GPUI (`#[derive(IntoElement)]`…) de résoudre
// leurs chemins à travers gpui-kit, et sert de réexport pour le binaire.
pub extern crate gpui_kit as gpui;

pub mod components;
mod foundation;
mod render;

use foundation::color;
pub use foundation::{assets, fonts, i18n, icons, theme};
/// Mouvement partagé (courbes, entrées, durées), réexporté pour l'app.
pub use mixtape_motion as motion;
pub use render::{backdrop, chrome, glow};

gpui::actions!(
    mixtape,
    [
        /// Focus sur l'élément interactif suivant (Tab).
        FocusNext,
        /// Focus sur l'élément interactif précédent (Maj+Tab).
        FocusPrevious,
    ]
);

use std::path::PathBuf;

pub use assets::{Assets, IconName};
pub use color::ToHsla;
pub use gpui_kit::base::input::{InputEvent, InputState};
pub use mixtape_theme::ThemeChoice;
pub use theme::ActiveTheme;

/// Réglages de démarrage du design system.
#[derive(Debug, Clone, Default)]
pub struct InitOptions {
    /// Dossier des thèmes de l'utilisateur, observé pour le rechargement à chaud.
    pub user_themes_dir: Option<PathBuf>,
    /// Dossier de polices supplémentaires (Inter et JetBrains Mono sont embarquées).
    pub fonts_dir: Option<PathBuf>,
    pub theme: ThemeChoice,
}

/// Ce que l'initialisation a pu faire, pour l'afficher ou le journaliser.
#[derive(Debug, Clone, Default)]
pub struct InitReport {
    pub fonts_loaded: usize,
    pub fonts_error: Option<String>,
    pub watch_error: Option<String>,
}

/// Abonne une vue racine aux changements de thème et de langue, pour qu'elle se
/// redessine. Garder les abonnements renvoyés aussi longtemps que la vue.
pub fn observe_design<V: 'static>(cx: &mut gpui::Context<V>) -> [gpui::Subscription; 2] {
    [theme::observe(cx), i18n::observe(cx)]
}

/// Navigation au clavier (Tab, Maj+Tab) à brancher sur l'élément racine d'une fenêtre.
pub fn keyboard_navigation(root: gpui::Div) -> gpui::Div {
    use gpui::InteractiveElement;
    root.on_action(|_: &FocusNext, window, cx| window.focus_next(cx))
        .on_action(|_: &FocusPrevious, window, cx| window.focus_prev(cx))
}

/// Initialise polices et thème. À appeler une fois, avant d'ouvrir une fenêtre.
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
