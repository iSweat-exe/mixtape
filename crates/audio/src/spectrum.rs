//! Spectre du son joué, pour les visualiseurs : FFT sur les dernières
//! 1024 valeurs de la sortie, regroupées en bandes de fréquences espacées
//! de façon logarithmique (comme l'oreille).

use std::f32::consts::PI;

/// Nombre d'échantillons analysés (puissance de deux).
pub(crate) const WINDOW: usize = 1024;
const LOWEST_HZ: f32 = 45.0;
const HIGHEST_HZ: f32 = 14_000.0;
/// Niveau (dB) ramené à 0 : en dessous, la bande est vide.
const FLOOR_DB: f32 = -62.0;

/// Niveaux de 0 à 1 de `bands` bandes, du grave à l'aigu, pour des
/// échantillons mono (`WINDOW` valeurs, la plus récente en dernier).
pub(crate) fn analyze(samples: &[f32], rate: u32, bands: usize) -> Vec<f32> {
    if bands == 0 {
        return Vec::new();
    }
    if samples.len() < WINDOW || rate == 0 {
        return vec![0.0; bands];
    }
    let samples = &samples[samples.len() - WINDOW..];
    let mut re: Vec<f32> = samples
        .iter()
        .enumerate()
        .map(|(i, s)| s * (0.5 - 0.5 * (2.0 * PI * i as f32 / (WINDOW as f32 - 1.0)).cos()))
        .collect();
    let mut im = vec![0.0f32; WINDOW];
    fft(&mut re, &mut im);

    // Amplitude d'un sinus de 1.0 après fenêtre de Hann : WINDOW / 4.
    let unit = WINDOW as f32 / 4.0;
    let bin_hz = rate as f32 / WINDOW as f32;
    let top = HIGHEST_HZ.min(rate as f32 / 2.0 * 0.95);
    let ratio = (top / LOWEST_HZ).powf(1.0 / bands as f32);
    (0..bands)
        .map(|b| {
            let lo = LOWEST_HZ * ratio.powi(b as i32);
            let hi = lo * ratio;
            let first = (lo / bin_hz).ceil() as usize;
            let last = (hi / bin_hz).floor() as usize;
            let (first, last) = if last < first {
                let nearest = ((lo * hi).sqrt() / bin_hz).round() as usize;
                (nearest, nearest)
            } else {
                (first, last)
            };
            let peak = (first..=last.min(WINDOW / 2 - 1))
                .map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt() / unit)
                .fold(0.0f32, f32::max);
            // L'énergie est faible dans l'aigu : on relève un peu les hautes
            // fréquences (3 dB par octave) pour que la courbe reste lisible.
            let tilt = 3.0 * (((lo * hi).sqrt()) / 120.0).max(1.0).log2();
            let db = 20.0 * (peak + 1e-9).log10() + tilt;
            ((db - FLOOR_DB) / -FLOOR_DB).clamp(0.0, 1.0)
        })
        .collect()
}

/// FFT itérative de Cooley-Tukey (taille : puissance de deux).
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = -2.0 * PI / len as f32;
        let (wr, wi) = (angle.cos(), angle.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let next = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = next;
            }
        }
        len <<= 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f32, rate: u32) -> Vec<f32> {
        (0..WINDOW)
            .map(|i| (2.0 * PI * hz * i as f32 / rate as f32).sin())
            .collect()
    }

    #[test]
    fn silence_is_flat() {
        let levels = analyze(&vec![0.0; WINDOW], 48_000, 24);
        assert_eq!(levels.len(), 24);
        assert!(levels.iter().all(|l| *l == 0.0));
    }

    #[test]
    fn a_tone_lights_its_own_band() {
        let levels = analyze(&sine(1_000.0, 48_000), 48_000, 32);
        let loudest = levels
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(i, _)| i)
            .unwrap();
        let ratio = (HIGHEST_HZ / LOWEST_HZ).powf(1.0 / 32.0);
        let expected = ((1_000.0f32 / LOWEST_HZ).ln() / ratio.ln()).floor() as usize;
        assert!(
            loudest.abs_diff(expected) <= 1,
            "bande {loudest}, attendue {expected}"
        );
        assert!(levels[loudest] > 0.8, "niveau {}", levels[loudest]);
        assert!(levels[0] < 0.3 && levels[31] < 0.3);
    }

    #[test]
    fn short_input_gives_silence() {
        assert_eq!(analyze(&[0.5; 10], 48_000, 4), vec![0.0; 4]);
    }
}
