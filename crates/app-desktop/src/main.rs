// Release : application graphique, sans fenêtre de console (les logs vont dans
// un fichier, voir `logging`). En développement, la console reste ouverte et
// affiche les logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Point d'entrée du bureau. L'application elle-même vit dans `mixtape-app` ;
//! ici, seulement ce qui n'existe que sur un poste : la ligne de commande, le
//! journal sur disque et les sous-processus de connexion.

mod logging;

use std::path::PathBuf;

use mixtape_app::launch::{self, Launch};
use mixtape_ui::gpui::{self};
use mixtape_ui::{Assets, InitOptions};

fn main() {
    // Sous-processus de connexion Google : sa propre fenêtre (webview du système),
    // puis les cookies sur la sortie standard. Voir `mixtape_provider_ytmusic::login`.
    if std::env::args().any(|a| a == "--ytmusic-login") {
        let title = std::env::args()
            .skip_while(|a| a != "--title")
            .nth(1)
            .unwrap_or_else(|| "Mixtape".into());
        if let Some(cookies) = mixtape_provider_ytmusic::login::run_login_window(&title) {
            // Sortie lue par le processus parent : ce n'est pas un log.
            #[allow(clippy::print_stdout)]
            {
                println!("{}{}", mixtape_provider_ytmusic::login::OUTPUT_PREFIX, cookies.0);
            }
        }
        return;
    }
    // Sous-processus de connexion de librespot (Spotify non officiel) : il peut
    // arrêter le processus pour un compte gratuit, d'où son isolement.
    if std::env::args().any(|a| a == mixtape_provider_spotify::LOGIN_ARG) {
        mixtape_provider_spotify::run_login_child();
        return;
    }
    logging::init();
    let launch = Launch {
        // `mixtape --atelier` ouvre l'atelier des composants au lieu de l'application.
        atelier: std::env::args().any(|a| a == "--atelier"),
        // Lien d'invitation ouvert par le système (schéma `mixtape://join/…`).
        invite: std::env::args().skip(1).find(|a| launch::is_invite_link(a)),
        // Les autres arguments sont des fichiers ou dossiers à lire (« Ouvrir avec »).
        files: std::env::args()
            .skip(1)
            .filter(|a| !a.starts_with("--") && !launch::is_invite_link(a))
            .map(PathBuf::from)
            .collect(),
    };
    let user_themes_dir = mixtape_core::layout::themes_dir();

    gpui::application().with_assets(Assets).run(move |cx| {
        gpui::init(cx);
        let report = mixtape_ui::init(
            InitOptions { user_themes_dir, fonts_dir: None, theme: Default::default() },
            cx,
        );
        if let Some(e) = report.fonts_error.as_ref().or(report.watch_error.as_ref()) {
            tracing::warn!("{e}");
        }

        if let Err(e) = launch::open_window(launch.clone(), cx) {
            tracing::error!("impossible d'ouvrir la fenêtre : {e}");
            cx.quit();
            return;
        }

        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
    });
}
