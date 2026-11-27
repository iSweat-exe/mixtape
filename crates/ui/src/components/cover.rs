use gpui::*;
use mixtape_theme::Color;

use crate::{ActiveTheme, ToHsla};

/// Pochette de remplacement : monogramme sur une couleur, avec un léger reflet.
/// Servira tant que les vraies pochettes ne sont pas chargées.
#[derive(Debug, IntoElement)]
pub struct Cover {
    monogram: SharedString,
    color: Color,
    size: Pixels,
    radius: Pixels,
}

impl Cover {
    pub fn new(monogram: impl Into<SharedString>, color: Color) -> Self {
        Self {
            monogram: monogram.into(),
            color,
            size: px(40.0),
            radius: px(6.0),
        }
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }

    pub fn radius(mut self, radius: Pixels) -> Self {
        self.radius = radius;
        self
    }
}

impl RenderOnce for Cover {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let font = f32::from(self.size) * 0.28;
        div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(self.size)
            .rounded(self.radius)
            .overflow_hidden()
            .bg(self.color.hsla())
            .border_1()
            .border_color(white().opacity(0.10))
            .text_color(theme.colors.on_accent.hsla())
            .text_size(px(font))
            .font_weight(FontWeight::BOLD)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .bg(linear_gradient(
                        180.0,
                        linear_color_stop(white().opacity(0.14), 0.0),
                        linear_color_stop(white().opacity(0.0), 0.55),
                    )),
            )
            .child(self.monogram)
    }
}
