//! Thème courant comme état global GPUI, avec rechargement à chaud.

use std::path::PathBuf;
use std::sync::Arc;

use futures::StreamExt;
use futures::channel::mpsc;
use gpui::{App, Context, Global, Subscription, WindowAppearance};
use mixtape_theme::{Appearance, Theme, ThemeChoice, ThemeManager, ThemeWatcher};

#[derive(Debug)]
struct ThemeState {
    manager: ThemeManager,
    _watcher: Option<ThemeWatcher>,
}

impl Global for ThemeState {}

/// Accès au thème courant depuis n'importe quel contexte GPUI.
pub trait ActiveTheme {
    fn theme(&self) -> Arc<Theme>;
}

impl ActiveTheme for App {
    fn theme(&self) -> Arc<Theme> {
        self.global::<ThemeState>().manager.current()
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

    cx.set_global(ThemeState {
        manager,
        _watcher: watcher,
    });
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
    cx.global_mut::<ThemeState>().manager.reload();
    cx.refresh_windows();
}

pub fn set_choice(choice: ThemeChoice, cx: &mut App) {
    cx.global_mut::<ThemeState>().manager.set_choice(choice);
    cx.refresh_windows();
}

/// À appeler quand le système passe du clair au sombre (ou l'inverse).
pub fn set_appearance(appearance: Appearance, cx: &mut App) {
    if cx
        .global_mut::<ThemeState>()
        .manager
        .set_appearance(appearance)
    {
        cx.refresh_windows();
    }
}
