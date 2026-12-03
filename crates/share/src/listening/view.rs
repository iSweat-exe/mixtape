//! Ce que l'interface voit d'une session d'écoute : participants, file, horloge.
//!
//! Des instantanés, construits par le nœud (`mixtape-sync`) à partir de l'état réseau.

use mixtape_core::TrackRef;

use crate::acl::PlaylistId;
use crate::listen::{GuestRights, ListenStatus, PlaybackState, SessionId};
use crate::{PublicKey, now_ms};

/// Un participant d'une session, vu d'ici.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Participant {
    pub user: PublicKey,
    pub pseudo: Option<String>,
    pub provider: Option<String>,
    pub status: ListenStatus,
    /// Écart avec la position attendue, en ms (positif : en retard).
    pub offset_ms: Option<i64>,
    pub substitute: bool,
    pub is_host: bool,
    pub is_me: bool,
    pub rights: GuestRights,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpcomingView {
    pub track: TrackRef,
    pub votes: usize,
    pub voted_by_me: bool,
}

/// Instantané d'une session pour l'interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListenView {
    pub id: SessionId,
    pub title: String,
    pub playlist: Option<PlaylistId>,
    pub host: PublicKey,
    pub am_host: bool,
    /// Droits de la session (ce que l'hôte accorde à tous).
    pub rights: GuestRights,
    /// Ce que je peux faire, moi.
    pub my_rights: GuestRights,
    pub now: Option<PlaybackState>,
    /// Horloge de l'hôte moins la mienne (inconnue tant qu'aucun ping n'a abouti).
    pub clock_offset_ms: Option<i64>,
    pub upcoming: Vec<UpcomingView>,
    pub participants: Vec<Participant>,
    /// Au moins un voisin gossip.
    pub connected: bool,
    pub started_ms: u64,
}

impl ListenView {
    /// Position où l'hôte en est maintenant, selon mon horloge corrigée.
    pub fn expected_position_ms(&self) -> Option<u64> {
        let host_now = (now_ms() as i64 + self.clock_offset_ms?).max(0) as u64;
        self.now.as_ref().map(|s| s.position_at(host_now))
    }

    /// Plus grand écart absolu parmi les participants qui écoutent.
    pub fn max_drift_ms(&self) -> Option<u64> {
        self.participants
            .iter()
            .filter_map(|p| p.offset_ms)
            .map(|o| o.unsigned_abs())
            .max()
    }
}
