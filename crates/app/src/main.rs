// Release : application graphique, sans fenêtre de console (les logs vont dans
// un fichier, voir `logging`). En développement, la console reste ouverte et
// affiche les logs.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![allow(
    clippy::too_many_lines,
    reason = "le rendu GPUI est une suite déclarative d'éléments : la longueur d'une vue ne mesure pas sa complexité"
)]

mod data;
mod dev;
mod services;
mod shell;
mod views;

use data::{artwork, avatars, demo, library, likes, resume, settings};
use dev::{atelier, atelier_gallery};
use services::{discord, logging, lyrics, notify, providers, update};
use views::{dialogs, fullscreen};

use std::path::PathBuf;

use mixtape_ui::gpui::{self, AppContext, Bounds, WindowBounds, px, size};
use mixtape_ui::i18n::t;
use mixtape_ui::{Assets, InitOptions, chrome};

fn main() {
    // Sous-processus de connexion Google : sa propre fenêtre (webview du système),
    // puis les cookies sur la sortie standard. Voir `mixtape_ytmusic::login`.
    if std::env::args().any(|a| a == "--ytmusic-login") {
        let title = std::env::args()
            .skip_while(|a| a != "--title")
            .nth(1)
            .unwrap_or_else(|| "Mixtape".into());
        if let Some(cookies) = mixtape_ytmusic::login::run_login_window(&title) {
            // Sortie lue par le processus parent : ce n'est pas un log.
            #[allow(clippy::print_stdout)]
            {
                println!("{}{}", mixtape_ytmusic::login::OUTPUT_PREFIX, cookies.0);
            }
        }
        return;
    }
    // Sous-processus de connexion de librespot (Spotify non officiel) : il peut
    // arrêter le processus pour un compte gratuit, d'où son isolement.
    if std::env::args().any(|a| a == mixtape_spotify::LOGIN_ARG) {
        mixtape_spotify::run_login_child();
        return;
    }
    logging::init();
    // `mixtape --atelier` ouvre l'atelier des composants au lieu de l'application.
    let atelier = std::env::args().any(|a| a == "--atelier");
    // Lien d'invitation ouvert par le système (schéma `mixtape://join/…`).
    let invite = std::env::args().skip(1).find(|a| shell::is_invite_link(a));
    // Les autres arguments sont des fichiers ou dossiers à lire (« Ouvrir avec »).
    let files: Vec<PathBuf> = std::env::args()
        .skip(1)
        .filter(|a| !a.starts_with("--") && !shell::is_invite_link(a))
        .map(PathBuf::from)
        .collect();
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

        let mut options = chrome::window_options(t!("app-name"));
        options.window_bounds =
            Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1440.0), px(900.0)), cx)));
        let opened = if atelier {
            gpui::open_window(options, cx, |window, cx| {
                cx.new(|cx| atelier::Atelier::new(window, cx))
            })
            .map(|_| ())
        } else {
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
        if let Err(e) = opened {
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
