//! Loro update wrapped in a signed message.
//!
//! Loro does not sign operations and identifies their author only by a numeric
//! PeerID chosen by the client. So a device's PeerID is fixed from its key
//! ([`peer_id_of`]), and each exported update:
//!
//! - contains only the operations of that PeerID, over a range of counters;
//! - is signed by the device key, itself attested by the user key ([`DeviceCert`]).
//!
//! The message is verified **before** any import. Since it contains only
//! operations of its author, it can be relayed as is: a peer passes on others'
//! messages without being able to alter them.

use iroh_base::{PublicKey, SecretKey, Signature};
use serde::{Deserialize, Serialize};

use crate::acl::PlaylistId;
use crate::codec;
use crate::keys::DeviceCert;
use crate::{Error, Result};

/// A device's Loro PeerID, derived from its key: a peer cannot pass as another
/// one in the document.
pub fn peer_id_of(device: &PublicKey) -> u64 {
    let h = blake3::hash(device.as_bytes());
    let mut b = [0u8; 8];
    b.copy_from_slice(&h.as_bytes()[..8]);
    // Loro reserves u64::MAX; stay below it.
    u64::from_le_bytes(b) % (u64::MAX - 1)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedUpdate {
    pub playlist: PlaylistId,
    pub cert: DeviceCert,
    /// Loro PeerID of the author (derived from `cert.device`).
    pub peer: u64,
    /// Counter range covered, `[start, end)`.
    pub start: i32,
    pub end: i32,
    /// Time of the edit on the author's side (signed): used by the Activity screen.
    #[serde(default)]
    pub at_ms: u64,
    #[serde(with = "codec::b64")]
    pub payload: Vec<u8>,
    #[serde(with = "codec::sig")]
    pub signature: Signature,
}

#[derive(Serialize)]
struct Body<'a> {
    playlist: &'a PlaylistId,
    cert: &'a DeviceCert,
    peer: u64,
    start: i32,
    end: i32,
    at_ms: u64,
    payload_hash: String,
}

impl SignedUpdate {
    pub fn sign(
        playlist: PlaylistId,
        cert: DeviceCert,
        device: &SecretKey,
        start: i32,
        end: i32,
        payload: Vec<u8>,
    ) -> Self {
        let peer = peer_id_of(&cert.device);
        let at_ms = crate::now_ms();
        let msg = signing_msg(&playlist, &cert, peer, start, end, at_ms, &payload);
        let signature = device.sign(&msg);
        Self { playlist, cert, peer, start, end, at_ms, payload, signature }
    }

    /// User key of the author.
    pub fn author(&self) -> &PublicKey {
        &self.cert.user
    }

    /// Checks signature, device attestation and content, without importing anything.
    pub fn verify(
        &self,
        playlist: &PlaylistId,
    ) -> Result<()> {
        if &self.playlist != playlist {
            return Err(Error::Protocol("update for another playlist".into()));
        }
        self.cert.verify()?;
        if self.peer != peer_id_of(&self.cert.device) {
            return Err(Error::Protocol("PeerID does not match the device".into()));
        }
        let msg = signing_msg(
            &self.playlist,
            &self.cert,
            self.peer,
            self.start,
            self.end,
            self.at_ms,
            &self.payload,
        );
        self.cert
            .device
            .verify(&msg, &self.signature)
            .map_err(|_| Error::BadSignature)?;

        // The content must only carry the announced operations.
        let meta = loro::LoroDoc::decode_import_blob_meta(&self.payload, true)
            .map_err(|e| Error::Protocol(format!("unreadable update: {e}")))?;
        let only_peer = |vv: &loro::VersionVector| vv.iter().all(|(p, _)| *p == self.peer);
        let start = meta.partial_start_vv.get(&self.peer).copied().unwrap_or(0);
        let end = meta.partial_end_vv.get(&self.peer).copied().unwrap_or(0);
        if !only_peer(&meta.partial_start_vv) || !only_peer(&meta.partial_end_vv) {
            return Err(Error::Protocol("update containing another peer's operations".into()));
        }
        if start != self.start || end != self.end || end <= start {
            return Err(Error::Protocol("inconsistent counter range".into()));
        }
        Ok(())
    }
}

#[allow(clippy::too_many_arguments, reason = "fields of an update signature")]
fn signing_msg(
    playlist: &PlaylistId,
    cert: &DeviceCert,
    peer: u64,
    start: i32,
    end: i32,
    at_ms: u64,
    payload: &[u8],
) -> Vec<u8> {
    let payload_hash = blake3::hash(payload).to_hex().to_string();
    codec::signing_bytes("update", &Body { playlist, cert, peer, start, end, at_ms, payload_hash })
}
