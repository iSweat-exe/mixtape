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

/// Réglage d'une entrée échelonnée.
#[derive(Debug, Clone, Copy)]
pub struct RiseSpec {
    /// Retard du premier élément (ms).
    pub base_ms: f32,
    /// Retard supplémentaire par rang (ms).
    pub step_ms: f32,
    /// Durée de l'entrée d'un élément (ms).
    pub duration_ms: f32,
    /// Distance de montée ou de glissement (px).
    pub distance: f32,
}

impl RiseSpec {
    /// Écrans de l'installeur : lent, expressif.
    pub const SCREEN: Self = Self { base_ms: 60.0, step_ms: 45.0, duration_ms: 380.0, distance: 18.0 };
    /// Blocs et lignes d'une page de l'app : court, pour ne jamais faire attendre un clic.
    pub const PAGE: Self = Self { base_ms: 0.0, step_ms: 32.0, duration_ms: 260.0, distance: 12.0 };
    /// La page entière, sous ses propres blocs : un simple souffle (fondu, 6 px).
    pub const PAGE_SHELL: Self =
        Self { base_ms: 0.0, step_ms: 0.0, duration_ms: 220.0, distance: 6.0 };
}

/// Identité d'une entrée : le groupe (`scope`), la visite de l'écran (`key`, qui
/// change pour rejouer l'entrée) et le rang dans le groupe.
#[derive(Debug, Clone, Copy)]
pub struct Slot {
    pub scope: &'static str,
    pub key: u64,
    pub index: usize,
}

/// Au-delà de ce rang, une entrée de page n'est plus animée : une longue liste
/// ne doit pas s'étirer en cascade.
pub const MAX_STAGGER: usize = 12;

/// Entrée d'un élément d'écran de l'installeur : monte de 18 px en apparaissant, à
/// son tour (`index`) dans l'écran identifié par `key`. Change de `key` à chaque
/// changement d'écran pour rejouer l'entrée.
pub fn rise(
    child: impl IntoElement,
    index: usize,
    key: u64,
    sign: f32,
    cx: &App,
) -> AnyElement {
    rise_with(RiseSpec::SCREEN, Slot { scope: "screen", key, index }, child, sign, cx)
}

/// Entrée de la page entière : fondu et léger souffle, sous l'entrée de ses blocs.
pub fn enter_page(
    child: impl IntoElement,
    key: u64,
    cx: &App,
) -> AnyElement {
    rise_with(RiseSpec::PAGE_SHELL, Slot { scope: "page", key, index: 0 }, child, 0.0, cx)
}

/// Entrée d'un bloc de page de l'app, du haut vers le bas. `scope` distingue les
/// groupes d'une même page (page, lignes, cartes…). Les rangs au-delà de
/// `MAX_STAGGER` apparaissent tout de suite, sans enveloppe.
pub fn enter(
    scope: &'static str,
    child: impl IntoElement,
    index: usize,
    key: u64,
    cx: &App,
) -> AnyElement {
    if index >= MAX_STAGGER {
        return child.into_any_element();
    }
    rise_with(RiseSpec::PAGE, Slot { scope, key, index }, child, 0.0, cx)
}

/// Entrée échelonnée avec un réglage donné. `sign` oriente un glissement
/// horizontal ; à 0, l'élément monte seulement.
pub fn rise_with(
    spec: RiseSpec,
    slot: Slot,
    child: impl IntoElement,
    sign: f32,
    cx: &App,
) -> AnyElement {
    let Slot { scope, key, index } = slot;
    let id = ElementId::Name(format!("rise-{scope}-{key}-{index}").into());
    if cx.reduce_motion() {
        return div()
            .child(child)
            .with_animation(
                id,
                Animation::new(Duration::from_millis(dur::SOFT)),
                |el, t| el.opacity(t),
            )
            .into_any_element();
    }
    let delay = spec.base_ms + spec.step_ms * index as f32;
    let duration = spec.duration_ms;
    let distance = spec.distance;
    div()
        .relative()
        .child(child)
        .with_animation(
            id,
            Animation::new(Duration::from_millis((delay + duration) as u64)),
            move |el, t| {
                let p = out_quint(staggered(t, delay, duration));
                let el = el.opacity(p);
                if sign == 0.0 {
                    el.top(px((1.0 - p) * distance))
                } else {
                    el.left(px((1.0 - p) * distance * sign))
                }
            },
        )
        .into_any_element()
}
