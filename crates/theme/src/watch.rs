//! Watches the themes folder, for hot reload.

use std::fmt;
use std::path::Path;
use std::time::Duration;

use notify_debouncer_mini::notify::{self, RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{DebounceEventResult, DebouncedEventBatch, Debouncer, new_debouncer};

use crate::registry::is_theme_file;

/// Grouping delay: an editor often writes a file in several passes.
const DEBOUNCE: Duration = Duration::from_millis(150);

/// Calls `on_change` (from a background thread) when a `.toml` in the folder changes.
/// Watching stops when the value is dropped.
pub struct ThemeWatcher {
    _debouncer: Debouncer<RecommendedWatcher>,
}

impl ThemeWatcher {
    /// Creates the folder if it does not exist, then watches it.
    pub fn spawn(
        dir: &Path,
        on_change: impl Fn() + Send + 'static,
    ) -> notify::Result<Self> {
        std::fs::create_dir_all(dir).map_err(notify::Error::io)?;
        let mut debouncer = new_debouncer(DEBOUNCE, move |result: DebounceEventResult| {
            match result {
                Ok(DebouncedEventBatch::Events(events)) => {
                    if events.iter().any(|e| is_theme_file(&e.path)) {
                        on_change();
                    }
                }
                // Events were lost: reload to be safe.
                Ok(_) => on_change(),
                Err(_) => {}
            }
        })?;
        debouncer.watcher().watch(dir, RecursiveMode::NonRecursive)?;
        Ok(Self { _debouncer: debouncer })
    }
}

impl fmt::Debug for ThemeWatcher {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.debug_struct("ThemeWatcher").finish_non_exhaustive()
    }
}
