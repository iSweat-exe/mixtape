//! Smooth gradients for GPUI.
//!
//! `linear_gradient` has two color stops and interpolates linearly, which shows as a hard
//! start and a visible band where a fade ends. The cure is the "easing gradient": many
//! stops placed along an easing curve, so the opacity leaves zero and reaches its end
//! value with zero slope. GPUI cannot hold that many stops, so this paints one solid
//! band per device pixel instead, each at the eased opacity of its position: no seams
//! (the bands share exact edges on the pixel grid), no steps, any curve.

use gpui::{App, Bounds, Hsla, Pixels, Window, fill, point, px, size};

/// Smooth start and end (zero slope at both): `3t² - 2t³`.
pub fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Smoother still (`6t⁵ - 15t⁴ + 10t³`): flatter at both ends than [`smoothstep`], for a
/// fade that must be invisible where it begins and where it joins a plain area.
pub fn smootherstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Paints `color` over `bounds`, its opacity going from 0 at the top to `peak` at the
/// bottom along `ease` (a function from 0..1 to 0..1, e.g. [`smootherstep`]).
pub fn paint_fade_down(
    window: &mut Window,
    _cx: &mut App,
    bounds: Bounds<Pixels>,
    color: Hsla,
    peak: f32,
    ease: impl Fn(f32) -> f32,
) {
    let scale = window.scale_factor();
    let height = f32::from(bounds.size.height);
    let bands = ((height * scale).ceil() as usize).clamp(1, 2048);
    let edge = |i: usize| bounds.origin.y + px(i as f32 * height / bands as f32);
    for i in 0..bands {
        let t = (i as f32 + 0.5) / bands as f32;
        let alpha = (ease(t) * peak).clamp(0.0, 1.0);
        if alpha <= 0.0 {
            continue;
        }
        let (top, bottom) = (edge(i), edge(i + 1));
        window.paint_quad(fill(
            Bounds {
                origin: point(bounds.origin.x, top),
                size: size(bounds.size.width, bottom - top),
            },
            color.opacity(alpha),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easings_start_and_end_flat() {
        for f in [smoothstep, smootherstep] {
            assert_eq!(f(0.0), 0.0);
            assert_eq!(f(1.0), 1.0);
            // Zero slope at both ends: the first and last steps are tiny.
            assert!(f(0.02) < 0.01 && 1.0 - f(0.98) < 0.01);
            assert!((f(0.5) - 0.5).abs() < 1e-6);
        }
    }

    #[test]
    fn easings_never_go_back() {
        let mut last = 0.0;
        for i in 0..=200 {
            let v = smootherstep(i as f32 / 200.0);
            assert!(v >= last);
            last = v;
        }
    }
}
