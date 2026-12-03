//! Hooking the curves up to GPUI.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt, AnyElement, App, ElementId, Entity, Hsla, MouseButton, Rgba,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::curves::{Spring, Tween, out_cubic, out_quint, staggered};

/// Common durations (ms). Short for everyday use; key moments (success, first launch) take
/// their own, longer durations.
pub mod dur {
    /// Hover, press, toggle switch flip.
    pub const FAST: u64 = 120;
    /// State change of a component (active icon, tab, menu).
    pub const BASE: u64 = 180;
    /// Entrance of a block or page.
    pub const SLOW: u64 = 320;
    /// Fade kept with "Reduce motion": no movement, but no abrupt jump either.
    pub const SOFT: u64 = 100;
}

/// Value of `id` that slides toward `target` over `ms` milliseconds. Requests the next
/// frames as long as it moves.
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

/// Value of `id` that reaches `target` like a spring: when interrupted, it keeps its speed
/// (no jerk). `response_ms`: snappiness (smaller, snappier); `damping`: 1 without bounce,
/// 0.6 to 0.8 for a slight bounce. With "Reduce motion": short fade, no bounce. Returns the
/// value and `true` once arrived and still (the value may overshoot the target during a
/// bounce).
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

/// `spring_full` without the arrival flag.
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

/// For values that don't move in space (opacity, tint, fill): a spring without bounce.
/// `ms` is the roughly visible duration of the fade.
pub fn fade(
    id: impl Into<ElementId>,
    target: f32,
    ms: u64,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    // A critically damped spring reaches ~95% in 0.75 × its response.
    spring(id, target, ms * 4 / 3, 1.0, window, cx).clamp(0.0, 1.0)
}

/// Spec of a staggered entrance.
#[derive(Debug, Clone, Copy)]
pub struct RiseSpec {
    /// Delay of the first element (ms).
    pub base_ms: f32,
    /// Extra delay per rank (ms).
    pub step_ms: f32,
    /// Duration of an element's entrance (ms).
    pub duration_ms: f32,
    /// Rise or slide distance (px).
    pub distance: f32,
}

impl RiseSpec {
    /// Installer screens: slow, expressive.
    pub const SCREEN: Self = Self {
        base_ms: 60.0,
        step_ms: 45.0,
        duration_ms: 380.0,
        distance: 18.0,
    };
    /// App page blocks and rows: short, so a click is never kept waiting.
    pub const PAGE: Self = Self {
        base_ms: 0.0,
        step_ms: 32.0,
        duration_ms: 260.0,
        distance: 12.0,
    };
    /// The whole page, under its own blocks: just a breath (fade, 6 px).
    pub const PAGE_SHELL: Self = Self {
        base_ms: 0.0,
        step_ms: 0.0,
        duration_ms: 220.0,
        distance: 6.0,
    };
}

/// Identity of an entry: the group (`scope`), the screen visit (`key`, which changes to
/// replay the entry) and the rank within the group.
#[derive(Debug, Clone, Copy)]
pub struct Slot {
    pub scope: &'static str,
    pub key: u64,
    pub index: usize,
}

/// Past this rank, a page entry is no longer animated: a long list must not cascade.
pub const MAX_STAGGER: usize = 12;

/// Entrance of an installer screen element: rises 18 px while appearing, in turn (`index`)
/// within the screen identified by `key`. Change `key` on every screen change to replay
/// the entrance.
pub fn rise(
    child: impl IntoElement,
    index: usize,
    key: u64,
    sign: f32,
    cx: &App,
) -> AnyElement {
    rise_with(RiseSpec::SCREEN, Slot { scope: "screen", key, index }, child, sign, cx)
}

/// Entrance of the whole page: fade and a slight breath, under the entrance of its blocks.
pub fn enter_page(
    child: impl IntoElement,
    key: u64,
    cx: &App,
) -> AnyElement {
    rise_with(RiseSpec::PAGE_SHELL, Slot { scope: "page", key, index: 0 }, child, 0.0, cx)
}

/// Entrance of an app page block, from top to bottom. `scope` tells apart the groups of one
/// page (page, rows, cards…). Ranks beyond `MAX_STAGGER` appear right away, without wrapper.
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

/// Animates the element itself (no wrapper: its flex rules stay intact), for content that
/// changes: new track, new message. Replays when `slot` changes.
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

/// Staggered entrance with a given spec. `sign` orients a horizontal slide; at 0, the
/// element only rises.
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

/// Interpolates two colors (premultiplied alpha: a transparent background does not
/// "pass through" black midway).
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

/// Interaction flags of an element (mouse over, button pressed).
#[derive(Debug, Default)]
struct Flags {
    hover: bool,
    press: bool,
}

/// Hover and press of an element, smoothed over time: `hover` and `press` go from 0 to 1
/// (instant for `press` with "Reduce motion", short fade for `hover`). Hook them up to the
/// element with `attach`.
#[derive(Debug, Clone)]
pub struct Interact {
    pub hover: f32,
    pub press: f32,
    /// Raw state (not smoothed): to drive other animations that have their own curve.
    pub hovered: bool,
    pub pressed: bool,
    flags: Entity<Flags>,
}

/// Hover liveliness (spring without bounce) and press (slight bounce on release: the
/// button "comes back" with a small kick).
const HOVER_MS: u64 = 160;
const PRESS_MS: u64 = 150;
const PRESS_DAMPING: f32 = 0.62;

/// Hover/press state of `id`, read in `render` then hooked up to the element with
/// `Interact::attach`.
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
    Interact { hover, press, hovered, pressed, flags }
}

impl Interact {
    /// Hooks the element up to hover and press tracking.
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
                // Leaving the element cancels the current press.
                set(&a, Some(*hovered), (!*hovered).then_some(false), cx);
            })
            .on_mouse_down(MouseButton::Left, move |_, _, cx| set(&b, None, Some(true), cx))
            .on_mouse_up(MouseButton::Left, move |_, _, cx| set(&c, None, Some(false), cx))
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| set(&d, None, Some(false), cx))
    }
}

/// Click counter for a ripple: each click replays one.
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

/// Marks a click: call from the element's click handler.
pub fn ripple_click(
    clicks: &Entity<u32>,
    cx: &mut App,
) {
    clicks.update(cx, |n, cx| {
        *n = n.wrapping_add(1);
        cx.notify();
    });
}

/// Ripple duration (ms).
const RIPPLE_MS: u64 = 520;

/// Ring that grows from `from` to `to` pixels while fading, centered on the parent (which
/// must be `relative`). `None` without a click or with "Reduce motion".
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
    // `flex_none`: the ring overflows its container, flex must not squash it into an oval.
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
        assert!(mid.r > 0.99 && mid.g > 0.99 && mid.b > 0.99, "no passing through black");
        assert!((mid.a - 0.05).abs() < 1e-3);
    }

    #[test]
    fn page_entrances_stay_short() {
        // The last animated block of a page enters in under half a second.
        let last = RiseSpec::PAGE.base_ms
            + RiseSpec::PAGE.step_ms * (MAX_STAGGER - 1) as f32
            + RiseSpec::PAGE.duration_ms;
        assert!(last < 700.0, "{last} ms");
    }
}
