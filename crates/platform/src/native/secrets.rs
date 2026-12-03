use mixtape_core::layout::KEYRING_SERVICE;

use crate::{Error, Result, SecretStore};

/// OS keychain (Windows Credential Manager, macOS Keychain, Secret Service on
/// Linux), under the `mixtape` service.
#[derive(Debug, Default, Clone, Copy)]
pub struct KeyringSecrets;

fn entry(name: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(KEYRING_SERVICE, name).map_err(|e| Error::Secrets(e.to_string()))
}

impl SecretStore for KeyringSecrets {
    fn get(
        &self,
        name: &str,
    ) -> Result<Option<String>> {
        match entry(name)?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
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
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(Error::Secrets(e.to_string())),
        }
    }
}
