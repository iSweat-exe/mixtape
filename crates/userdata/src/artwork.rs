//! Cover art, downloaded once and then kept in the cache directory.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use mixtape_core::ProviderId;

/// Maximum accepted size for a cover.
#[cfg(not(target_family = "wasm"))]
const MAX_BYTES: u64 = 5 * 1024 * 1024;
/// Beyond this, the least recently seen covers are deleted at startup.
const MAX_CACHE_BYTES: u64 = 1024 * 1024 * 1024;
/// First delay before retrying a failed cover (then ×4 at each failure).
const RETRY_BASE: Duration = Duration::from_secs(10);
/// Maximum delay between two attempts.
const RETRY_MAX: Duration = Duration::from_secs(30 * 60);

#[derive(Debug)]
pub struct ArtworkCache {
    dir: Option<PathBuf>,
    /// Addresses being downloaded.
    inflight: HashSet<String>,
    /// Failed addresses: number of failures and time of the last one. Retried after a
    /// growing delay, and reset to zero at the next launch.
    failed: RefCell<HashMap<String, (u32, Instant)>>,
    /// Addresses already on disk: no system call on every render.
    present: RefCell<HashSet<String>>,
    /// Covers requested by the display, downloaded at the next tick.
    wanted: RefCell<Vec<String>>,
    /// Addresses found at the services for tracks received without a cover
    /// (`service:id` → address), kept on disk across launches.
    known: RefCell<HashMap<String, String>>,
    index: Option<PathBuf>,
    /// Tracks to query at their service, and those already queried.
    meta_wanted: RefCell<Vec<(ProviderId, String)>>,
    meta_asked: RefCell<HashSet<String>>,
    /// Artist photos to look up (once per launch).
    artist_wanted: RefCell<Vec<ArtistQuery>>,
}

/// What we know about an artist to find their photo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtistQuery {
    pub name: String,
    /// Artist's YouTube Music page, if known.
    pub page: Option<String>,
    /// One of their tracks: on SoundCloud, the avatar of whoever published it.
    pub track: Option<(ProviderId, String)>,
}

fn artist_key(name: &str) -> String {
    format!("artist:{}", name.trim().to_lowercase())
}

impl ArtworkCache {
    #[allow(
        clippy::new_without_default,
        reason = "creates the cache directory and starts a thread: not a harmless 'default' value"
    )]
    pub fn new() -> Self {
        let dir = mixtape_core::layout::artwork_dir();
        if let Some(dir) = dir.clone() {
            // Cleanup off the display thread: leftovers of interrupted downloads,
            // unreadable files, cache too big.
            let _ = std::thread::Builder::new()
                .name("artwork-prune".into())
                .spawn(move || prune(&dir, MAX_CACHE_BYTES));
        }
        let mut cache = Self::with_dir(dir);
        cache.index = mixtape_core::layout::artwork_index_file();
        if let Some(known) = cache
            .index
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
        {
            cache.known = RefCell::new(known);
        }
        cache
    }

    fn with_dir(dir: Option<PathBuf>) -> Self {
        Self {
            dir,
            inflight: HashSet::new(),
            failed: RefCell::default(),
            present: RefCell::default(),
            wanted: RefCell::default(),
            known: RefCell::default(),
            index: None,
            meta_wanted: RefCell::default(),
            meta_asked: RefCell::default(),
            artist_wanted: RefCell::default(),
        }
    }

    /// An artist's photo already found; otherwise the search is requested (once per launch).
    /// A failed search is remembered too.
    pub fn artist_url(
        &self,
        query: ArtistQuery,
    ) -> Option<String> {
        let key = artist_key(&query.name);
        if let Some(url) = self.known.borrow().get(&key) {
            return (!url.is_empty()).then(|| url.clone());
        }
        if !query.name.trim().is_empty() && self.meta_asked.borrow_mut().insert(key) {
            self.artist_wanted.borrow_mut().push(query);
        }
        None
    }

    pub fn take_artist_wanted(&self) -> Vec<ArtistQuery> {
        std::mem::take(&mut *self.artist_wanted.borrow_mut())
    }

    /// Remembers an artist's photo (`None`: nothing found, no need to search).
    pub fn remember_artist(
        &self,
        name: &str,
        url: Option<&str>,
    ) {
        self.remember_key(artist_key(name), url.unwrap_or_default());
    }

    /// A track's cover address: the one it carries, otherwise the one found earlier at the
    /// service, otherwise the one derived from its identifier. Without any of these, the
    /// track is noted so its details are requested from the service (once per launch).
    pub fn url_for(
        &self,
        provider: ProviderId,
        id: &str,
        given: Option<&str>,
    ) -> Option<String> {
        if let Some(url) = given {
            return Some(url.to_owned());
        }
        let key = format!("{provider}:{id}");
        if let Some(url) = self.known.borrow().get(&key) {
            return Some(url.clone());
        }
        if let Some(url) = fallback_url(provider, id) {
            return Some(url);
        }
        if matches!(provider, ProviderId::SoundCloud | ProviderId::Spotify | ProviderId::Deezer)
            && !id.is_empty()
            && self.meta_asked.borrow_mut().insert(key)
        {
            self.meta_wanted.borrow_mut().push((provider, id.to_owned()));
        }
        None
    }

    /// Tracks whose details (and so cover) must be requested from the service.
    pub fn take_meta_wanted(&self) -> Vec<(ProviderId, String)> {
        std::mem::take(&mut *self.meta_wanted.borrow_mut())
    }

    /// Remembers the cover found for a track, on disk.
    pub fn remember(
        &self,
        provider: ProviderId,
        id: &str,
        url: &str,
    ) {
        self.remember_key(format!("{provider}:{id}"), url);
    }

    fn remember_key(
        &self,
        key: String,
        url: &str,
    ) {
        let mut known = self.known.borrow_mut();
        if known.get(&key).map(String::as_str) == Some(url) {
            return;
        }
        known.insert(key, url.to_owned());
        let (Some(path), Ok(json)) = (&self.index, serde_json::to_string(&*known)) else {
            return;
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = path.with_extension("part");
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }

    /// Must we wait before (re)requesting this address?
    fn blocked(
        &self,
        url: &str,
    ) -> bool {
        if self.inflight.contains(url) {
            return true;
        }
        self.failed.borrow().get(url).is_some_and(|&(n, at)| {
            let wait = RETRY_BASE
                .saturating_mul(4u32.saturating_pow(n.saturating_sub(1)))
                .min(RETRY_MAX);
            at.elapsed() < wait
        })
    }

    /// End of a download started after [`Self::claim`]: on failure, the address will be
    /// retried later instead of forgotten.
    pub fn finished(
        &mut self,
        url: &str,
        ok: bool,
    ) {
        self.inflight.remove(url);
        let mut failed = self.failed.borrow_mut();
        if ok {
            failed.remove(url);
            self.present.borrow_mut().insert(url.to_owned());
        } else {
            let entry = failed.entry(url.to_owned()).or_insert((0, Instant::now()));
            entry.0 += 1;
            entry.1 = Instant::now();
        }
    }

    fn path_for(
        &self,
        url: &str,
    ) -> Option<PathBuf> {
        // Stable name derived from the address (FNV-1a 64 bits).
        let hash = url.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
        let ext = if url.contains(".png") { "png" } else { "jpg" };
        self.dir.as_ref().map(|d| d.join(format!("{hash:016x}.{ext}")))
    }

    /// Local path if the cover is already cached.
    pub fn get(
        &self,
        url: &str,
    ) -> Option<PathBuf> {
        let path = self.path_for(url)?;
        if self.present.borrow().contains(url) {
            return Some(path);
        }
        path.is_file().then(|| {
            self.present.borrow_mut().insert(url.to_owned());
            path
        })
    }

    /// Like [`Self::get`], and otherwise notes the cover to download: everything displayed
    /// ends up with its cover, wherever the track comes from.
    pub fn lookup(
        &self,
        url: &str,
    ) -> Option<PathBuf> {
        let found = self.get(url);
        if found.is_none() && !self.blocked(url) {
            let mut wanted = self.wanted.borrow_mut();
            if !wanted.iter().any(|u| u == url) {
                wanted.push(url.to_owned());
            }
        }
        found
    }

    /// Covers requested since the last call.
    pub fn take_wanted(&self) -> Vec<String> {
        std::mem::take(&mut *self.wanted.borrow_mut())
    }

    /// Address to download, if it is neither cached nor already requested. The caller then
    /// starts [`download`] in the background.
    pub fn claim(
        &mut self,
        url: &str,
    ) -> Option<(String, PathBuf)> {
        if self.get(url).is_some() || self.blocked(url) {
            return None;
        }
        let path = self.path_for(url)?;
        self.inflight.insert(url.to_owned());
        Some((url.to_owned(), path))
    }
}

/// A track's cover: the one it carries, otherwise the YouTube thumbnail derived from its
/// identifier (tracks received from a peer or imported before covers travelled with tracks).
pub fn url_of(t: &mixtape_core::TrackRef) -> Option<String> {
    t.artwork_url.clone().or_else(|| fallback_url(t.provider, &t.id))
}

/// Cover derived from the identifier alone, when the service allows it (YouTube video
/// thumbnail).
pub fn fallback_url(
    provider: mixtape_core::ProviderId,
    id: &str,
) -> Option<String> {
    (provider == mixtape_core::ProviderId::YtMusic && !id.is_empty())
        .then(|| format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg"))
}

/// High-definition address of the same cover, when the service allows choosing the size in
/// the address (YouTube Music, YouTube, SoundCloud). `None`: the given address is already
/// the best known.
pub fn hires_url(url: &str) -> Option<String> {
    // lh3.googleusercontent.com / yt3.ggpht.com: size after the last "=".
    if url.contains("googleusercontent.com") || url.contains("ggpht.com") {
        let base = url.rsplit_once('=').map_or(url, |(b, _)| b);
        return Some(format!("{base}=w1200-h1200-l90-rj"));
    }
    // i.ytimg.com/vi/<id>/<size>.jpg: the video's largest image.
    if let Some(rest) = url.split("i.ytimg.com/vi/").nth(1) {
        let id = rest.split('/').next().filter(|id| !id.is_empty())?;
        return Some(format!("https://i.ytimg.com/vi/{id}/maxresdefault.jpg"));
    }
    // SoundCloud: -large (100 px) or -t300x300 → -t500x500.
    if url.contains("sndcdn.com") {
        for small in ["-large.", "-t300x300.", "-t250x250.", "-crop."] {
            if url.contains(small) {
                return Some(url.replacen(small, "-t500x500.", 1));
            }
        }
    }
    None
}

/// No blocking request in the browser: the web UI will have to go through the async `Http`
/// trait of `mixtape-platform` to download covers.
#[cfg(target_family = "wasm")]
const NO_BLOCKING_HTTP: &str = "download unavailable in the browser";

#[cfg(target_family = "wasm")]
pub fn fetch_bytes(_url: &str) -> Result<Vec<u8>, String> {
    Err(NO_BLOCKING_HTTP.into())
}

#[cfg(target_family = "wasm")]
pub fn download(
    _url: &str,
    _path: &PathBuf,
) -> Result<(), String> {
    Err(NO_BLOCKING_HTTP.into())
}

/// Bytes of an online image (blocking), size bounded.
#[cfg(not(target_family = "wasm"))]
pub fn fetch_bytes(url: &str) -> Result<Vec<u8>, String> {
    if !url.starts_with("https://") {
        return Err("insecure address".into());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into();
    let mut bytes = Vec::new();
    agent
        .get(url)
        .call()
        .map_err(|e| e.to_string())?
        .into_body()
        .into_reader()
        .take(MAX_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// Downloads a cover to `path` (blocking). Writes a temporary file first, so that a
/// half-written image is never left behind.
#[cfg(not(target_family = "wasm"))]
pub fn download(
    url: &str,
    path: &PathBuf,
) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("insecure address".into());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into();
    let response = agent
        .get(url)
        .header("User-Agent", "mixtape/0.1")
        .header("Accept", "image/jpeg,image/png,image/webp,image/*;q=0.8")
        .call()
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    response
        .into_body()
        .into_reader()
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    // Never a truncated image or an error page in the cache: it would stay there forever
    // in place of the cover.
    if bytes.len() as u64 > MAX_BYTES {
        return Err("cover too large".into());
    }
    if !is_image(&bytes) {
        return Err("response is not an image".into());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

/// Side of the reduced picture a colour is taken from.
pub const SAMPLE_SIDE: u32 = 24;

/// RGBA pixels of the middle square of a picture, reduced to [`SAMPLE_SIDE`]: enough to take a
/// colour from. The sides are left out: the covers of videos have black bands there.
pub fn sample(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let picture = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    Ok(picture
        .resize_to_fill(SAMPLE_SIDE, SAMPLE_SIDE, image::imageops::FilterType::Triangle)
        .to_rgba8()
        .into_raw())
}

/// Do the bytes start like an image the display can read?
fn is_image(bytes: &[u8]) -> bool {
    bytes.len() >= 64
        && matches!(
            image::guess_format(bytes),
            Ok(image::ImageFormat::Jpeg | image::ImageFormat::Png | image::ImageFormat::WebP)
        )
}

/// Cache folder cleanup: deletes the `.part` files and the files that are not images, then
/// the oldest while the total exceeds `max`.
fn prune(
    dir: &Path,
    max: u64,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut kept: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let mut head = [0u8; 64];
        let valid = path.extension().is_some_and(|e| e != "part")
            && std::fs::File::open(&path).and_then(|mut f| f.read_exact(&mut head)).is_ok()
            && is_image(&head);
        if !valid {
            let _ = std::fs::remove_file(&path);
            continue;
        }
        let used = meta.accessed().or_else(|_| meta.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
        kept.push((path, meta.len(), used));
    }
    let mut total: u64 = kept.iter().map(|k| k.1).sum();
    if total <= max {
        return;
    }
    kept.sort_by_key(|k| k.2);
    for (path, len, _) in kept {
        if total <= max {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total -= len;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failed_artwork_is_retried_after_a_delay() {
        let mut cache =
            ArtworkCache::with_dir(Some(std::env::temp_dir().join("mixtape-artwork-retry")));
        let url = "https://i.ytimg.com/vi/retry/hqdefault.jpg";
        assert!(cache.claim(url).is_some());
        assert!(cache.claim(url).is_none(), "already in progress");
        cache.finished(url, false);
        assert!(cache.claim(url).is_none(), "too early");
        assert!(cache.lookup(url).is_none());
        assert!(cache.take_wanted().is_empty(), "not requested again while waiting");
        // Old failure: the delay has elapsed, a new attempt is allowed.
        cache
            .failed
            .borrow_mut()
            .insert(url.into(), (1, Instant::now() - RETRY_BASE * 2));
        assert!(cache.claim(url).is_some());
    }

    #[test]
    fn tracks_without_artwork_are_looked_up_once_and_remembered() {
        let cache = ArtworkCache::with_dir(None);
        assert_eq!(cache.url_for(ProviderId::SoundCloud, "42", None), None);
        assert_eq!(cache.url_for(ProviderId::SoundCloud, "42", None), None);
        assert_eq!(cache.take_meta_wanted(), [(ProviderId::SoundCloud, "42".to_owned())]);
        assert!(cache.take_meta_wanted().is_empty(), "only one request");
        cache.remember(ProviderId::SoundCloud, "42", "https://i1.sndcdn.com/a.jpg");
        assert_eq!(
            cache.url_for(ProviderId::SoundCloud, "42", None).as_deref(),
            Some("https://i1.sndcdn.com/a.jpg")
        );
        // YouTube: thumbnail derived, no request to the service.
        assert!(cache.url_for(ProviderId::YtMusic, "v", None).is_some());
        assert!(cache.take_meta_wanted().is_empty());
    }

    #[test]
    fn artist_photos_are_searched_once_and_remembered() {
        let cache = ArtworkCache::with_dir(None);
        let q = |name: &str| ArtistQuery { name: name.into(), page: None, track: None };
        assert_eq!(cache.artist_url(q("Eva")), None);
        assert_eq!(cache.artist_url(q(" eva ")), None, "same artist");
        assert_eq!(cache.take_artist_wanted().len(), 1);
        cache.remember_artist("Eva", Some("https://lh3.googleusercontent.com/e"));
        assert_eq!(
            cache.artist_url(q("EVA")).as_deref(),
            Some("https://lh3.googleusercontent.com/e")
        );
        // Nothing found: monogram, no new search.
        cache.remember_artist("Unknown", None);
        assert_eq!(cache.artist_url(q("Unknown")), None);
        assert!(cache.take_artist_wanted().is_empty());
    }

    #[test]
    fn a_sample_leaves_out_the_side_bands() {
        // Black, red, black: only the red middle remains.
        let picture = image::RgbaImage::from_fn(96, 48, |x, _| {
            let red = if (24..72).contains(&x) { 255 } else { 0 };
            image::Rgba([red, 0, 0, 255])
        });
        let mut png = std::io::Cursor::new(Vec::new());
        picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let pixels = sample(png.get_ref()).unwrap();
        assert_eq!(pixels.len(), (SAMPLE_SIDE * SAMPLE_SIDE * 4) as usize);
        let middle_row = &pixels[12 * 24 * 4..13 * 24 * 4];
        assert!(middle_row.chunks(4).all(|p| p[0] > 200));
        assert!(sample(b"not a picture").is_err());
    }

    #[test]
    fn rejects_non_images() {
        let mut html = b"<!DOCTYPE html><html><body>404 Not Found</body></html>".to_vec();
        html.resize(128, b' ');
        assert!(!is_image(&html));
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0];
        jpeg.resize(128, 0);
        assert!(is_image(&jpeg));
    }

    #[test]
    fn prune_removes_garbage_and_oldest() {
        let dir = std::env::temp_dir().join("mixtape-artwork-prune");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0];
        jpeg.resize(1000, 0);
        std::fs::write(dir.join("a.jpg"), &jpeg).unwrap();
        std::fs::write(dir.join("b.jpg"), &jpeg).unwrap();
        std::fs::write(dir.join("c.part"), &jpeg).unwrap();
        std::fs::write(dir.join("d.jpg"), b"<html>error</html>").unwrap();
        prune(&dir, 1500);
        let left = std::fs::read_dir(&dir).unwrap().count();
        assert_eq!(left, 1, "only one jpeg fits under the limit");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn claims_each_url_once() {
        let mut cache =
            ArtworkCache::with_dir(Some(std::env::temp_dir().join("mixtape-artwork-test")));
        let url = "https://i1.sndcdn.com/artworks-x-t500x500.jpg";
        let (u, p) = cache.claim(url).unwrap();
        assert_eq!(u, url);
        assert!(p.to_string_lossy().ends_with(".jpg"));
        assert!(cache.claim(url).is_none(), "already requested");
        assert_ne!(cache.path_for(url), cache.path_for("https://other/x.jpg"));
        assert!(download("http://example/x.jpg", &p).is_err(), "plain HTTP refused");
    }

    #[test]
    fn hires() {
        assert_eq!(
            hires_url("https://lh3.googleusercontent.com/abc=w120-h120-l90-rj").as_deref(),
            Some("https://lh3.googleusercontent.com/abc=w1200-h1200-l90-rj")
        );
        assert_eq!(
            hires_url("https://i.ytimg.com/vi/XYZ/hqdefault.jpg?sqp=1").as_deref(),
            Some("https://i.ytimg.com/vi/XYZ/maxresdefault.jpg")
        );
        assert_eq!(
            hires_url("https://i1.sndcdn.com/artworks-1-large.jpg").as_deref(),
            Some("https://i1.sndcdn.com/artworks-1-t500x500.jpg")
        );
        assert_eq!(hires_url("https://i.scdn.co/image/ab67"), None);
    }

    #[test]
    fn display_requests_missing_artwork_once() {
        let cache =
            ArtworkCache::with_dir(Some(std::env::temp_dir().join("mixtape-artwork-lookup")));
        let url = "https://i.ytimg.com/vi/absent/hqdefault.jpg";
        assert!(cache.lookup(url).is_none());
        assert!(cache.lookup(url).is_none());
        assert_eq!(cache.take_wanted(), [url]);
        assert!(cache.take_wanted().is_empty());
    }

    #[test]
    fn youtube_tracks_get_a_thumbnail() {
        use mixtape_core::{ProviderId, TrackRef};
        let yt = TrackRef::new(ProviderId::YtMusic, "abc");
        assert_eq!(url_of(&yt).as_deref(), Some("https://i.ytimg.com/vi/abc/hqdefault.jpg"));
        let mut sc = TrackRef::new(ProviderId::SoundCloud, "1");
        assert_eq!(url_of(&sc), None);
        sc.artwork_url = Some("https://x/y.jpg".into());
        assert_eq!(url_of(&sc).as_deref(), Some("https://x/y.jpg"));
    }
}
