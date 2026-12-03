//! Design system tokens, TOML theme loading and hot reload.
//!
//! A theme is a small TOML file that only holds values, never code. It can inherit from
//! another theme (`extends`) and only redefine a few tokens. This crate does not depend
//! on GPUI: the `ui` crate converts the tokens into GPUI types.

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
