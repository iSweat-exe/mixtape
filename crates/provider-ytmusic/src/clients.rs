//! The application clients asked for a stream, as data: YouTube stops serving one of them
//! every few months. The list built into the application can be replaced by a newer one,
//! published next to the update feed, without publishing the application again.
//!
//! A downloaded list is only read when it is signed by the key of `clients.pub`, and only
//! kept when its `serial` is above the current one: an old list cannot be served again.
//! It holds names and versions, never an address nor code.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

const EMBEDDED: &str = include_str!("../clients.json");
/// The public key, in hexadecimal. Empty: no list is ever downloaded.
const PUBLIC_KEY: &str = include_str!("../clients.pub");
/// Where the signed list is published.
pub(crate) const PUBLISHED: &str =
    "https://github.com/iSweat-exe/mixtape/releases/download/updates/youtube-clients.json";
/// What this version understands. A list written otherwise carries another number.
const FORMAT: u32 = 1;
/// Signed along with the list, so that a signature made for something else is worth nothing.
const PURPOSE: &[u8] = b"mixtape youtube clients\0";
const MAX_SIZE: u64 = 64 * 1024;

/// An application of YouTube's, as it introduces itself in a `player` request.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(crate) struct PlayerClient {
    /// Ours: two versions of the same application are two clients.
    pub key: String,
    pub name: String,
    pub id: String,
    pub version: String,
    pub user_agent: String,
    /// What it says of the device it runs on.
    #[serde(default)]
    pub device: Map<String, Value>,
}

/// The client whose addresses need YouTube's own player to be read (see `solver`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(crate) struct Ciphered {
    pub client: PlayerClient,
    /// Which build of the player goes with it, below `/s/player/<id>/`.
    pub player: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(crate) struct ClientList {
    format: u32,
    serial: u64,
    /// In the order they are tried.
    pub clients: Vec<PlayerClient>,
    pub ciphered: Option<Ciphered>,
}

impl ClientList {
    fn parse(text: &str) -> Result<Self, String> {
        let list: Self = serde_json::from_str(text).map_err(|e| e.to_string())?;
        if list.format != FORMAT {
            return Err(format!("format {} is not understood", list.format));
        }
        let clean = |c: &PlayerClient| {
            [&c.key, &c.name, &c.id, &c.version, &c.user_agent]
                .iter()
                .all(|text| !text.is_empty() && !text.chars().any(char::is_control))
        };
        // The path ends up in an address: nothing that could lead elsewhere.
        let path = |p: &str| {
            !p.contains("..")
                && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b))
        };
        let sound = !list.clients.is_empty()
            && list.clients.iter().all(clean)
            && list.ciphered.as_ref().is_none_or(|c| clean(&c.client) && path(&c.player));
        if sound { Ok(list) } else { Err("the list is not usable".into()) }
    }

    fn embedded() -> Self {
        // A test reads the file: it cannot be wrong in a published application.
        Self::parse(EMBEDDED).unwrap_or(Self {
            format: FORMAT,
            serial: 0,
            clients: Vec::new(),
            ciphered: None,
        })
    }
}

/// The published file: the list as text, exactly as it was signed.
#[derive(Serialize, Deserialize)]
struct Signed {
    list: String,
    signature: String,
}

fn message(list: &str) -> Vec<u8> {
    [PURPOSE, list.as_bytes()].concat()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn from_hex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let text = text.trim();
    if text.len() != N * 2 || !text.is_ascii() {
        return None;
    }
    let mut out = [0; N];
    for (i, byte) in out.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

fn verified(
    file: &str,
    key: &VerifyingKey,
) -> Result<ClientList, String> {
    let signed: Signed = serde_json::from_str(file).map_err(|e| e.to_string())?;
    let signature = from_hex(&signed.signature).ok_or("the signature is not one")?;
    key.verify_strict(&message(&signed.list), &Signature::from_bytes(&signature))
        .map_err(|_| "the signature is not ours".to_owned())?;
    ClientList::parse(&signed.list)
}

/// The secret key: 32 bytes in hexadecimal.
fn signing_key(seed: &str) -> Result<SigningKey, String> {
    from_hex(seed)
        .map(|seed| SigningKey::from_bytes(&seed))
        .ok_or_else(|| "the key must be 32 bytes in hexadecimal (64 characters)".into())
}

/// The content of `clients.pub` that goes with a secret key.
#[doc(hidden)]
pub fn public_key(seed: &str) -> Result<String, String> {
    Ok(hex(&signing_key(seed)?.verifying_key().to_bytes()))
}

/// The file to publish for the list built into this version. Refused when the application
/// would not accept it.
#[doc(hidden)]
pub fn signed_list(seed: &str) -> Result<String, String> {
    let key = signing_key(seed)?;
    if from_hex(PUBLIC_KEY) != Some(key.verifying_key().to_bytes()) {
        return Err("clients.pub does not hold the public key of this secret key".into());
    }
    sign(EMBEDDED, &key)
}

fn sign(
    list: &str,
    key: &SigningKey,
) -> Result<String, String> {
    ClientList::parse(list)?;
    let signature = hex(&key.sign(&message(list)).to_bytes());
    serde_json::to_string(&Signed { list: list.to_owned(), signature }).map_err(|e| e.to_string())
}

#[derive(Debug)]
struct Current {
    list: Arc<ClientList>,
    /// When the published list was last asked for, whatever came of it.
    asked: Option<Instant>,
}

/// The list in use, and where a newer one comes from.
#[derive(Debug)]
pub(crate) struct ClientSource {
    /// Without a key or an address, the built-in list is the only one.
    remote: Option<(String, VerifyingKey)>,
    cache: Option<PathBuf>,
    current: Mutex<Current>,
}

impl ClientSource {
    /// `published`: the address of the signed list, or `None` to do without.
    pub fn new(published: Option<&str>) -> Self {
        let key = from_hex(PUBLIC_KEY).and_then(|key| VerifyingKey::from_bytes(&key).ok());
        let cache = mixtape_core::layout::youtube_clients_file();
        Self::with(published.map(str::to_owned).zip(key), cache)
    }

    fn with(
        remote: Option<(String, VerifyingKey)>,
        cache: Option<PathBuf>,
    ) -> Self {
        let mut list = ClientList::embedded();
        // Verified again: the file on the disk is no safer than the network.
        if let Some((_, key)) = &remote
            && let Some(file) = cache.as_ref().and_then(|p| std::fs::read_to_string(p).ok())
            && let Ok(kept) = verified(&file, key)
            && kept.serial > list.serial
        {
            list = kept;
        }
        Self {
            remote,
            cache,
            current: Mutex::new(Current { list: Arc::new(list), asked: None }),
        }
    }

    fn current(&self) -> MutexGuard<'_, Current> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn list(&self) -> Arc<ClientList> {
        self.current().list.clone()
    }

    /// Asks for the published list, unless that was done less than `age` ago. `true` when
    /// the list changed. Blocking.
    pub fn refresh(
        &self,
        age: Duration,
    ) -> bool {
        let Some((url, _)) = &self.remote else {
            return false;
        };
        {
            let mut current = self.current();
            if current.asked.is_some_and(|at| at.elapsed() < age) {
                return false;
            }
            current.asked = Some(Instant::now());
        }
        download(url).is_ok_and(|file| self.accept(&file))
    }

    /// Takes a published file, if it is ours and newer.
    fn accept(
        &self,
        file: &str,
    ) -> bool {
        let Some(Ok(list)) = self.remote.as_ref().map(|(_, key)| verified(file, key)) else {
            return false;
        };
        let mut current = self.current();
        if list.serial <= current.list.serial {
            return false;
        }
        current.list = Arc::new(list);
        drop(current);
        if let Some(path) = &self.cache {
            // Not kept: it will be downloaded again at the next start.
            let _ = path.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(path, file);
        }
        true
    }
}

fn download(url: &str) -> Result<String, String> {
    crate::api::agent()
        .get(url)
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(MAX_SIZE).read_to_string())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(seed: u8) -> SigningKey {
        SigningKey::from_bytes(&[seed; 32])
    }

    fn source(cache: Option<PathBuf>) -> ClientSource {
        ClientSource::with(Some(("http://unused".into(), key(7).verifying_key())), cache)
    }

    /// The built-in list, with another serial and first client.
    fn list(
        serial: u64,
        version: &str,
    ) -> String {
        let mut list: Value = serde_json::from_str(EMBEDDED).unwrap();
        list["serial"] = serial.into();
        list["clients"][0]["version"] = version.into();
        list.to_string()
    }

    #[test]
    fn the_built_in_list_is_sound() {
        let list = ClientList::parse(EMBEDDED).unwrap();
        let mut keys: Vec<_> = list.clients.iter().map(|c| &c.key).collect();
        keys.dedup();
        assert_eq!(keys, ["visionos-0.1", "ios-producer"]);
        assert!(list.ciphered.is_some());
        assert!(PUBLIC_KEY.trim().is_empty() || from_hex::<32>(PUBLIC_KEY).is_some());
    }

    #[test]
    fn a_newer_signed_list_replaces_the_current_one() {
        let dir = std::env::temp_dir().join(format!("mixtape-clients-{}", std::process::id()));
        let cache = dir.join("list.json");
        let source = source(Some(cache.clone()));
        let newer = sign(&list(u64::MAX - 1, "9.9"), &key(7)).unwrap();
        assert!(source.accept(&newer));
        assert_eq!(source.list().clients[0].version, "9.9");
        // The same one again, then an older one, change nothing.
        assert!(!source.accept(&newer));
        assert!(!source.accept(&sign(&list(1, "0.0"), &key(7)).unwrap()));
        assert_eq!(source.list().clients[0].version, "9.9");
        // Found again at the next start, unless the file was tampered with.
        assert_eq!(self::source(Some(cache.clone())).list().clients[0].version, "9.9");
        std::fs::write(&cache, newer.replace("9.9", "6.6")).unwrap();
        assert_eq!(self::source(Some(cache)).list().clients[0].version, "0.1");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_list_signed_by_someone_else_is_refused() {
        let source = source(None);
        assert!(!source.accept(&sign(&list(u64::MAX, "9.9"), &key(8)).unwrap()));
        assert!(!source.accept("not a list"));
        // Signed by us, but without the purpose of the list.
        let bare = list(u64::MAX, "9.9");
        let signature = hex(&key(7).sign(bare.as_bytes()).to_bytes());
        let file = serde_json::to_string(&Signed { list: bare, signature }).unwrap();
        assert!(!source.accept(&file));
        assert_eq!(source.list().clients[0].version, "0.1");
    }

    #[test]
    fn an_unusable_list_is_not_even_signed() {
        let without = |change: fn(&mut Value)| {
            let mut list: Value = serde_json::from_str(EMBEDDED).unwrap();
            change(&mut list);
            sign(&list.to_string(), &key(7)).is_err()
        };
        assert!(without(|l| l["format"] = 2.into()));
        assert!(without(|l| l["clients"] = Value::Array(Vec::new())));
        assert!(without(|l| l["clients"][0]["user_agent"] = "a\r\nCookie: b".into()));
        assert!(without(|l| l["ciphered"]["player"] = "../../elsewhere".into()));
        assert!(without(|l| l["ciphered"]["player"] = "a?b".into()));
    }

    #[test]
    fn nothing_is_asked_without_a_key() {
        let source = ClientSource::with(None, None);
        assert!(!source.refresh(Duration::ZERO));
        assert!(source.current().asked.is_none());
    }
}
