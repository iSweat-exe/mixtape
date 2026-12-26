//! Short links: `mixtape://join/` and a code of 16 characters.
//!
//! The code does not hold the invitation, it finds it: the full link is encrypted and left in
//! the public directory, where devices already leave their addresses. The place and the
//! encryption key both come from the code. Whoever runs the directory sees neither the code nor
//! the invitation, and 80 random bits cannot be searched.
//!
//! This is the portable part; `mixtape-p2p` talks to the directory.

use aes_gcm::aead::Aead;
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use iroh_base::SecretKey;

use crate::{Error, Result, codec};

/// Digits and letters without `i`, `l`, `o` and `u`, which are misread (Crockford's base 32).
const ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
/// Characters of a code, of 5 bits each.
const LEN: usize = 16;
const BYTES: usize = 10;

const PLACE: &str = "mixtape 2026-12-26 short link place";
const CIPHER: &str = "mixtape 2026-12-26 short link cipher";

#[derive(Clone, PartialEq, Eq)]
pub struct ShortCode([u8; BYTES]);

impl std::fmt::Debug for ShortCode {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        // It opens the invitation: not for logs.
        f.write_str("ShortCode(…)")
    }
}

impl std::fmt::Display for ShortCode {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        let bits = self.0.iter().fold(0u128, |bits, b| (bits << 8) | u128::from(*b));
        for at in (0..LEN).rev() {
            let digit = ALPHABET[(bits >> (5 * at)) as usize & 31];
            write!(f, "{}", char::from(digit))?;
        }
        Ok(())
    }
}

impl ShortCode {
    pub fn random() -> Self {
        Self(codec::random())
    }

    /// The code of a short link, with or without its scheme. `None`: this is a full link, or no
    /// link at all.
    pub fn from_link(
        scheme: &str,
        link: &str,
    ) -> Option<Self> {
        let link = link.trim();
        let body = link.strip_prefix(scheme).unwrap_or(link);
        if body.len() != LEN {
            return None;
        }
        let mut bits = 0u128;
        for c in body.bytes() {
            // Typed by hand, a code may hold what the alphabet leaves out.
            let c = match c.to_ascii_lowercase() {
                b'i' | b'l' => b'1',
                b'o' => b'0',
                other => other,
            };
            bits = (bits << 5) | ALPHABET.iter().position(|a| *a == c)? as u128;
        }
        let mut bytes = [0; BYTES];
        bytes.copy_from_slice(&bits.to_be_bytes()[16 - BYTES..]);
        Some(Self(bytes))
    }

    /// The key whose public half is the place in the directory, and which signs what is there.
    pub fn place(&self) -> SecretKey {
        SecretKey::from_bytes(&blake3::derive_key(PLACE, &self.0))
    }

    fn cipher(&self) -> Aes256Gcm {
        Aes256Gcm::new(&blake3::derive_key(CIPHER, &self.0).into())
    }

    /// Encrypts the only link this code will ever stand for. A code is never used twice, so
    /// neither is its key: the nonce can be constant.
    #[allow(clippy::expect_used, reason = "fails only beyond 64 GB")]
    pub fn seal(
        &self,
        link: &str,
    ) -> Vec<u8> {
        self.cipher()
            .encrypt(&Nonce::default(), link.as_bytes())
            .expect("a link is short")
    }

    pub fn open(
        &self,
        sealed: &[u8],
    ) -> Result<String> {
        let bad = || Error::BadInvite("unreadable link".into());
        let link = self.cipher().decrypt(&Nonce::default(), sealed).map_err(|_| bad())?;
        String::from_utf8(link).map_err(|_| bad())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::invite::SCHEME;

    #[test]
    fn a_code_is_read_back_however_it_is_typed() {
        for _ in 0..100 {
            let code = ShortCode::random();
            let text = code.to_string();
            assert_eq!(text.len(), LEN);
            assert_eq!(ShortCode::from_link(SCHEME, &text).as_ref(), Some(&code));
            let link = format!("  {SCHEME}{}\n", text.to_uppercase());
            assert_eq!(ShortCode::from_link(SCHEME, &link), Some(code));
        }
        let typed = ShortCode::from_link(SCHEME, "oOiIlL0000000000").unwrap();
        assert_eq!(typed.to_string(), "0011110000000000");
    }

    #[test]
    fn full_links_and_other_text_are_not_codes() {
        for text in ["", "abc", "0123456789abcdef0", "0123456789abcde!", "mixtape://join/2AAAA"] {
            assert_eq!(ShortCode::from_link(SCHEME, text), None, "{text}");
        }
        let code = ShortCode::random();
        assert_eq!(ShortCode::from_link(SCHEME, &format!("mixtape://listen/{code}")), None);
    }

    #[test]
    fn only_the_code_opens_what_it_sealed() {
        let code = ShortCode::random();
        let sealed = code.seal("mixtape://join/2abc");
        assert_eq!(code.open(&sealed).unwrap(), "mixtape://join/2abc");
        assert!(ShortCode::random().open(&sealed).is_err());
        let mut changed = sealed;
        changed[0] ^= 1;
        assert!(code.open(&changed).is_err());
        assert_ne!(code.place().public(), ShortCode::random().place().public());
    }

    /// The other side may run a later version: the same code must lead to the same place.
    #[test]
    fn the_place_and_the_cipher_never_change() {
        let code = ShortCode([7; BYTES]);
        assert_eq!(code.to_string(), "0w3ge1r70w3ge1r7");
        assert_eq!(
            code.place().public().to_string(),
            "253514ca396e1ec96c72c651b804535f583e91152b98af1a1c89d2ffa3db9b5b"
        );
        assert_eq!(codec::hex(&code.seal("a")), "a0eef8a2f8444f5a66b78054eb3337b0c2");
    }
}
