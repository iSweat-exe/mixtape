//! Effet de vague des paroles mot par mot : un fondu doux qui balaie le mot
//! chanté, et un léger soulèvement qui se propage de mot en mot.
//!
//! Fonctions pures : l'interface n'a qu'à lire les nombres qu'elles rendent.

/// Nombre de bandes qui composent le dégradé du bord (plus il y en a, plus il est lisse).
pub const BANDS: usize = 8;

/// Durée minimale de la montée d'un mot, même s'il est chanté très vite.
const RISE_MIN_MS: f32 = 260.0;
/// Durée de la retombée, une fois le mot chanté.
const FALL_MS: f32 = 560.0;

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// Hauteur du soulèvement d'un mot (0 à 1) : monte vite et se pose doucement
/// pendant qu'il est chanté, reste en haut jusqu'à sa fin, puis retombe.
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

/// Une couche de clarté : le texte clair, rogné à `edge` (part de la largeur du
/// mot, de 0 à 1), peint avec l'opacité `alpha`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layer {
    pub edge: f32,
    pub alpha: f32,
}

/// Les couches qui dessinent le bord adouci d'un mot à l'avancement `progress`
/// (0 à 1), `feather` étant la largeur du dégradé en part de la largeur du mot.
///
/// Les couches se superposent au texte terne : la clarté d'un point est le
/// produit des transparences des couches qui le recouvrent. Les opacités sont
/// calculées pour que cette clarté suive une courbe lisse, sans couture entre
/// bandes (chaque couche est rognée une seule fois, sur un bord).
pub fn layers(
    progress: f32,
    feather: f32,
) -> Vec<Layer> {
    let feather = feather.clamp(0.05, 2.0);
    let progress = progress.clamp(0.0, 1.0);
    if progress <= 0.0 {
        return Vec::new();
    }
    // Le bord avance de 0 à 1 + feather : le mot est entièrement clair à la fin.
    let front = progress * (1.0 + feather);
    // Clarté visée (0 terne, 1 clair) au milieu de la bande k (1..=BANDS).
    let target = |k: usize| smoothstep(1.0 - (k as f32 - 0.5) / BANDS as f32);
    // Part de transparence restante sous la bande k : 0 pour la zone pleine (k = 0).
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

    /// Clarté finale (0 terne, 1 clair) au point `u` du mot, pour des couches données.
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
            assert!((v - last).abs() < 0.08, "saut à {t} ms : {last} -> {v}");
            last = v;
        }
    }

    #[test]
    fn very_short_words_still_rise_smoothly() {
        // Un mot de 40 ms ne doit pas sauter : la montée dure au moins RISE_MIN_MS.
        let mut last = 0.0;
        for t in 1_000..1_400 {
            let v = lift(1_000, 1_040, t);
            assert!((v - last).abs() < 0.1, "saut à {t} ms");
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
                // Plus on avance vers la droite, moins c'est clair.
                assert!(b <= last + 1e-4, "non monotone à u={u} (p={step}/20)");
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
        // Loin devant le bord : aucune couche ne recouvre le point.
        assert_eq!(brightness(&l, 1.0), 0.0);
        // Bien derrière le bord : plein.
        assert!(brightness(&l, 0.0) > 0.999);
    }

    #[test]
    fn layer_count_is_bounded() {
        assert!(layers(0.5, 0.5).len() <= BANDS + 1);
    }
}
