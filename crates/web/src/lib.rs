//! Spike web : ouvre une vue de démonstration construite avec `mixtape-ui` dans un
//! canvas du navigateur (WebGPU, repli WebGL2). Aucune donnée réelle, aucun service.
//!
//! Ce crate ne compile que pour `wasm32-unknown-unknown` ; sur les autres cibles il
//! est vide, pour ne pas gêner `cargo check --workspace`.

#[cfg(target_family = "wasm")]
mod demo;

#[cfg(target_family = "wasm")]
mod entry {
    use mixtape_ui::gpui::{self, AppContext};
    use mixtape_ui::{Assets, InitOptions};
    use wasm_bindgen::prelude::wasm_bindgen;

    /// Point d'entrée appelé par le JavaScript généré par wasm-bindgen.
    #[wasm_bindgen(start)]
    pub fn start() {
        gpui::platform::web_init();
        // Une seule fenêtre, un seul thread : pas besoin de SharedArrayBuffer.
        gpui::platform::single_threaded_web()
            .with_assets(Assets)
            .run(|cx| {
                gpui::init(cx);
                let report = mixtape_ui::init(InitOptions::default(), cx);
                if let Some(e) = report.fonts_error.as_ref().or(report.watch_error.as_ref()) {
                    log::warn!("{e}");
                }
                let opened = gpui::open_window(
                    gpui::WindowOptions::default(),
                    cx,
                    |_window, cx| cx.new(crate::demo::Demo::new),
                );
                if let Err(e) = opened {
                    log::error!("impossible d'ouvrir la fenêtre : {e}");
                }
            });
    }
}
