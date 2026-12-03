//! Ouvre la fenêtre de l'application ou celle de l'atelier.
//!
//! Partagé par le binaire du bureau et, plus tard, le point d'entrée web : chacun
//! prépare son contexte GPUI (thèmes, polices, plateforme), puis appelle ici.

use std::path::PathBuf;

use mixtape_ui::chrome;
use mixtape_ui::gpui::{self, App, AppContext, Bounds, WindowBounds, px, size};
use mixtape_ui::i18n::t;

use crate::{atelier, shell};

/// Ce qu'on demande à l'application d'ouvrir au démarrage.
#[derive(Debug, Clone, Default)]
pub struct Launch {
    /// Fichiers ou dossiers à lire (« Ouvrir avec »).
    pub files: Vec<PathBuf>,
    /// Lien d'invitation (`mixtape://join/…`) ouvert par le système.
    pub invite: Option<String>,
    /// L'atelier des composants au lieu de l'application.
    pub atelier: bool,
}

/// Un argument de la ligne de commande est-il un lien d'invitation ?
pub fn is_invite_link(arg: &str) -> bool {
    shell::is_invite_link(arg)
}

/// Ouvre la fenêtre principale. L'erreur est un message prêt à journaliser.
pub fn open_window(
    launch: Launch,
    cx: &mut App,
) -> Result<(), String> {
    let mut options = chrome::window_options(t!("app-name"));
    options.window_bounds =
        Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1440.0), px(900.0)), cx)));
    let opened = if launch.atelier {
        gpui::open_window(options, cx, |window, cx| {
            cx.new(|cx| atelier::Atelier::new(window, cx))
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
