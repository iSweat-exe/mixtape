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
struct SliderState {
    bounds: Bounds<Pixels>,
    dragging: bool,
}

/// Curseur de lecture ou de volume : piste, tampon, remplissage et poignée.
///
/// Valeur entre 0 et 1. Clic ou glissement pour la changer, flèches au clavier
/// (pas de 5 %, Maj : 15 %). L'état de glissement est gardé par GPUI d'un rendu à
/// l'autre grâce à l'identifiant.
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    value: f32,
    buffered: Option<f32>,
    /// Remplissage en accent même au repos (lecture en cours).
    emphasized: bool,
    /// Poignée visible en permanence (barre de lecture), sinon au survol.
    thumb_always: bool,
    /// Lecture seule : grisé, ni clic, ni glissement, ni clavier.
    disabled: bool,
    on_change: Option<ChangeHandler>,
}

impl fmt::Debug for Slider {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.debug_struct("Slider")
            .field("id", &self.id)
            .field("value", &self.value)
            .finish_non_exhaustive()
    }
}

impl Slider {
    pub fn new(
        id: impl Into<ElementId>,
        value: f32,
    ) -> Self {
        Self {
            id: id.into(),
            value: value.clamp(0.0, 1.0),
            buffered: None,
            emphasized: false,
            thumb_always: false,
            disabled: false,
            on_change: None,
        }
    }

    /// Part déjà téléchargée, affichée derrière le remplissage.
    pub fn buffered(
        mut self,
        buffered: f32,
    ) -> Self {
        self.buffered = Some(buffered.clamp(0.0, 1.0));
        self
    }

    pub fn emphasized(
        mut self,
        emphasized: bool,
    ) -> Self {
        self.emphasized = emphasized;
        self
    }

    /// Poignée toujours visible, avec son halo (barre de lecture de la maquette).
    pub fn thumb_always(
        mut self,
        always: bool,
    ) -> Self {
        self.thumb_always = always;
        self
    }

    pub fn disabled(
        mut self,
        disabled: bool,
    ) -> Self {
        self.disabled = disabled;
        self
    }

    /// Le rappel reçoit la nouvelle valeur (entre 0 et 1), comme un `cx.listener`.
    pub fn on_change(
        mut self,
        handler: impl Fn(&f32, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

fn ratio(
    bounds: Bounds<Pixels>,
    x: Pixels,
) -> f32 {
    let width = f32::from(bounds.size.width);
    if width <= 0.0 {
        return 0.0;
    }
    (f32::from(x - bounds.origin.x) / width).clamp(0.0, 1.0)
}

impl RenderOnce for Slider {
    #[allow(
        clippy::too_many_lines,
        reason = "rendu d'un seul élément : le scinder disperserait son état"
    )]
    fn render(
        self,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| SliderState::default());
        let (focus, focused) = focus_state(&self.id, window, cx);
        let dragging = state.read(cx).dragging;
        let disabled = self.disabled;
        // Survol et glissement lissés : la piste s'épaissit, la poignée apparaît et
        // grossit, le remplissage prend l'accent, tout en douceur.
        let motion = interact(&self.id, window, cx);
        let drag_key = ElementId::NamedChild(Arc::new(self.id.clone()), "drag".into());
        let drag_t = spring(drag_key, f32::from(u8::from(dragging)), 180, 0.7, window, cx);
        let engaged = (if disabled { drag_t } else { motion.hover.max(drag_t) }).clamp(0.0, 1.0);
        let value = self.value;
        // Maquette : remplissage accent pour la lecture, gris secondaire pour le volume.
        let rest_fill = if self.emphasized { c.accent.hsla() } else { c.text_secondary.hsla() };
        let fill = lerp_color(rest_fill, c.accent.hsla(), engaged);
        let thumb_vis = if self.thumb_always { 1.0 } else { engaged };
        let on_change = self.on_change.filter(|_| !disabled);

        let track_h = px(4.0 + 2.0 * engaged);
        let thumb = px((12.0 + 4.0 * drag_t) * (0.7 + 0.3 * thumb_vis.clamp(0.0, 1.0)));
        let pct = |v: f32| relative(v);

        motion
            .attach(div().id(self.id.clone()))
            .relative()
            .flex()
            .items_center()
            .w_full()
            .h(px(16.0))
            .when(disabled, |d| d.opacity(0.45).cursor_default())
            .when(!disabled, |d| d.cursor_pointer())
            .track_focus(&focus)
            .when(focused, |d| d.child(ring(px(4.0), cx)))
            // Piste.
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(track_h)
                    .rounded_full()
                    .bg(c.border.hsla())
                    .when_some(self.buffered, |d, b| {
                        d.child(
                            div()
                                .absolute()
                                .top_0()
                                .left_0()
                                .h_full()
                                .w(pct(b))
                                .rounded_full()
                                .bg(c.text_primary.alpha(0.14)),
                        )
                    })
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .left_0()
                            .h_full()
                            .w(pct(value))
                            .rounded_full()
                            .bg(fill),
                    ),
            )
            // Poignée : 12 px, halo de 4 px à 25 % d'accent (maquette).
            .child(
                div()
                    .absolute()
                    .left(pct(value))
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
                    )
                    .opacity(thumb_vis),
            )
            // Mesure des bornes et suivi du glissement hors de l'élément.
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
                                    h(&ratio(bounds, e.position.x), window, cx);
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
                    let bounds = state.update(cx, |s, cx| {
                        s.dragging = true;
                        cx.notify();
                        s.bounds
                    });
                    if let Some(h) = &on_change {
                        h(&ratio(bounds, e.position.x), window, cx);
                    }
                    window.refresh();
                })
            })
            .on_key_down(move |e, window, cx| {
                let step = if e.keystroke.modifiers.shift { 0.15 } else { 0.05 };
                let next = match e.keystroke.key.as_str() {
                    "left" | "down" => Some(value - step),
                    "right" | "up" => Some(value + step),
                    "home" => Some(0.0),
                    "end" => Some(1.0),
                    _ => None,
                };
                if let (Some(v), Some(h)) = (next, &on_change) {
                    h(&v.clamp(0.0, 1.0), window, cx);
                    cx.stop_propagation();
                }
            })
    }
}
