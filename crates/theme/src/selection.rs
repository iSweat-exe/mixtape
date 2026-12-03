//! The user's theme choice, including "follow the system".

use crate::registry::{DEFAULT_DARK, DEFAULT_LIGHT};

/// Appearance requested by the operating system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Appearance {
    Light,
    #[default]
    Dark,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ThemeChoice {
    /// Takes the designated light or dark theme, depending on the system appearance.
    FollowSystem { light: String, dark: String },
    /// Always the same theme.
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
