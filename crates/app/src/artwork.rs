//! Pochettes téléchargées une fois, puis gardées dans le dossier de cache.

use std::cell::RefCell;
use std::collections::HashSet;
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

/// Taille maximale acceptée pour une pochette.
const MAX_BYTES: u64 = 5 * 1024 * 1024;

#[derive(Debug)]
pub struct ArtworkCache {
    dir: Option<PathBuf>,
    /// Adresses en cours de téléchargement ou en échec (pas de nouvel essai).
    requested: HashSet<String>,
    /// Adresses déjà présentes sur le disque : plus d'appel système à chaque rendu.
    present: RefCell<HashSet<String>>,
    /// Pochettes demandées par l'affichage, téléchargées au prochain battement.
    wanted: RefCell<Vec<String>>,
}

impl ArtworkCache {
    pub fn new() -> Self {
        Self {
            dir: dirs::cache_dir().map(|d| d.join("mixtape").join("artwork")),
            requested: HashSet::new(),
            present: RefCell::default(),
            wanted: RefCell::default(),
        }
    }

    fn path_for(&self, url: &str) -> Option<PathBuf> {
        // Nom stable dérivé de l'adresse (FNV-1a 64 bits).
        let hash = url.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        });
        let ext = if url.contains(".png") { "png" } else { "jpg" };
        self.dir
            .as_ref()
            .map(|d| d.join(format!("{hash:016x}.{ext}")))
    }

    /// Chemin local si la pochette est déjà en cache.
    pub fn get(&self, url: &str) -> Option<PathBuf> {
        let path = self.path_for(url)?;
        if self.present.borrow().contains(url) {
            return Some(path);
        }
        path.is_file().then(|| {
            self.present.borrow_mut().insert(url.to_owned());
            path
        })
    }

    /// Comme [`Self::get`], et sinon note la pochette à télécharger : tout ce
    /// qui s'affiche finit par avoir sa pochette, d'où que vienne la piste.
    pub fn lookup(&self, url: &str) -> Option<PathBuf> {
        let found = self.get(url);
        if found.is_none() && !self.requested.contains(url) {
            let mut wanted = self.wanted.borrow_mut();
            if !wanted.iter().any(|u| u == url) {
                wanted.push(url.to_owned());
            }
        }
        found
    }

    /// Pochettes demandées depuis le dernier appel.
    pub fn take_wanted(&self) -> Vec<String> {
        std::mem::take(&mut *self.wanted.borrow_mut())
    }

    /// Adresse à télécharger, si elle n'est ni en cache ni déjà demandée.
    /// L'appelant lance ensuite [`download`] en arrière-plan.
    pub fn claim(&mut self, url: &str) -> Option<(String, PathBuf)> {
        if self.get(url).is_some() || !self.requested.insert(url.to_owned()) {
            return None;
        }
        self.path_for(url).map(|p| (url.to_owned(), p))
    }
}

/// Pochette d'une piste : celle qu'elle porte, sinon la miniature YouTube
/// déduite de l'identifiant (pistes reçues d'un pair ou importées avant que
/// les pochettes voyagent avec les pistes).
pub fn url_of(t: &mixtape_core::TrackRef) -> Option<String> {
    t.artwork_url.clone().or_else(|| {
        (t.provider == mixtape_core::ProviderId::YtMusic && !t.id.is_empty())
            .then(|| format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", t.id))
    })
}

/// Adresse de la même pochette en haute définition, quand le service permet de
/// choisir la taille dans l'adresse (YouTube Music, YouTube, SoundCloud).
/// `None` : l'adresse donnée est déjà la meilleure connue.
pub fn hires_url(url: &str) -> Option<String> {
    // lh3.googleusercontent.com / yt3.ggpht.com : taille après le dernier « = ».
    if url.contains("googleusercontent.com") || url.contains("ggpht.com") {
        let base = url.rsplit_once('=').map_or(url, |(b, _)| b);
        return Some(format!("{base}=w1200-h1200-l90-rj"));
    }
    // i.ytimg.com/vi/<id>/<taille>.jpg : la plus grande image de la vidéo.
    if let Some(rest) = url.split("i.ytimg.com/vi/").nth(1) {
        let id = rest.split('/').next().filter(|id| !id.is_empty())?;
        return Some(format!("https://i.ytimg.com/vi/{id}/maxresdefault.jpg"));
    }
    // SoundCloud : -large (100 px) ou -t300x300 → -t500x500.
    if url.contains("sndcdn.com") {
        for small in ["-large.", "-t300x300.", "-t250x250.", "-crop."] {
            if url.contains(small) {
                return Some(url.replacen(small, "-t500x500.", 1));
            }
        }
    }
    None
}

/// Octets d'une image en ligne (bloquant), taille bornée.
pub fn fetch_bytes(url: &str) -> Result<Vec<u8>, String> {
    if !url.starts_with("https://") {
        return Err("adresse non sécurisée".into());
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

/// Télécharge une pochette vers `path` (bloquant). Écrit d'abord un fichier
/// temporaire, pour ne jamais laisser d'image à moitié écrite.
pub fn download(url: &str, path: &PathBuf) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("adresse non sécurisée".into());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into();
    let response = agent
        .get(url)
        .header("User-Agent", "mixtape/0.1")
        .call()
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    response
        .into_body()
        .into_reader()
        .take(MAX_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("part");
    std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claims_each_url_once() {
        let mut cache = ArtworkCache {
            dir: Some(std::env::temp_dir().join("mixtape-artwork-test")),
            requested: HashSet::new(),
            present: RefCell::default(),
            wanted: RefCell::default(),
        };
        let url = "https://i1.sndcdn.com/artworks-x-t500x500.jpg";
        let (u, p) = cache.claim(url).unwrap();
        assert_eq!(u, url);
        assert!(p.to_string_lossy().ends_with(".jpg"));
        assert!(cache.claim(url).is_none(), "déjà demandée");
        assert_ne!(cache.path_for(url), cache.path_for("https://autre/x.jpg"));
        assert!(
            download("http://exemple/x.jpg", &p).is_err(),
            "HTTP simple refusé"
        );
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
        let cache = ArtworkCache {
            dir: Some(std::env::temp_dir().join("mixtape-artwork-lookup")),
            requested: HashSet::new(),
            present: RefCell::default(),
            wanted: RefCell::default(),
        };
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
        assert_eq!(
            url_of(&yt).as_deref(),
            Some("https://i.ytimg.com/vi/abc/hqdefault.jpg")
        );
        let mut sc = TrackRef::new(ProviderId::SoundCloud, "1");
        assert_eq!(url_of(&sc), None);
        sc.artwork_url = Some("https://x/y.jpg".into());
        assert_eq!(url_of(&sc).as_deref(), Some("https://x/y.jpg"));
    }
}
