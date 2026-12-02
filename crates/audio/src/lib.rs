//! Moteur audio de Mixtape : décodage (symphonia), rééchantillonnage (rubato) et
//! sortie (cpal), avec lecture de fichiers locaux et de flux HTTP.
//!
//! Ce crate ne connaît ni l'interface ni les services : on lui donne une
//! [`SourceSpec`], il joue. La file de lecture vit dans `mixtape-core`.

mod decode;
mod engine;
mod source;
mod spectrum;

pub use decode::{Decoder, TrackInfo, probe};
pub use engine::{PlaybackState, Player, PlayerEvent, Status};
pub use source::{HlsPlaylist, MediaHandle, ReadSeek, SourceSpec};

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
