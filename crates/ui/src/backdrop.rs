//! Fond d'image : pochette en cours ou image du thème, réduite, floutée, et
//! couleur dominante pour l'accent tiré de la pochette.
//!
//! GPUI ne sait pas flouter une image à l'affichage : on la réduit (le fond est
//! flou de toute façon, une petite image étirée suffit) puis on la floute une
//! fois, en arrière-plan. Le résultat est une [`RenderImage`] prête à dessiner.

use std::path::Path;
use std::sync::Arc;

use gpui::RenderImage;
use image::{Frame, ImageBuffer, Rgba, RgbaImage, imageops};
use mixtape_theme::Color;

/// Plus grand côté de l'image floutée.
const MAX_SIDE: u32 = 360;
/// Largeur de référence de la fenêtre pour convertir le flou en pixels d'image.
const REFERENCE_WIDTH: f32 = 1440.0;

/// Image floutée et couleur dominante d'un fichier.
#[derive(Debug, Clone)]
pub struct Prepared {
    pub image: Arc<RenderImage>,
    pub dominant: Option<Color>,
}

/// Lit, réduit et floute une image (bloquant : à lancer en arrière-plan).
/// `blur` est un rayon en pixels d'écran, comme dans les réglages.
pub fn prepare(path: &Path, blur: f32) -> Result<Prepared, String> {
    let decoded = decode(path)?;
    let small = decoded.thumbnail(MAX_SIDE, MAX_SIDE).to_rgba8();
    let dominant = dominant_color(&small);
    let sigma = blur.max(0.0) * small.width() as f32 / REFERENCE_WIDTH;
    let blurred = if sigma >= 0.5 {
        imageops::fast_blur(&small, sigma)
    } else {
        small
    };
    Ok(Prepared {
        image: Arc::new(to_render_image(blurred)),
        dominant,
    })
}

/// Couleur dominante seule (pour l'accent, sans flou).
pub fn dominant_of(path: &Path) -> Option<Color> {
    let decoded = decode(path).ok()?;
    dominant_color(&decoded.thumbnail(48, 48).to_rgba8())
}

fn decode(path: &Path) -> Result<image::DynamicImage, String> {
    image::ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?
        .decode()
        .map_err(|e| e.to_string())
}

/// Image GPUI depuis des pixels BGRA (une image de vidéo).
pub fn from_bgra(width: u32, height: u32, bgra: Vec<u8>) -> Option<Arc<RenderImage>> {
    let buffer = ImageBuffer::<Rgba<u8>, _>::from_raw(width, height, bgra)?;
    Some(Arc::new(RenderImage::new(vec![Frame::new(buffer)])))
}

/// Taille de l'image du visualiseur : floue et étirée, inutile d'aller plus haut.
const VIZ_W: u32 = 192;
const VIZ_H: u32 = 108;

/// Image d'un visualiseur audio : une barre par niveau (0 à 1), du bas vers le
/// haut, dégradées de `fg` posées sur `bg`, puis très floutées. `blur` est un
/// rayon en pixels d'écran, comme dans les réglages.
pub fn visualizer_frame(levels: &[f32], bg: Color, fg: Color, blur: f32) -> Arc<RenderImage> {
    let mut img = RgbaImage::from_pixel(VIZ_W, VIZ_H, Rgba([bg.b, bg.g, bg.r, 255]));
    let n = levels.len().max(1) as u32;
    let slot = VIZ_W as f32 / n as f32;
    let top = fg.mix(Color::WHITE, 0.35);
    for (i, level) in levels.iter().enumerate() {
        let height = (level.clamp(0.0, 1.0) * VIZ_H as f32 * 0.85).round() as u32;
        if height == 0 {
            continue;
        }
        let x0 = (i as f32 * slot + slot * 0.12).round() as u32;
        let x1 = (((i + 1) as f32 * slot) - slot * 0.12).round() as u32;
        for y in (VIZ_H - height)..VIZ_H {
            // 0 au pied de la barre, 1 à son sommet.
            let t = (VIZ_H - 1 - y) as f32 / height as f32;
            let c = fg.mix(top, t);
            // Plus lumineux près du sommet, éteint au pied.
            let strength = 0.45 + 0.55 * t;
            let px = Rgba([
                lerp_u8(bg.b, c.b, strength),
                lerp_u8(bg.g, c.g, strength),
                lerp_u8(bg.r, c.r, strength),
                255,
            ]);
            for x in x0..x1.min(VIZ_W) {
                img.put_pixel(x, y, px);
            }
        }
    }
    // Toujours doux, même avec un flou réglé au plus bas.
    let sigma = (blur.max(24.0) * VIZ_W as f32 / REFERENCE_WIDTH).max(2.0);
    Arc::new(RenderImage::new(vec![Frame::new(imageops::fast_blur(
        &img, sigma,
    ))]))
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t.clamp(0.0, 1.0)).round() as u8
}

fn to_render_image(mut rgba: RgbaImage) -> RenderImage {
    // GPUI attend du BGRA.
    for p in rgba.pixels_mut() {
        p.0.swap(0, 2);
    }
    RenderImage::new(vec![Frame::new(rgba)])
}

/// Moyenne des pixels pondérée par leur saturation et leur luminosité : un fond
/// gris ne noie pas la couleur d'un sujet.
pub fn dominant_color(img: &RgbaImage) -> Option<Color> {
    let (mut r, mut g, mut b, mut w) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for p in img.pixels() {
        let [pr, pg, pb, pa] = p.0;
        if pa < 128 {
            continue;
        }
        let (_, s, l) = hsl(Color::rgb(pr, pg, pb));
        let weight = 0.05 + f64::from(s) * (1.0 - (f64::from(l) - 0.5).abs() * 2.0);
        r += f64::from(pr) * weight;
        g += f64::from(pg) * weight;
        b += f64::from(pb) * weight;
        w += weight;
    }
    (w > 0.0).then(|| Color::rgb((r / w) as u8, (g / w) as u8, (b / w) as u8))
}

/// Accent lisible tiré d'une couleur de pochette : saturation et luminosité
/// ramenées dans une plage utile, puis contraste d'au moins 3:1 avec la
/// surface (garde-fou). Renvoie (accent, texte posé sur l'accent).
pub fn accent_from(color: Color, surface: Color, dark: bool) -> (Color, Color) {
    let (h, s, l) = hsl(color);
    let s = s.clamp(0.45, 0.85);
    let l = if dark {
        l.clamp(0.55, 0.70)
    } else {
        l.clamp(0.30, 0.45)
    };
    let toward = if dark { Color::WHITE } else { Color::BLACK };
    let accent = from_hsl(h, s, l).readable_on(surface, toward, 3.0);
    let dark_ink = Color::rgb(0x1A, 0x12, 0x06);
    let on = if accent.contrast_ratio(dark_ink) >= accent.contrast_ratio(Color::WHITE) {
        dark_ink
    } else {
        Color::WHITE
    };
    (accent, on)
}

fn hsl(c: Color) -> (f32, f32, f32) {
    let (r, g, b) = (
        f32::from(c.r) / 255.0,
        f32::from(c.g) / 255.0,
        f32::from(c.b) / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < f32::EPSILON {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if max == r {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    (h, s, l)
}

fn from_hsl(h: f32, s: f32, l: f32) -> Color {
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let channel = |t: f32| {
        let t = t.rem_euclid(1.0);
        let v = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        (v.clamp(0.0, 1.0) * 255.0).round() as u8
    };
    Color::rgb(channel(h + 1.0 / 3.0), channel(h), channel(h - 1.0 / 3.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsl_round_trip() {
        for c in [
            Color::rgb(0xF0, 0xA2, 0x3B),
            Color::rgb(0x8F, 0xB8, 0xA8),
            Color::rgb(10, 20, 200),
        ] {
            let (h, s, l) = hsl(c);
            let back = from_hsl(h, s, l);
            assert!(
                (i16::from(back.r) - i16::from(c.r)).abs() <= 1,
                "{c:?} → {back:?}"
            );
            assert!(
                (i16::from(back.b) - i16::from(c.b)).abs() <= 1,
                "{c:?} → {back:?}"
            );
        }
    }

    #[test]
    fn accent_stays_readable_on_dark_surface() {
        let surface = Color::rgb(0x12, 0x11, 0x10);
        for c in [
            Color::rgb(5, 5, 5),
            Color::rgb(30, 10, 120),
            Color::rgb(250, 250, 250),
        ] {
            let (accent, on) = accent_from(c, surface, true);
            assert!(accent.contrast_ratio(surface) >= 3.0, "{accent:?}");
            assert!(accent.contrast_ratio(on) >= 3.0, "{accent:?} / {on:?}");
        }
    }

    #[test]
    fn dominant_prefers_saturated_pixels() {
        let mut img = RgbaImage::from_pixel(10, 10, Rgba([128, 128, 128, 255]));
        for x in 0..3 {
            img.put_pixel(x, 0, Rgba([230, 40, 40, 255]));
        }
        let d = dominant_color(&img).unwrap();
        assert!(d.r > d.g + 10, "{d:?}");
    }
}
