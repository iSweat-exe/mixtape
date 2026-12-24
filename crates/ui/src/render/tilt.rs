//! Tilted thumbnails (the "fan" of a card).
//!
//! GPUI draws an image axis-aligned only: no rotation. So each tilted thumbnail is baked on
//! the CPU, one image per angle (half-degree steps), with its ring and its drop shadow
//! already in it. Baking a ~160×180 px sprite takes well under a millisecond, and the
//! results are kept: during an animation each angle is only computed once.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use gpui::RenderImage;
use image::{Frame, RgbaImage, imageops};

/// Ring around the thumbnail (CSS `0 0 0 2px #1b1b1d`), in logical pixels.
const RING: f32 = 2.0;
const RING_COLOR: [f32; 3] = [27.0 / 255.0, 27.0 / 255.0, 29.0 / 255.0];
/// Shadow (CSS `0 10px 20px -8px rgba(0,0,0,.8)`), in logical pixels.
const SHADOW_DY: f32 = 10.0;
const SHADOW_BLUR: f32 = 20.0;
const SHADOW_SPREAD: f32 = -8.0;
const SHADOW_ALPHA: f32 = 0.8;
/// Beyond this many baked sprites, the cache starts over.
const MAX_CACHED: usize = 512;

/// Size of a thumbnail, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thumb {
    pub width: f32,
    pub height: f32,
    pub radius: f32,
}

impl Thumb {
    /// Margin around the thumbnail in its sprite: room for the rotation, the ring and the
    /// shadow.
    pub fn pad(self) -> f32 {
        (self.height * 0.45).ceil()
    }
}

/// A baked sprite: draw it centered on the thumbnail's center, at `width` × `height`
/// logical pixels.
#[derive(Debug, Clone)]
pub struct Baked {
    pub image: Arc<RenderImage>,
    pub width: f32,
    pub height: f32,
}

type SpriteKey = (PathBuf, u32, u32, u32, i32);
type SourceKey = (PathBuf, u32, u32);

#[derive(Default)]
struct Cache {
    sources: HashMap<SourceKey, Option<Arc<RgbaImage>>>,
    sprites: HashMap<SpriteKey, Baked>,
    warmed: std::collections::HashSet<(PathBuf, u32, u32, u32)>,
}

fn cache() -> &'static Mutex<Cache> {
    static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();
    CACHE.get_or_init(Mutex::default)
}

/// Sprite of the thumbnail `path` tilted by `degrees` (clockwise), for a display scale of
/// `scale`. `None` if the image cannot be read.
pub fn baked(
    path: &Path,
    thumb: Thumb,
    degrees: f32,
    scale: f32,
) -> Option<Baked> {
    let scale = scale.clamp(1.0, 4.0);
    // Half-degree steps: finer than the eye can tell on a 60 px thumbnail.
    let step = (degrees.clamp(-45.0, 45.0) * 2.0).round() as i32;
    bake_step(path, thumb, step, scale)
}

fn bake_step(
    path: &Path,
    thumb: Thumb,
    step: i32,
    scale: f32,
) -> Option<Baked> {
    let milli = |v: f32| (v * 1000.0).round() as u32;
    let key: SpriteKey =
        (path.to_path_buf(), milli(thumb.width), milli(thumb.height), milli(scale), step);
    let (w, h) = ((thumb.width * scale).round() as u32, (thumb.height * scale).round() as u32);
    let source_key: SourceKey = (path.to_path_buf(), w, h);
    let cached_source = {
        let guard = cache().lock().ok()?;
        if let Some(hit) = guard.sprites.get(&key) {
            return Some(hit.clone());
        }
        guard.sources.get(&source_key).cloned()
    };
    // Decoding and baking happen outside the lock: the UI thread must never wait for a
    // background warm-up.
    let source = match cached_source {
        Some(known) => known?,
        None => {
            let loaded = load_cover(path, w, h).map(Arc::new);
            cache().lock().ok()?.sources.insert(source_key, loaded.clone());
            loaded?
        }
    };
    let pad = thumb.pad();
    let sprite_w = ((thumb.width + 2.0 * pad) * scale).ceil() as u32;
    let sprite_h = ((thumb.height + 2.0 * pad) * scale).ceil() as u32;
    let rgba = render(&source, thumb, scale, step as f32 * 0.5, sprite_w, sprite_h);
    let baked = Baked {
        image: Arc::new(RenderImage::new(vec![Frame::new(rgba)])),
        width: sprite_w as f32 / scale,
        height: sprite_h as f32 / scale,
    };
    let mut guard = cache().lock().ok()?;
    if guard.sprites.len() >= MAX_CACHED {
        guard.sprites.clear();
    }
    guard.sprites.insert(key, baked.clone());
    Some(baked)
}

/// Bakes, on a background thread, every angle a fan can pass through (left and right
/// thumbnails between 8° and 16°, the middle one flat), so that no frame of the hover
/// animation has to decode or bake anything. Does nothing for a thumbnail already warmed.
pub fn warm(
    paths: &[PathBuf],
    thumb: Thumb,
    scale: f32,
) {
    let scale = scale.clamp(1.0, 4.0);
    let milli = |v: f32| (v * 1000.0).round() as u32;
    let fresh: Vec<PathBuf> = {
        let Ok(mut guard) = cache().lock() else { return };
        paths
            .iter()
            .filter(|p| {
                guard.warmed.insert((
                    (*p).clone(),
                    milli(thumb.width),
                    milli(thumb.height),
                    milli(scale),
                ))
            })
            .cloned()
            .collect()
    };
    if fresh.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        for path in fresh {
            let steps = std::iter::once(0).chain((16..=32).flat_map(|s| [s, -s]));
            for step in steps {
                let _ = bake_step(&path, thumb, step, scale);
            }
        }
    });
}

/// The image, scaled to cover `w` × `h` then cropped around its center.
fn load_cover(
    path: &Path,
    w: u32,
    h: u32,
) -> Option<RgbaImage> {
    let decoded = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?.decode().ok()?;
    let rgba = decoded.to_rgba8();
    let (iw, ih) = rgba.dimensions();
    if iw == 0 || ih == 0 || w == 0 || h == 0 {
        return None;
    }
    let k = (w as f32 / iw as f32).max(h as f32 / ih as f32);
    let (nw, nh) = (((iw as f32 * k).ceil() as u32).max(w), ((ih as f32 * k).ceil() as u32).max(h));
    let resized = imageops::resize(&rgba, nw, nh, imageops::FilterType::Lanczos3);
    let (x, y) = ((nw - w) / 2, (nh - h) / 2);
    Some(imageops::crop_imm(&resized, x, y, w, h).to_image())
}

/// Signed distance to a rounded rectangle centered at the origin (negative inside).
fn rounded_box(
    x: f32,
    y: f32,
    half_w: f32,
    half_h: f32,
    radius: f32,
) -> f32 {
    let r = radius.min(half_w).min(half_h).max(0.0);
    let (qx, qy) = (x.abs() - (half_w - r), y.abs() - (half_h - r));
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

/// Bilinear sample (edges clamped), channels 0 to 1.
fn sample(
    img: &RgbaImage,
    x: f32,
    y: f32,
) -> [f32; 3] {
    let (w, h) = img.dimensions();
    let fx = (x - 0.5).clamp(0.0, (w - 1) as f32);
    let fy = (y - 0.5).clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (fx.floor() as u32, fy.floor() as u32);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
    let at = |px: u32, py: u32| img.get_pixel(px, py).0;
    let (a, b, c, d) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
    let mut out = [0.0; 3];
    for (i, o) in out.iter_mut().enumerate() {
        let top = f32::from(a[i]) * (1.0 - tx) + f32::from(b[i]) * tx;
        let bottom = f32::from(c[i]) * (1.0 - tx) + f32::from(d[i]) * tx;
        *o = (top * (1.0 - ty) + bottom * ty) / 255.0;
    }
    out
}

/// Draws the sprite: shadow, ring, then the image, all rotated by `degrees` around the
/// center. Output in the byte order GPUI expects (BGRA, straight alpha).
fn render(
    source: &RgbaImage,
    thumb: Thumb,
    scale: f32,
    degrees: f32,
    sprite_w: u32,
    sprite_h: u32,
) -> RgbaImage {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (half_w, half_h) = (source.width() as f32 / 2.0, source.height() as f32 / 2.0);
    let radius = thumb.radius * scale;
    let ring = RING * scale;
    let (shadow_dy, spread) = (SHADOW_DY * scale, SHADOW_SPREAD * scale);
    // A Gaussian blur of radius `b` has a deviation of b / 2; a logistic curve of scale
    // 0.55 σ is its closest smooth stand-in.
    let shadow_soft = (SHADOW_BLUR * scale / 2.0) * 0.55;
    let (center_x, center_y) = (sprite_w as f32 / 2.0, sprite_h as f32 / 2.0);
    let mut out = RgbaImage::new(sprite_w, sprite_h);
    for (x, y, pixel) in out.enumerate_pixels_mut() {
        let (dx, dy) = (x as f32 + 0.5 - center_x, y as f32 + 0.5 - center_y);
        // Back into the thumbnail's own frame (the shadow turns with it).
        let (lx, ly) = (dx * cos + dy * sin, -dx * sin + dy * cos);
        let shadow_d =
            rounded_box(lx, ly - shadow_dy, half_w + spread, half_h + spread, radius + spread);
        let shadow_a = SHADOW_ALPHA / (1.0 + (shadow_d / shadow_soft).exp());
        let ring_a = (0.5 - rounded_box(lx, ly, half_w + ring, half_h + ring, radius + ring))
            .clamp(0.0, 1.0);
        let image_a = (0.5 - rounded_box(lx, ly, half_w, half_h, radius)).clamp(0.0, 1.0);
        // Premultiplied "over" compositing.
        let mut rgb = [0.0_f32; 3];
        let mut alpha = shadow_a;
        for (c, ring_c) in rgb.iter_mut().zip(RING_COLOR) {
            *c = ring_c * ring_a;
        }
        alpha = ring_a + alpha * (1.0 - ring_a);
        if image_a > 0.0 {
            let color = sample(source, lx + half_w, ly + half_h);
            for (c, img_c) in rgb.iter_mut().zip(color) {
                *c = img_c * image_a + *c * (1.0 - image_a);
            }
            alpha = image_a + alpha * (1.0 - image_a);
        }
        if alpha <= 0.0 {
            *pixel = image::Rgba([0, 0, 0, 0]);
            continue;
        }
        let byte = |v: f32| ((v / alpha).clamp(0.0, 1.0) * 255.0).round() as u8;
        // BGRA.
        *pixel =
            image::Rgba([byte(rgb[2]), byte(rgb[1]), byte(rgb[0]), (alpha * 255.0).round() as u8]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounded_box_is_negative_inside_and_positive_outside() {
        assert!(rounded_box(0.0, 0.0, 30.0, 38.0, 14.0) < -20.0);
        assert!(rounded_box(40.0, 0.0, 30.0, 38.0, 14.0) > 5.0);
        // At the very corner, the rounding cuts the square's tip.
        assert!(rounded_box(29.0, 37.0, 30.0, 38.0, 14.0) > 0.0);
    }

    #[test]
    fn the_shadow_does_not_cover_the_image() {
        let src = RgbaImage::from_pixel(60, 76, image::Rgba([200, 100, 50, 255]));
        let thumb = Thumb { width: 60.0, height: 76.0, radius: 14.0 };
        let (w, h) = (
            ((thumb.width + 2.0 * thumb.pad()) as u32),
            ((thumb.height + 2.0 * thumb.pad()) as u32),
        );
        let out = render(&src, thumb, 1.0, 0.0, w, h);
        // Center: the image, opaque (BGRA order).
        let center = out.get_pixel(w / 2, h / 2).0;
        assert_eq!(center, [50, 100, 200, 255]);
        // A corner of the sprite: nothing.
        assert_eq!(out.get_pixel(0, 0).0[3], 0);
    }

    #[test]
    fn rotating_moves_the_corners() {
        let src = RgbaImage::from_pixel(60, 76, image::Rgba([255, 255, 255, 255]));
        let thumb = Thumb { width: 60.0, height: 76.0, radius: 2.0 };
        let pad = thumb.pad();
        let (w, h) = (((thumb.width + 2.0 * pad) as u32), ((thumb.height + 2.0 * pad) as u32));
        // Pixel just inside the top-left corner of the unrotated thumbnail.
        let (x, y) = (pad as u32 + 2, pad as u32 + 2);
        let flat = render(&src, thumb, 1.0, 0.0, w, h).get_pixel(x, y).0[3];
        let tilted = render(&src, thumb, 1.0, 20.0, w, h).get_pixel(x, y).0;
        assert_eq!(flat, 255);
        assert!(tilted != [255, 255, 255, 255], "the corner must have moved: {tilted:?}");
    }
}
