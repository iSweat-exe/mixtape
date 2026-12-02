//! Types que le lecteur partage avec l'interface, identiques sur le bureau et dans
//! le navigateur.

use std::time::Duration;

use crate::TrackInfo;

/// État de lecture visible par l'interface.
#[derive(Debug, Clone, PartialEq)]
pub enum PlaybackState {
    Idle,
    Loading,
    Playing,
    Paused,
    /// La piste est terminée (la suivante n'a pas encore été lancée).
    Ended,
    Error(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Status {
    pub state: PlaybackState,
    pub position: Duration,
    pub duration: Option<Duration>,
    pub info: TrackInfo,
}

/// Événements que l'interface doit traiter (passage à la piste suivante…).
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerEvent {
    /// La piste chargée par la commande numéro `load_id` est terminée.
    Ended {
        load_id: u64,
    },
    Failed {
        load_id: u64,
        message: String,
    },
    /// La sortie audio a signalé une erreur (périphérique débranché…).
    OutputError(String),
}
