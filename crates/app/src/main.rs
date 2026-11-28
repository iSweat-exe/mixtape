mod artwork;
mod atelier;
mod atelier_gallery;
mod demo;
mod dialogs;
mod fullscreen;
mod library;
mod lyrics;
mod notify;
mod settings;
mod shell;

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
            println!("{}{}", mixtape_ytmusic::login::OUTPUT_PREFIX, cookies.0);
        }
        return;
    }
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
    let user_themes_dir = dirs::config_dir().map(|d| d.join("mixtape").join("themes"));
    // Polices lues depuis le dépôt pour l'instant ; elles seront embarquées dans le binaire.
    let fonts_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");

    gpui::application().with_assets(Assets).run(move |cx| {
        gpui::init(cx);
        let report = mixtape_ui::init(
            InitOptions {
                user_themes_dir,
                fonts_dir: Some(fonts_dir),
                theme: Default::default(),
            },
            cx,
        );
        if let Some(e) = report.fonts_error.as_ref().or(report.watch_error.as_ref()) {
            eprintln!("avertissement : {e}");
        }

        let mut options = chrome::window_options(t!("app-name"));
        options.window_bounds = Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(1440.0), px(900.0)),
            cx,
        )));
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
            eprintln!("impossible d'ouvrir la fenêtre : {e}");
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
