//! Network config (`mixtape_share::config`, portable) to the iroh endpoint.
//!
//! Relay and directory choices, their input and serialization live in `mixtape-share`;
//! only their translation into `iroh::Endpoint` is here.

use iroh::address_lookup::{DnsAddressLookup, PkarrPublisher, PkarrResolver};
use iroh::endpoint::{Builder, presets};
use iroh::{Endpoint, RelayMode, RelayUrl};

use crate::config::{NetworkConfig, RelayChoice};
use crate::{Error, Result};

/// Builds an iroh endpoint builder from a [`NetworkConfig`].
pub(crate) trait NetworkConfigExt {
    fn builder(&self) -> Result<Builder>;
}

fn relay_mode(choice: &RelayChoice) -> Result<RelayMode> {
    Ok(match choice {
        RelayChoice::Default => RelayMode::Default,
        RelayChoice::Disabled => RelayMode::Disabled,
        RelayChoice::Custom(urls) => {
            let parsed = urls
                .iter()
                .map(|u| {
                    u.parse::<RelayUrl>()
                        .map_err(|_| Error::Config(format!("invalid relay URL: {u}")))
                })
                .collect::<Result<Vec<_>>>()?;
            if parsed.is_empty() { RelayMode::Disabled } else { RelayMode::custom(parsed) }
        }
    })
}

impl NetworkConfigExt for NetworkConfig {
    fn builder(&self) -> Result<Builder> {
        let mut b = Endpoint::builder(presets::Minimal).relay_mode(relay_mode(&self.relay)?);
        if let Some(host) = self.dns.host() {
            let pkarr: url::Url = format!("https://{host}/pkarr")
                .parse()
                .map_err(|_| Error::Config(format!("invalid DNS host name: {host}")))?;
            b = b
                .address_lookup(PkarrPublisher::builder(pkarr.clone()))
                .address_lookup(PkarrResolver::builder(pkarr))
                .address_lookup(DnsAddressLookup::builder(host.to_owned()));
        }
        if let Some(addr) = self.bind {
            b = b
                .clear_ip_transports()
                .bind_addr(addr)
                .map_err(|e| Error::Config(e.to_string()))?;
        }
        Ok(b)
    }
}
