//! What the UI sees of a listening session: participants, queue, clock.
//!
//! Snapshots, built by the node (`mixtape-p2p`) from network state.

use mixtape_core::TrackRef;

use crate::acl::PlaylistId;
use crate::social::Compat;
use crate::listen::{GuestRights, ListenStatus, PlaybackState, SessionId};
use crate::{PublicKey, now_ms};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Participant {
    pub user: PublicKey,
    pub pseudo: Option<String>,
    pub provider: Option<String>,
    pub status: ListenStatus,
    /// Offset from the expected position, in ms (positive: behind).
    pub offset_ms: Option<i64>,
    pub substitute: bool,
    pub is_host: bool,
    pub is_me: bool,
    pub rights: GuestRights,
    /// Their protocol compared to ours (`Compatible` while unknown).
    pub compat: Compat,
    /// Their application version, when they announced it.
    pub app_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpcomingView {
    pub track: TrackRef,
    pub votes: usize,
    pub voted_by_me: bool,
}

/// Snapshot of a session for the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListenView {
    pub id: SessionId,
    pub title: String,
    pub playlist: Option<PlaylistId>,
    pub host: PublicKey,
    pub am_host: bool,
    /// Session rights (what the host grants everyone).
    pub rights: GuestRights,
    /// What I can do myself.
    pub my_rights: GuestRights,
    pub now: Option<PlaybackState>,
    /// Host clock minus mine (unknown until a ping succeeds).
    pub clock_offset_ms: Option<i64>,
    pub upcoming: Vec<UpcomingView>,
    pub participants: Vec<Participant>,
    /// At least one gossip neighbour.
    pub connected: bool,
    pub started_ms: u64,
    /// Messages arrived that this build cannot read: someone probably runs another version.
    pub unreadable: bool,
}

impl ListenView {
    /// Position the host is at now, per my corrected clock.
    pub fn expected_position_ms(&self) -> Option<u64> {
        let host_now = (now_ms() as i64 + self.clock_offset_ms?).max(0) as u64;
        self.now.as_ref().map(|s| s.position_at(host_now))
    }

    /// Largest absolute offset among participants who are listening.
    pub fn max_drift_ms(&self) -> Option<u64> {
        self.participants
            .iter()
            .filter_map(|p| p.offset_ms)
            .map(|o| o.unsigned_abs())
            .max()
    }
}
