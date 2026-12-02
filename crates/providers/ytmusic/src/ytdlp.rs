//! Installation de `yt-dlp`, le secours externe pour les titres sans flux direct.
//!
//! `yt-dlp` n'est jamais embarqué : quand il manque, l'application le propose à
//! l'utilisateur, qui accepte ou non. Une fois accepté, le binaire officiel est
//! téléchargé depuis les versions publiées par le projet, vérifié (SHA-256, avec
//! le fichier `SHA2-256SUMS` publié à côté), puis rangé dans le dossier de données
//! de l'application, sans droits administrateur et sans toucher au système.
//! [`crate::stream`] cherche d'abord cette copie, puis le `PATH`.

use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};

/// Dernière version publiée par le projet.
const RELEASES: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download";

/// Avancement d'un téléchargement, lisible depuis l'interface.
#[derive(Debug, Default)]
pub struct Progress {
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub cancel: AtomicBool,
}

/// Nom du binaire publié pour cette machine, s'il en existe un.
pub fn asset_name() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Some("yt-dlp.exe"),
        ("macos", _) => Some("yt-dlp_macos"),
        ("linux", "x86_64") => Some("yt-dlp_linux"),
        ("linux", "aarch64") => Some("yt-dlp_linux_aarch64"),
        _ => None,
    }
}

/// Peut-on installer `yt-dlp` automatiquement sur cette machine ?
pub fn can_install() -> bool {
    asset_name().is_some() && install_dir().is_some()
}

/// Dossier où l'application range ses outils externes (`…/mixtape/bin`).
pub fn install_dir() -> Option<PathBuf> {
    dirs::data_local_dir().map(|d| d.join("mixtape").join("bin"))
}

/// Chemin de la copie locale, qu'elle existe ou non.
pub fn local_path() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "yt-dlp.exe"
    } else {
        "yt-dlp"
    };
    install_dir().map(|d| d.join(name))
}

/// Empreinte annoncée pour `asset` dans un fichier `SHA2-256SUMS`
/// (lignes `empreinte  nom`, le nom pouvant être précédé de `*`).
pub fn expected_hash(sums: &str, asset: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (hash, name) = line.split_once(char::is_whitespace)?;
        let name = name.trim().trim_start_matches('*');
        (name == asset && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| hash.to_ascii_lowercase())
    })
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(15)))
        // Pas de limite globale (fichier d'une vingtaine de Mo), mais un serveur
        // muet finit en erreur.
        .timeout_per_read(Some(Duration::from_secs(30)))
        .build()
        .into()
}

/// Télécharge, vérifie et range `yt-dlp`. Bloquant ; annulable par
/// `progress.cancel`. Renvoie le chemin de la copie locale.
pub fn install(progress: &Progress) -> Result<PathBuf, String> {
    let asset = asset_name().ok_or("aucun binaire yt-dlp publié pour cette machine")?;
    let target = local_path().ok_or("dossier de données introuvable")?;
    let dir = target.parent().ok_or("dossier de données introuvable")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let agent = agent();

    // Empreinte attendue, avant de télécharger quoi que ce soit.
    let sums = agent
        .get(&format!("{RELEASES}/SHA2-256SUMS"))
        .call()
        .map_err(|e| format!("empreintes yt-dlp : {e}"))?
        .body_mut()
        .read_to_string()
        .map_err(|e| e.to_string())?;
    let expected = expected_hash(&sums, asset).ok_or("empreinte de yt-dlp introuvable")?;

    let mut response = agent
        .get(&format!("{RELEASES}/{asset}"))
        .call()
        .map_err(|e| format!("téléchargement de yt-dlp : {e}"))?;
    let total = response
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    progress.total.store(total, Ordering::SeqCst);

    let partial = target.with_extension("part");
    let mut file = std::fs::File::create(&partial).map_err(|e| e.to_string())?;
    let mut reader = response.body_mut().as_reader();
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let downloaded = loop {
        if progress.cancel.load(Ordering::SeqCst) {
            drop(file);
            let _ = std::fs::remove_file(&partial);
            return Err("annulé".into());
        }
        let n = match reader.read(&mut buf) {
            Ok(n) => n,
            Err(e) => {
                drop(file);
                let _ = std::fs::remove_file(&partial);
                return Err(e.to_string());
            }
        };
        if n == 0 {
            break Ok(());
        }
        hasher.update(&buf[..n]);
        if let Err(e) = file.write_all(&buf[..n]) {
            break Err(e.to_string());
        }
        progress.done.fetch_add(n as u64, Ordering::SeqCst);
    };
    let finished = downloaded.and_then(|()| file.flush().map_err(|e| e.to_string()));
    drop(file);
    if let Err(e) = finished {
        let _ = std::fs::remove_file(&partial);
        return Err(e);
    }
    let digest: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if digest != expected {
        let _ = std::fs::remove_file(&partial);
        return Err("empreinte SHA-256 différente : fichier refusé".into());
    }
    make_executable(&partial)?;
    std::fs::rename(&partial, &target).map_err(|e| e.to_string())?;
    Ok(target)
}

#[cfg(unix)]
fn make_executable(path: &std::path::Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| e.to_string())
}

#[cfg(not(unix))]
fn make_executable(_: &std::path::Path) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_hash_of_an_asset() {
        let h1 = "a".repeat(64);
        let h2 = "B".repeat(64);
        let sums = format!("{h1}  yt-dlp\n{h2} *yt-dlp.exe\nshort  yt-dlp_macos\n");
        assert_eq!(expected_hash(&sums, "yt-dlp"), Some(h1));
        assert_eq!(
            expected_hash(&sums, "yt-dlp.exe"),
            Some("b".repeat(64)),
            "casse normalisée, `*` ignoré"
        );
        assert_eq!(expected_hash(&sums, "yt-dlp_macos"), None, "empreinte trop courte");
        assert_eq!(expected_hash(&sums, "absent"), None);
    }

    #[test]
    fn local_copy_lives_in_the_app_data_dir() {
        let path = local_path().expect("dossier de données");
        assert!(path.ends_with(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" }));
        assert!(path.parent().is_some_and(|p| p.ends_with("bin")));
    }
}
