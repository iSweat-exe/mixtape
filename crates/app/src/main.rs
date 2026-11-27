mod prototype;

use std::path::PathBuf;

use mixtape_ui::gpui::{self, AppContext, Bounds, WindowBounds, px, size};
use mixtape_ui::i18n::t;
use mixtape_ui::{InitOptions, chrome};

use prototype::Prototype;

fn main() {
    let user_themes_dir = dirs::config_dir().map(|d| d.join("mixtape").join("themes"));
    // Prototype : polices lues depuis le dépôt. Elles seront embarquées dans le binaire.
    let fonts_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/fonts");

    gpui::application().run(move |cx| {
        gpui::init(cx);
        let report = mixtape_ui::init(
            InitOptions {
                user_themes_dir: user_themes_dir.clone(),
                fonts_dir: Some(fonts_dir),
                theme: Default::default(),
            },
            cx,
        );

        let mut options = chrome::window_options(t!("app-name"));
        options.window_bounds = Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(1280.0), px(820.0)),
            cx,
        )));
        let opened = gpui::open_window(options, cx, |window, cx| {
            cx.new(|cx| Prototype::new(report, user_themes_dir, window, cx))
        });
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
