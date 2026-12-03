use std::time::Duration;

use gpui::*;

use mixtape_motion::spring_full;

use crate::assets::IconName;

/// Interface icon. Without an explicit color, it takes the parent text color
/// (hover included).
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

    /// Active state: the icon morphs from outline to filled (cross-fade and a small
    /// bounce). No effect for an icon without a filled variant (`IconName::filled`).
    /// `id` identifies the icon to remember its transition.
    pub fn active(
        mut self,
        id: impl Into<ElementId>,
        on: bool,
    ) -> Self {
        self.active = Some((id.into(), on));
        self
    }

    /// Continuous rotation (loading indicator).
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
        // GPUI's SVGs do not inherit the text color: read it from the parent's style
        // stack, already applied at construction time.
        let color = self.color.unwrap_or_else(|| window.text_style().color);
        if let Some((id, on)) = self.active.clone()
            && let Some(filled) = self.name.filled()
        {
            return active_icon(self.name, filled, self.size, color, (id, on), window, cx);
        }
        let icon = svg().path(self.name.path()).size(self.size).flex_none().text_color(color);
        if self.spin {
            // GPU-driven rotation: avoids re-rendering the view on every frame.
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

/// Icon that morphs from outline to its filled variant: a light spring blends one
/// into the other, and the filled one overshoots its size slightly before settling
/// (no bounce with "Reduce motion").
#[allow(
    clippy::too_many_arguments,
    reason = "internal render function: grouping these parameters would not help"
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
    // `t` overshoots 1 during the bounce: opacity stays clamped, scale does not.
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
