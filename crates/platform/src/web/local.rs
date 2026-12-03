use data_encoding::BASE64;

use crate::memory::MemoryStorage;
use crate::storage::{Location, Storage, validate_dir, validate_name};
use crate::{Error, Result, SecretStore};

const PREFIX: &str = "mixtape:";

fn local_storage() -> Result<web_sys::Storage> {
    web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .ok_or_else(|| Error::Unavailable("localStorage".into()))
}

fn js(e: wasm_bindgen::JsValue) -> String {
    e.as_string().unwrap_or_else(|| format!("{e:?}"))
}

/// Fichiers dans `localStorage`, en base64, sous la clé `mixtape:<emplacement>:<nom>`.
///
/// `localStorage` est synchrone (comme le trait) mais plafonné à environ 5 Mo pour
/// toute l'origine : c'est assez pour les réglages, la reprise et les playlists. Le
/// cache ([`Location::Cache`]) reste en mémoire, perdu au rechargement. IndexedDB,
/// asynchrone, lèvera ces limites plus tard.
#[derive(Debug, Default)]
pub struct LocalStorageStorage {
    cache: MemoryStorage,
}

fn key(
    location: Location,
    name: &str,
) -> String {
    format!("{PREFIX}{}:{name}", location.as_str())
}

impl Storage for LocalStorageStorage {
    fn read(
        &self,
        location: Location,
        name: &str,
    ) -> Result<Option<Vec<u8>>> {
        if location == Location::Cache {
            return self.cache.read(location, name);
        }
        validate_name(name)?;
        let Some(text) = local_storage()?
            .get_item(&key(location, name))
            .map_err(|e| Error::Storage(js(e)))?
        else {
            return Ok(None);
        };
        BASE64
            .decode(text.as_bytes())
            .map(Some)
            .map_err(|e| Error::Storage(e.to_string()))
    }

    fn write(
        &self,
        location: Location,
        name: &str,
        data: &[u8],
    ) -> Result<()> {
        if location == Location::Cache {
            return self.cache.write(location, name, data);
        }
        validate_name(name)?;
        local_storage()?
            .set_item(&key(location, name), &BASE64.encode(data))
            // Le plus souvent : quota dépassé.
            .map_err(|e| Error::Storage(js(e)))
    }

    fn remove(
        &self,
        location: Location,
        name: &str,
    ) -> Result<()> {
        if location == Location::Cache {
            return self.cache.remove(location, name);
        }
        validate_name(name)?;
        local_storage()?
            .remove_item(&key(location, name))
            .map_err(|e| Error::Storage(js(e)))
    }

    fn list(
        &self,
        location: Location,
        dir: &str,
    ) -> Result<Vec<String>> {
        if location == Location::Cache {
            return self.cache.list(location, dir);
        }
        validate_dir(dir)?;
        let storage = local_storage()?;
        let mut prefix = key(location, dir);
        if !dir.is_empty() {
            prefix.push('/');
        } else {
            prefix.push_str("");
        }
        let count = storage.length().map_err(|e| Error::Storage(js(e)))?;
        let mut names: Vec<String> = (0..count)
            .filter_map(|i| storage.key(i).ok().flatten())
            .filter_map(|k| k.strip_prefix(&prefix).map(str::to_owned))
            .map(|rest| rest.split('/').next().unwrap_or(&rest).to_owned())
            .collect();
        names.sort();
        names.dedup();
        Ok(names)
    }
}

/// Secrets dans `localStorage`, sous `mixtape:secret:<nom>`.
///
/// **Pas un vrai coffre** : le navigateur n'en offre pas de synchrone, et ces valeurs
/// sont lisibles par tout script de l'origine et par les extensions. À remplacer par
/// du chiffrement WebCrypto (clé non exportable) avant d'y mettre des jetons réels.
#[derive(Debug, Default, Clone, Copy)]
pub struct LocalStorageSecrets;

fn secret_key(name: &str) -> String {
    format!("{PREFIX}secret:{name}")
}

impl SecretStore for LocalStorageSecrets {
    fn get(
        &self,
        name: &str,
    ) -> Result<Option<String>> {
        local_storage()?.get_item(&secret_key(name)).map_err(|e| Error::Secrets(js(e)))
    }

    fn set(
        &self,
        name: &str,
        secret: &str,
    ) -> Result<()> {
        local_storage()?
            .set_item(&secret_key(name), secret)
            .map_err(|e| Error::Secrets(js(e)))
    }

    fn delete(
        &self,
        name: &str,
    ) -> Result<()> {
        local_storage()?
            .remove_item(&secret_key(name))
            .map_err(|e| Error::Secrets(js(e)))
    }
}
