//! Un son de test généré en mémoire, pour les démonstrations et les essais : pas
//! de fichier à livrer, et le décodage passe par le même chemin qu'un vrai morceau.

use std::f32::consts::TAU;

/// Fondu d'entrée et de sortie, pour éviter les claquements.
const FADE_SECONDS: f32 = 0.02;
const AMPLITUDE: f32 = 0.2;

/// Un WAV stéréo 16 bits de `seconds` secondes à `rate` Hz. Le canal `i` joue
/// la fréquence `freqs[i % freqs.len()]` (deux fréquences : une par oreille).
///
/// Une liste vide donne du silence.
pub fn tone_wav(
    freqs: &[f32],
    seconds: f32,
    rate: u32,
) -> Vec<u8> {
    const CHANNELS: u16 = 2;
    let frames = (seconds.max(0.0) * rate as f32) as usize;
    let fade = ((FADE_SECONDS * rate as f32) as usize).max(1);
    let data_len = (frames * CHANNELS as usize * 2) as u32;

    let mut wav = Vec::with_capacity(44 + data_len as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&CHANNELS.to_le_bytes());
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * u32::from(CHANNELS) * 2).to_le_bytes());
    wav.extend_from_slice(&(CHANNELS * 2).to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());

    for n in 0..frames {
        let envelope = (n.min(frames - 1 - n) as f32 / fade as f32).min(1.0);
        for channel in 0..CHANNELS as usize {
            let sample = match freqs.get(channel % freqs.len().max(1)) {
                Some(f) => (TAU * f * n as f32 / rate as f32).sin() * AMPLITUDE * envelope,
                None => 0.0,
            };
            wav.extend_from_slice(&((sample * f32::from(i16::MAX)) as i16).to_le_bytes());
        }
    }
    wav
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::io::Cursor;

    use super::*;
    use crate::{Decoder, MediaHandle, SourceSpec};

    fn decode_all(
        wav: Vec<u8>,
        out_rate: u32,
    ) -> Vec<f32> {
        let len = wav.len() as u64;
        let spec = SourceSpec::Media {
            media: MediaHandle::new(Box::new(Cursor::new(wav)), len),
            container: Some("wav".into()),
        };
        let mut decoder = Decoder::open(&spec, out_rate, 2).unwrap();
        let mut samples = Vec::new();
        while decoder.decode_into(&mut samples).unwrap() {}
        samples
    }

    #[test]
    fn header_matches_the_data() {
        let wav = tone_wav(&[440.0], 0.5, 8000);
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(wav.len(), 44 + 8000 / 2 * 4);
        assert_eq!(u32::from_le_bytes(wav[4..8].try_into().unwrap()) as usize, wav.len() - 8);
        assert!(tone_wav(&[], 0.1, 8000).iter().skip(44).all(|b| *b == 0), "silence");
    }

    #[test]
    fn decodes_at_its_own_rate() {
        let samples = decode_all(tone_wav(&[440.0, 660.0], 1.0, 44_100), 44_100);
        assert_eq!(samples.len(), 44_100 * 2);
        let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!((peak - AMPLITUDE).abs() < 0.01, "crête {peak}");
    }

    #[test]
    fn resamples_to_the_output_rate() {
        let samples = decode_all(tone_wav(&[440.0], 1.0, 44_100), 48_000);
        let frames = samples.len() / 2;
        assert!((frames as i64 - 48_000).abs() < 1_200, "{frames} images");
        let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!(peak > 0.15 && peak < 0.25, "crête {peak}");
    }
}
