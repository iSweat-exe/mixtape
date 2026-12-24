// Phones have a store of their own behind the same calls.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use keyring as backend;
#[cfg(any(target_os = "android", target_os = "ios"))]
use keyring_core as backend;
use mixtape_core::layout::keyring_service;

use crate::{Error, Result, SecretStore};

/// OS keychain (Windows Credential Manager, macOS and iOS Keychain, Android Keystore,
/// Secret Service on Linux), under the `mixtape` service (`mixtape.<profile>` for the profiles other
/// than the default one: each profile has its own sessions and identity).
#[derive(Debug, Default, Clone, Copy)]
pub struct KeyringSecrets;

fn entry(name: &str) -> Result<backend::Entry> {
    #[cfg(any(target_os = "android", target_os = "ios"))]
    phone_store()?;
    backend::Entry::new(&keyring_service(), name).map_err(|e| Error::Secrets(e.to_string()))
}

/// Phones: the store is chosen once, before the first secret.
#[cfg(any(target_os = "android", target_os = "ios"))]
fn phone_store() -> Result<()> {
    use std::sync::OnceLock;

    static CHOSEN: OnceLock<std::result::Result<(), String>> = OnceLock::new();
    CHOSEN
        .get_or_init(|| {
            #[cfg(target_os = "android")]
            let store = android_native_keyring_store::Store::new();
            #[cfg(target_os = "ios")]
            let store = apple_native_keyring_store::protected::Store::new();
            store.map(|s| backend::set_default_store(s)).map_err(|e| e.to_string())
        })
        .clone()
        .map_err(Error::Secrets)
}

impl SecretStore for KeyringSecrets {
    fn get(
        &self,
        name: &str,
    ) -> Result<Option<String>> {
        match entry(name)?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(backend::Error::NoEntry) => Ok(None),
            Err(e) => Err(Error::Secrets(e.to_string())),
        }
    }

    fn set(
        &self,
        name: &str,
        secret: &str,
    ) -> Result<()> {
        entry(name)?.set_password(secret).map_err(|e| Error::Secrets(e.to_string()))
    }

    fn delete(
        &self,
        name: &str,
    ) -> Result<()> {
        match entry(name)?.delete_credential() {
            Ok(()) | Err(backend::Error::NoEntry) => Ok(()),
            Err(e) => Err(Error::Secrets(e.to_string())),
        }
    }
}
