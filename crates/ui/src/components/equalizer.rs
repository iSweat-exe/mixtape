use std::f32::consts::TAU;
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

impl RenderOnce for Equalizer {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let color = theme.colors.accent.hsla();
        let animate = theme.background.motion == BackgroundMotion::Full;
        // (durée, déphasage) de chaque barre, comme la maquette.
        let bars = [(900u64, 0.0f32), (700, 0.43), (1100, 0.55)];
        div()
            .id(self.id)
            .flex()
            .flex_row()
            .flex_none()
            .items_end()
            .gap(px(2.0))
            .h(px(12.0))
            .children(bars.into_iter().enumerate().map(move |(i, (ms, phase))| {
                let bar = div().w(px(3.0)).rounded(px(1.0)).bg(color);
                if animate {
                    bar.h(px(6.0))
                        .with_animation(
                            ("eq-bar", i),
                            Animation::new(Duration::from_millis(ms)).repeat(),
                            move |b, t| {
                                let wave = (1.0 - ((t + phase) * TAU).cos()) / 2.0;
                                b.h(px(12.0 * (0.3 + 0.7 * wave)))
                            },
                        )
                        .into_any_element()
                } else {
                    bar.h(px([8.0, 12.0, 5.0][i])).into_any_element()
                }
            }))
    }
}
