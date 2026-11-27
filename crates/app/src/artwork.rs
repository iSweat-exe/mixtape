//! Pochettes téléchargées une fois, puis gardées dans le dossier de cache.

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
}

impl ArtworkCache {
    pub fn new() -> Self {
        Self {
            dir: dirs::cache_dir().map(|d| d.join("mixtape").join("artwork")),
            requested: HashSet::new(),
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
        self.path_for(url).filter(|p| p.is_file())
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
}
