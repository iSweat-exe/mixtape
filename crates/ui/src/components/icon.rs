use std::time::Duration;

use gpui::*;

use crate::assets::IconName;

/// Icône d'interface. Sans couleur explicite, elle prend celle du texte parent
/// (survol compris).
#[derive(Debug, IntoElement)]
pub struct Icon {
    name: IconName,
    size: Pixels,
    color: Option<Hsla>,
    spin: bool,
}

impl Icon {
    pub fn new(name: IconName) -> Self {
        Self {
            name,
            size: px(18.0),
            color: None,
            spin: false,
        }
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    /// Rotation continue (indicateur de chargement).
    pub fn spinning(mut self) -> Self {
        self.spin = true;
        self
    }
}

impl RenderOnce for Icon {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        // Les SVG de GPUI n'héritent pas de la couleur du texte : on la lit dans la
        // pile de styles du parent, déjà appliquée au moment de la construction.
        let color = self.color.unwrap_or_else(|| window.text_style().color);
        let icon = svg()
            .path(self.name.path())
            .size(self.size)
            .flex_none()
            .text_color(color);
        if self.spin {
            // Rotation faite par le GPU : pas de rendu de la vue à chaque image.
            icon.with_timed_transformation(TimedTransformation::rotation(
                Duration::from_millis(900),
                Transformation::default(),
            ))
            .into_any_element()
        } else {
            icon.into_any_element()
        }
    }
}
