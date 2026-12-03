use std::path::PathBuf;

use gpui::prelude::FluentBuilder;
use gpui::*;
use mixtape_theme::Color;

use crate::{ActiveTheme, ToHsla};

/// Cover: the image if it is cached, otherwise a monogram on a color, with a slight
/// sheen.
#[derive(Debug, IntoElement)]
pub struct Cover {
    monogram: SharedString,
    color: Color,
    size: Pixels,
    radius: Pixels,
    image: Option<PathBuf>,
}

impl Cover {
    pub fn new(
        monogram: impl Into<SharedString>,
        color: Color,
    ) -> Self {
        Self {
            monogram: monogram.into(),
            color,
            size: px(40.0),
            radius: px(6.0),
            image: None,
        }
    }

    pub fn size(
        mut self,
        size: Pixels,
    ) -> Self {
        self.size = size;
        self
    }

    pub fn radius(
        mut self,
        radius: Pixels,
    ) -> Self {
        self.radius = radius;
        self
    }

    /// Local image (cached cover) shown over the monogram.
    pub fn image(
        mut self,
        image: Option<PathBuf>,
    ) -> Self {
        self.image = image;
        self
    }
}

impl RenderOnce for Cover {
    fn render(
        self,
        _: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let font = f32::from(self.size) * 0.28;
        let has_image = self.image.is_some();
        div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(self.size)
            .rounded(self.radius)
            .overflow_hidden()
            .text_color(theme.colors.on_accent.hsla())
            .text_size(px(font))
            .font_weight(FontWeight::BOLD)
            // Monogram only without an image: otherwise its color and border show
            // around the cover (colored fringe).
            .when(!has_image, |d| {
                d.bg(self.color.hsla())
                    .border_1()
                    .border_color(white().opacity(0.10))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            // Rounded like the cover: GPUI's clipping does not follow the
                            // corners (gray square behind a circle).
                            .rounded(self.radius)
                            .bg(linear_gradient(
                                180.0,
                                linear_color_stop(white().opacity(0.14), 0.0),
                                linear_color_stop(white().opacity(0.0), 0.55),
                            )),
                    )
                    .child(self.monogram)
            })
            .when_some(self.image, |d, path| {
                d.child(
                    img(path)
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .rounded(self.radius)
                        .object_fit(ObjectFit::Cover),
                )
            })
    }
}
