//! Anneau de focus clavier, commun aux éléments interactifs.
//!
//! Une ombre ne convient pas : sous un fond translucide elle remplit tout
//! l'élément. On superpose donc un contour de 2 px, décalé de 3 px, visible
//! seulement quand l'élément a le focus et que la dernière saisie venait du clavier.

use gpui::*;

use crate::{ActiveTheme, ToHsla};

/// Poignée de focus de l'élément `id`, gardée d'un rendu à l'autre, et vrai si
/// l'anneau doit être affiché.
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

/// Contour à poser comme enfant d'un élément `relative()`, de rayon `radius`.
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
