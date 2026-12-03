//! Branchement des courbes sur GPUI.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt, AnyElement, App, ElementId, Entity, Hsla, MouseButton, Rgba,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::curves::{Spring, Tween, out_cubic, out_quint, staggered};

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

/// Valeur de `id` qui rejoint `target` comme un ressort : interrompue, elle garde sa
/// vitesse (pas de saccade). `response_ms` : vivacité (plus petit, plus vif) ;
/// `damping` : 1 sans rebond, 0,6 à 0,8 pour un rebond léger. Avec « Réduire les
/// animations » : fondu court, sans rebond. Renvoie la valeur et `true` une fois
/// arrivée et immobile (la valeur peut dépasser la cible pendant un rebond).
pub fn spring_full(
    id: impl Into<ElementId>,
    target: f32,
    response_ms: u64,
    damping: f32,
    window: &mut Window,
    cx: &mut App,
) -> (f32, bool) {
    let state = window.use_keyed_state(id, cx, |_, _| Spring::new(target));
    let (response, damping) =
        if cx.reduce_motion() { (response_ms.min(dur::SOFT), 1.0) } else { (response_ms, damping) };
    let now = Instant::now();
    let (value, settled) = state.update(cx, |s, _| {
        s.set_target(target);
        s.advance(now, response as f32 / 1000.0, damping);
        (s.value(), s.settled())
    });
    if !settled {
        window.request_animation_frame();
    }
    (value, settled)
}

/// `spring_full` sans l'indicateur d'arrivée.
pub fn spring(
    id: impl Into<ElementId>,
    target: f32,
    response_ms: u64,
    damping: f32,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    spring_full(id, target, response_ms, damping, window, cx).0
}

/// Pour les valeurs qui ne bougent pas dans l'espace (opacité, teinte, remplissage) :
/// un ressort sans rebond. `ms` est la durée à peu près visible du fondu.
pub fn fade(
    id: impl Into<ElementId>,
    target: f32,
    ms: u64,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    // Un ressort critique atteint ~95 % en 0,75 × sa réponse.
    spring(id, target, ms * 4 / 3, 1.0, window, cx).clamp(0.0, 1.0)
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
    pub const SCREEN: Self = Self {
        base_ms: 60.0,
        step_ms: 45.0,
        duration_ms: 380.0,
        distance: 18.0,
    };
    /// Blocs et lignes d'une page de l'app : court, pour ne jamais faire attendre un clic.
    pub const PAGE: Self = Self {
        base_ms: 0.0,
        step_ms: 32.0,
        duration_ms: 260.0,
        distance: 12.0,
    };
    /// La page entière, sous ses propres blocs : un simple souffle (fondu, 6 px).
    pub const PAGE_SHELL: Self = Self {
        base_ms: 0.0,
        step_ms: 0.0,
        duration_ms: 220.0,
        distance: 6.0,
    };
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

/// Anime l'élément lui-même (sans enveloppe : ses règles de flex restent
/// intactes), pour un contenu qui change : nouvelle piste, nouveau message. Se
/// rejoue quand `slot` change.
pub fn rise_on<E: IntoElement + Styled + 'static>(
    spec: RiseSpec,
    slot: Slot,
    element: E,
    sign: f32,
    cx: &App,
) -> AnyElement {
    let Slot { scope, key, index } = slot;
    let id = ElementId::Name(format!("rise-on-{scope}-{key}-{index}").into());
    if cx.reduce_motion() {
        return element
            .with_animation(id, Animation::new(Duration::from_millis(dur::SOFT)), |el, t| {
                el.opacity(t)
            })
            .into_any_element();
    }
    let delay = spec.base_ms + spec.step_ms * index as f32;
    let duration = spec.duration_ms;
    let distance = spec.distance;
    element
        .relative()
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
            .with_animation(id, Animation::new(Duration::from_millis(dur::SOFT)), |el, t| {
                el.opacity(t)
            })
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

/// Interpole deux couleurs (alpha prémultiplié : un fond transparent ne
/// « traverse » pas le noir en route).
pub fn lerp_color(
    a: Hsla,
    b: Hsla,
    t: f32,
) -> Hsla {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.0 {
        return a;
    }
    if t >= 1.0 {
        return b;
    }
    let (a, b) = (Rgba::from(a), Rgba::from(b));
    let alpha = a.a + (b.a - a.a) * t;
    if alpha <= f32::EPSILON {
        return gpui::transparent_black();
    }
    let mix = |x: f32, y: f32| (x * a.a + (y * b.a - x * a.a) * t) / alpha;
    Rgba {
        r: mix(a.r, b.r),
        g: mix(a.g, b.g),
        b: mix(a.b, b.b),
        a: alpha,
    }
    .into()
}

/// Indicateurs d'interaction d'un élément (souris dessus, bouton enfoncé).
#[derive(Debug, Default)]
struct Flags {
    hover: bool,
    press: bool,
}

/// Survol et appui d'un élément, lissés dans le temps : `hover` et `press` vont
/// de 0 à 1 (instantanés avec « Réduire les animations » pour `press`, fondu court
/// pour `hover`). À brancher sur l'élément avec `attach`.
#[derive(Debug, Clone)]
pub struct Interact {
    pub hover: f32,
    pub press: f32,
    flags: Entity<Flags>,
}

/// Vivacité du survol (ressort sans rebond) et de l'appui (rebond léger au
/// relâchement : le bouton « revient » avec un petit élan).
const HOVER_MS: u64 = 160;
const PRESS_MS: u64 = 150;
const PRESS_DAMPING: f32 = 0.62;

/// État de survol/appui de `id`, à lire dans `render` puis à brancher sur
/// l'élément avec `Interact::attach`.
pub fn interact(
    id: &ElementId,
    window: &mut Window,
    cx: &mut App,
) -> Interact {
    let key = |name: &'static str| ElementId::NamedChild(Arc::new(id.clone()), name.into());
    let flags = window.use_keyed_state(key("flags"), cx, |_, _| Flags::default());
    let (hovered, pressed) = {
        let f = flags.read(cx);
        (f.hover, f.press)
    };
    let hover = spring(key("hover"), f32::from(u8::from(hovered)), HOVER_MS, 1.0, window, cx)
        .clamp(0.0, 1.0);
    let press =
        spring(key("press"), f32::from(u8::from(pressed)), PRESS_MS, PRESS_DAMPING, window, cx);
    Interact { hover, press, flags }
}

impl Interact {
    /// Relie l'élément au suivi du survol et de l'appui.
    pub fn attach<E: StatefulInteractiveElement>(
        &self,
        element: E,
    ) -> E {
        let set =
            |flags: &Entity<Flags>, hover: Option<bool>, press: Option<bool>, cx: &mut App| {
                flags.update(cx, |f, cx| {
                    let before = (f.hover, f.press);
                    f.hover = hover.unwrap_or(f.hover);
                    f.press = press.unwrap_or(f.press);
                    if before != (f.hover, f.press) {
                        cx.notify();
                    }
                });
            };
        let (a, b, c, d) =
            (self.flags.clone(), self.flags.clone(), self.flags.clone(), self.flags.clone());
        element
            .on_hover(move |hovered, _, cx| {
                // Quitter l'élément annule l'appui en cours.
                set(&a, Some(*hovered), (!*hovered).then_some(false), cx);
            })
            .on_mouse_down(MouseButton::Left, move |_, _, cx| set(&b, None, Some(true), cx))
            .on_mouse_up(MouseButton::Left, move |_, _, cx| set(&c, None, Some(false), cx))
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| set(&d, None, Some(false), cx))
    }
}

/// Compteur de clics d'une ondulation : chaque clic en rejoue une.
pub fn ripple_clicks(
    id: &ElementId,
    window: &mut Window,
    cx: &mut App,
) -> Entity<u32> {
    window.use_keyed_state(
        ElementId::NamedChild(Arc::new(id.clone()), "ripple".into()),
        cx,
        |_, _| 0,
    )
}

/// Marque un clic : à appeler dans le gestionnaire de clic de l'élément.
pub fn ripple_click(
    clicks: &Entity<u32>,
    cx: &mut App,
) {
    clicks.update(cx, |n, cx| {
        *n = n.wrapping_add(1);
        cx.notify();
    });
}

/// Durée de l'ondulation (ms).
const RIPPLE_MS: u64 = 520;

/// Anneau qui grossit de `from` à `to` pixels en s'effaçant, centré sur le
/// parent (qui doit être `relative`). `None` sans clic ou avec « Réduire les
/// animations ».
pub fn ripple_ring(
    id: &ElementId,
    count: u32,
    (from, to): (f32, f32),
    color: Hsla,
    cx: &App,
) -> Option<AnyElement> {
    if count == 0 || cx.reduce_motion() {
        return None;
    }
    let anim_id = ElementId::NamedChild(Arc::new(id.clone()), format!("ring-{count}").into());
    // `flex_none` : l'anneau dépasse son conteneur, flex ne doit pas l'écraser
    // en ovale.
    let ring = div().flex_none().rounded_full().border_2().border_color(color).with_animation(
        anim_id,
        Animation::new(Duration::from_millis(RIPPLE_MS)),
        move |el, t| {
            let p = out_cubic(t);
            let size = from + (to - from) * p;
            el.size(px(size)).opacity(0.7 * (1.0 - p))
        },
    );
    Some(
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(ring)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba(
        r: f32,
        g: f32,
        b: f32,
        a: f32,
    ) -> Hsla {
        Rgba { r, g, b, a }.into()
    }

    fn close(
        a: Hsla,
        b: Hsla,
    ) -> bool {
        let (a, b) = (Rgba::from(a), Rgba::from(b));
        (a.r - b.r).abs() < 1e-3
            && (a.g - b.g).abs() < 1e-3
            && (a.b - b.b).abs() < 1e-3
            && (a.a - b.a).abs() < 1e-3
    }

    #[test]
    fn lerp_color_reaches_both_ends() {
        let (a, b) = (rgba(1.0, 0.0, 0.0, 1.0), rgba(0.0, 0.0, 1.0, 1.0));
        assert!(close(lerp_color(a, b, 0.0), a));
        assert!(close(lerp_color(a, b, 1.0), b));
        assert!(close(lerp_color(a, b, 0.5), rgba(0.5, 0.0, 0.5, 1.0)));
    }

    #[test]
    fn lerp_color_from_transparent_keeps_the_target_hue() {
        let target = rgba(1.0, 1.0, 1.0, 0.1);
        let mid = Rgba::from(lerp_color(gpui::transparent_black(), target, 0.5));
        assert!(mid.r > 0.99 && mid.g > 0.99 && mid.b > 0.99, "pas de passage par le noir");
        assert!((mid.a - 0.05).abs() < 1e-3);
    }

    #[test]
    fn page_entrances_stay_short() {
        // Le dernier bloc animé d'une page entre en moins d'une demi-seconde.
        let last = RiseSpec::PAGE.base_ms
            + RiseSpec::PAGE.step_ms * (MAX_STAGGER - 1) as f32
            + RiseSpec::PAGE.duration_ms;
        assert!(last < 700.0, "{last} ms");
    }
}
