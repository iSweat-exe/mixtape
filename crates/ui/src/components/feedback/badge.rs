use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::ActiveTheme;
use crate::assets::IconName;
use crate::components::{Icon, Tone};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BadgeSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl BadgeSize {
    /// (hauteur, padding, taille du texte, taille de l'icône)
    fn dims(self) -> (f32, f32, f32, f32) {
        match self {
            Self::Small => (20.0, 7.0, 11.0, 10.0),
            Self::Medium => (24.0, 9.0, 12.0, 12.0),
            Self::Large => (28.0, 11.0, 13.0, 14.0),
        }
    }
}

/// Pastille : état, rôle, service. Le ton est toujours doublé d'un texte.
#[derive(Debug, IntoElement)]
pub struct Badge {
    label: SharedString,
    tone: Tone,
    size: BadgeSize,
    dot: bool,
    icon: Option<IconName>,
}

impl Badge {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            tone: Tone::Neutral,
            size: BadgeSize::Medium,
            dot: false,
            icon: None,
        }
    }

    pub fn tone(
        mut self,
        tone: Tone,
    ) -> Self {
        self.tone = tone;
        self
    }

    pub fn size(
        mut self,
        size: BadgeSize,
    ) -> Self {
        self.size = size;
        self
    }

    /// Point de 6 px devant le texte (état en ligne, synchronisé…).
    pub fn dot(mut self) -> Self {
        self.dot = true;
        self
    }

    pub fn icon(
        mut self,
        icon: IconName,
    ) -> Self {
        self.icon = Some(icon);
        self
    }
}

impl RenderOnce for Badge {
    fn render(
        self,
        _: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let colors = self.tone.colors(&theme);
        let (h, pad, font, icon) = self.size.dims();
        div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(px(5.0))
            .h(px(h))
            .px(px(pad))
            .rounded_full()
            .bg(colors.bg)
            .border_1()
            .border_color(colors.border)
            .text_color(colors.fg)
            .text_size(px(font))
            .font_weight(FontWeight::SEMIBOLD)
            .when(self.dot, |d| d.child(div().size(px(6.0)).rounded_full().bg(colors.fg)))
            .children(self.icon.map(|i| Icon::new(i).size(px(icon))))
            .child(div().truncate().child(self.label))
    }
}
