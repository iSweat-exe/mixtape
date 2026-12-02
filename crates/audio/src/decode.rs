//! Décodage (symphonia) et conversion vers le format de la sortie : nombre de
//! canaux et fréquence d'échantillonnage (rubato).

use std::time::Duration;

use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Indexing, Resampler};
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::{MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::{MetadataOptions, StandardTag};
use symphonia::core::units::Time;

use crate::{Error, SourceSpec};

/// Informations lues dans le fichier (étiquettes et durée).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TrackInfo {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub duration: Option<Duration>,
}

/// Taille des blocs passés au rééchantillonneur.
const CHUNK: usize = 1024;

pub struct Decoder {
    reader: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    info: TrackInfo,
    out_channels: usize,
    resampler: Option<Fft<f32>>,
    /// Échantillons entrelacés, déjà au nombre de canaux de sortie, en attente de
    /// rééchantillonnage.
    pending: Vec<f32>,
    scratch: Vec<f32>,
    finished: bool,
    /// Trames source à jeter après un déplacement : le format se place au début du
    /// paquet, avant la position demandée.
    skip_frames: u64,
    in_rate: u32,
}

impl std::fmt::Debug for Decoder {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Decoder").field("info", &self.info).finish_non_exhaustive()
    }
}

fn open_reader(spec: &SourceSpec) -> Result<Box<dyn FormatReader>, Error> {
    let source = spec.open()?;
    let mss = MediaSourceStream::new(source, MediaSourceStreamOptions::default());
    let mut hint = Hint::new();
    if let Some(ext) = spec.extension_hint() {
        hint.with_extension(&ext);
    }
    symphonia::default::get_probe()
        .probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())
        .map_err(|e| Error::Unsupported(e.to_string()))
}

fn read_info(
    reader: &mut dyn FormatReader,
    track_duration: Option<Duration>,
) -> TrackInfo {
    let mut info = TrackInfo { duration: track_duration, ..TrackInfo::default() };
    // Les étiquettes peuvent être réparties sur plusieurs révisions (ID3 en tête,
    // bloc INFO, commentaires Vorbis…) : on les parcourt toutes.
    let mut metadata = reader.metadata();
    loop {
        if let Some(revision) = metadata.current() {
            let tracks = revision.per_track.iter().flat_map(|t| t.metadata.tags.iter());
            for tag in revision.media.tags.iter().chain(tracks) {
                let (slot, value) = match &tag.std {
                    Some(StandardTag::TrackTitle(v)) => (&mut info.title, v),
                    Some(StandardTag::Artist(v)) => (&mut info.artist, v),
                    Some(StandardTag::Album(v)) => (&mut info.album, v),
                    _ => continue,
                };
                let clean = value.trim_matches(|c: char| c == '\0' || c.is_whitespace());
                if slot.is_none() && !clean.is_empty() {
                    *slot = Some(clean.to_owned());
                }
            }
        }
        if metadata.pop().is_none() {
            break;
        }
    }
    info
}

/// Lit les étiquettes et la durée d'une source, sans la décoder.
pub fn probe(spec: &SourceSpec) -> Result<TrackInfo, Error> {
    let mut reader = open_reader(spec)?;
    let duration = reader.default_track(TrackType::Audio).and_then(track_duration);
    Ok(read_info(reader.as_mut(), duration))
}

fn track_duration(track: &symphonia::core::formats::Track) -> Option<Duration> {
    let tb = track.time_base?;
    let frames = track.num_frames?;
    let time = tb.calc_time(symphonia::core::units::Timestamp::new(frames as i64))?;
    Some(Duration::from_secs_f64(time.as_secs_f64().max(0.0)))
}

impl Decoder {
    /// Ouvre une source et prépare la conversion vers `out_rate` Hz, `out_channels` canaux.
    pub fn open(
        spec: &SourceSpec,
        out_rate: u32,
        out_channels: usize,
    ) -> Result<Self, Error> {
        let mut reader = open_reader(spec)?;
        let track = reader
            .default_track(TrackType::Audio)
            .ok_or_else(|| Error::Unsupported("aucune piste audio".into()))?
            .clone();
        let params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or_else(|| Error::Unsupported("paramètres audio absents".into()))?
            .clone();
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(&params, &AudioDecoderOptions::default())
            .map_err(|e| Error::Unsupported(e.to_string()))?;
        let in_rate = params.sample_rate.unwrap_or(out_rate);
        let resampler = if in_rate != out_rate {
            Some(
                Fft::<f32>::new(
                    in_rate as usize,
                    out_rate as usize,
                    CHUNK,
                    out_channels,
                    FixedSync::Input,
                )
                .map_err(|e| Error::Unsupported(e.to_string()))?,
            )
        } else {
            None
        };
        // Un flux HLS n'est vu qu'à travers son premier segment : la durée lue ici
        // serait fausse (quelques secondes). L'appelant fournit celle du service.
        let known_duration = match spec {
            SourceSpec::Hls { .. } => None,
            _ => track_duration(&track),
        };
        let info = read_info(reader.as_mut(), known_duration);
        Ok(Self {
            reader,
            decoder,
            track_id: track.id,
            info,
            out_channels: out_channels.max(1),
            resampler,
            pending: Vec::new(),
            scratch: Vec::new(),
            finished: false,
            skip_frames: 0,
            in_rate,
        })
    }

    pub fn info(&self) -> &TrackInfo {
        &self.info
    }

    /// Va à `position`. Renvoie la position réellement atteinte.
    pub fn seek(
        &mut self,
        position: Duration,
    ) -> Result<Duration, Error> {
        let time = Time::try_from_secs_f64(position.as_secs_f64()).unwrap_or_default();
        let seeked = self
            .reader
            .seek(SeekMode::Accurate, SeekTo::Time { time, track_id: Some(self.track_id) })
            .map_err(|e| Error::Decode(e.to_string()))?;
        self.decoder.reset();
        if let Some(r) = &mut self.resampler {
            r.reset();
        }
        self.pending.clear();
        self.finished = false;
        let time_base = self
            .reader
            .tracks()
            .iter()
            .find(|t| t.id == self.track_id)
            .and_then(|t| t.time_base);
        let to_secs =
            |ts| time_base.and_then(|tb| tb.calc_time(ts)).map(|t| t.as_secs_f64().max(0.0));
        match (to_secs(seeked.actual_ts), to_secs(seeked.required_ts)) {
            (Some(actual), Some(required)) if required > actual => {
                self.skip_frames = ((required - actual) * f64::from(self.in_rate)).round() as u64;
                Ok(Duration::from_secs_f64(required))
            }
            (Some(actual), _) => {
                self.skip_frames = 0;
                Ok(Duration::from_secs_f64(actual))
            }
            _ => {
                self.skip_frames = 0;
                Ok(position)
            }
        }
    }

    /// Ajoute à `out` des échantillons entrelacés au format de sortie. Renvoie
    /// `false` quand la source est épuisée (et tout a été rendu).
    pub fn decode_into(
        &mut self,
        out: &mut Vec<f32>,
    ) -> Result<bool, Error> {
        if self.finished {
            return Ok(false);
        }
        // Décode des paquets jusqu'à avoir assez pour un bloc (ou la fin).
        let need = self.resampler.as_ref().map_or(1, |r| r.input_frames_next()) * self.out_channels;
        let mut eof = false;
        while self.pending.len() < need {
            match self.reader.next_packet() {
                Ok(Some(packet)) => {
                    if packet.track_id != self.track_id {
                        continue;
                    }
                    match self.decoder.decode(&packet) {
                        Ok(buf) => {
                            let channels = buf.spec().channels().count().max(1);
                            self.scratch.clear();
                            buf.copy_to_vec_interleaved(&mut self.scratch);
                            let frames = (self.scratch.len() / channels) as u64;
                            let skip = self.skip_frames.min(frames);
                            self.skip_frames -= skip;
                            let start = skip as usize * channels;
                            map_channels(
                                &self.scratch[start..],
                                channels,
                                self.out_channels,
                                &mut self.pending,
                            );
                        }
                        // Paquet corrompu : on le saute, comme les lecteurs habituels.
                        Err(SymError::DecodeError(_)) => continue,
                        Err(e) => return Err(Error::Decode(e.to_string())),
                    }
                }
                Ok(None) => {
                    eof = true;
                    break;
                }
                Err(SymError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                    eof = true;
                    break;
                }
                Err(e) => return Err(Error::Decode(e.to_string())),
            }
        }

        let ch = self.out_channels;
        match &mut self.resampler {
            None => {
                out.append(&mut self.pending);
            }
            Some(r) => {
                while self.pending.len() >= r.input_frames_next() * ch {
                    let frames = r.input_frames_next();
                    let input = InterleavedSlice::new(&self.pending[..frames * ch], ch, frames)
                        .map_err(|e| Error::Decode(e.to_string()))?;
                    let resampled =
                        r.process(&input, None).map_err(|e| Error::Decode(e.to_string()))?;
                    out.extend_from_slice(&resampled.take_data());
                    self.pending.drain(..frames * ch);
                }
                if eof && !self.pending.is_empty() {
                    // Dernier bloc incomplet : complété par du silence.
                    let frames = self.pending.len() / ch;
                    let full = r.input_frames_next();
                    self.pending.resize(full * ch, 0.0);
                    let input = InterleavedSlice::new(&self.pending[..], ch, full)
                        .map_err(|e| Error::Decode(e.to_string()))?;
                    let indexing = Indexing {
                        input_offset: 0,
                        output_offset: 0,
                        partial_len: Some(frames),
                        active_channels_mask: None,
                    };
                    let resampled = r
                        .process(&input, Some(&indexing))
                        .map_err(|e| Error::Decode(e.to_string()))?;
                    let keep = ((frames as f64) * r.resample_ratio()).round() as usize * ch;
                    let data = resampled.take_data();
                    out.extend_from_slice(&data[..keep.min(data.len())]);
                    self.pending.clear();
                }
            }
        }
        if eof {
            self.finished = true;
        }
        Ok(!eof)
    }
}

/// Convertit des échantillons entrelacés de `from` canaux vers `to` canaux :
/// mono → copié sur les deux premiers, plus de canaux → les deux premiers gardés.
fn map_channels(
    input: &[f32],
    from: usize,
    to: usize,
    out: &mut Vec<f32>,
) {
    if from == to {
        out.extend_from_slice(input);
        return;
    }
    for frame in input.chunks_exact(from) {
        for c in 0..to {
            let sample = match (from, c) {
                (1, 0 | 1) => frame[0],
                (_, c) if c < from && c < 2 => frame[c],
                _ => 0.0,
            };
            out.push(sample);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::map_channels;

    #[test]
    fn channel_mapping() {
        let mut out = Vec::new();
        map_channels(&[0.5, -0.5], 1, 2, &mut out);
        assert_eq!(out, [0.5, 0.5, -0.5, -0.5]);

        out.clear();
        map_channels(&[0.1, 0.2, 0.3, 0.4, 0.5, 0.6], 6, 2, &mut out);
        assert_eq!(out, [0.1, 0.2]);

        out.clear();
        map_channels(&[0.1, 0.2], 2, 4, &mut out);
        assert_eq!(out, [0.1, 0.2, 0.0, 0.0]);
    }
}
