//! Jetons du design system, chargement des thèmes TOML et rechargement à chaud.
//!
//! Un thème est un petit fichier TOML qui ne contient que des valeurs, jamais de code.
//! Il peut hériter d'un autre thème (`extends`) et ne redéfinir que quelques jetons.
//! Ce crate ne dépend pas de GPUI : le crate `ui` convertit les jetons en types GPUI.

mod background;
mod color;
mod contrast;
mod error;
mod file;
mod manager;
mod registry;
mod selection;
pub mod tokens;
mod watch;

pub use background::{Background, BackgroundKind, BackgroundMotion};
pub use color::{Color, ParseColorError};
pub use contrast::{ContrastWarning, WCAG_AA, check_contrast};
pub use error::{FileError, ThemeError};
pub use file::{SCHEMA_VERSION, ThemeFile, ThemeKind, ThemeMeta};
pub use manager::ThemeManager;
pub use registry::{DEFAULT_DARK, DEFAULT_LIGHT, Origin, Theme, ThemeInfo, ThemeRegistry};
pub use selection::{Appearance, ThemeChoice};
pub use watch::ThemeWatcher;
