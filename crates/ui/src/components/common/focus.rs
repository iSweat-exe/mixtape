//! Keyboard focus ring, shared by interactive elements.
//!
//! A shadow does not work: under a translucent background it fills the whole
//! element. So we overlay a 2 px outline, offset by 3 px, visible only when the
//! element has focus and the last input came from the keyboard.

use gpui::*;

use crate::{ActiveTheme, ToHsla};

/// Focus handle of element `id`, kept across renders, and whether the ring should
/// be shown.
pub(crate) fn focus_state(
    id: &ElementId,
    window: &mut Window,
    cx: &mut App,
) -> (FocusHandle, bool) {
    let handle = window
        .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle().tab_stop(true))
        .read(cx)
        .clone();
    let visible = handle.is_focused(window) && window.last_input_was_keyboard();
    (handle, visible)
}

/// Outline to place as a child of a `relative()` element, with radius `radius`.
pub(crate) fn ring(
    radius: Pixels,
    cx: &App,
) -> Div {
    let offset = px(3.0);
    div()
        .absolute()
        .top(-offset)
        .left(-offset)
        .right(-offset)
        .bottom(-offset)
        .rounded(radius + offset)
        .border_2()
        .border_color(cx.theme().colors.focus_ring.hsla())
}
