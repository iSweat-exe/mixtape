//! Mises à jour : vérification, téléchargement en arrière-plan, installation.
//!
//! Le flux est un petit JSON publié avec chaque version (voir
//! `.github/workflows/release.yml`) :
//!
//! ```json
//! { "version": "0.4.0", "notes": "…", "platforms": {
//!     "windows-x86_64": { "url": "…/Mixtape_0.4.0_x64-setup.exe", "sha256": "…", "size": 39845888 } } }
//! ```
//!
//! Son adresse est fixée à la compilation (`MIXTAPE_UPDATE_FEED`, renseignée par
//! la CI de publication) : une version compilée localement ne vérifie rien.
//! Le fichier téléchargé est vérifié (SHA-256) avant d'être proposé.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use serde::Deserialize;
use sha2::{Digest, Sha256};

/// Adresse du flux, s'il y en a un pour cette version.
pub fn feed_url() -> Option<&'static str> {
    option_env!("MIXTAPE_UPDATE_FEED").filter(|u| !u.trim().is_empty())
}

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// Plateforme de ce binaire, telle que le flux la nomme.
pub fn platform() -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        other => other,
    };
    format!("{os}-{}", std::env::consts::ARCH)
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Asset {
    pub url: String,
    pub sha256: String,
    #[serde(default)]
    pub size: u64,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct Feed {
    pub version: String,
    #[serde(default)]
    pub notes: String,
    pub platforms: std::collections::BTreeMap<String, Asset>,
}

/// Mise à jour proposée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub asset: Asset,
}

/// `a` est-elle plus récente que `b` ? Versions `x.y.z` ; à numéro égal, une
/// préversion (`-beta`) précède la version finale. Les métadonnées `+…` sont ignorées.
pub fn newer(a: &str, b: &str) -> bool {
    let parse = |v: &str| {
        let v = v.trim().trim_start_matches('v');
        let v = v.split('+').next().unwrap_or(v);
        let (core, pre) = v.split_once('-').map_or((v, None), |(c, p)| (c, Some(p)));
        let mut n = core.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
        let num = [
            n.next().unwrap_or(0),
            n.next().unwrap_or(0),
            n.next().unwrap_or(0),
        ];
        (num, pre.is_none(), pre.unwrap_or("").to_owned())
    };
    parse(a) > parse(b)
}

/// Lit le flux et renvoie la mise à jour pour cette plateforme, s'il y en a une. Bloquant.
pub fn check(url: &str) -> Result<Option<Release>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .into();
    let text = agent
        .get(url)
        .call()
        .map_err(|e| e.to_string())?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let feed: Feed = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    Ok(release_for(&feed, &platform()))
}

pub fn release_for(feed: &Feed, platform: &str) -> Option<Release> {
    if !newer(&feed.version, CURRENT) {
        return None;
    }
    let asset = feed.platforms.get(platform)?.clone();
    Some(Release {
        version: feed.version.clone(),
        notes: feed.notes.clone(),
        asset,
    })
}

/// Avancement d'un téléchargement, lisible depuis l'interface.
#[derive(Debug, Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub cancel: AtomicBool,
}

/// Dossier des installateurs téléchargés.
pub fn download_dir() -> PathBuf {
    std::env::temp_dir().join("mixtape-update")
}

/// Télécharge et vérifie l'installateur. Bloquant ; annulable par `progress.cancel`.
pub fn download(release: &Release, progress: Arc<Progress>) -> Result<PathBuf, String> {
    let dir = download_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let name = release
        .asset
        .url
        .rsplit('/')
        .next()
        .filter(|n| !n.is_empty())
        .unwrap_or("mixtape-update");
    let path = dir.join(name);
    let partial = path.with_extension("part");
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        // Pas de limite globale (gros fichier), mais un serveur muet finit en erreur.
        .timeout_per_read(Some(Duration::from_secs(30)))
        .build()
        .into();
    let mut response = agent
        .get(&release.asset.url)
        .call()
        .map_err(|e| e.to_string())?;
    let total = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(release.asset.size);
    progress.total.store(total, Ordering::SeqCst);
    let mut reader = response.body_mut().as_reader();
    let mut file = std::fs::File::create(&partial).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        if progress.cancel.load(Ordering::SeqCst) {
            drop(file);
            let _ = std::fs::remove_file(&partial);
            return Err("annulé".into());
        }
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        progress.done.fetch_add(n as u64, Ordering::SeqCst);
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    let digest = hex(&hasher.finalize());
    if !digest.eq_ignore_ascii_case(release.asset.sha256.trim()) {
        let _ = std::fs::remove_file(&partial);
        return Err("empreinte SHA-256 différente : fichier refusé".into());
    }
    std::fs::rename(&partial, &path).map_err(|e| e.to_string())?;
    Ok(path)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Lance l'installation. Sous Windows, l'installateur NSIS remplace l'app ; sous Linux, l'AppImage remplace le fichier courant ; sous macOS,
/// l'image disque s'ouvre. L'appelant quitte ensuite l'application.
pub fn install(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new(path)
            .arg("/P") // installation sans questions, avec la barre de progression
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(target_os = "linux")]
    {
        let current = std::env::var_os("APPIMAGE").map(PathBuf::from).ok_or(
            "installation hors AppImage : mettez à jour par votre gestionnaire de paquets",
        )?;
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
        std::fs::rename(path, &current)
            .or_else(|_| std::fs::copy(path, &current).map(|_| ()))
            .map_err(|e| e.to_string())?;
        std::process::Command::new(&current)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(newer("0.4.0", "0.3.9"));
        assert!(newer("v1.0.0", "0.9.9"));
        assert!(!newer("0.4.0", "0.4.0"));
        assert!(!newer("0.4.0-beta", "0.4.0"));
        // Sur une préversion, la version finale du même numéro est une mise à jour.
        assert!(newer("0.4.0", "0.4.0-beta"));
        assert!(newer("0.4.0-beta.2", "0.4.0-beta.1"));
        // Numéros incomplets et métadonnées.
        assert!(!newer("1.2.0", "1.2"));
        assert!(!newer("1.2.0+build7", "1.2.0"));
        assert!(newer("0.10.0", "0.9.0"));
    }

    #[test]
    fn picks_the_platform_asset() {
        let feed: Feed = serde_json::from_str(
            r#"{"version":"99.0.0","notes":"Écouter ensemble","platforms":{
                "windows-x86_64":{"url":"https://x/a.exe","sha256":"ab","size":10}}}"#,
        )
        .unwrap();
        assert_eq!(
            release_for(&feed, "windows-x86_64").unwrap().asset.url,
            "https://x/a.exe"
        );
        assert!(release_for(&feed, "linux-x86_64").is_none());
        let old = Feed {
            version: "0.0.1".into(),
            ..feed
        };
        assert!(release_for(&old, "windows-x86_64").is_none());
    }
}
