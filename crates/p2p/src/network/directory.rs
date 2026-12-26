//! Short links: the invitation is left, encrypted, in the directory where devices already
//! publish their addresses, and a code of 16 characters finds it (see [`ShortCode`]).

use std::sync::Arc;
use std::time::Duration;

use data_encoding::BASE64URL_NOPAD;
use iroh::Endpoint;
use iroh::address_lookup::PkarrRelayClient;
use iroh_dns::pkarr::SignedPacket;
use mixtape_share::code::ShortCode;
use url::Url;

use super::node::Node;
use crate::config::{DnsChoice, NetworkConfig};
use crate::{Error, Result, now_ms};

/// Name of our records, next to iroh's own `_iroh`.
const RECORD: &str = "_mixtape";
/// Longest text of one TXT record.
const CHUNK: usize = 250;
const RECORD_TTL_SECS: u32 = 300;
/// The person waits for their link: past this, they get the full one.
const PUBLISH_TIMEOUT: Duration = Duration::from_secs(4);
const RESOLVE_TIMEOUT: Duration = Duration::from_secs(10);
/// The directory forgets what is not published again, after seven days for the public one.
const REPUBLISH_EVERY: Duration = Duration::from_secs(12 * 3600);

/// Where short links are kept.
#[derive(Debug, Clone)]
pub(crate) struct Directory {
    url: Url,
    /// Friends look in the public directory: links are not shortened by someone who uses
    /// another one, whose codes would not be found.
    publish: bool,
}

impl Directory {
    /// `None` when the person wants no directory.
    pub(crate) fn of(config: &NetworkConfig) -> Option<Self> {
        let publish = match config.dns {
            DnsChoice::Default => true,
            DnsChoice::Custom(_) => false,
            DnsChoice::Disabled => return None,
        };
        let url = format!("https://{}/pkarr", DnsChoice::Default.host()?).parse().ok()?;
        Some(Self { url, publish })
    }

    fn client(
        &self,
        endpoint: &Endpoint,
    ) -> Result<PkarrRelayClient> {
        let dns = endpoint.dns_resolver().map_err(|e| Error::Network(e.to_string()))?;
        Ok(PkarrRelayClient::new(self.url.clone(), endpoint.tls_config().clone(), dns.clone()))
    }

    async fn publish(
        &self,
        endpoint: &Endpoint,
        code: &ShortCode,
        sealed: &str,
    ) -> Result<()> {
        let chunks = sealed.as_bytes().chunks(CHUNK).map(String::from_utf8_lossy);
        // Signed anew each time: the directory keeps the most recent.
        let packet = SignedPacket::from_txt_strings(&code.place(), RECORD, chunks, RECORD_TTL_SECS)
            .map_err(|e| Error::BadInvite(e.to_string()))?;
        let client = self.client(endpoint)?;
        tokio::time::timeout(PUBLISH_TIMEOUT, client.publish(&packet))
            .await
            .map_err(|_| Error::Network("the directory does not respond".into()))?
            .map_err(|e| Error::Network(e.to_string()))
    }

    async fn resolve(
        &self,
        endpoint: &Endpoint,
        code: &ShortCode,
    ) -> Result<String> {
        let client = self.client(endpoint)?;
        let packet = tokio::time::timeout(RESOLVE_TIMEOUT, client.resolve(code.place().public()))
            .await
            .map_err(|_| Error::Network("the directory does not respond".into()))?
            .map_err(|_| Error::BadInvite("this link is unknown or has expired".into()))?;
        let sealed = BASE64URL_NOPAD
            .decode(packet.txt_records(RECORD).concat().as_bytes())
            .map_err(|_| Error::BadInvite("unreadable link".into()))?;
        code.open(&sealed)
    }
}

impl Node {
    /// Keeps short links in this directory instead of the public one (`None`: nowhere).
    pub fn use_directory(
        &self,
        url: Option<Url>,
    ) {
        let directory = url.map(|url| Directory { url, publish: true });
        *self.inner.directory.lock().unwrap_or_else(|e| e.into_inner()) = directory;
    }

    fn directory(&self) -> Option<Directory> {
        self.inner.directory.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The short form of a full link, valid for `ttl`. The full link comes back when it cannot
    /// be shortened: no directory, or one that does not answer.
    pub async fn shorten(
        &self,
        scheme: &str,
        link: String,
        ttl: Duration,
    ) -> String {
        let Some(directory) = self.directory().filter(|d| d.publish && self.is_online()) else {
            return link;
        };
        let code = ShortCode::random();
        let sealed = BASE64URL_NOPAD.encode(&code.seal(&link));
        if directory.publish(&self.inner.endpoint, &code, &sealed).await.is_err() {
            return link;
        }
        let short = format!("{scheme}{code}");
        self.keep_published(directory, code, sealed, ttl);
        short
    }

    /// Publishes the link again from time to time while it is valid and the application runs.
    fn keep_published(
        &self,
        directory: Directory,
        code: ShortCode,
        sealed: String,
        ttl: Duration,
    ) {
        let expires = now_ms().saturating_add(ttl.as_millis() as u64);
        if ttl <= REPUBLISH_EVERY {
            return;
        }
        let inner = Arc::downgrade(&self.inner);
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(REPUBLISH_EVERY).await;
                let Some(inner) = inner.upgrade() else { break };
                if now_ms() >= expires || inner.endpoint.is_closed() {
                    break;
                }
                if inner.is_up() {
                    // Missed once, it is still there: the next time will do.
                    let _ = directory.publish(&inner.endpoint, &code, &sealed).await;
                }
            }
        });
    }

    /// The full link behind a short one; a full link comes back as it is.
    pub(crate) async fn full_link(
        &self,
        scheme: &str,
        link: &str,
    ) -> Result<String> {
        let Some(code) = ShortCode::from_link(scheme, link) else {
            return Ok(link.to_owned());
        };
        if !self.is_online() {
            return Err(Error::Network("offline".into()));
        }
        let directory = self.directory().ok_or_else(|| {
            Error::Network("short links need the DNS directory, which is off".into())
        })?;
        directory.resolve(&self.inner.endpoint, &code).await
    }
}
