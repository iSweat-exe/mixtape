//! GPUI interface of the installer: a 760 × 500 window, screens that slide over each other,
//! and the engine (`mixtape_installer::engine`) in a thread.

mod app;
mod assets;
mod glow;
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
        /// Focus on the next interactive element (Tab).
        FocusNext,
        /// Focus on the previous interactive element (Shift+Tab).
        FocusPrevious,
    ]
);

/// Window size, as in the mockup.
pub const WINDOW_SIZE: (f32, f32) = (760.0, 500.0);

/// Opens the window and returns when it is closed.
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

/// A font that fails to load does not prevent installing: the system provides its own.
#[allow(clippy::print_stderr)]
fn tracing_free_warn(message: &str) {
    eprintln!("mixtape-setup: fonts: {message}");
}

/// The folder field comes from gpui-kit: we give it the installer's palette.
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

    /// Keys written literally in the interface code: `t("key"` and `tr("key"`.
    fn literal_keys(source: &str) -> Vec<String> {
        let mut keys = Vec::new();
        for opener in ["t(\"", "tr(\""] {
            for (at, _) in source.match_indices(opener) {
                // `format!(`, `set(` and `gt(` are not translation calls.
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
                        "{file}: key \"{key}\" missing in {}",
                        language.id
                    );
                }
                checked += 1;
            }
        }
        assert!(checked > 30, "the scan found almost nothing ({checked}): did the pattern change?");
    }

    #[test]
    fn the_key_scanner_ignores_other_calls() {
        let found = literal_keys(r#"x.t("a-b"); format!("zz"); let set("no"); y.tr("c-d", &[]);"#);
        assert_eq!(found, ["a-b", "c-d"]);
    }
}
