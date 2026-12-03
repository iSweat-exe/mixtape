use std::time::Duration;

use gpui::*;

use mixtape_motion::spring_full;

use crate::assets::IconName;

/// Icône d'interface. Sans couleur explicite, elle prend celle du texte parent
/// (survol compris).
#[derive(Debug, IntoElement)]
pub struct Icon {
    name: IconName,
    size: Pixels,
    color: Option<Hsla>,
    spin: bool,
    active: Option<(ElementId, bool)>,
}

impl Icon {
    pub fn new(name: IconName) -> Self {
        Self { name, size: px(18.0), color: None, spin: false, active: None }
    }

    pub fn size(
        mut self,
        size: Pixels,
    ) -> Self {
        self.size = size;
        self
    }

    pub fn color(
        mut self,
        color: Hsla,
    ) -> Self {
        self.color = Some(color);
        self
    }

    /// État actif : l'icône passe du contour au remplissage (fondu et petit
    /// rebond). Sans effet pour une icône sans variante remplie (`IconName::filled`).
    /// `id` identifie l'icône pour mémoriser sa transition.
    pub fn active(
        mut self,
        id: impl Into<ElementId>,
        on: bool,
    ) -> Self {
        self.active = Some((id.into(), on));
        self
    }

    /// Rotation continue (indicateur de chargement).
    pub fn spinning(mut self) -> Self {
        self.spin = true;
        self
    }
}

impl RenderOnce for Icon {
    fn render(
        self,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        // Les SVG de GPUI n'héritent pas de la couleur du texte : on la lit dans la
        // pile de styles du parent, déjà appliquée au moment de la construction.
        let color = self.color.unwrap_or_else(|| window.text_style().color);
        if let Some((id, on)) = self.active.clone()
            && let Some(filled) = self.name.filled()
        {
            return active_icon(self.name, filled, self.size, color, (id, on), window, cx);
        }
        let icon = svg().path(self.name.path()).size(self.size).flex_none().text_color(color);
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

/// Icône qui passe du contour à sa variante remplie : un ressort léger les fond
/// l'une dans l'autre, et la remplie se pose en dépassant à peine sa taille avant
/// de s'y fixer (sans rebond avec « Réduire les animations »).
#[allow(
    clippy::too_many_arguments,
    reason = "fonction interne de rendu : regrouper ces paramètres n'apporterait rien"
)]
fn active_icon(
    outline: IconName,
    filled: IconName,
    size: Pixels,
    color: Hsla,
    (id, on): (ElementId, bool),
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let (t, settled) = spring_full(id, f32::from(u8::from(on)), 300, 0.7, window, cx);
    let glyph = |name: IconName, size: Pixels| {
        svg().path(name.path()).size(size).flex_none().text_color(color)
    };
    if settled {
        return glyph(if on { filled } else { outline }, size).into_any_element();
    }
    // `t` dépasse 1 pendant le rebond : l'opacité reste bornée, l'échelle non.
    let shown = t.clamp(0.0, 1.0);
    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(size)
        .child(glyph(outline, size).opacity(1.0 - shown))
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(glyph(filled, size * (0.78 + 0.22 * t.max(0.0))).opacity(shown)),
        )
        .into_any_element()
}
