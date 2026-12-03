//! Soft glows for the "ambient" background.
//!
//! GPUI can draw neither a radial gradient nor a background blur, and the blur of
//! its shadows is not enough for a glow several hundred pixels wide. So we compute
//! a small radial gradient image once, which GPUI stretches with linear filtering:
//! the result is smooth and costs nothing to display.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use gpui::{Div, Img, ObjectFit, ParentElement, RenderImage, Styled, StyledImage, div, img, px};
use image::{Frame, ImageBuffer, Rgba};
use mixtape_theme::Color;

/// Side of the computed image. Stretched up to ~1000 px, it shows no visible banding.
const SIZE: u32 = 192;

thread_local! {
    static CACHE: RefCell<HashMap<(Color, u8), Arc<RenderImage>>> = RefCell::new(HashMap::new());
}

/// Image of an elliptical glow: `color` at the center with opacity `alpha`,
/// transparent at the edge. The ellipse takes the shape of the element displaying it.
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

/// `img` element ready to place at an absolute position (size set by the caller).
pub fn radial_img(
    color: Color,
    alpha: f32,
) -> Img {
    img(radial(color, alpha)).object_fit(ObjectFit::Fill)
}

/// Margin trimmed around a glow. GPUI packs images into a shared atlas: when
/// stretched, the image samples a few texels from its neighbor at the quad edge,
/// drawing a thin colored line along the glow. The glow is transparent there, so
/// trimming it loses nothing.
const BLEED: f32 = 12.0;

/// `w` × `h` glow at an absolute position, edges trimmed (see [`BLEED`]). Place it
/// with `.top()`, `.left()`, `.right()` or `.bottom()`.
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
        // Soft falloff (smoothstep), close to a CSS radial-gradient "transparent 62 %".
        let t = 1.0 - d;
        let falloff = t * t * (3.0 - 2.0 * t);
        let a = (f32::from(alpha) * falloff).round() as u8;
        // GPUI expects BGRA.
        Rgba([color.b, color.g, color.r, a])
    });
    RenderImage::new(vec![Frame::new(buffer)])
}
