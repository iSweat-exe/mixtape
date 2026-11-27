mod artwork;
mod atelier;
mod demo;
mod library;
mod settings;
mod shell;

use std::path::PathBuf;

use mixtape_ui::gpui::{self, AppContext, Bounds, WindowBounds, px, size};
use mixtape_ui::i18n::t;
use mixtape_ui::{Assets, InitOptions, chrome};

fn main() {
    // `mixtape --atelier` ouvre l'atelier des composants au lieu de l'application.
    let atelier = std::env::args().any(|a| a == "--atelier");
    // Les autres arguments sont des fichiers ou dossiers à lire (« Ouvrir avec »).
    let files: Vec<PathBuf> = std::env::args()
        .skip(1)
        .filter(|a| !a.starts_with("--"))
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
