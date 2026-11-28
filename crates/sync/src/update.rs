//! Mise à jour Loro enveloppée dans un message signé.
//!
//! Loro ne signe pas les opérations et n'identifie leur auteur que par un
//! PeerID numérique, choisi par le client. On fixe donc le PeerID d'un appareil
//! à partir de sa clé ([`peer_id_of`]), et chaque mise à jour exportée :
//!
//! - ne contient que les opérations de ce PeerID, sur un intervalle de compteurs ;
//! - est signée par la clé de l'appareil, elle-même attestée par la clé
//!   d'utilisateur ([`DeviceCert`]).
//!
//! Le message est vérifié **avant** tout import. Comme il ne contient que des
//! opérations de son auteur, on peut le relayer tel quel : un pair transmet les
//! messages des autres sans pouvoir les modifier.

use iroh::{PublicKey, SecretKey, Signature};
use serde::{Deserialize, Serialize};

use crate::acl::PlaylistId;
use crate::codec;
use crate::keys::DeviceCert;
use crate::{Error, Result};

/// PeerID Loro d'un appareil, dérivé de sa clé : un pair ne peut pas se faire
/// passer pour un autre dans le document.
pub fn peer_id_of(device: &PublicKey) -> u64 {
    let h = blake3::hash(device.as_bytes());
    let mut b = [0u8; 8];
    b.copy_from_slice(&h.as_bytes()[..8]);
    // Loro réserve u64::MAX ; on reste en dessous.
    u64::from_le_bytes(b) % (u64::MAX - 1)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignedUpdate {
    pub playlist: PlaylistId,
    pub cert: DeviceCert,
    /// PeerID Loro de l'auteur (dérivé de `cert.device`).
    pub peer: u64,
    /// Intervalle de compteurs couvert, `[start, end)`.
    pub start: i32,
    pub end: i32,
    /// Heure de l'édition chez son auteur (signée) : sert à l'écran Activité.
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
        Self {
            playlist,
            cert,
            peer,
            start,
            end,
            at_ms,
            payload,
            signature,
        }
    }

    /// Clé de l'utilisateur auteur.
    pub fn author(&self) -> &PublicKey {
        &self.cert.user
    }

    /// Vérifie signature, attestation d'appareil et contenu, sans rien importer.
    pub fn verify(&self, playlist: &PlaylistId) -> Result<()> {
        if &self.playlist != playlist {
            return Err(Error::Protocol("mise à jour d'une autre playlist".into()));
        }
        self.cert.verify()?;
        if self.peer != peer_id_of(&self.cert.device) {
            return Err(Error::Protocol(
                "PeerID qui ne correspond pas à l'appareil".into(),
            ));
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

        // Le contenu doit ne porter que les opérations annoncées.
        let meta = loro::LoroDoc::decode_import_blob_meta(&self.payload, true)
            .map_err(|e| Error::Protocol(format!("mise à jour illisible : {e}")))?;
        let only_peer = |vv: &loro::VersionVector| vv.iter().all(|(p, _)| *p == self.peer);
        let start = meta.partial_start_vv.get(&self.peer).copied().unwrap_or(0);
        let end = meta.partial_end_vv.get(&self.peer).copied().unwrap_or(0);
        if !only_peer(&meta.partial_start_vv) || !only_peer(&meta.partial_end_vv) {
            return Err(Error::Protocol(
                "mise à jour contenant les opérations d'un autre pair".into(),
            ));
        }
        if start != self.start || end != self.end || end <= start {
            return Err(Error::Protocol("intervalle de compteurs incohérent".into()));
        }
        Ok(())
    }
}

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
    codec::signing_bytes(
        "update",
        &Body {
            playlist,
            cert,
            peer,
            start,
            end,
            at_ms,
            payload_hash,
        },
    )
}
