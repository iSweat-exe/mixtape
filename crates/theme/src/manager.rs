//! Current theme state: loading, reloading and falling back to the previous theme.

use std::path::PathBuf;
use std::sync::Arc;

use crate::registry::{DEFAULT_DARK, DEFAULT_LIGHT};
use crate::{
    Appearance, ContrastWarning, FileError, Theme, ThemeChoice, ThemeError, ThemeRegistry,
    check_contrast,
};

/// Keeps the current theme. If the chosen theme becomes invalid, the previous one is kept
/// and the error is exposed to the settings: the UI never breaks.
#[derive(Debug)]
pub struct ThemeManager {
    user_dir: Option<PathBuf>,
    registry: ThemeRegistry,
    choice: ThemeChoice,
    appearance: Appearance,
    current: Arc<Theme>,
    warnings: Vec<ContrastWarning>,
    error: Option<ThemeError>,
}

impl ThemeManager {
    /// `user_dir` is the `themes/` folder of the user configuration.
    pub fn new(
        user_dir: Option<PathBuf>,
        choice: ThemeChoice,
        appearance: Appearance,
    ) -> Self {
        let builtins = ThemeRegistry::with_builtins();
        let fallback_id = match appearance {
            Appearance::Light => DEFAULT_LIGHT,
            Appearance::Dark => DEFAULT_DARK,
        };
        #[allow(clippy::panic, reason = "bundled themes are embedded and checked by the tests")]
        let fallback = match builtins.resolve(fallback_id) {
            Ok(theme) => theme,
            // Covered by the tests: bundled themes are always complete.
            Err(e) => panic!("bundled theme {fallback_id} is invalid: {e}"),
        };
        let mut manager = Self {
            user_dir,
            registry: builtins,
            choice,
            appearance,
            current: Arc::new(fallback),
            warnings: Vec::new(),
            error: None,
        };
        manager.reload();
        manager
    }

    /// Rereads the user folder and reapplies the current choice. Returns `true` if the
    /// displayed theme changed.
    pub fn reload(&mut self) -> bool {
        let mut registry = ThemeRegistry::with_builtins();
        if let Some(dir) = &self.user_dir {
            registry.load_dir(dir);
        }
        self.registry = registry;
        self.apply()
    }

    pub fn set_choice(
        &mut self,
        choice: ThemeChoice,
    ) -> bool {
        self.choice = choice;
        self.apply()
    }

    pub fn set_appearance(
        &mut self,
        appearance: Appearance,
    ) -> bool {
        self.appearance = appearance;
        self.apply()
    }

    fn apply(&mut self) -> bool {
        let id = self.choice.theme_id(self.appearance);
        match self.registry.resolve(id) {
            Ok(theme) => {
                self.error = None;
                self.warnings = check_contrast(&theme);
                let changed = *self.current != theme;
                if changed {
                    self.current = Arc::new(theme);
                }
                changed
            }
            Err(e) => {
                self.error = Some(e);
                false
            }
        }
    }

    /// Theme used to draw the UI.
    pub fn current(&self) -> Arc<Theme> {
        Arc::clone(&self.current)
    }

    pub fn choice(&self) -> &ThemeChoice {
        &self.choice
    }

    pub fn registry(&self) -> &ThemeRegistry {
        &self.registry
    }

    /// Why the chosen theme could not be applied (the previous one stays displayed).
    pub fn error(&self) -> Option<&ThemeError> {
        self.error.as_ref()
    }

    /// User files that could not be loaded.
    pub fn file_errors(&self) -> &[FileError] {
        self.registry.errors()
    }

    /// Contrast warnings of the current theme.
    pub fn warnings(&self) -> &[ContrastWarning] {
        &self.warnings
    }
}
