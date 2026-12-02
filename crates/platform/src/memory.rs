//! Réalisations en mémoire : tests, et caches du navigateur qui n'ont pas à survivre.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, MutexGuard};

use crate::http::{Http, Request, Response};
use crate::storage::{Location, Storage, validate_dir, validate_name};
use crate::{Error, Result, SecretStore};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // Un verrou empoisonné ne porte que des données simples : on les reprend.
    m.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Debug, Default)]
pub struct MemoryStorage {
    files: Mutex<BTreeMap<(Location, String), Vec<u8>>>,
}

impl Storage for MemoryStorage {
    fn read(
        &self,
        location: Location,
        name: &str,
    ) -> Result<Option<Vec<u8>>> {
        validate_name(name)?;
        Ok(lock(&self.files).get(&(location, name.to_owned())).cloned())
    }

    fn write(
        &self,
        location: Location,
        name: &str,
        data: &[u8],
    ) -> Result<()> {
        validate_name(name)?;
        lock(&self.files).insert((location, name.to_owned()), data.to_vec());
        Ok(())
    }

    fn remove(
        &self,
        location: Location,
        name: &str,
    ) -> Result<()> {
        validate_name(name)?;
        lock(&self.files).remove(&(location, name.to_owned()));
        Ok(())
    }

    fn list(
        &self,
        location: Location,
        dir: &str,
    ) -> Result<Vec<String>> {
        validate_dir(dir)?;
        let prefix = if dir.is_empty() { String::new() } else { format!("{dir}/") };
        let mut names: Vec<String> = lock(&self.files)
            .keys()
            .filter(|(loc, _)| *loc == location)
            .filter_map(|(_, name)| name.strip_prefix(&prefix))
            // Un sous-dossier compte une fois, sous son nom.
            .map(|rest| rest.split('/').next().unwrap_or(rest).to_owned())
            .collect();
        names.dedup();
        Ok(names)
    }
}

#[derive(Debug, Default)]
pub struct MemorySecrets {
    secrets: Mutex<HashMap<String, String>>,
}

impl SecretStore for MemorySecrets {
    fn get(
        &self,
        name: &str,
    ) -> Result<Option<String>> {
        Ok(lock(&self.secrets).get(name).cloned())
    }

    fn set(
        &self,
        name: &str,
        secret: &str,
    ) -> Result<()> {
        lock(&self.secrets).insert(name.to_owned(), secret.to_owned());
        Ok(())
    }

    fn delete(
        &self,
        name: &str,
    ) -> Result<()> {
        lock(&self.secrets).remove(name);
        Ok(())
    }
}

/// HTTP absent : toute requête échoue. Pour les tests qui ne doivent pas sortir.
#[derive(Debug, Default, Clone, Copy)]
pub struct UnavailableHttp;

#[cfg_attr(target_family = "wasm", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_family = "wasm"), async_trait::async_trait)]
impl Http for UnavailableHttp {
    async fn send(
        &self,
        _request: Request,
    ) -> Result<Response> {
        Err(Error::Unavailable("pas de réseau".into()))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn storage_round_trip_and_listing() {
        let s = MemoryStorage::default();
        assert_eq!(s.read(Location::Data, "a.json").unwrap(), None);
        s.write(Location::Data, "a.json", b"1").unwrap();
        s.write(Location::Data, "playlists/x.json", b"2").unwrap();
        s.write(Location::Data, "playlists/y.json", b"3").unwrap();
        s.write(Location::Cache, "a.json", b"other").unwrap();
        assert_eq!(s.read(Location::Data, "a.json").unwrap().as_deref(), Some(&b"1"[..]));
        assert_eq!(s.read(Location::Cache, "a.json").unwrap().as_deref(), Some(&b"other"[..]));

        let mut root = s.list(Location::Data, "").unwrap();
        root.sort();
        assert_eq!(root, ["a.json", "playlists"]);
        let mut inner = s.list(Location::Data, "playlists").unwrap();
        inner.sort();
        assert_eq!(inner, ["x.json", "y.json"]);
        assert!(s.list(Location::Data, "absent").unwrap().is_empty());

        s.remove(Location::Data, "a.json").unwrap();
        s.remove(Location::Data, "a.json").unwrap();
        assert_eq!(s.read(Location::Data, "a.json").unwrap(), None);
        assert!(s.write(Location::Data, "../x", b"").is_err());
    }

    #[test]
    fn secrets_round_trip() {
        let s = MemorySecrets::default();
        assert_eq!(s.get("k").unwrap(), None);
        s.set("k", "v").unwrap();
        assert_eq!(s.get("k").unwrap().as_deref(), Some("v"));
        s.delete("k").unwrap();
        s.delete("k").unwrap();
        assert_eq!(s.get("k").unwrap(), None);
    }
}
