use std::time::Duration;

use gpui::*;
use mixtape_theme::BackgroundMotion;

use crate::{ActiveTheme, ToHsla};

/// Égaliseur de la piste en cours : trois barres. C'est la seule animation en boucle
/// autorisée par la maquette ; « Réduire les animations » la fige.
#[derive(Debug, IntoElement)]
pub struct Equalizer {
    id: ElementId,
}

impl Equalizer {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into() }
    }
}

/// Une barre pleine : le SVG est peint une fois, puis déplacé par le GPU.
const BAR: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="3" height="12" viewBox="0 0 3 12"><rect width="3" height="12" rx="1"/></svg>"#;

/// Hauteur de l'égaliseur, en pixels.
const HEIGHT: f32 = 12.0;

impl RenderOnce for Equalizer {
    fn render(
        self,
        _: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let color = theme.colors.accent.hsla();
        let animate = theme.background.motion == BackgroundMotion::Full;
        // (durée d'un aller, hauteur au repos) de chaque barre, comme la maquette.
        let bars = [(450u64, 0.66f32), (350, 1.0), (550, 0.42)];
        div()
            .id(self.id)
            .flex()
            .flex_row()
            .flex_none()
            .items_end()
            .gap(px(2.0))
            .h(px(HEIGHT))
            .children(bars.into_iter().map(move |(ms, rest)| {
                // Barre posée en bas : réduire la hauteur, c'est aussi la descendre
                // de la moitié de ce qu'elle perd.
                let pose = |k: f32| {
                    Transformation::scale(size(1.0, k))
                        .with_translation(point(px(0.0), px(HEIGHT * (1.0 - k) / 2.0)))
                };
                let bar = svg().data(BAR).w(px(3.0)).h(px(HEIGHT)).text_color(color);
                if animate {
                    // Animée par le GPU, sur l'horloge commune : la vue n'est pas
                    // redessinée à chaque image (sinon toute la fenêtre l'est).
                    bar.with_timed_transformation(
                        TimedTransformation::new(Duration::from_millis(ms * 2))
                            .from(pose(0.3))
                            .to(pose(1.0))
                            .with_easing(Easing::EaseInOut)
                            .alternate(),
                    )
                } else {
                    bar.with_transformation(pose(rest))
                }
            }))
    }
}
