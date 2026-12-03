//! Moteur audio de Mixtape : décodage (symphonia), rééchantillonnage (rubato) et
//! sortie (cpal sur le bureau, Web Audio dans le navigateur), avec lecture de
//! fichiers locaux et de flux HTTP (bureau seulement pour l'instant).
//!
//! Ce crate ne connaît ni l'interface ni les services : on lui donne une
//! [`SourceSpec`], il joue. La file de lecture vit dans `mixtape-core`.

mod decode;
mod source;
mod spectrum;
mod status;
mod tone;

// Deux moteurs, une seule API : le bureau décode sur un fil et joue par un tampon
// circulaire (cpal) ; le navigateur n'a qu'un fil et programme des blocs d'avance
// dans Web Audio. Décodage, rééchantillonnage et spectre sont communs.
#[cfg(not(target_family = "wasm"))]
mod engine;
#[cfg(target_family = "wasm")]
#[path = "engine_web.rs"]
mod engine;

pub use decode::{Decoder, TrackInfo, probe};
pub use engine::{OutputDevice, Player, output_devices};
pub use source::{HlsPlaylist, MediaHandle, ReadSeek, SourceSpec};
pub use status::{PlaybackState, PlayerEvent, Status};
pub use tone::tone_wav;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("impossible d'ouvrir la source : {0}")]
    Open(String),
    #[error("format non pris en charge : {0}")]
    Unsupported(String),
    #[error("erreur de décodage : {0}")]
    Decode(String),
    #[error("sortie audio indisponible : {0}")]
    Output(String),
}
