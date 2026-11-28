//! Lien d'invitation `mixtape://join/…`.
//!
//! Le lien porte tout ce qu'il faut pour la première connexion : l'identifiant
//! de la playlist, l'adresse de l'appareil hôte (sa clé, son relais et ses
//! adresses directes) et la capacité signée par le propriétaire. Comme le
//! relais de l'hôte y figure, rejoindre ne dépend pas de l'annuaire DNS.

use data_encoding::BASE64URL_NOPAD;
use iroh::EndpointAddr;
use serde::{Deserialize, Serialize};

use crate::acl::{PlaylistId, SignedCapability};
use crate::{Error, Result};

pub const SCHEME: &str = "mixtape://join/";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Invite {
    pub playlist: PlaylistId,
    /// Titre au moment de l'invitation, pour l'écran d'accueil de l'invité.
    pub title: String,
    pub inviter: Option<String>,
    pub track_count: u32,
    pub host: EndpointAddr,
    pub capability: SignedCapability,
}

impl Invite {
    pub fn to_link(&self) -> String {
        let json = serde_json::to_vec(self).expect("sérialisation d'un type maison");
        format!("{SCHEME}{}", BASE64URL_NOPAD.encode(&json))
    }

    /// Lit un lien, avec ou sans le schéma, en tolérant les espaces autour.
    /// Vérifie la signature de la capacité (pas l'expiration : voir [`Invite::is_expired`]).
    pub fn parse(link: &str) -> Result<Self> {
        let body = link.trim();
        let body = body.strip_prefix(SCHEME).unwrap_or(body);
        let json = BASE64URL_NOPAD
            .decode(body.as_bytes())
            .map_err(|_| Error::BadInvite("lien illisible".into()))?;
        let invite: Invite =
            serde_json::from_slice(&json).map_err(|_| Error::BadInvite("lien incomplet".into()))?;
        invite.capability.verify(&invite.playlist)?;
        Ok(invite)
    }

    pub fn is_expired(&self, now_ms: u64) -> bool {
        self.capability.is_expired(now_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acl::Role;
    use iroh::SecretKey;

    #[test]
    fn link_round_trips_and_rejects_tampering() {
        let owner = SecretKey::generate();
        let id = PlaylistId::new(owner.public());
        let cap = SignedCapability::issue(&owner, id, Role::Editor, u64::MAX, false).unwrap();
        let invite = Invite {
            playlist: id,
            title: "Route du soir".into(),
            inviter: Some("Inès".into()),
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
    }
}
