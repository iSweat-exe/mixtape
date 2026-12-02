//! Interface GPUI de l'installeur : une fenêtre de 760 × 500, des écrans qui
//! glissent l'un vers l'autre, et le moteur (`mixtape_installer::engine`) dans un fil.

mod app;
mod assets;
mod glow;
mod motion;
mod palette;
mod screens;
mod view;
mod widgets;

use gpui::{
    AppContext, Bounds, KeyBinding, TitlebarOptions, WindowBounds, WindowDecorations,
    WindowOptions, point, px, size,
};
use palette::{self as p, c, ca};

use mixtape_installer::flow::Args;

gpui::actions!(
    installer,
    [
        /// Focus sur l'élément interactif suivant (Tab).
        FocusNext,
        /// Focus sur l'élément interactif précédent (Maj+Tab).
        FocusPrevious,
    ]
);

/// Taille de la fenêtre, comme la maquette.
pub const WINDOW_SIZE: (f32, f32) = (760.0, 500.0);

/// Ouvre la fenêtre et rend la main quand elle est fermée.
pub fn run(args: Args) {
    gpui::application().with_assets(assets::Assets).run(move |cx| {
        gpui::init(cx);
        if let Some(e) = assets::load_fonts(cx) {
            tracing_free_warn(&e);
        }
        style_inputs(cx);
        cx.bind_keys([
            KeyBinding::new("tab", FocusNext, None),
            KeyBinding::new("shift-tab", FocusPrevious, None),
        ]);

        let title = mixtape_installer::i18n::Texts::system().t("window-title-install");
        let bounds = Bounds::centered(None, size(px(WINDOW_SIZE.0), px(WINDOW_SIZE.1)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(title.into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(14.0), px(12.0))),
            }),
            window_decorations: Some(WindowDecorations::Client),
            is_resizable: false,
            app_owns_titlebar_drag: true,
            ..Default::default()
        };
        let opened = gpui::open_window(options, cx, |window, cx| {
            let view = cx.new(|cx| app::Installer::new(args.clone(), window, cx));
            let focus = view.read(cx).focus.clone();
            window.focus(&focus, cx);
            view
        });
        if opened.is_err() {
            cx.quit();
            return;
        }
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}

/// Une police qui ne se charge pas n'empêche pas d'installer : le système fournit la sienne.
#[allow(clippy::print_stderr)]
fn tracing_free_warn(message: &str) {
    eprintln!("mixtape-setup : polices : {message}");
}

/// Le champ du dossier vient de gpui-kit : on lui donne la palette de l'installeur.
fn style_inputs(cx: &mut gpui::App) {
    let base = gpui_kit::base::Theme::global_mut(cx);
    base.appearance = gpui_kit::base::ThemeAppearance::Dark;
    let t = &mut base.tokens.colors;
    t.background = c(p::INPUT);
    t.foreground = c(p::TEXT);
    t.surface = c(p::INPUT);
    t.surface_foreground = c(p::TEXT);
    t.primary = c(p::ACCENT);
    t.primary_foreground = c(p::ON_ACCENT);
    t.accent = c(p::ACCENT);
    t.accent_foreground = c(p::ON_ACCENT);
    t.muted = c(p::INPUT);
    t.muted_foreground = c(p::TEXT_MUTED);
    t.destructive = c(p::DANGER);
    t.border = c(p::INPUT_BORDER);
    t.input = c(p::INPUT_BORDER);
    t.ring = c(p::ACCENT);
    t.selection = ca(p::ACCENT, 0.32);
    base.tokens.typography.sans = "JetBrains Mono".into();
    base.tokens.typography.mono = "JetBrains Mono".into();
}

#[cfg(test)]
mod tests {
    use mixtape_installer::i18n::{LANGUAGES, Texts};

    /// Clés écrites en toutes lettres dans le code de l'interface : `t("clé"` et `tr("clé"`.
    fn literal_keys(source: &str) -> Vec<String> {
        let mut keys = Vec::new();
        for opener in ["t(\"", "tr(\""] {
            for (at, _) in source.match_indices(opener) {
                // `format!(`, `set(`, `gt(` ne sont pas des appels de traduction.
                let before = source[..at].chars().next_back();
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let rest = &source[at + opener.len()..];
                if let Some(end) = rest.find('"') {
                    keys.push(rest[..end].to_owned());
                }
            }
        }
        keys
    }

    #[test]
    fn every_text_key_used_by_the_interface_exists_in_every_language() {
        let sources = [
            ("app.rs", include_str!("app.rs")),
            ("screens.rs", include_str!("screens.rs")),
            ("view.rs", include_str!("view.rs")),
            ("widgets.rs", include_str!("widgets.rs")),
        ];
        let mut checked = 0;
        for (file, source) in sources {
            for key in literal_keys(source) {
                for language in LANGUAGES {
                    let texts = Texts::for_id(language.id);
                    let value = texts.t(&key);
                    assert!(
                        !value.trim().is_empty() && value != key,
                        "{file} : la clé « {key} » manque en {}",
                        language.id
                    );
                }
                checked += 1;
            }
        }
        assert!(
            checked > 30,
            "le balayage n'a presque rien trouvé ({checked}) : le motif a changé ?"
        );
    }

    #[test]
    fn the_key_scanner_ignores_other_calls() {
        let found = literal_keys(r#"x.t("a-b"); format!("zz"); let set("no"); y.tr("c-d", &[]);"#);
        assert_eq!(found, ["a-b", "c-d"]);
    }
}
