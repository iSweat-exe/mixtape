use gpui::*;

use super::{Button, ButtonSize, ButtonVariant, Icon, Tone};
use crate::{ActiveTheme, ToHsla};

/// Bandeau d'information dans le flux de la page (annoncé sans prendre le focus).
#[derive(IntoElement)]
pub struct Banner {
    tone: Tone,
    title: SharedString,
    description: Option<SharedString>,
    action: Option<Button>,
}

impl std::fmt::Debug for Banner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Banner")
            .field("title", &self.title)
            .finish_non_exhaustive()
    }
}

impl Banner {
    pub fn new(tone: Tone, title: impl Into<SharedString>) -> Self {
        Self {
            tone,
            title: title.into(),
            description: None,
            action: None,
        }
    }

    pub fn description(mut self, text: impl Into<SharedString>) -> Self {
        self.description = Some(text.into());
        self
    }

    /// Bouton d'action (30 px, discret).
    pub fn action(mut self, button: Button) -> Self {
        self.action = Some(
            button
                .size(ButtonSize::Small)
                .variant(ButtonVariant::Secondary),
        );
        self
    }
}

impl RenderOnce for Banner {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = self.tone.colors(&theme);
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(12.0))
            .px(px(14.0))
            .py(px(12.0))
            .rounded(px(theme.shape.radius_md))
            .bg(colors.bg)
            .border_1()
            .border_color(colors.border)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(28.0))
                    .rounded(px(8.0))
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
                            .text_color(theme.colors.text_primary.hsla())
                            .child(self.title),
                    )
                    .children(self.description.map(|d| {
                        div()
                            .text_size(px(12.0))
                            .line_height(relative(1.5))
                            .text_color(theme.colors.text_secondary.hsla())
                            .child(d)
                    })),
            )
            .children(self.action)
    }
}
