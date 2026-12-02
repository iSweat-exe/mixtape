//! Palette de la maquette (fond chaud, accent ambre). L'installeur a la sienne :
//! il ne dépend pas du design system de l'application.

use gpui::{Hsla, Rgba, rgb};

pub const WINDOW: u32 = 0x161513;
pub const CHROME: u32 = 0x121110;
pub const CARD: u32 = 0x1B1A18;
pub const INPUT: u32 = 0x0D0C0B;
pub const INPUT_BORDER: u32 = 0x2E2B27;
pub const LOG_BORDER: u32 = 0x24221F;
pub const OUTLINE: u32 = 0x3A3631;

pub const TEXT: u32 = 0xF1ECE4;
pub const TEXT_SOFT: u32 = 0xCFC7BA;
pub const TEXT_MUTED: u32 = 0xA39B8F;
pub const TEXT_DIM: u32 = 0x6B655C;

pub const ACCENT: u32 = 0xF0A23B;
pub const ACCENT_HOVER: u32 = 0xF5B456;
pub const ON_ACCENT: u32 = 0x1A1206;
pub const LINK: u32 = 0xF6C177;

pub const SUCCESS: u32 = 0x7BC48A;
pub const ON_SUCCESS: u32 = 0x0E1A10;

pub const DANGER: u32 = 0xE77B6B;
pub const DANGER_HOVER: u32 = 0xEE8E80;
pub const ON_DANGER: u32 = 0x1A0B08;
pub const DANGER_SURFACE: u32 = 0x2A1C1A;
pub const DANGER_BORDER: u32 = 0x5A2E28;
pub const DANGER_TEXT: u32 = 0xF0C2BA;

pub const SPOTIFY: u32 = 0x1DB954;
pub const YOUTUBE: u32 = 0xFF3B30;
pub const SOUNDCLOUD: u32 = 0xFF7A1A;
pub const CLOSE_HOVER: u32 = 0xC4473A;

/// Couleur opaque.
pub fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// Couleur `hex` à l'opacité `alpha` (0 à 1).
pub fn ca(
    hex: u32,
    alpha: f32,
) -> Hsla {
    let mut color: Hsla = rgb(hex).into();
    color.a = alpha;
    color
}

/// Voile clair de la maquette : `rgba(241, 236, 228, alpha)`.
pub fn veil(alpha: f32) -> Hsla {
    ca(TEXT, alpha)
}

/// Mélange de deux couleurs dans l'espace RVB (pas en teinte : pas de détour
/// par le cercle chromatique entre deux couleurs voisines).
pub fn mix(
    from: Hsla,
    to: Hsla,
    t: f32,
) -> Hsla {
    let t = t.clamp(0.0, 1.0);
    let (a, b) = (from.to_rgb(), to.to_rgb());
    let lerp = |x: f32, y: f32| x + (y - x) * t;
    Rgba {
        r: lerp(a.r, b.r),
        g: lerp(a.g, b.g),
        b: lerp(a.b, b.b),
        a: lerp(a.a, b.a),
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channels(color: Hsla) -> [f32; 4] {
        let rgba = color.to_rgb();
        [rgba.r, rgba.g, rgba.b, rgba.a]
    }

    fn near(
        a: [f32; 4],
        b: [f32; 4],
    ) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.01)
    }

    #[test]
    fn mix_reaches_both_ends() {
        let (a, b) = (c(ACCENT), c(SUCCESS));
        assert!(near(channels(mix(a, b, 0.0)), channels(a)));
        assert!(near(channels(mix(a, b, 1.0)), channels(b)));
    }

    #[test]
    fn mix_is_clamped() {
        let (a, b) = (c(TEXT), c(WINDOW));
        assert!(near(channels(mix(a, b, -3.0)), channels(a)));
        assert!(near(channels(mix(a, b, 9.0)), channels(b)));
    }

    #[test]
    fn mix_blends_opacity_too() {
        let mid = mix(ca(ACCENT, 0.0), ca(ACCENT, 1.0), 0.5);
        assert!((mid.a - 0.5).abs() < 0.01);
    }

    #[test]
    fn alpha_helpers_keep_the_color() {
        assert!(near(channels(ca(ACCENT, 1.0)), channels(c(ACCENT))));
        assert!((ca(ACCENT, 0.25).a - 0.25).abs() < f32::EPSILON);
        assert!((veil(0.06).a - 0.06).abs() < f32::EPSILON);
    }
}
