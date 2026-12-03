use std::fmt;
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::FluentBuilder;
use gpui::*;
use mixtape_motion::{interact, lerp_color, spring};

use crate::components::focus::{focus_state, ring};
use crate::{ActiveTheme, ToHsla};

type ChangeHandler = Rc<dyn Fn(&f32, &mut Window, &mut App) + 'static>;

#[derive(Default)]
struct VSliderState {
    bounds: Bounds<Pixels>,
    dragging: bool,
}

/// Vertical slider (equalizer band): the value goes from 0 at the bottom to 1 at the top.
///
/// Click or drag to change it, arrow keys on the keyboard (step 5 %, Shift: 15 %), double click
/// to bring it back to the `rest` value (the middle by default). A tick marks that value.
#[derive(IntoElement)]
pub struct VSlider {
    id: ElementId,
    value: f32,
    rest: f32,
    height: Pixels,
    disabled: bool,
    on_change: Option<ChangeHandler>,
}

impl fmt::Debug for VSlider {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.debug_struct("VSlider")
            .field("id", &self.id)
            .field("value", &self.value)
            .finish_non_exhaustive()
    }
}

impl VSlider {
    pub fn new(
        id: impl Into<ElementId>,
        value: f32,
    ) -> Self {
        Self {
            id: id.into(),
            value: value.clamp(0.0, 1.0),
            rest: 0.5,
            height: px(140.0),
            disabled: false,
            on_change: None,
        }
    }

    /// Value a double click goes back to, and where the tick is drawn.
    pub fn rest(
        mut self,
        rest: f32,
    ) -> Self {
        self.rest = rest.clamp(0.0, 1.0);
        self
    }

    pub fn height(
        mut self,
        height: Pixels,
    ) -> Self {
        self.height = height;
        self
    }

    pub fn disabled(
        mut self,
        disabled: bool,
    ) -> Self {
        self.disabled = disabled;
        self
    }

    /// The callback receives the new value (between 0 and 1), like a `cx.listener`.
    pub fn on_change(
        mut self,
        handler: impl Fn(&f32, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

/// Value under the pointer: 1 at the top of the track, 0 at the bottom.
fn ratio(
    bounds: Bounds<Pixels>,
    y: Pixels,
) -> f32 {
    let height = f32::from(bounds.size.height);
    if height <= 0.0 {
        return 0.0;
    }
    (1.0 - f32::from(y - bounds.origin.y) / height).clamp(0.0, 1.0)
}

impl RenderOnce for VSlider {
    #[allow(
        clippy::too_many_lines,
        reason = "single-element render: splitting it would scatter its state"
    )]
    fn render(
        self,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| VSliderState::default());
        let (focus, focused) = focus_state(&self.id, window, cx);
        let dragging = state.read(cx).dragging;
        let disabled = self.disabled;
        let motion = interact(&self.id, window, cx);
        let drag_key = ElementId::NamedChild(Arc::new(self.id.clone()), "drag".into());
        let drag_t = spring(drag_key, f32::from(u8::from(dragging)), 180, 0.7, window, cx);
        let engaged = (if disabled { drag_t } else { motion.hover.max(drag_t) }).clamp(0.0, 1.0);
        let (value, rest) = (self.value, self.rest);
        let fill = lerp_color(c.text_secondary.hsla(), c.accent.hsla(), engaged);
        let on_change = self.on_change.filter(|_| !disabled);

        let track_w = px(4.0 + 2.0 * engaged);
        let thumb = px((12.0 + 4.0 * drag_t) * (0.7 + 0.3 * engaged));
        let pct = |v: f32| relative(v);

        motion
            .attach(div().id(self.id.clone()))
            .relative()
            .flex()
            .justify_center()
            .w(px(28.0))
            .h(self.height)
            .when(disabled, |d| d.opacity(0.45).cursor_default())
            .when(!disabled, |d| d.cursor_pointer())
            .track_focus(&focus)
            .when(focused, |d| d.child(ring(px(4.0), cx)))
            // Track, with the fill growing from the rest value toward the thumb.
            .child(
                div().relative().h_full().w(track_w).rounded_full().bg(c.border.hsla()).child(
                    div()
                        .absolute()
                        .left_0()
                        .w_full()
                        .bottom(pct(value.min(rest)))
                        .h(pct((value - rest).abs()))
                        .rounded_full()
                        .bg(fill),
                ),
            )
            // Tick at the rest value.
            .child(
                div()
                    .absolute()
                    .bottom(pct(rest))
                    .left(px(5.0))
                    .w(px(18.0))
                    .h(px(1.0))
                    .bg(c.text_primary.alpha(0.18)),
            )
            .child(
                div()
                    .absolute()
                    .bottom(pct(value))
                    .mb(-(thumb + px(8.0)) / 2.0)
                    .left(px(14.0))
                    .ml(-(thumb + px(8.0)) / 2.0)
                    .size(thumb + px(8.0))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(c.accent.alpha(0.25))
                    .child(
                        div()
                            .size(thumb)
                            .rounded_full()
                            .bg(c.accent.mix(mixtape_theme::Color::WHITE, 0.92).hsla()),
                    ),
            )
            // Measures the bounds and tracks dragging outside the element.
            .child({
                let measure = state.clone();
                let state = state.clone();
                let on_change = on_change.clone();
                canvas(
                    move |bounds, _, cx| measure.update(cx, |s, _| s.bounds = bounds),
                    move |_, _, window, _| {
                        if !dragging {
                            return;
                        }
                        let move_state = state.clone();
                        let on_change_move = on_change.clone();
                        window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                            if phase.bubble() && e.dragging() {
                                let bounds = move_state.read(cx).bounds;
                                if let Some(h) = &on_change_move {
                                    h(&ratio(bounds, e.position.y), window, cx);
                                }
                            }
                        });
                        let up_state = state.clone();
                        window.on_mouse_event(move |_: &MouseUpEvent, phase, window, cx| {
                            if phase.bubble() {
                                up_state.update(cx, |s, cx| {
                                    s.dragging = false;
                                    cx.notify();
                                });
                                window.refresh();
                            }
                        });
                    },
                )
                .absolute()
                .size_full()
            })
            .when(!disabled, |d| {
                let state = state.clone();
                let on_change = on_change.clone();
                d.on_mouse_down(MouseButton::Left, move |e, window, cx| {
                    if e.click_count >= 2 {
                        if let Some(h) = &on_change {
                            h(&rest, window, cx);
                        }
                        window.refresh();
                        return;
                    }
                    let bounds = state.update(cx, |s, cx| {
                        s.dragging = true;
                        cx.notify();
                        s.bounds
                    });
                    if let Some(h) = &on_change {
                        h(&ratio(bounds, e.position.y), window, cx);
                    }
                    window.refresh();
                })
            })
            .on_key_down(move |e, window, cx| {
                let step = if e.keystroke.modifiers.shift { 0.15 } else { 0.05 };
                let next = match e.keystroke.key.as_str() {
                    "down" | "left" => Some(value - step),
                    "up" | "right" => Some(value + step),
                    "home" => Some(1.0),
                    "end" => Some(0.0),
                    "0" => Some(rest),
                    _ => None,
                };
                if let (Some(v), Some(h)) = (next, &on_change) {
                    h(&v.clamp(0.0, 1.0), window, cx);
                    cx.stop_propagation();
                }
            })
    }
}

#[cfg(test)]
mod tests {
    // No `use super::*`: it would bring `gpui::test` and shadow `#[test]`.
    use gpui::{Bounds, point, px, size};

    use super::ratio;

    #[test]
    fn value_is_read_from_the_bottom_up() {
        let bounds = Bounds::new(point(px(0.0), px(100.0)), size(px(28.0), px(200.0)));
        assert_eq!(ratio(bounds, px(300.0)), 0.0, "bottom of the track");
        assert_eq!(ratio(bounds, px(100.0)), 1.0, "top of the track");
        assert!((ratio(bounds, px(200.0)) - 0.5).abs() < 1e-6);
        // Beyond the ends: clamped.
        assert_eq!(ratio(bounds, px(900.0)), 0.0);
        assert_eq!(ratio(bounds, px(-50.0)), 1.0);
        // A track without height gives 0 rather than NaN.
        let flat = Bounds::new(point(px(0.0), px(0.0)), size(px(28.0), px(0.0)));
        assert_eq!(ratio(flat, px(10.0)), 0.0);
    }
}
