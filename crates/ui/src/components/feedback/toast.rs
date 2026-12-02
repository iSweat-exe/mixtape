use gpui::*;

use crate::components::{Icon, Tone};
use crate::{ActiveTheme, ToHsla};

/// Toast (notification passagère). Composant visuel seul : la pile et le minuteur
/// de 4 s viendront avec le gestionnaire de notifications.
#[derive(Debug, IntoElement)]
pub struct Toast {
    tone: Tone,
    title: SharedString,
    body: Option<SharedString>,
    /// Temps restant, de 1 (plein) à 0.
    remaining: f32,
}

impl Toast {
    pub fn new(
        tone: Tone,
        title: impl Into<SharedString>,
    ) -> Self {
        Self { tone, title: title.into(), body: None, remaining: 1.0 }
    }

    pub fn body(
        mut self,
        body: impl Into<SharedString>,
    ) -> Self {
        self.body = Some(body.into());
        self
    }

    pub fn remaining(
        mut self,
        remaining: f32,
    ) -> Self {
        self.remaining = remaining.clamp(0.0, 1.0);
        self
    }
}

impl RenderOnce for Toast {
    fn render(
        self,
        _: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let colors = self.tone.colors(&theme);
        div()
            .relative()
            .w(px(360.0))
            .overflow_hidden()
            .rounded(px(14.0))
            .bg(c.surface_raised.mix(c.text_primary, 0.04).hsla())
            .border_1()
            .border_color(c.text_primary.alpha(0.08))
            .shadow(vec![BoxShadow {
                color: black().opacity(0.4),
                offset: point(px(0.0), px(12.0)),
                blur_radius: px(28.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(12.0))
                    .p(px(14.0))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(32.0))
                            .rounded(px(10.0))
                            .bg(colors.bg)
                            .text_color(colors.fg)
                            .child(Icon::new(self.tone.icon()).size(px(16.0))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(c.text_primary.hsla())
                                    .child(self.title),
                            )
                            .children(self.body.map(|b| {
                                div()
                                    .text_size(px(12.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(b)
                            })),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .h(px(3.0))
                    .w(relative(self.remaining))
                    .bg(colors.fg),
            )
    }
}
