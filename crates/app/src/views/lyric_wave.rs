//! Word-by-word lyric wave effect: a soft fade sweeps across the word being sung,
//! and a slight lift spreads from word to word.
//!
//! Pure functions: the interface only has to read the numbers they return.

/// Number of bands making up the edge gradient (more bands, smoother result).
pub const BANDS: usize = 8;

/// Minimum duration of a word's rise, even if it is sung very fast.
const RISE_MIN_MS: f32 = 260.0;
/// Duration of the fall, once the word has been sung.
const FALL_MS: f32 = 560.0;

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Lift height of a word (0 to 1): rises quickly and settles gently while it is sung,
/// stays at the top until its end, then falls.
pub fn lift(
    start_ms: u64,
    end_ms: u64,
    position_ms: u64,
) -> f32 {
    let (start, end, now) = (start_ms as f32, end_ms.max(start_ms) as f32, position_ms as f32);
    if now <= start {
        return 0.0;
    }
    let rise = (end - start).max(RISE_MIN_MS);
    if now < start + rise {
        return out_cubic((now - start) / rise);
    }
    let hold_end = end.max(start + rise);
    if now <= hold_end {
        return 1.0;
    }
    1.0 - smoothstep((now - hold_end) / FALL_MS)
}

/// A brightness layer: the bright text, clipped at `edge` (fraction of the word
/// width, 0 to 1), painted with opacity `alpha`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layer {
    pub edge: f32,
    pub alpha: f32,
}

/// The layers that draw the soft edge of a word at progress `progress` (0 to 1),
/// `feather` being the gradient width as a fraction of the word width.
///
/// Layers stack over the dim text: a point's brightness is the product of the
/// transparencies of the layers covering it. Opacities are computed so that this
/// brightness follows a smooth curve, without seams between bands (each layer is
/// clipped once, on one edge).
pub fn layers(
    progress: f32,
    feather: f32,
) -> Vec<Layer> {
    let feather = feather.clamp(0.05, 2.0);
    let progress = progress.clamp(0.0, 1.0);
    if progress <= 0.0 {
        return Vec::new();
    }
    // The edge moves from 0 to 1 + feather: the word is fully bright at the end.
    let front = progress * (1.0 + feather);
    // Target brightness (0 dim, 1 bright) at the middle of band k (1..=BANDS).
    let target = |k: usize| smoothstep(1.0 - (k as f32 - 0.5) / BANDS as f32);
    // Remaining transparency below band k: 0 for the solid zone (k = 0).
    let rest = |k: usize| if k == 0 { 0.0 } else { 1.0 - target(k) };
    (0..=BANDS)
        .filter_map(|k| {
            let edge = (front - feather + feather * k as f32 / BANDS as f32).min(1.0);
            if edge <= 0.0 {
                return None;
            }
            let below = if k == BANDS { 1.0 } else { rest(k + 1) };
            let alpha = if k == 0 { 1.0 } else { 1.0 - rest(k) / below };
            Some(Layer { edge, alpha: alpha.clamp(0.0, 1.0) })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{BANDS, layers, lift};

    /// Final brightness (0 dim, 1 bright) at point `u` of the word, for the given layers.
    fn brightness(
        layers: &[super::Layer],
        u: f32,
    ) -> f32 {
        let through: f32 = layers.iter().filter(|l| l.edge >= u).map(|l| 1.0 - l.alpha).product();
        1.0 - through
    }

    #[test]
    fn lift_rises_holds_then_falls() {
        assert_eq!(lift(1_000, 2_000, 900), 0.0);
        assert!(lift(1_000, 2_000, 1_100) > 0.0);
        assert_eq!(lift(1_000, 2_000, 2_000), 1.0);
        let falling = lift(1_000, 2_000, 2_200);
        assert!(falling > 0.0 && falling < 1.0);
        assert_eq!(lift(1_000, 2_000, 3_000), 0.0);
    }

    #[test]
    fn lift_is_continuous_and_bounded() {
        let mut last = 0.0;
        for t in 900..3_200 {
            let v = lift(1_000, 1_800, t);
            assert!((0.0..=1.0).contains(&v));
            assert!((v - last).abs() < 0.08, "jump at {t} ms: {last} -> {v}");
            last = v;
        }
    }

    #[test]
    fn very_short_words_still_rise_smoothly() {
        // A 40 ms word must not jump: the rise lasts at least RISE_MIN_MS.
        let mut last = 0.0;
        for t in 1_000..1_400 {
            let v = lift(1_000, 1_040, t);
            assert!((v - last).abs() < 0.1, "jump at {t} ms");
            last = v;
        }
    }

    #[test]
    fn no_layers_before_the_word_starts() {
        assert!(layers(0.0, 0.5).is_empty());
    }

    #[test]
    fn edge_is_smooth_and_monotone() {
        let feather = 0.5;
        for step in 1..20 {
            let l = layers(step as f32 / 20.0, feather);
            let mut last = f32::MAX;
            for i in 0..=100 {
                let u = i as f32 / 100.0;
                let b = brightness(&l, u);
                assert!((-1e-4..=1.0001).contains(&b));
                // The further right we go, the dimmer it is.
                assert!(b <= last + 1e-4, "not monotonic at u={u} (p={step}/20)");
                last = b;
            }
        }
    }

    #[test]
    fn word_is_fully_bright_at_the_end_and_dim_ahead_of_the_edge() {
        let l = layers(1.0, 0.5);
        for i in 0..=10 {
            assert!(brightness(&l, i as f32 / 10.0) > 0.999);
        }
        let l = layers(0.6, 0.5);
        // Far ahead of the edge: no layer covers the point.
        assert_eq!(brightness(&l, 1.0), 0.0);
        // Well behind the edge: full.
        assert!(brightness(&l, 0.0) > 0.999);
    }

    #[test]
    fn layer_count_is_bounded() {
        assert!(layers(0.5, 0.5).len() <= BANDS + 1);
    }
}
