//! Branchement des courbes sur GPUI.

use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{Animation, AnimationExt, AnyElement, App, ElementId, Window, div, px};

use crate::curves::{Tween, out_quint, staggered};

/// Durées communes (ms). Courtes pour l'usage quotidien ; les moments clés
/// (réussite, premier lancement) prennent leurs propres durées plus longues.
pub mod dur {
    /// Survol, appui, bascule d'un interrupteur.
    pub const FAST: u64 = 120;
    /// Changement d'état d'un composant (icône active, onglet, menu).
    pub const BASE: u64 = 180;
    /// Entrée d'un bloc ou d'une page.
    pub const SLOW: u64 = 320;
    /// Fondu qui reste avec « Réduire les animations » : plus de mouvement, mais
    /// pas de saut sec non plus.
    pub const SOFT: u64 = 100;
}

/// Valeur de `id` qui glisse vers `target` en `ms` millisecondes. Demande les
/// images suivantes tant que ça bouge.
pub fn tween(
    id: impl Into<ElementId>,
    target: f32,
    ms: u64,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let state = window.use_keyed_state(id, cx, |_, _| Tween::new(target));
    let now = Instant::now();
    let duration = if cx.reduce_motion() { Duration::ZERO } else { Duration::from_millis(ms) };
    let (value, animating) = state.update(cx, |t, _| {
        t.retarget(target, now, duration);
        (t.value(now), t.is_animating(now))
    });
    if animating {
        window.request_animation_frame();
    }
    value
}

/// Comme `tween`, pour les valeurs qui ne bougent pas dans l'espace (opacité,
/// teinte, remplissage) : avec « Réduire les animations », garde un fondu court
/// (`dur::SOFT`) au lieu de sauter.
pub fn fade(
    id: impl Into<ElementId>,
    target: f32,
    ms: u64,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let state = window.use_keyed_state(id, cx, |_, _| Tween::new(target));
    let now = Instant::now();
    let ms = if cx.reduce_motion() { ms.min(dur::SOFT) } else { ms };
    let (value, animating) = state.update(cx, |t, _| {
        t.retarget(target, now, Duration::from_millis(ms));
        (t.value(now), t.is_animating(now))
    });
    if animating {
        window.request_animation_frame();
    }
    value
}

/// Entrée d'un élément d'écran : monte de 12 px en apparaissant, à son tour
/// (`index`) dans l'écran identifié par `key`. Change de `key` à chaque changement
/// d'écran pour rejouer l'entrée.
pub fn rise(
    child: impl IntoElement,
    index: usize,
    key: u64,
    sign: f32,
    cx: &App,
) -> AnyElement {
    if cx.reduce_motion() {
        return div()
            .child(child)
            .with_animation(
                ElementId::Name(format!("rise-{key}-{index}").into()),
                Animation::new(Duration::from_millis(dur::SOFT)),
                |el, t| el.opacity(t),
            )
            .into_any_element();
    }
    const STEP_MS: f32 = 45.0;
    const DURATION_MS: f32 = 380.0;
    let delay = 60.0 + STEP_MS * index as f32;
    div()
        .relative()
        .child(child)
        .with_animation(
            ElementId::Name(format!("rise-{key}-{index}").into()),
            Animation::new(Duration::from_millis((delay + DURATION_MS) as u64)),
            move |el, t| {
                let p = out_quint(staggered(t, delay, DURATION_MS));
                el.opacity(p).left(px((1.0 - p) * 18.0 * sign))
            },
        )
        .into_any_element()
}
