//! Observation du dossier des thèmes, pour le rechargement à chaud.

use std::fmt;
use std::path::Path;
use std::time::Duration;

use notify_debouncer_mini::notify::{self, RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{DebounceEventResult, DebouncedEventBatch, Debouncer, new_debouncer};

use crate::registry::is_theme_file;

/// Délai de regroupement : un éditeur écrit souvent un fichier en plusieurs fois.
const DEBOUNCE: Duration = Duration::from_millis(150);

/// Appelle `on_change` (depuis un thread d'arrière-plan) quand un `.toml` du
/// dossier change. L'observation s'arrête quand la valeur est détruite.
pub struct ThemeWatcher {
    _debouncer: Debouncer<RecommendedWatcher>,
}

impl ThemeWatcher {
    /// Crée le dossier s'il n'existe pas, puis l'observe.
    pub fn spawn(dir: &Path, on_change: impl Fn() + Send + 'static) -> notify::Result<Self> {
        std::fs::create_dir_all(dir).map_err(notify::Error::io)?;
        let mut debouncer = new_debouncer(DEBOUNCE, move |result: DebounceEventResult| {
            match result {
                Ok(DebouncedEventBatch::Events(events)) => {
                    if events.iter().any(|e| is_theme_file(&e.path)) {
                        on_change();
                    }
                }
                // Événements perdus : on recharge par précaution.
                Ok(_) => on_change(),
                Err(_) => {}
            }
        })?;
        debouncer
            .watcher()
            .watch(dir, RecursiveMode::NonRecursive)?;
        Ok(Self {
            _debouncer: debouncer,
        })
    }
}

impl fmt::Debug for ThemeWatcher {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ThemeWatcher").finish_non_exhaustive()
    }
}
