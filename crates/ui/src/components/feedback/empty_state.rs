use gpui::*;

use crate::assets::IconName;
use crate::components::{Button, ButtonSize, Icon, Tone};
use crate::{ActiveTheme, ToHsla};

/// État vide : icône, titre, texte et action principale facultative.
#[derive(IntoElement)]
pub struct EmptyState {
    icon: IconName,
    tone: Tone,
    title: SharedString,
    body: Option<SharedString>,
    action: Option<Button>,
}

impl std::fmt::Debug for EmptyState {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("EmptyState").field("title", &self.title).finish_non_exhaustive()
    }
}

impl EmptyState {
    pub fn new(
        icon: IconName,
        title: impl Into<SharedString>,
    ) -> Self {
        Self {
            icon,
            tone: Tone::Neutral,
            title: title.into(),
            body: None,
            action: None,
        }
    }

    pub fn tone(
        mut self,
        tone: Tone,
    ) -> Self {
        self.tone = tone;
        self
    }

    pub fn body(
        mut self,
        body: impl Into<SharedString>,
    ) -> Self {
        self.body = Some(body.into());
        self
    }

    pub fn action(
        mut self,
        button: Button,
    ) -> Self {
        self.action = Some(button.size(ButtonSize::Small));
        self
    }
}

impl RenderOnce for EmptyState {
    fn render(
        self,
        _: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let colors = self.tone.colors(&theme);
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(12.0))
            .p(px(24.0))
            .max_w(px(420.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(52.0))
                    .rounded(px(14.0))
                    .bg(colors.bg)
                    .text_color(colors.fg)
                    .child(Icon::new(self.icon).size(px(24.0))),
            )
            .child(
                div()
                    .text_size(px(16.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.colors.text_primary.hsla())
                    .child(self.title),
            )
            .children(self.body.map(|b| {
                div()
                    .max_w(px(320.0))
                    .text_center()
                    .text_size(px(13.0))
                    .line_height(relative(1.55))
                    .text_color(theme.colors.text_secondary.hsla())
                    .child(b)
            }))
            .children(self.action)
    }
}
