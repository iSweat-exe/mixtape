//! Halo ambré en haut à gauche de la barre latérale.
//!
//! GPUI n'a pas de dégradé radial : on précalcule l'image une fois (la maquette
//! dit `radial-gradient(260px 220px at 0 0, ambre à 18 %, transparent 70 %)`).

use std::sync::Arc;

use gpui::RenderImage;
use image::{Frame, ImageBuffer, Rgba};

use super::palette::ACCENT;

pub const WIDTH: u32 = 260;
pub const HEIGHT: u32 = 220;
/// Opacité au centre du halo.
const PEAK: f32 = 0.18;
/// Fraction du rayon où le halo s'éteint.
const REACH: f32 = 0.70;

/// Opacité du halo à `(x, y)` pixels du coin : décroît linéairement jusqu'à `REACH`
/// du rayon elliptique.
pub fn alpha_at(
    x: f32,
    y: f32,
) -> f32 {
    let d = ((x / WIDTH as f32).powi(2) + (y / HEIGHT as f32).powi(2)).sqrt();
    (PEAK * (1.0 - d / REACH)).max(0.0)
}

/// Pixels BGRA, alpha prémultiplié (ce que GPUI attend d'une `RenderImage`).
pub fn pixels() -> Vec<u8> {
    let (r, g, b) =
        (((ACCENT >> 16) & 0xFF) as f32, ((ACCENT >> 8) & 0xFF) as f32, (ACCENT & 0xFF) as f32);
    let mut out = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let a = alpha_at(x as f32 + 0.5, y as f32 + 0.5);
            out.extend_from_slice(&[
                (b * a) as u8,
                (g * a) as u8,
                (r * a) as u8,
                (a * 255.0) as u8,
            ]);
        }
    }
    out
}

pub fn image() -> Option<Arc<RenderImage>> {
    let buffer = ImageBuffer::<Rgba<u8>, _>::from_raw(WIDTH, HEIGHT, pixels())?;
    Some(Arc::new(RenderImage::new(vec![Frame::new(buffer)])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_halo_is_strongest_in_the_corner() {
        assert!((alpha_at(0.0, 0.0) - PEAK).abs() < 1e-6);
        assert!(alpha_at(0.0, 0.0) > alpha_at(40.0, 40.0));
        assert!(alpha_at(40.0, 40.0) > alpha_at(120.0, 100.0));
    }

    #[test]
    fn the_halo_fades_out_before_the_edges() {
        assert_eq!(alpha_at(WIDTH as f32, HEIGHT as f32), 0.0);
        assert_eq!(alpha_at(WIDTH as f32 * REACH, 0.0), 0.0);
        assert_eq!(alpha_at(0.0, HEIGHT as f32 * REACH), 0.0);
    }

    #[test]
    fn the_halo_never_exceeds_its_peak() {
        for y in (0..HEIGHT).step_by(11) {
            for x in (0..WIDTH).step_by(13) {
                let a = alpha_at(x as f32, y as f32);
                assert!((0.0..=PEAK).contains(&a), "({x}, {y}) : {a}");
            }
        }
    }

    #[test]
    fn pixel_buffer_has_the_right_size() {
        assert_eq!(pixels().len(), (WIDTH * HEIGHT * 4) as usize);
        assert!(image().is_some());
    }

    #[test]
    fn colors_are_premultiplied() {
        let px = pixels();
        // Premier pixel : presque toute l'opacité, donc l'ambre presque plein, mais
        // jamais au-dessus de son opacité.
        let (b, g, r, a) = (px[0], px[1], px[2], px[3]);
        assert!(a > 40 && a < 50, "alpha : {a}");
        assert!(r <= a && g <= a && b <= a);
        // Dernier pixel : transparent.
        let last = &px[px.len() - 4..];
        assert_eq!(last, [0, 0, 0, 0]);
    }
}
