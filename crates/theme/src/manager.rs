//! État du thème courant : chargement, rechargement et repli sur le thème précédent.

use std::path::PathBuf;
use std::sync::Arc;

use crate::registry::{DEFAULT_DARK, DEFAULT_LIGHT};
use crate::{
    Appearance, ContrastWarning, FileError, Theme, ThemeChoice, ThemeError, ThemeRegistry,
    check_contrast,
};

/// Garde le thème courant. Si le thème choisi devient invalide, on garde le
/// précédent et on expose l'erreur pour les réglages : l'interface ne casse jamais.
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
    /// `user_dir` est le dossier `themes/` de la configuration utilisateur.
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
        #[allow(
            clippy::panic,
            reason = "les thèmes livrés sont embarqués et vérifiés par les tests"
        )]
        let fallback = match builtins.resolve(fallback_id) {
            Ok(theme) => theme,
            // Couvert par les tests : les thèmes livrés sont toujours complets.
            Err(e) => panic!("thème livré {fallback_id} invalide : {e}"),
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

    /// Relit le dossier utilisateur et réapplique le choix courant.
    /// Renvoie `true` si le thème affiché a changé.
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

    /// Thème à utiliser pour dessiner l'interface.
    pub fn current(&self) -> Arc<Theme> {
        Arc::clone(&self.current)
    }

    pub fn choice(&self) -> &ThemeChoice {
        &self.choice
    }

    pub fn registry(&self) -> &ThemeRegistry {
        &self.registry
    }

    /// Pourquoi le thème choisi n'a pas pu être appliqué (le précédent reste affiché).
    pub fn error(&self) -> Option<&ThemeError> {
        self.error.as_ref()
    }

    /// Fichiers utilisateur qui n'ont pas pu être chargés.
    pub fn file_errors(&self) -> &[FileError] {
        self.registry.errors()
    }

    /// Avertissements de contraste du thème courant.
    pub fn warnings(&self) -> &[ContrastWarning] {
        &self.warnings
    }
}
