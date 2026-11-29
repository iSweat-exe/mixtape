//! Photos de profil : la mienne (choisie dans les réglages, envoyée aux amis
//! avec la présence) et celles des amis (reçues, gardées en cache pour les
//! afficher même hors ligne).
//!
//! Chaque photo est écrite dans un fichier nommé par son condensé : GPUI garde
//! les images en mémoire par chemin, une nouvelle photo doit donc changer de chemin.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use mixtape_sync::{AVATAR_MAX_BYTES, PublicKey};

/// Côté de la photo envoyée.
const SIDE: u32 = 256;

/// Photo connue de chaque utilisateur (moi compris), par clé.
static REGISTRY: Mutex<Option<HashMap<[u8; 32], PathBuf>>> = Mutex::new(None);
/// Ma photo, avant même que le nœud de partage (et donc ma clé) soit prêt.
static MINE: Mutex<Option<PathBuf>> = Mutex::new(None);

fn mine_source() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("mixtape").join("avatar.jpg"))
}

fn cache_dir() -> Option<PathBuf> {
    dirs::cache_dir().map(|d| d.join("mixtape").join("avatars"))
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn registry<T>(f: impl FnOnce(&mut HashMap<[u8; 32], PathBuf>) -> T) -> T {
    let mut guard = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(load_cached))
}

/// Photos d'amis déjà reçues lors d'un lancement précédent.
fn load_cached() -> HashMap<[u8; 32], PathBuf> {
    let mut out = HashMap::new();
    let Some(entries) = cache_dir().and_then(|d| std::fs::read_dir(d).ok()) else {
        return out;
    };
    for path in entries.flatten().map(|e| e.path()) {
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Some((user, _)) = stem.split_once('-') else {
            continue;
        };
        if let Ok(key) = PublicKey::from_z32(user) {
            out.insert(*key.as_bytes(), path);
        }
    }
    out
}

/// Photo d'un utilisateur, si on en connaît une.
pub fn path_of(user: &PublicKey) -> Option<PathBuf> {
    registry(|r| r.get(user.as_bytes()).cloned())
}

/// Ma photo, pour l'afficher (barre latérale, réglages).
pub fn mine() -> Option<PathBuf> {
    MINE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Octets de ma photo, lus au lancement (à envoyer aux amis).
pub fn load_mine() -> Option<Vec<u8>> {
    let bytes = std::fs::read(mine_source()?).ok()?;
    let path = write_cached("me", &bytes)?;
    *MINE.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
    Some(bytes)
}

/// Choisit une nouvelle photo : recadrée au carré, réduite, enregistrée.
/// Renvoie les octets à envoyer aux amis.
pub fn set_mine(source: &Path) -> Result<Vec<u8>, String> {
    let img = image::open(source).map_err(|e| e.to_string())?;
    let bytes = encode(&img)?;
    let dest = mine_source().ok_or("dossier de configuration introuvable")?;
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    mixtape_core::atomic_write(&dest, &bytes).map_err(|e| e.to_string())?;
    let path = write_cached("me", &bytes).ok_or("cache inaccessible")?;
    *MINE.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
    Ok(bytes)
}

/// Retire ma photo (l'initiale revient).
pub fn remove_mine() {
    if let Some(p) = mine_source() {
        let _ = std::fs::remove_file(p);
    }
    *MINE.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Centre carré, 256 px, JPEG : assez petit pour voyager avec la présence.
fn encode(img: &image::DynamicImage) -> Result<Vec<u8>, String> {
    let s = img.width().min(img.height());
    if s == 0 {
        return Err("image vide".into());
    }
    let (x, y) = ((img.width() - s) / 2, (img.height() - s) / 2);
    let square = img
        .crop_imm(x, y, s, s)
        .resize_exact(SIDE, SIDE, image::imageops::FilterType::Lanczos3)
        .to_rgb8();
    for quality in [85, 70, 55] {
        let mut out = std::io::Cursor::new(Vec::new());
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality)
            .encode_image(&square)
            .map_err(|e| e.to_string())?;
        let bytes = out.into_inner();
        if bytes.len() <= AVATAR_MAX_BYTES {
            return Ok(bytes);
        }
    }
    Err("image trop détaillée".into())
}

/// Écrit `bytes` dans le cache sous `<préfixe>-<condensé>.jpg` et efface les
/// photos précédentes de ce préfixe.
fn write_cached(prefix: &str, bytes: &[u8]) -> Option<PathBuf> {
    let dir = cache_dir()?;
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join(format!("{prefix}-{:016x}.jpg", fnv(bytes)));
    if !path.exists() {
        mixtape_core::atomic_write(&path, bytes).ok()?;
    }
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for old in entries.flatten().map(|e| e.path()) {
            let same_owner = old
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| s.split_once('-'))
                .is_some_and(|(p, _)| p == prefix);
            if same_owner && old != path {
                let _ = std::fs::remove_file(old);
            }
        }
    }
    Some(path)
}

/// Ma clé, une fois le nœud prêt : ma photo s'affiche aussi là où l'on me
/// montre comme les autres (participants d'une écoute, membres).
pub fn set_my_key(me: &PublicKey) {
    let mine = mine();
    registry(|r| match mine {
        Some(p) => r.insert(*me.as_bytes(), p),
        None => r.remove(me.as_bytes()),
    });
}

/// Photo reçue d'un ami. Sans photo annoncée, la dernière connue reste :
/// un ami hors ligne n'annonce rien. Une image illisible est ignorée.
pub fn update_friend(user: &PublicKey, bytes: Option<&[u8]>) {
    let Some(bytes) = bytes else {
        return;
    };
    let current = registry(|r| r.get(user.as_bytes()).cloned());
    let name = format!("{:016x}.jpg", fnv(bytes));
    if current.is_some_and(|p| p.to_string_lossy().ends_with(&name)) {
        return;
    }
    let readable =
        image::load_from_memory(bytes).is_ok_and(|img| img.width() <= 1024 && img.height() <= 1024);
    if !readable {
        return;
    }
    if let Some(path) = write_cached(&user.to_z32(), bytes) {
        registry(|r| r.insert(*user.as_bytes(), path));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photos_are_square_small_jpegs() {
        let img = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(900, 400, |x, y| {
            image::Rgb([(x % 256) as u8, (y % 256) as u8, ((x * y) % 256) as u8])
        }));
        let bytes = encode(&img).unwrap();
        assert!(bytes.len() <= AVATAR_MAX_BYTES);
        let back = image::load_from_memory(&bytes).unwrap();
        assert_eq!((back.width(), back.height()), (SIDE, SIDE));
    }
}
