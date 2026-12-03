//! Device key and user key.
//!
//! - The **device key** is this machine's iroh identifier: peers connect to it,
//!   and QUIC proves they are talking to its holder.
//! - The **user key** identifies a person. It appears in the member log and signs
//!   the keys of their devices ([`DeviceCert`]), so one user can have several devices.
//!
//! Both stay in the platform vault: the OS keyring (Windows Credential Manager,
//! macOS Keychain, Linux Secret Service), see `mixtape_platform`.

use std::collections::HashMap;
use std::sync::Mutex;

use data_encoding::BASE64URL_NOPAD;
use iroh_base::{PublicKey, SecretKey, Signature};
use serde::{Deserialize, Serialize};

use crate::codec;
use crate::{Error, Result};

const DEVICE_ENTRY: &str = "sync-device-key";
const USER_ENTRY: &str = "sync-user-key";

/// A secret store, by name. The OS vault in production, memory in tests (two
/// devices in the same process).
pub trait KeyStore: Send + Sync {
    fn get(
        &self,
        name: &str,
    ) -> Result<Option<Vec<u8>>>;
    fn set(
        &self,
        name: &str,
        secret: &[u8],
    ) -> Result<()>;
}

/// Platform vault (`mixtape_platform::SecretStore`): the OS keyring on desktop.
/// Bytes are kept there as base64.
#[derive(Debug, Default, Clone, Copy)]
pub struct OsKeyStore;

fn key_err(e: impl std::fmt::Display) -> Error {
    Error::KeyStore(e.to_string())
}

impl KeyStore for OsKeyStore {
    fn get(
        &self,
        name: &str,
    ) -> Result<Option<Vec<u8>>> {
        match mixtape_platform::current().secrets.get(name).map_err(key_err)? {
            Some(text) => BASE64URL_NOPAD.decode(text.as_bytes()).map(Some).map_err(key_err),
            None => Ok(None),
        }
    }

    fn set(
        &self,
        name: &str,
        secret: &[u8],
    ) -> Result<()> {
        mixtape_platform::current()
            .secrets
            .set(name, &BASE64URL_NOPAD.encode(secret))
            .map_err(key_err)
    }
}

#[derive(Debug, Default)]
pub struct MemoryKeyStore(Mutex<HashMap<String, Vec<u8>>>);

impl KeyStore for MemoryKeyStore {
    #[allow(
        clippy::expect_used,
        reason = "in-memory store for tests and demos: a poisoned lock is a bug"
    )]
    fn get(
        &self,
        name: &str,
    ) -> Result<Option<Vec<u8>>> {
        Ok(self.0.lock().expect("poisoned store").get(name).cloned())
    }

    #[allow(
        clippy::expect_used,
        reason = "in-memory store for tests and demos: a poisoned lock is a bug"
    )]
    fn set(
        &self,
        name: &str,
        secret: &[u8],
    ) -> Result<()> {
        self.0.lock().expect("poisoned store").insert(name.to_owned(), secret.to_vec());
        Ok(())
    }
}

/// Attestation that "this device belongs to this user", signed by the user key.
/// It travels with each update so any peer can attach an unknown device to a
/// known member.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceCert {
    pub user: PublicKey,
    pub device: PublicKey,
    #[serde(with = "codec::sig")]
    pub signature: Signature,
}

#[derive(Serialize)]
struct DeviceCertBody<'a> {
    user: &'a PublicKey,
    device: &'a PublicKey,
}

impl DeviceCert {
    pub fn issue(
        user: &SecretKey,
        device: PublicKey,
    ) -> Self {
        let user_pub = user.public();
        let msg = codec::signing_bytes(
            "device-cert",
            &DeviceCertBody { user: &user_pub, device: &device },
        );
        Self { user: user_pub, device, signature: user.sign(&msg) }
    }

    pub fn verify(&self) -> Result<()> {
        let msg = codec::signing_bytes(
            "device-cert",
            &DeviceCertBody { user: &self.user, device: &self.device },
        );
        self.user.verify(&msg, &self.signature).map_err(|_| Error::BadSignature)
    }
}

/// This device's identity: its two keys and the attestation linking them.
#[derive(Clone)]
pub struct Identity {
    device: SecretKey,
    user: SecretKey,
    cert: DeviceCert,
}

impl std::fmt::Debug for Identity {
    // Never log secrets.
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Identity")
            .field("device", &self.device.public().fmt_short().to_string())
            .field("user", &self.user.public().fmt_short().to_string())
            .finish()
    }
}

impl Identity {
    /// Reads the keys from the vault, or creates them on first launch.
    pub fn load_or_create(store: &dyn KeyStore) -> Result<Self> {
        let device = load_or_generate(store, DEVICE_ENTRY)?;
        let user = load_or_generate(store, USER_ENTRY)?;
        Ok(Self::from_keys(device, user))
    }

    /// Ephemeral identity (tests, demos).
    pub fn generate() -> Self {
        Self::from_keys(SecretKey::generate(), SecretKey::generate())
    }

    pub fn from_keys(
        device: SecretKey,
        user: SecretKey,
    ) -> Self {
        let cert = DeviceCert::issue(&user, device.public());
        Self { device, user, cert }
    }

    /// Attaches this device to an existing user (second device): the imported
    /// user key replaces the one in the vault.
    pub fn adopt_user_key(
        store: &dyn KeyStore,
        user_secret: &[u8; 32],
    ) -> Result<Self> {
        store.set(USER_ENTRY, user_secret)?;
        Self::load_or_create(store)
    }

    pub fn device_secret(&self) -> &SecretKey {
        &self.device
    }

    pub fn device(&self) -> PublicKey {
        self.device.public()
    }

    pub fn user(&self) -> PublicKey {
        self.user.public()
    }

    pub fn user_secret(&self) -> &SecretKey {
        &self.user
    }

    pub fn cert(&self) -> &DeviceCert {
        &self.cert
    }
}

fn load_or_generate(
    store: &dyn KeyStore,
    name: &str,
) -> Result<SecretKey> {
    if let Some(bytes) = store.get(name)? {
        let arr: [u8; 32] = bytes
            .try_into()
            .map_err(|_| Error::KeyStore(format!("{name}: wrong key size")))?;
        return Ok(SecretKey::from_bytes(&arr));
    }
    let key = SecretKey::generate();
    store.set(name, &key.to_bytes())?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_persist_in_store() {
        let store = MemoryKeyStore::default();
        let a = Identity::load_or_create(&store).unwrap();
        let b = Identity::load_or_create(&store).unwrap();
        assert_eq!(a.device(), b.device());
        assert_eq!(a.user(), b.user());
        assert_ne!(a.device(), a.user());
    }

    #[test]
    fn device_cert_verifies_and_rejects_tampering() {
        let id = Identity::generate();
        id.cert().verify().unwrap();
        let mut forged = id.cert().clone();
        forged.device = Identity::generate().device();
        assert!(forged.verify().is_err());
    }

    #[test]
    fn second_device_shares_user_key() {
        let laptop = Identity::generate();
        let store = MemoryKeyStore::default();
        let phone = Identity::adopt_user_key(&store, &laptop.user_secret().to_bytes()).unwrap();
        assert_eq!(phone.user(), laptop.user());
        assert_ne!(phone.device(), laptop.device());
    }
}
