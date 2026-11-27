//! Thème courant comme état global GPUI, avec rechargement à chaud.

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
    /// Accent imposé (tiré de la pochette) : (accent, texte posé dessus).
    accent: Option<(Color, Color)>,
    /// Thème du gestionnaire avec l'accent imposé, recalculé à chaque changement.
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

/// Accès au thème courant depuis n'importe quel contexte GPUI.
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

/// Installe le thème et, si possible, l'observation du dossier utilisateur.
/// Renvoie l'erreur d'observation éventuelle (le thème marche quand même).
pub(crate) fn init(user_dir: Option<PathBuf>, choice: ThemeChoice, cx: &mut App) -> Option<String> {
    let appearance = appearance_of(cx.window_appearance());
    let manager = ThemeManager::new(user_dir.clone(), choice, appearance);

    let mut watch_error = None;
    let watcher = user_dir.and_then(|dir| {
        // Le watcher appelle depuis son thread ; on repasse sur le thread GPUI par un canal.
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
    cx.set_global(ThemeState {
        manager,
        _watcher: watcher,
        accent: None,
        effective,
    });
    sync_base_theme(cx);
    watch_error
}

/// Redessine la vue à chaque changement de thème (choix, apparence, fichier).
///
/// `refresh_windows()` ne suffit pas : une vue GPUI ne refait son rendu que si elle
/// est signalée. Chaque vue racine garde l'abonnement renvoyé.
pub fn observe<V: 'static>(cx: &mut Context<V>) -> Subscription {
    cx.observe_global::<ThemeState>(|_, cx| cx.notify())
}

/// Gestionnaire de thèmes, pour les réglages (liste, erreurs, avertissements).
pub fn manager(cx: &App) -> &ThemeManager {
    &cx.global::<ThemeState>().manager
}

/// Relit les thèmes de l'utilisateur et redessine toutes les fenêtres.
pub fn reload(cx: &mut App) {
    let state = cx.global_mut::<ThemeState>();
    state.manager.reload();
    state.refresh();
    sync_base_theme(cx);
    cx.refresh_windows();
}

pub fn set_choice(choice: ThemeChoice, cx: &mut App) {
    let state = cx.global_mut::<ThemeState>();
    state.manager.set_choice(choice);
    state.refresh();
    sync_base_theme(cx);
    cx.refresh_windows();
}

/// À appeler quand le système passe du clair au sombre (ou l'inverse).
pub fn set_appearance(appearance: Appearance, cx: &mut App) {
    let state = cx.global_mut::<ThemeState>();
    if state.manager.set_appearance(appearance) {
        state.refresh();
        sync_base_theme(cx);
        cx.refresh_windows();
    }
}

/// Impose un accent (accent tiré de la pochette), ou rend celui du thème avec
/// `None`. Ne redessine que si l'accent change.
pub fn set_accent_override(accent: Option<(Color, Color)>, cx: &mut App) {
    let state = cx.global_mut::<ThemeState>();
    if state.accent == accent {
        return;
    }
    state.accent = accent;
    state.refresh();
    sync_base_theme(cx);
    cx.refresh_windows();
}

/// Accent imposé en ce moment, s'il y en a un.
pub fn accent_override(cx: &App) -> Option<(Color, Color)> {
    cx.global::<ThemeState>().accent
}

/// Thème du gestionnaire, sans l'accent imposé (cartes de thème des réglages).
pub fn base_theme(cx: &App) -> Arc<Theme> {
    cx.global::<ThemeState>().manager.current()
}

/// Reporte le thème courant sur celui de gpui-base, qui dessine le champ de saisie
/// (texte, sélection, curseur). Appelé à chaque changement de thème.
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
