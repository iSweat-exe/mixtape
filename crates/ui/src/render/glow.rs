//! Halos doux pour le fond « ambiant ».
//!
//! GPUI ne sait dessiner ni dégradé radial ni flou d'arrière-plan, et le flou de
//! ses ombres ne suffit pas pour un halo de plusieurs centaines de pixels. On
//! calcule donc une fois une petite image de dégradé radial, que GPUI étire avec
//! un filtrage linéaire : le résultat est lisse et ne coûte rien à l'affichage.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use gpui::{Div, Img, ObjectFit, ParentElement, RenderImage, Styled, StyledImage, div, img, px};
use image::{Frame, ImageBuffer, Rgba};
use mixtape_theme::Color;

/// Côté de l'image calculée. Étirée jusqu'à ~1000 px, elle reste sans palier visible.
const SIZE: u32 = 192;

thread_local! {
    static CACHE: RefCell<HashMap<(Color, u8), Arc<RenderImage>>> = RefCell::new(HashMap::new());
}

/// Image d'un halo elliptique : `color` au centre avec l'opacité `alpha`,
/// transparent au bord. L'ellipse prend la forme de l'élément qui l'affiche.
pub fn radial(
    color: Color,
    alpha: f32,
) -> Arc<RenderImage> {
    let alpha_byte = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    CACHE.with(|cache| {
        Arc::clone(
            cache
                .borrow_mut()
                .entry((color, alpha_byte))
                .or_insert_with(|| Arc::new(render(color, alpha_byte))),
        )
    })
}

/// Élément `img` prêt à placer en position absolue (taille à fixer par l'appelant).
pub fn radial_img(
    color: Color,
    alpha: f32,
) -> Img {
    img(radial(color, alpha)).object_fit(ObjectFit::Fill)
}

/// Marge rognée autour d'un halo. GPUI range les images dans un atlas commun :
/// étirée plusieurs fois, l'image échantillonne en bord de quad quelques texels
/// de sa voisine, ce qui dessine une fine ligne colorée au bord du halo. Le halo
/// est transparent à cet endroit : on ne perd rien en le coupant.
const BLEED: f32 = 12.0;

/// Halo de `w` × `h` en position absolue, bords rognés (voir [`BLEED`]).
/// À placer avec `.top()`, `.left()`, `.right()` ou `.bottom()`.
pub fn halo(
    color: Color,
    alpha: f32,
    w: f32,
    h: f32,
) -> Div {
    div()
        .absolute()
        .w(px(w - 2.0 * BLEED))
        .h(px(h - 2.0 * BLEED))
        .overflow_hidden()
        .child(
            radial_img(color, alpha)
                .absolute()
                .w(px(w))
                .h(px(h))
                .top(px(-BLEED))
                .left(px(-BLEED)),
        )
}

fn render(
    color: Color,
    alpha: u8,
) -> RenderImage {
    let center = (SIZE as f32 - 1.0) / 2.0;
    let buffer = ImageBuffer::from_fn(SIZE, SIZE, |x, y| {
        let dx = (x as f32 - center) / center;
        let dy = (y as f32 - center) / center;
        let d = (dx * dx + dy * dy).sqrt().min(1.0);
        // Décroissance douce (smoothstep), proche d'un radial-gradient CSS « transparent 62 % ».
        let t = 1.0 - d;
        let falloff = t * t * (3.0 - 2.0 * t);
        let a = (f32::from(alpha) * falloff).round() as u8;
        // GPUI attend du BGRA.
        Rgba([color.b, color.g, color.r, a])
    });
    RenderImage::new(vec![Frame::new(buffer)])
}
