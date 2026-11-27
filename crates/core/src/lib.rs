//! Modèle de domaine de Mixtape, indépendant de l'interface, du réseau et des services.
//!
//! Ce crate ne contient que nos propres types : aucun type GPUI, Loro ou iroh n'y entre,
//! pour que ces choix restent réversibles.

pub mod player;
pub mod queue;
pub mod track;

pub use player::{Playback, PlayerState};
pub use queue::{Queue, RepeatMode};
pub use track::{ParseProviderIdError, ProviderId, TrackMeta, TrackRef};
