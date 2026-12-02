//! Icônes d'interface embarquées dans le binaire, servies à GPUI.
//!
//! À passer à `Application::with_assets`. Les icônes sont des SVG d'une seule
//! couleur : GPUI les teint avec la couleur du texte (`Icon::color`).

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

macro_rules! icons {
    ($($variant:ident => $file:literal),* $(,)?) => {
        /// Icônes d'interface, tracées dans une grille de 24 px (trait 1,8).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum IconName {
            $($variant),*
        }

        impl IconName {
            pub const ALL: &[IconName] = &[$(IconName::$variant),*];

            pub fn path(self) -> &'static str {
                match self {
                    $(IconName::$variant => concat!("icons/ui/", $file, ".svg")),*
                }
            }
        }

        fn load_icon(path: &str) -> Option<&'static [u8]> {
            match path {
                $(concat!("icons/ui/", $file, ".svg") => Some(include_bytes!(
                    concat!("../../../../assets/icons/ui/", $file, ".svg")
                )),)*
                _ => None,
            }
        }
    };
}

icons! {
    Album => "album",
    AlertCircle => "alert-circle",
    ArrowDown => "arrow-down",
    ArrowUp => "arrow-up",
    Ban => "ban",
    Bell => "bell",
    Check => "check",
    ChevronDown => "chevron-down",
    ChevronRight => "chevron-right",
    ChevronUp => "chevron-up",
    Close => "close",
    Copy => "copy",
    Edit => "edit",
    External => "external",
    Eye => "eye",
    EyeOff => "eye-off",
    Friends => "friends",
    Globe => "globe",
    Gradient => "gradient",
    Grid => "grid",
    Grip => "grip",
    Headphones => "headphones",
    Heart => "heart",
    Home => "home",
    Image => "image",
    Import => "import",
    Info => "info",
    Library => "library",
    Link => "link",
    List => "list",
    LogOut => "log-out",
    Lyrics => "lyrics",
    Mail => "mail",
    Message => "message",
    Monitor => "monitor",
    More => "more",
    Mute => "mute",
    Next => "next",
    Pause => "pause",
    Pin => "pin",
    Play => "play",
    PlayNext => "play-next",
    Plus => "plus",
    Previous => "previous",
    Queue => "queue",
    Repeat => "repeat",
    Search => "search",
    Settings => "settings",
    Share => "share",
    Shuffle => "shuffle",
    Speaker => "speaker",
    Spinner => "spinner",
    Square => "square",
    Star => "star",
    Sync => "sync",
    Resync => "resync",
    Trash => "trash",
    Undo => "undo",
    User => "user",
    UserPlus => "user-plus",
    Users => "users",
    Video => "video",
    Volume => "volume",
    Warning => "warning",
}

/// Source d'assets de l'application.
#[derive(Debug, Clone, Copy, Default)]
pub struct Assets;

impl AssetSource for Assets {
    fn load(
        &self,
        path: &str,
    ) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(load_icon(path).map(Cow::Borrowed))
    }

    fn list(
        &self,
        path: &str,
    ) -> Result<Vec<SharedString>> {
        Ok(IconName::ALL
            .iter()
            .map(|i| i.path())
            .filter(|p| p.starts_with(path))
            .map(SharedString::from)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_embedded() {
        for icon in IconName::ALL {
            let bytes = load_icon(icon.path()).expect("icône embarquée");
            assert!(bytes.starts_with(b"<svg"), "{icon:?}");
        }
        assert!(Assets.list("icons/ui/").unwrap().len() == IconName::ALL.len());
    }
}
