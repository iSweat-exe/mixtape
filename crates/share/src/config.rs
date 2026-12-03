//! Relay and DNS directory addresses, configurable.
//!
//! By default iroh uses n0's public relays and the `dns.iroh.link` directory:
//! free but rate-limited, and meant for development. They can be replaced by a
//! self-hosted `iroh-relay` and `iroh-dns-server`, or turned off (local network only).

use std::net::SocketAddr;

use iroh_base::RelayUrl;
use serde::{Deserialize, Serialize};

use crate::{Error, Result};

/// n0's directory, shown in the settings.
pub const N0_DNS: &str = "dns.iroh.link";

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "mode", content = "urls", rename_all = "snake_case")]
pub enum RelayChoice {
    /// n0's public relays.
    #[default]
    Default,
    /// Self-hosted relays (`iroh-relay`), by URL.
    Custom(Vec<String>),
    /// No relay: direct connections only.
    Disabled,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "mode", content = "host", rename_all = "snake_case")]
pub enum DnsChoice {
    /// `dns.iroh.link`.
    #[default]
    Default,
    /// A self-hosted `iroh-dns-server`, by hostname.
    Custom(String),
    /// No directory: only devices whose address we already have (invitation
    /// link, peers already seen) can be reached.
    Disabled,
}

impl RelayChoice {
    /// Parses the settings input: empty or "n0" for the default, "none" / "off"
    /// to disable, otherwise comma-separated URLs.
    pub fn parse(text: &str) -> Result<Self> {
        let t = text.trim();
        match t.to_lowercase().as_str() {
            "" | "n0" | "default" => return Ok(Self::Default),
            "off" | "none" => return Ok(Self::Disabled),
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
                .map_err(|_| Error::Config(format!("invalid relay URL: {u}")))?;
        }
        Ok(Self::Custom(urls))
    }

    /// Text to put back in the settings field.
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
            "" | N0_DNS | "default" => return Ok(Self::Default),
            "off" | "none" => return Ok(Self::Disabled),
            _ => {}
        }
        let host = t.strip_prefix("https://").unwrap_or(t).trim_end_matches('/');
        let valid = !host.is_empty()
            && host.split('.').count() >= 2
            && host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == ':');
        if !valid {
            return Err(Error::Config(format!("invalid DNS hostname: {t}")));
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

/// Network configuration of the node.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct NetworkConfig {
    #[serde(default)]
    pub relay: RelayChoice,
    #[serde(default)]
    pub dns: DnsChoice,
    /// Listen address; by default, all interfaces on a free port.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bind: Option<SocketAddr>,
}

impl NetworkConfig {
    /// Local network only, without relays or directory (tests, offline demos).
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
        assert!(RelayChoice::parse("not a url").is_err());

        assert_eq!(DnsChoice::parse("dns.iroh.link").unwrap(), DnsChoice::Default);
        assert_eq!(
            DnsChoice::parse("https://dns.example.org/").unwrap(),
            DnsChoice::Custom("dns.example.org".into())
        );
        assert_eq!(DnsChoice::parse("none").unwrap(), DnsChoice::Disabled);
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
