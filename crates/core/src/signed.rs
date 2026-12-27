//! Files published on the Internet and only believed when signed: the update feed and the
//! list of YouTube clients. The secret key belongs to whoever publishes; the application
//! holds the public one.
//!
//! The content travels as text, exactly as it was signed.

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Envelope {
    content: String,
    signature: String,
}

/// `purpose` is signed along with the content, so that a signature made for one kind of file
/// is worth nothing for another.
fn message(
    purpose: &str,
    content: &str,
) -> Vec<u8> {
    [purpose.as_bytes(), b"\0", content.as_bytes()].concat()
}

/// Lowercase hexadecimal.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn from_hex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let text = text.trim();
    if text.len() != N * 2 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0; N];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

/// Checks the files of one publisher.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PublicKey(VerifyingKey);

impl PublicKey {
    /// From hexadecimal. `None` when the text holds no key.
    pub fn parse(text: &str) -> Option<Self> {
        VerifyingKey::from_bytes(&from_hex(text)?).ok().map(Self)
    }

    /// The content of `file`, if it was signed by this publisher for this purpose.
    pub fn open(
        &self,
        purpose: &str,
        file: &str,
    ) -> Result<String, String> {
        let envelope: Envelope = serde_json::from_str(file).map_err(|e| e.to_string())?;
        let signature = from_hex(&envelope.signature).ok_or("the signature is not one")?;
        self.0
            .verify_strict(&message(purpose, &envelope.content), &Signature::from_bytes(&signature))
            .map_err(|_| "the signature is not ours".to_owned())?;
        Ok(envelope.content)
    }
}

impl std::fmt::Display for PublicKey {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.write_str(&hex(self.0.as_bytes()))
    }
}

/// Signs files. Never part of the application.
pub struct SecretKey(SigningKey);

impl std::fmt::Debug for SecretKey {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.write_str("SecretKey(..)")
    }
}

impl SecretKey {
    /// From a seed of 32 random bytes in hexadecimal.
    pub fn parse(seed: &str) -> Result<Self, String> {
        from_hex(seed)
            .map(|seed| Self(SigningKey::from_bytes(&seed)))
            .ok_or_else(|| "the key must be 32 bytes in hexadecimal (64 characters)".into())
    }

    pub fn public(&self) -> PublicKey {
        PublicKey(self.0.verifying_key())
    }

    /// The file to publish.
    pub fn sign(
        &self,
        purpose: &str,
        content: &str,
    ) -> Result<String, String> {
        let signature = hex(&self.0.sign(&message(purpose, content)).to_bytes());
        serde_json::to_string(&Envelope { content: content.to_owned(), signature })
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn key(byte: &str) -> SecretKey {
        SecretKey::parse(&byte.repeat(32)).unwrap()
    }

    #[test]
    fn only_what_the_publisher_signed_for_this_purpose_is_read() {
        let file = key("07").sign("feed", "{\"a\": 1}").unwrap();
        let public = key("07").public();
        assert_eq!(public.open("feed", &file).unwrap(), "{\"a\": 1}");
        assert!(public.open("clients", &file).is_err(), "another purpose");
        assert!(key("08").public().open("feed", &file).is_err(), "another key");
        assert!(public.open("feed", &file.replace(": 1", ": 2")).is_err(), "changed");
        assert!(public.open("feed", "{\"a\": 1}").is_err(), "not signed");
        assert!(public.open("feed", r#"{"content":"x","signature":"zz"}"#).is_err());
    }

    #[test]
    fn keys_are_read_from_hexadecimal() {
        let public = key("07").public();
        assert_eq!(PublicKey::parse(&format!(" {public}\n")), Some(public));
        for bad in ["", "07", &"zz".repeat(32), &"+7".repeat(32), &"\u{e9}".repeat(32)] {
            assert!(PublicKey::parse(bad).is_none(), "{bad}");
            assert!(SecretKey::parse(bad).is_err(), "{bad}");
        }
        assert_eq!(format!("{:?}", key("07")), "SecretKey(..)");
    }
}
