use std::fmt;

use gpui::prelude::FluentBuilder;
use gpui::*;

use super::focus::{focus_state, ring};
use crate::{ActiveTheme, ToHsla};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SwitchSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl SwitchSize {
    /// (largeur de la glissière, taille de la poignée)
    fn dims(self) -> (f32, f32) {
        match self {
            Self::Small => (32.0, 14.0),
            Self::Medium => (40.0, 18.0),
            Self::Large => (48.0, 22.0),
        }
    }
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Interrupteur. Toute la ligne (libellé compris) est cliquable, 44 px minimum.
#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    on: bool,
    label: Option<SharedString>,
    description: Option<SharedString>,
    size: SwitchSize,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl fmt::Debug for Switch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Switch")
            .field("id", &self.id)
            .field("on", &self.on)
            .finish_non_exhaustive()
    }
}

impl Switch {
    pub fn new(id: impl Into<ElementId>, on: bool) -> Self {
        Self {
            id: id.into(),
            on,
            label: None,
            description: None,
            size: SwitchSize::Medium,
            disabled: false,
            on_click: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn size(mut self, size: SwitchSize) -> Self {
        self.size = size;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let (track_w, knob) = self.size.dims();
        let track_h = knob + 4.0;
        let (focus, focused) = focus_state(&self.id, window, cx);
        // Désactivé : contour pour garder 3:1 avec le fond (remarque de l'atelier).
        let (track_bg, track_border) = if self.on {
            (c.accent.hsla(), c.accent.hsla())
        } else {
            (c.text_primary.alpha(0.16), c.text_primary.alpha(0.32))
        };

        div()
            .id(self.id)
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(12.0))
            .min_h(px(44.0))
            .when(self.disabled, |d| d.opacity(0.45))
            .when(!self.disabled, |d| {
                d.cursor_pointer()
                    .track_focus(&focus)
                    .when_some(self.on_click, |d, h| d.on_click(h))
            })
            .when(self.label.is_some() || self.description.is_some(), |d| {
                d.child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(2.0))
                        .children(self.label.map(|l| {
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::MEDIUM)
                                .child(l)
                        }))
                        .children(self.description.map(|t| {
                            div()
                                .text_size(px(12.0))
                                .text_color(c.text_secondary.hsla())
                                .child(t)
                        })),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .w(px(track_w))
                    .h(px(track_h))
                    .px(px(1.0))
                    .rounded_full()
                    .bg(track_bg)
                    .border_1()
                    .border_color(track_border)
                    .when(self.on, |d| d.justify_end())
                    .child(div().size(px(knob)).rounded_full().bg(gpui::white())),
            )
            .when(focused, |d| d.child(ring(px(8.0), cx)))
    }
}
