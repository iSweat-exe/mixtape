//! Adresses de relais et d'annuaire DNS, configurables.
//!
//! Par défaut, iroh passe par les relais publics et l'annuaire `dns.iroh.link`
//! de n0, gratuits mais limités et présentés comme destinés au développement.
//! On peut les remplacer par un `iroh-relay` et un `iroh-dns-server` auto-hébergés,
//! ou les couper (réseau local seulement).

use std::net::SocketAddr;

use iroh_base::RelayUrl;
use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// Annuaire de n0, affiché dans les réglages.
pub const N0_DNS: &str = "dns.iroh.link";

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "mode", content = "urls", rename_all = "snake_case")]
pub enum RelayChoice {
    /// Relais publics de n0.
    #[default]
    Default,
    /// Relais auto-hébergés (`iroh-relay`), par URL.
    Custom(Vec<String>),
    /// Aucun relais : connexions directes seulement.
    Disabled,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "mode", content = "host", rename_all = "snake_case")]
pub enum DnsChoice {
    /// `dns.iroh.link`.
    #[default]
    Default,
    /// Un `iroh-dns-server` auto-hébergé, par nom d'hôte.
    Custom(String),
    /// Pas d'annuaire : on ne joint que les appareils dont on a l'adresse
    /// (lien d'invitation, pairs déjà vus).
    Disabled,
}

impl RelayChoice {
    /// Lit la saisie des réglages : vide ou « n0 » pour le défaut, « aucun » /
    /// « off » pour couper, sinon des URL séparées par des virgules.
    pub fn parse(text: &str) -> Result<Self> {
        let t = text.trim();
        match t.to_lowercase().as_str() {
            "" | "n0" | "default" | "défaut" => return Ok(Self::Default),
            "off" | "none" | "aucun" | "désactivé" => return Ok(Self::Disabled),
            _ => {}
        }
        let urls: Vec<String> = t
            .split([',', ' ', '\n'])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        for u in &urls {
            u.parse::<RelayUrl>()
                .map_err(|_| Error::Config(format!("URL de relais invalide : {u}")))?;
        }
        Ok(Self::Custom(urls))
    }

    /// Texte à remettre dans le champ des réglages.
    pub fn to_input(&self) -> String {
        match self {
            Self::Default => String::new(),
            Self::Disabled => "off".into(),
            Self::Custom(urls) => urls.join(", "),
        }
    }
}

impl DnsChoice {
    pub fn parse(text: &str) -> Result<Self> {
        let t = text.trim().trim_end_matches('.');
        match t.to_lowercase().as_str() {
            "" | N0_DNS | "default" | "défaut" => return Ok(Self::Default),
            "off" | "none" | "aucun" | "désactivé" => return Ok(Self::Disabled),
            _ => {}
        }
        let host = t.strip_prefix("https://").unwrap_or(t).trim_end_matches('/');
        let valid = !host.is_empty()
            && host.split('.').count() >= 2
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == ':');
        if !valid {
            return Err(Error::Config(format!("nom d'hôte DNS invalide : {t}")));
        }
        Ok(Self::Custom(host.to_owned()))
    }

    pub fn host(&self) -> Option<&str> {
        match self {
            Self::Default => Some(N0_DNS),
            Self::Custom(h) => Some(h),
            Self::Disabled => None,
        }
    }

    pub fn to_input(&self) -> String {
        match self {
            Self::Default => N0_DNS.into(),
            Self::Disabled => "off".into(),
            Self::Custom(h) => h.clone(),
        }
    }
}

/// Configuration réseau du nœud.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct NetworkConfig {
    #[serde(default)]
    pub relay: RelayChoice,
    #[serde(default)]
    pub dns: DnsChoice,
    /// Adresse d'écoute ; par défaut, toutes les interfaces sur un port libre.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bind: Option<SocketAddr>,
}

impl NetworkConfig {
    /// Réseau local seulement, sans relais ni annuaire (tests, démonstration hors ligne).
    pub fn local_only() -> Self {
        Self {
            relay: RelayChoice::Disabled,
            dns: DnsChoice::Disabled,
            bind: Some(SocketAddr::from(([127, 0, 0, 1], 0))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_settings_inputs() {
        assert_eq!(RelayChoice::parse("").unwrap(), RelayChoice::Default);
        assert_eq!(RelayChoice::parse(" off ").unwrap(), RelayChoice::Disabled);
        assert_eq!(
            RelayChoice::parse("https://relay.example.org").unwrap(),
            RelayChoice::Custom(vec!["https://relay.example.org".into()])
        );
        assert!(RelayChoice::parse("pas une url").is_err());

        assert_eq!(DnsChoice::parse("dns.iroh.link").unwrap(), DnsChoice::Default);
        assert_eq!(
            DnsChoice::parse("https://dns.example.org/").unwrap(),
            DnsChoice::Custom("dns.example.org".into())
        );
        assert_eq!(DnsChoice::parse("aucun").unwrap(), DnsChoice::Disabled);
        assert!(DnsChoice::parse("localhost").is_err());
    }

    #[test]
    fn round_trips_through_toml_like_serde() {
        let cfg = NetworkConfig {
            relay: RelayChoice::Custom(vec!["https://r.example.org".into()]),
            dns: DnsChoice::Custom("dns.example.org".into()),
            bind: None,
        };
        let json = serde_json::to_string(&cfg).unwrap();
        assert_eq!(serde_json::from_str::<NetworkConfig>(&json).unwrap(), cfg);
    }
}
