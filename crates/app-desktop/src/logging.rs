//! Application log.
//!
//! - **Development** (`cargo run`): the console stays open and receives the logs.
//! - **Release**: the executable is a graphical app, without console (see
//!   `windows_subsystem` in `main.rs`). Logs go to a file, `mixtape.log`, next to the app's
//!   data, for bug reports.
//!
//! The level is set with the `MIXTAPE_LOG` environment variable (`RUST_LOG` syntax, for
//! example `MIXTAPE_LOG=debug` or `MIXTAPE_LOG=mixtape_p2p=trace`). The `log::…!` calls of
//! dependencies (GPUI…) and the `tracing::…!` ones (iroh…) go through the same log.

use tracing_subscriber::EnvFilter;

/// Project crates, to set their level in one block.
const OWN_CRATES: [&str; 12] = [
    "mixtape",
    "mixtape_audio",
    "mixtape_core",
    "mixtape_userdata",
    "mixtape_desktop",
    "mixtape_lyrics",
    "mixtape_provider",
    "mixtape_app",
    "mixtape_provider_soundcloud",
    "mixtape_provider_spotify",
    "mixtape_p2p",
    "mixtape_provider_ytmusic",
];

/// Beyond this size, the file is set aside (`mixtape.log.old`) at the next launch.
#[cfg(not(debug_assertions))]
const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;

fn filter() -> EnvFilter {
    if let Ok(filter) = EnvFilter::try_from_env("MIXTAPE_LOG") {
        return filter;
    }
    // The project is verbose in development, quiet in release; everything else only warns.
    let level = if cfg!(debug_assertions) { "debug" } else { "info" };
    let spec = OWN_CRATES
        .iter()
        .fold(String::from("warn"), |acc, c| format!("{acc},{c}={level}"));
    EnvFilter::new(spec)
}

/// Log folder (`…/mixtape/logs`).
#[cfg(not(debug_assertions))]
fn log_dir() -> Option<std::path::PathBuf> {
    mixtape_core::layout::logs_dir()
}

/// Installs the log. Call once, at app startup.
pub fn init() {
    install();
    // A panic must not disappear: without a console, nobody would see it.
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("panic: {info}");
        previous(info);
    }));
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "starting Mixtape");
}

#[cfg(debug_assertions)]
fn install() {
    let _ = tracing_subscriber::fmt().with_env_filter(filter()).with_target(true).try_init();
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
        std::fs::OpenOptions::new().create(true).append(true).open(path).ok()
    });
    // Without a writable folder, the log is simply silent.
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
