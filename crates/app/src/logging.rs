//! Journal de l'application.
//!
//! - **Développement** (`cargo run`) : la console reste ouverte et reçoit les logs.
//! - **Release** : l'exécutable est une application graphique, sans console
//!   (voir `windows_subsystem` dans `main.rs`). Les logs vont dans un fichier,
//!   `mixtape.log`, à côté des données de l'application, pour les rapports de bug.
//!
//! Le niveau se règle avec la variable d'environnement `MIXTAPE_LOG` (syntaxe
//! `RUST_LOG`, par exemple `MIXTAPE_LOG=debug` ou `MIXTAPE_LOG=mixtape_sync=trace`).
//! Les `log::…!` des dépendances (GPUI…) et les `tracing::…!` (iroh…) passent
//! par le même journal.

use tracing_subscriber::EnvFilter;

/// Crates du projet, pour régler leur niveau d'un bloc.
const OWN_CRATES: [&str; 8] = [
    "mixtape",
    "mixtape_audio",
    "mixtape_core",
    "mixtape_provider",
    "mixtape_soundcloud",
    "mixtape_spotify",
    "mixtape_sync",
    "mixtape_ytmusic",
];

/// Au-delà, le fichier est mis de côté (`mixtape.log.old`) au lancement suivant.
#[cfg(not(debug_assertions))]
const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;

fn filter() -> EnvFilter {
    if let Ok(filter) = EnvFilter::try_from_env("MIXTAPE_LOG") {
        return filter;
    }
    // Le projet est bavard en développement, sobre en release ; le reste, en alerte.
    let level = if cfg!(debug_assertions) {
        "debug"
    } else {
        "info"
    };
    let spec = OWN_CRATES
        .iter()
        .fold(String::from("warn"), |acc, c| format!("{acc},{c}={level}"));
    EnvFilter::new(spec)
}

/// Dossier du journal (`…/mixtape/logs`).
#[cfg(not(debug_assertions))]
fn log_dir() -> Option<std::path::PathBuf> {
    dirs::data_local_dir().map(|d| d.join("mixtape").join("logs"))
}

/// Installe le journal. À appeler une fois, au démarrage de l'application.
pub fn init() {
    install();
    // Une panique ne doit pas disparaître : sans console, personne ne la verrait.
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("panique : {info}");
        previous(info);
    }));
    tracing::info!(
        version = env!("CARGO_PKG_VERSION"),
        "démarrage de Mixtape"
    );
}

#[cfg(debug_assertions)]
fn install() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter())
        .with_target(true)
        .try_init();
}

#[cfg(not(debug_assertions))]
fn install() {
    use std::sync::Arc;

    let file = log_dir().and_then(|dir| {
        std::fs::create_dir_all(&dir).ok()?;
        let path = dir.join("mixtape.log");
        if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_LOG_BYTES) {
            let _ = std::fs::rename(&path, dir.join("mixtape.log.old"));
        }
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .ok()
    });
    // Sans dossier d'écriture, le journal est simplement muet.
    let _ = match file {
        Some(file) => tracing_subscriber::fmt()
            .with_env_filter(filter())
            .with_ansi(false)
            .with_writer(Arc::new(file))
            .try_init(),
        None => tracing_subscriber::fmt()
            .with_env_filter(filter())
            .with_writer(std::io::sink)
            .try_init(),
    };
}
