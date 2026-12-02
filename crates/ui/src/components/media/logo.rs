use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::{ActiveTheme, ToHsla};

/// Logo « cassette » de mixtape, dessiné aux couleurs du thème, avec ou sans le nom.
#[derive(Debug, IntoElement)]
pub struct Logo {
    size: f32,
    wordmark: Option<SharedString>,
}

impl Logo {
    /// Logo seul, 28 px de côté.
    pub fn new() -> Self {
        Self { size: 28.0, wordmark: None }
    }

    pub fn size(
        mut self,
        size: f32,
    ) -> Self {
        self.size = size;
        self
    }

    /// Nom affiché à droite (« mixtape »).
    pub fn wordmark(
        mut self,
        name: impl Into<SharedString>,
    ) -> Self {
        self.wordmark = Some(name.into());
        self
    }
}

impl Default for Logo {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for Logo {
    fn render(
        self,
        _: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let accent = theme.colors.accent.hsla();
        let hole = theme.colors.surface.hsla();
        // Proportions du SVG de la maquette (grille de 28).
        let u = self.size / 28.0;
        let reel = move || div().size(px(4.0 * u)).rounded_full().bg(accent);
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(10.0))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(self.size))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(24.0 * u))
                            .h(px(16.0 * u))
                            .rounded(px(4.0 * u))
                            .bg(accent)
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .items_center()
                                    .justify_between()
                                    .px(px(2.0 * u))
                                    .w(px(16.0 * u))
                                    .h(px(7.0 * u))
                                    .rounded(px(3.5 * u))
                                    .bg(hole)
                                    .child(reel())
                                    .child(reel()),
                            ),
                    ),
            )
            .when_some(self.wordmark, |d, name| {
                d.child(
                    div()
                        .text_size(px(18.0 * u))
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.colors.text_primary.hsla())
                        .child(name),
                )
            })
    }
}
