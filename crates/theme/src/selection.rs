//! Choix du thème par l'utilisateur, y compris « suivre le système ».

use crate::registry::{DEFAULT_DARK, DEFAULT_LIGHT};

/// Apparence demandée par le système d'exploitation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Appearance {
    Light,
    #[default]
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeChoice {
    /// Prend le thème clair ou sombre désigné, selon l'apparence du système.
    FollowSystem { light: String, dark: String },
    /// Toujours le même thème.
    Fixed(String),
}

impl Default for ThemeChoice {
    fn default() -> Self {
        Self::FollowSystem {
            light: DEFAULT_LIGHT.to_owned(),
            dark: DEFAULT_DARK.to_owned(),
        }
    }
}

impl ThemeChoice {
    pub fn theme_id(
        &self,
        appearance: Appearance,
    ) -> &str {
        match (self, appearance) {
            (Self::Fixed(id), _) => id,
            (Self::FollowSystem { light, .. }, Appearance::Light) => light,
            (Self::FollowSystem { dark, .. }, Appearance::Dark) => dark,
        }
    }
}
