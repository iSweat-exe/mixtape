//! `mixtape://join/…` invitation link.
//!
//! The link carries everything needed for the first connection: the playlist id,
//! the host device's address (its key, relay and direct addresses) and the
//! capability signed by the owner. Since the host's relay is included, joining
//! does not depend on the DNS directory.

use iroh_base::EndpointAddr;
use serde::{Deserialize, Serialize};

use crate::Result;
use crate::acl::{PlaylistId, SignedCapability};

pub const SCHEME: &str = "mixtape://join/";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invite {
    pub playlist: PlaylistId,
    /// Title at invitation time, for the guest's welcome screen.
    pub title: String,
    pub inviter: Option<String>,
    pub track_count: u32,
    pub host: EndpointAddr,
    pub capability: SignedCapability,
}

impl Invite {
    /// Short link (compact format), or JSON if the invitation does not fit the format.
    pub fn to_link(&self) -> String {
        match crate::link::encode_invite(self) {
            Some(body) => format!("{SCHEME}{body}"),
            None => crate::codec::to_link(SCHEME, self),
        }
    }

    /// Reads a link, with or without the scheme, tolerating spaces around it.
    /// Checks the capability signature (not expiry: see [`Invite::is_expired`]).
    pub fn parse(link: &str) -> Result<Self> {
        let body = link.trim();
        let body = body.strip_prefix(SCHEME).unwrap_or(body);
        let invite: Invite = match crate::link::decode_invite(body) {
            Some(compact) => compact?,
            // Older links: JSON in base64.
            None => crate::codec::from_link(SCHEME, link)?,
        };
        invite.capability.verify(&invite.playlist)?;
        Ok(invite)
    }

    pub fn is_expired(
        &self,
        now_ms: u64,
    ) -> bool {
        self.capability.is_expired(now_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acl::Role;
    use iroh_base::SecretKey;

    #[test]
    fn link_round_trips_and_rejects_tampering() {
        let owner = SecretKey::generate();
        let id = PlaylistId::new(owner.public());
        let cap = SignedCapability::issue(&owner, id, Role::Editor, u64::MAX, false).unwrap();
        let invite = Invite {
            playlist: id,
            title: "Evening drive".into(),
            inviter: Some("Ines".into()),
            track_count: 3,
            host: EndpointAddr::new(SecretKey::generate().public()),
            capability: cap,
        };
        let link = invite.to_link();
        assert!(link.starts_with(SCHEME));
        assert_eq!(Invite::parse(&format!("  {link}\n")).unwrap(), invite);

        let mut forged = invite.clone();
        forged.capability.capability.role = Role::Owner;
        assert!(Invite::parse(&forged.to_link()).is_err());
        assert!(Invite::parse("mixtape://join/pas-un-lien").is_err());
        assert!(Invite::parse("mixtape://join/2AAAA").is_err(), "truncated compact link");
    }

    #[test]
    fn compact_links_are_short_and_old_links_still_open() {
        let owner = SecretKey::generate();
        let id = PlaylistId::new(owner.public());
        let cap =
            SignedCapability::issue(&owner, id, Role::Editor, 1_795_904_880_631, true).unwrap();
        let host: EndpointAddr = serde_json::from_value(serde_json::json!({
            "id": SecretKey::generate().public(),
            "addrs": [
                { "Relay": "https://euc1-1.relay.n0.iroh.link./" },
                { "Ip": "88.182.240.35:60228" },
                { "Ip": "192.168.1.36:60228" },
                { "Ip": "[2a01:e0a:dbc:8f0:1145:b393:773e:ed38]:60230" }
            ]
        }))
        .unwrap();
        let invite = Invite {
            playlist: id,
            title: "Hello".into(),
            inviter: Some("iSweat".into()),
            track_count: 4,
            host,
            capability: cap,
        };
        let link = invite.to_link();
        assert!(link.len() < 320, "{} characters: {link}", link.len());
        let back = Invite::parse(&link).unwrap();
        assert_eq!(back.capability, invite.capability, "signature still valid");
        assert_eq!((back.title.as_str(), back.track_count), ("Hello", 4));
        assert_eq!(back.inviter.as_deref(), Some("iSweat"));
        // Only the relay travels: local IPs do not help a friend elsewhere.
        let addrs = serde_json::to_value(&back.host).unwrap()["addrs"].clone();
        assert_eq!(addrs, serde_json::json!([{ "Relay": "https://euc1-1.relay.n0.iroh.link./" }]));
        assert_eq!(back.host.id, invite.host.id);

        // Old JSON link: still readable.
        let old = crate::codec::to_link(SCHEME, &invite);
        assert!(old.len() > 800);
        assert_eq!(Invite::parse(&old).unwrap(), invite);

        // Capability tampered with in a short link: rejected.
        let mut forged = invite.clone();
        forged.capability.capability.role = Role::Owner;
        assert!(Invite::parse(&forged.to_link()).is_err());
    }
}
