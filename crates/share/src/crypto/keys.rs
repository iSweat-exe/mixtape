//! Clé d'appareil et clé d'utilisateur.
//!
//! - La **clé d'appareil** est l'identifiant iroh de cette machine : on la joint
//!   par elle, et QUIC prouve qu'on parle bien à son détenteur.
//! - La **clé d'utilisateur** désigne une personne. Elle figure dans le journal
//!   des membres et signe les clés de ses appareils ([`DeviceCert`]), pour
//!   qu'un même utilisateur ait plusieurs appareils.
//!
//! Les deux restent dans le coffre de la plateforme : le trousseau de l'OS
//! (Gestionnaire d'identification Windows, Trousseau macOS, Secret Service sous
//! Linux), voir `mixtape_platform`.

use std::collections::HashMap;
use std::sync::Mutex;

use data_encoding::BASE64URL_NOPAD;
use iroh_base::{PublicKey, SecretKey, Signature};
use serde::{Deserialize, Serialize};

use crate::codec;
use crate::{Error, Result};

const DEVICE_ENTRY: &str = "sync-device-key";
const USER_ENTRY: &str = "sync-user-key";

/// Un coffre de secrets, par nom. Le coffre de l'OS en production, la mémoire
/// dans les tests (deux appareils dans le même processus).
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

/// Coffre de la plateforme (`mixtape_platform::SecretStore`) : le trousseau de
/// l'OS sur le bureau. Les octets y sont gardés en base64.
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

/// Coffre en mémoire, pour les tests et les démonstrations.
#[derive(Debug, Default)]
pub struct MemoryKeyStore(Mutex<HashMap<String, Vec<u8>>>);

impl KeyStore for MemoryKeyStore {
    #[allow(
        clippy::expect_used,
        reason = "coffre en mémoire pour tests et démos : un verrou empoisonné est un bogue"
    )]
    fn get(
        &self,
        name: &str,
    ) -> Result<Option<Vec<u8>>> {
        Ok(self.0.lock().expect("coffre empoisonné").get(name).cloned())
    }

    #[allow(
        clippy::expect_used,
        reason = "coffre en mémoire pour tests et démos : un verrou empoisonné est un bogue"
    )]
    fn set(
        &self,
        name: &str,
        secret: &[u8],
    ) -> Result<()> {
        self.0
            .lock()
            .expect("coffre empoisonné")
            .insert(name.to_owned(), secret.to_vec());
        Ok(())
    }
}

/// Attestation « cet appareil appartient à cet utilisateur », signée par la
/// clé d'utilisateur. Elle voyage avec chaque mise à jour, pour que tout pair
/// puisse rattacher un appareil inconnu à un membre connu.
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

/// L'identité de cet appareil : ses deux clés et l'attestation qui les lie.
#[derive(Clone)]
pub struct Identity {
    device: SecretKey,
    user: SecretKey,
    cert: DeviceCert,
}

impl std::fmt::Debug for Identity {
    // Jamais les secrets dans un journal.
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
    /// Lit les clés dans le coffre, ou les crée au premier lancement.
    pub fn load_or_create(store: &dyn KeyStore) -> Result<Self> {
        let device = load_or_generate(store, DEVICE_ENTRY)?;
        let user = load_or_generate(store, USER_ENTRY)?;
        Ok(Self::from_keys(device, user))
    }

    /// Identité éphémère (tests, démonstrations).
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

    /// Rattache cet appareil à un utilisateur existant (second appareil) :
    /// la clé d'utilisateur importée remplace celle du coffre.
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
            .map_err(|_| Error::KeyStore(format!("{name} : taille de clé incorrecte")))?;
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
