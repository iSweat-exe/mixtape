//! Profile pictures: mine (picked in the settings, sent to friends with the presence) and
//! those of friends (received, cached so they can be shown even offline).
//!
//! Each picture is written to a file named after its digest: an interface may keep images
//! in memory by path, so a new picture must change path.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use mixtape_share::{AVATAR_MAX_BYTES, PublicKey};

/// Side length of the sent picture, in pixels.
const SIDE: u32 = 256;

/// Known picture of each user (me included), by key.
static REGISTRY: Mutex<Option<HashMap<[u8; 32], PathBuf>>> = Mutex::new(None);
/// My picture, before the sharing node (and so my key) is ready.
static MINE: Mutex<Option<PathBuf>> = Mutex::new(None);

fn mine_source() -> Option<PathBuf> {
    mixtape_core::layout::avatar_file()
}

fn cache_dir() -> Option<PathBuf> {
    mixtape_core::layout::avatars_dir()
}

fn fnv(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

fn registry<T>(f: impl FnOnce(&mut HashMap<[u8; 32], PathBuf>) -> T) -> T {
    let mut guard = REGISTRY.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(load_cached))
}

/// Friends' pictures already received during a previous launch.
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

/// The pictures known, mine included, each with the key of its owner.
pub fn known() -> Vec<(PublicKey, PathBuf)> {
    registry(|r| {
        r.iter()
            .filter_map(|(key, path)| Some((PublicKey::from_bytes(key).ok()?, path.clone())))
            .collect()
    })
}

/// My picture, for display (sidebar, settings).
pub fn mine() -> Option<PathBuf> {
    MINE.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Bytes of my picture, read at launch (to send to friends).
pub fn load_mine() -> Option<Vec<u8>> {
    let bytes = std::fs::read(mine_source()?).ok()?;
    let path = write_cached("me", &bytes)?;
    *MINE.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
    Some(bytes)
}

/// Picks a new picture: cropped to a square, shrunk, saved.
/// Returns the bytes to send to friends.
pub fn set_mine(source: &Path) -> Result<Vec<u8>, String> {
    let img = image::open(source).map_err(|e| e.to_string())?;
    let bytes = encode(&img)?;
    let dest = mine_source().ok_or("config directory not found")?;
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    mixtape_core::atomic_write(&dest, &bytes).map_err(|e| e.to_string())?;
    let path = write_cached("me", &bytes).ok_or("cache not accessible")?;
    *MINE.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
    Ok(bytes)
}

/// A picture file cropped to a square and shrunk, small enough to travel with a document.
pub fn square_jpeg(picture: &[u8]) -> Result<Vec<u8>, String> {
    encode(&image::load_from_memory(picture).map_err(|e| e.to_string())?)
}

/// Removes my picture (the initial comes back).
pub fn remove_mine() {
    if let Some(p) = mine_source() {
        let _ = std::fs::remove_file(p);
    }
    *MINE.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Centre square, 256 px, JPEG: small enough to travel with the presence.
fn encode(img: &image::DynamicImage) -> Result<Vec<u8>, String> {
    let s = img.width().min(img.height());
    if s == 0 {
        return Err("empty image".into());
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
    Err("image too detailed".into())
}

/// Writes `bytes` to the cache as `<prefix>-<digest>.jpg` and deletes the previous pictures
/// with this prefix.
fn write_cached(
    prefix: &str,
    bytes: &[u8],
) -> Option<PathBuf> {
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

/// My key, once the node is ready: my picture also shows wherever I appear like the others
/// (listening participants, members).
pub fn set_my_key(me: &PublicKey) {
    let mine = mine();
    registry(|r| match mine {
        Some(p) => r.insert(*me.as_bytes(), p),
        None => r.remove(me.as_bytes()),
    });
}

/// What a friend announced: their picture, or none if they removed it. Only for friends who
/// announced something: the last picture of the others stays. An unreadable image is ignored.
pub fn update_friend(
    user: &PublicKey,
    bytes: Option<&[u8]>,
) {
    let Some(bytes) = bytes else {
        if let Some(path) = registry(|r| r.remove(user.as_bytes())) {
            let _ = std::fs::remove_file(path);
        }
        return;
    };
    let current = registry(|r| r.get(user.as_bytes()).cloned());
    let name = format!("{:016x}.jpg", fnv(bytes));
    if current.is_some_and(|p| p.to_string_lossy().ends_with(&name)) {
        return;
    }
    if !is_small_picture(bytes) {
        return;
    }
    if let Some(path) = write_cached(&user.to_z32(), bytes) {
        registry(|r| r.insert(*user.as_bytes(), path));
    }
}

/// Whether these bytes, which come from someone else, are a picture worth showing. Its size is
/// read before it is decoded: a small file can announce a huge picture.
fn is_small_picture(bytes: &[u8]) -> bool {
    let size = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()
        .and_then(|reader| reader.into_dimensions().ok());
    size.is_some_and(|(width, height)| width <= 1024 && height <= 1024)
        && image::load_from_memory(bytes).is_ok()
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
