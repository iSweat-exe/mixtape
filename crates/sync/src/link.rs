//! Liens d'invitation compacts (version 2), playlist et écoute à plusieurs :
//! octets bruts au lieu de JSON.
//!
//! Le lien JSON (version 1) répétait l'identifiant de la playlist, écrivait les
//! clés en hexadécimal ou en z32 puis encodait le tout en base64, et listait
//! toutes les adresses IP de l'hôte : plus de 1 200 caractères. Ici, les clés
//! et la signature sont des octets, les nombres des entiers variables, et
//! l'hôte n'est décrit que par son relais quand il en a un (le relais suffit à
//! le joindre ; la connexion directe se négocie ensuite). Environ 4 fois plus court.
//!
//! Les liens version 1 restent lisibles. La signature porte toujours sur la
//! capacité JSON, reconstruite à l'identique avant vérification.

use data_encoding::BASE64URL_NOPAD;
use iroh::{EndpointAddr, PublicKey, Signature};

use crate::acl::{Capability, PlaylistId, Role, SignedCapability};
use crate::invite::Invite;
use crate::listen::{
    GuestRights, ListenInvite, SessionCapability, SessionId, SignedSessionCapability,
};
use crate::{Error, Result};

/// Premier caractère d'un lien version 2. Un lien JSON en base64 commence
/// toujours par `ey` (`{"`), jamais par ce chiffre.
const V2: char = '2';

const FLAG_SINGLE_USE: u8 = 1;
const FLAG_ISSUER_IS_OWNER: u8 = 2;
const FLAG_INVITER: u8 = 4;

const ADDR_RELAY: u8 = 0;
const ADDR_IP: u8 = 1;

fn bad() -> Error {
    Error::BadInvite("lien illisible".into())
}

// ── Écriture ──────────────────────────────────────────────────────────────

struct Writer(Vec<u8>);

impl Writer {
    fn byte(&mut self, b: u8) {
        self.0.push(b);
    }
    fn bytes(&mut self, b: &[u8]) {
        self.0.extend_from_slice(b);
    }
    fn varint(&mut self, mut v: u64) {
        while v >= 0x80 {
            self.0.push((v as u8) | 0x80);
            v >>= 7;
        }
        self.0.push(v as u8);
    }
    fn str(&mut self, s: &str) {
        self.varint(s.len() as u64);
        self.bytes(s.as_bytes());
    }
}

// ── Lecture ───────────────────────────────────────────────────────────────

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.0.len() < n {
            return Err(bad());
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        self.take(N)?.try_into().map_err(|_| bad())
    }
    fn varint(&mut self) -> Result<u64> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let b = self.byte()?;
            v |= u64::from(b & 0x7f) << shift;
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err(bad())
    }
    fn str(&mut self) -> Result<String> {
        let n = usize::try_from(self.varint()?).map_err(|_| bad())?;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| bad())
    }
    fn key(&mut self) -> Result<PublicKey> {
        PublicKey::from_bytes(&self.array()?).map_err(|_| bad())
    }
}

// ── Hôte ──────────────────────────────────────────────────────────────────

/// Adresses gardées : le relais s'il y en a un (les IP locales ou IPv6
/// n'aident pas un ami ailleurs), sinon les IP (réseau local sans relais).
fn host_addrs(host: &EndpointAddr) -> Vec<(u8, String)> {
    let value = serde_json::to_value(host).unwrap_or_default();
    let addrs = value["addrs"].as_array().cloned().unwrap_or_default();
    let relays: Vec<(u8, String)> = addrs
        .iter()
        .filter_map(|a| a["Relay"].as_str())
        .map(|r| (ADDR_RELAY, r.to_owned()))
        .collect();
    if !relays.is_empty() {
        return relays;
    }
    addrs
        .iter()
        .filter_map(|a| a["Ip"].as_str())
        .map(|ip| (ADDR_IP, ip.to_owned()))
        .collect()
}

fn host_from(id: PublicKey, addrs: Vec<(u8, String)>) -> Result<EndpointAddr> {
    let addrs: Vec<serde_json::Value> = addrs
        .into_iter()
        .map(|(kind, a)| match kind {
            ADDR_RELAY => serde_json::json!({ "Relay": a }),
            _ => serde_json::json!({ "Ip": a }),
        })
        .collect();
    let value = serde_json::json!({ "id": id, "addrs": addrs });
    serde_json::from_value(value).map_err(|_| bad())
}

// ── Invitation ────────────────────────────────────────────────────────────

fn role_byte(r: Role) -> u8 {
    match r {
        Role::Reader => 0,
        Role::Editor => 1,
        Role::Owner => 2,
    }
}

fn role_of(b: u8) -> Result<Role> {
    Ok(match b {
        0 => Role::Reader,
        1 => Role::Editor,
        2 => Role::Owner,
        _ => return Err(bad()),
    })
}

/// Corps compact d'une invitation, ou `None` si elle sort du format (nonce
/// inhabituel, capacité d'une autre playlist) : on garde alors le JSON.
pub(crate) fn encode_invite(invite: &Invite) -> Option<String> {
    let cap = &invite.capability.capability;
    if cap.playlist != invite.playlist {
        return None;
    }
    let nonce: [u8; 12] = data_encoding::HEXLOWER
        .decode(cap.nonce.as_bytes())
        .ok()?
        .try_into()
        .ok()?;
    let mut w = Writer(Vec::with_capacity(256));
    w.bytes(invite.playlist.owner.as_bytes());
    w.bytes(&invite.playlist.nonce);
    let mut flags = 0;
    if cap.single_use {
        flags |= FLAG_SINGLE_USE;
    }
    if cap.issuer == invite.playlist.owner {
        flags |= FLAG_ISSUER_IS_OWNER;
    }
    if invite.inviter.is_some() {
        flags |= FLAG_INVITER;
    }
    w.byte(flags);
    w.byte(role_byte(cap.role));
    w.varint(cap.expires_at_ms);
    w.varint(cap.issued_at_ms);
    w.bytes(&nonce);
    if flags & FLAG_ISSUER_IS_OWNER == 0 {
        w.bytes(cap.issuer.as_bytes());
    }
    w.bytes(&invite.capability.signature.to_bytes());
    w.str(&invite.title);
    if let Some(name) = &invite.inviter {
        w.str(name);
    }
    w.varint(u64::from(invite.track_count));
    w.bytes(invite.host.id.as_bytes());
    let addrs = host_addrs(&invite.host);
    w.varint(addrs.len() as u64);
    for (kind, a) in addrs {
        w.byte(kind);
        w.str(&a);
    }
    Some(format!("{V2}{}", BASE64URL_NOPAD.encode(&w.0)))
}

/// Lit le corps d'un lien version 2 (`None` : ce n'en est pas un).
pub(crate) fn decode_invite(body: &str) -> Option<Result<Invite>> {
    let rest = body.strip_prefix(V2)?;
    Some(decode_v2(rest))
}

fn decode_v2(rest: &str) -> Result<Invite> {
    let bytes = BASE64URL_NOPAD.decode(rest.as_bytes()).map_err(|_| bad())?;
    let mut r = Reader(&bytes);
    let playlist = PlaylistId {
        owner: r.key()?,
        nonce: r.array()?,
    };
    let flags = r.byte()?;
    let role = role_of(r.byte()?)?;
    let expires_at_ms = r.varint()?;
    let issued_at_ms = r.varint()?;
    let nonce: [u8; 12] = r.array()?;
    let issuer = if flags & FLAG_ISSUER_IS_OWNER != 0 {
        playlist.owner
    } else {
        r.key()?
    };
    let signature = Signature::from_bytes(&r.array()?);
    let title = r.str()?;
    let inviter = if flags & FLAG_INVITER != 0 {
        Some(r.str()?)
    } else {
        None
    };
    let track_count = u32::try_from(r.varint()?).map_err(|_| bad())?;
    let host_id = r.key()?;
    let count = r.varint()?;
    if count > 16 {
        return Err(bad());
    }
    let mut addrs = Vec::new();
    for _ in 0..count {
        let kind = r.byte()?;
        addrs.push((kind, r.str()?));
    }
    Ok(Invite {
        playlist,
        title,
        inviter,
        track_count,
        host: host_from(host_id, addrs)?,
        capability: SignedCapability {
            capability: Capability {
                playlist,
                role,
                expires_at_ms,
                single_use: flags & FLAG_SINGLE_USE != 0,
                nonce: crate::codec::hex(&nonce),
                issuer,
                issued_at_ms,
            },
            signature,
        },
    })
}

// ── Écoute à plusieurs ────────────────────────────────────────────────────

const LISTEN_PSEUDO: u8 = 1;
const LISTEN_PLAYLIST: u8 = 2;
const LISTEN_GUEST: u8 = 4;
const RIGHT_PAUSE: u8 = 1;
const RIGHT_SKIP: u8 = 2;
const RIGHT_ADD: u8 = 4;

/// Corps compact d'une invitation à écouter, ou `None` si elle sort du format.
pub(crate) fn encode_listen(invite: &ListenInvite) -> Option<String> {
    let cap = &invite.capability.capability;
    if cap.session != invite.session || cap.host != invite.host_user {
        return None;
    }
    let nonce: [u8; 12] = data_encoding::HEXLOWER
        .decode(cap.nonce.as_bytes())
        .ok()?
        .try_into()
        .ok()?;
    let mut w = Writer(Vec::with_capacity(256));
    w.bytes(&invite.session.0);
    w.bytes(invite.host_user.as_bytes());
    let mut flags = 0;
    if invite.host_pseudo.is_some() {
        flags |= LISTEN_PSEUDO;
    }
    if invite.playlist.is_some() {
        flags |= LISTEN_PLAYLIST;
    }
    if cap.guest.is_some() {
        flags |= LISTEN_GUEST;
    }
    w.byte(flags);
    let r = cap.rights;
    w.byte(
        u8::from(r.pause) * RIGHT_PAUSE
            + u8::from(r.skip) * RIGHT_SKIP
            + u8::from(r.add) * RIGHT_ADD,
    );
    w.varint(cap.expires_at_ms);
    w.bytes(&nonce);
    w.bytes(&invite.capability.signature.to_bytes());
    if let Some(guest) = &cap.guest {
        w.bytes(guest.as_bytes());
    }
    w.str(&invite.title);
    if let Some(p) = &invite.host_pseudo {
        w.str(p);
    }
    if let Some(pl) = &invite.playlist {
        w.bytes(pl.owner.as_bytes());
        w.bytes(&pl.nonce);
    }
    w.bytes(invite.host.id.as_bytes());
    let addrs = host_addrs(&invite.host);
    w.varint(addrs.len() as u64);
    for (kind, a) in addrs {
        w.byte(kind);
        w.str(&a);
    }
    Some(format!("{V2}{}", BASE64URL_NOPAD.encode(&w.0)))
}

/// Lit le corps d'un lien d'écoute version 2 (`None` : ce n'en est pas un).
pub(crate) fn decode_listen(body: &str) -> Option<Result<ListenInvite>> {
    let rest = body.strip_prefix(V2)?;
    Some(decode_listen_v2(rest))
}

fn decode_listen_v2(rest: &str) -> Result<ListenInvite> {
    let bytes = BASE64URL_NOPAD.decode(rest.as_bytes()).map_err(|_| bad())?;
    let mut r = Reader(&bytes);
    let session = SessionId(r.array()?);
    let host_user = r.key()?;
    let flags = r.byte()?;
    let rights = r.byte()?;
    let expires_at_ms = r.varint()?;
    let nonce: [u8; 12] = r.array()?;
    let signature = Signature::from_bytes(&r.array()?);
    let guest = if flags & LISTEN_GUEST != 0 {
        Some(r.key()?)
    } else {
        None
    };
    let title = r.str()?;
    let host_pseudo = if flags & LISTEN_PSEUDO != 0 {
        Some(r.str()?)
    } else {
        None
    };
    let playlist = if flags & LISTEN_PLAYLIST != 0 {
        Some(PlaylistId {
            owner: r.key()?,
            nonce: r.array()?,
        })
    } else {
        None
    };
    let host_id = r.key()?;
    let count = r.varint()?;
    if count > 16 {
        return Err(bad());
    }
    let mut addrs = Vec::new();
    for _ in 0..count {
        let kind = r.byte()?;
        addrs.push((kind, r.str()?));
    }
    Ok(ListenInvite {
        session,
        host_user,
        host_pseudo,
        host: host_from(host_id, addrs)?,
        title,
        playlist,
        capability: SignedSessionCapability {
            capability: SessionCapability {
                session,
                host: host_user,
                guest,
                rights: GuestRights {
                    pause: rights & RIGHT_PAUSE != 0,
                    skip: rights & RIGHT_SKIP != 0,
                    add: rights & RIGHT_ADD != 0,
                },
                expires_at_ms,
                nonce: crate::codec::hex(&nonce),
            },
            signature,
        },
    })
}
