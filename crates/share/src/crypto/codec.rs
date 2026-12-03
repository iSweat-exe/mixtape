//! Shared encoding helpers: bytes as base64 in JSON, random bytes, hex digests.

use data_encoding::BASE64URL_NOPAD;
use serde::{Deserialize, Deserializer, Serializer};

/// `#[serde(with = "codec::b64")]` for a `Vec<u8>`.
pub mod b64 {
    use super::*;

    pub fn serialize<S: Serializer>(
        bytes: &[u8],
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.serialize_str(&BASE64URL_NOPAD.encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<u8>, D::Error> {
        let s = String::deserialize(d)?;
        BASE64URL_NOPAD.decode(s.as_bytes()).map_err(serde::de::Error::custom)
    }
}

/// `#[serde(with = "codec::b64_opt")]` for an `Option<Vec<u8>>`.
pub mod b64_opt {
    use super::*;

    pub fn serialize<S: Serializer>(
        bytes: &Option<Vec<u8>>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        match bytes {
            Some(b) => s.serialize_some(&BASE64URL_NOPAD.encode(b)),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Vec<u8>>, D::Error> {
        Option::<String>::deserialize(d)?
            .map(|s| BASE64URL_NOPAD.decode(s.as_bytes()).map_err(serde::de::Error::custom))
            .transpose()
    }
}

/// `#[serde(with = "codec::sig")]` for an ed25519 signature.
pub mod sig {
    use super::*;
    use iroh_base::Signature;

    pub fn serialize<S: Serializer>(
        sig: &Signature,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        s.serialize_str(&BASE64URL_NOPAD.encode(&sig.to_bytes()))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Signature, D::Error> {
        let s = String::deserialize(d)?;
        let bytes = BASE64URL_NOPAD.decode(s.as_bytes()).map_err(serde::de::Error::custom)?;
        let arr: [u8; Signature::LENGTH] = bytes
            .try_into()
            .map_err(|_| serde::de::Error::custom("signature has the wrong size"))?;
        Ok(Signature::from_bytes(&arr))
    }
}

/// Link: `scheme` + JSON in base64 URL (playlist and listen invitations).
#[allow(clippy::expect_used, reason = "serialization of an in-house type: infallible")]
pub fn to_link<T: serde::Serialize>(
    scheme: &str,
    value: &T,
) -> String {
    let json = serde_json::to_vec(value).expect("serialization of an in-house type");
    format!("{scheme}{}", BASE64URL_NOPAD.encode(&json))
}

/// Reads a link, with or without the scheme, tolerating spaces around it.
pub fn from_link<T: serde::de::DeserializeOwned>(
    scheme: &str,
    link: &str,
) -> crate::Result<T> {
    let body = link.trim();
    let body = body.strip_prefix(scheme).unwrap_or(body);
    let json = BASE64URL_NOPAD
        .decode(body.as_bytes())
        .map_err(|_| crate::Error::BadInvite("unreadable link".into()))?;
    serde_json::from_slice(&json).map_err(|_| crate::Error::BadInvite("incomplete link".into()))
}

#[allow(
    clippy::expect_used,
    reason = "without a system randomness source, nothing safe can proceed"
)]
pub fn random<const N: usize>() -> [u8; N] {
    let mut out = [0u8; N];
    getrandom::fill(&mut out).expect("system randomness source unavailable");
    out
}

pub fn hex(bytes: &[u8]) -> String {
    data_encoding::HEXLOWER.encode(bytes)
}

/// Message to sign: a domain prefix, then the JSON of the body. The prefix
/// prevents replaying a signature from one message type as another.
#[allow(clippy::expect_used, reason = "serialization of an in-house type: infallible")]
pub fn signing_bytes<T: serde::Serialize>(
    domain: &str,
    body: &T,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(64);
    out.extend_from_slice(b"mixtape-p2p/v1/");
    out.extend_from_slice(domain.as_bytes());
    out.push(0);
    out.extend_from_slice(&serde_json::to_vec(body).expect("serialization of an in-house type"));
    out
}
