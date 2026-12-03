use std::time::Duration;

use gpui::*;
use mixtape_theme::BackgroundMotion;

use crate::{ActiveTheme, ToHsla};

/// Track equalizer: three bars. It is the only looping animation the mockup allows;
/// "Reduce motion" freezes it.
#[derive(Debug, IntoElement)]
pub struct Equalizer {
    id: ElementId,
}

impl Equalizer {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into() }
    }
}

/// A solid bar: the SVG is painted once, then moved by the GPU.
const BAR: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="3" height="12" viewBox="0 0 3 12"><rect width="3" height="12" rx="1"/></svg>"#;

/// Equalizer height, in pixels.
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
        // (duration of one way, resting height) of each bar, as in the mockup.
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
                // Bar resting at the bottom: shrinking its height also moves it down by
                // half of what it loses.
                let pose = |k: f32| {
                    Transformation::scale(size(1.0, k))
                        .with_translation(point(px(0.0), px(HEIGHT * (1.0 - k) / 2.0)))
                };
                let bar = svg().data(BAR).w(px(3.0)).h(px(HEIGHT)).text_color(color);
                if animate {
                    // Animated by the GPU, on the shared clock: the view is not redrawn
                    // on each frame (otherwise the whole window would be).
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
