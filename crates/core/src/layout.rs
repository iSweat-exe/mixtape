//! Identité de l'application et emplacement de ses fichiers : **l'unique source
//! de vérité**, partagée par l'application, ses services et l'installeur.
//!
//! Ni l'application ni l'installeur n'écrivent `"mixtape"` ou ne composent un
//! chemin eux-mêmes : changer un dossier se fait ici, une seule fois, et la
//! désinstallation ([`user_data_entries`]) retrouve exactement ce que l'app écrit.

use std::path::PathBuf;

/// Nom affiché.
pub const APP_NAME: &str = "Mixtape";
/// Nom des dossiers de l'application, sous les dossiers de données du système.
pub const APP_DIR: &str = "mixtape";
/// Exécutable de l'application (doit rester celui du `[[bin]]` du crate `app`).
pub const APP_EXE: &str = if cfg!(windows) { "mixtape.exe" } else { "mixtape" };
/// Schéma des liens ouverts par le système (`mixtape://join/…`).
pub const URL_SCHEME: &str = "mixtape";
/// Nom du service dans le trousseau du système (jetons des services de streaming).
pub const KEYRING_SERVICE: &str = "mixtape";

/// Noms de fichiers et sous-dossiers, ensemble pour qu'un doublon saute aux yeux.
pub mod names {
    pub const THEMES: &str = "themes";
    pub const SETTINGS: &str = "settings.toml";
    pub const LIKED: &str = "liked.json";
    pub const AVATAR: &str = "avatar.jpg";
    pub const RESUME: &str = "resume.json";
    pub const IMPORT: &str = "import.json";
    pub const PLAYLISTS: &str = "playlists";
    pub const ARTWORK: &str = "artwork";
    pub const ARTWORK_INDEX: &str = "artwork-index.json";
    pub const AVATARS: &str = "avatars";
    pub const LYRICS: &str = "lyrics";
    pub const COVERS: &str = "covers";
    pub const LOGS: &str = "logs";
    /// Outils externes téléchargés à la demande (yt-dlp).
    pub const TOOLS: &str = "bin";
}

fn app_dir(base: Option<PathBuf>) -> Option<PathBuf> {
    base.map(|b| b.join(APP_DIR))
}

/// Réglages et préférences (`%APPDATA%\mixtape`).
pub fn config_dir() -> Option<PathBuf> {
    app_dir(dirs::config_dir())
}

/// Données de l'utilisateur : playlists, reprise de lecture (`%APPDATA%\mixtape`).
pub fn data_dir() -> Option<PathBuf> {
    app_dir(dirs::data_dir())
}

/// Données propres à cette machine (`%LOCALAPPDATA%\mixtape`).
pub fn local_data_dir() -> Option<PathBuf> {
    app_dir(dirs::data_local_dir())
}

/// Caches, effaçables sans perte (`%LOCALAPPDATA%\mixtape`).
pub fn cache_dir() -> Option<PathBuf> {
    app_dir(dirs::cache_dir())
}

/// Dossier proposé par l'installeur : sans droit d'administrateur, par utilisateur.
pub fn default_install_dir() -> Option<PathBuf> {
    local_data_dir()
}

pub fn themes_dir() -> Option<PathBuf> {
    config_dir().map(|d| d.join(names::THEMES))
}

pub fn settings_file() -> Option<PathBuf> {
    config_dir().map(|d| d.join(names::SETTINGS))
}

pub fn liked_file() -> Option<PathBuf> {
    config_dir().map(|d| d.join(names::LIKED))
}

pub fn avatar_file() -> Option<PathBuf> {
    config_dir().map(|d| d.join(names::AVATAR))
}

pub fn resume_file() -> Option<PathBuf> {
    data_dir().map(|d| d.join(names::RESUME))
}

pub fn import_file() -> Option<PathBuf> {
    data_dir().map(|d| d.join(names::IMPORT))
}

pub fn playlists_dir() -> Option<PathBuf> {
    data_dir().map(|d| d.join(names::PLAYLISTS))
}

pub fn artwork_dir() -> Option<PathBuf> {
    cache_dir().map(|d| d.join(names::ARTWORK))
}

pub fn artwork_index_file() -> Option<PathBuf> {
    cache_dir().map(|d| d.join(names::ARTWORK_INDEX))
}

pub fn avatars_dir() -> Option<PathBuf> {
    cache_dir().map(|d| d.join(names::AVATARS))
}

pub fn lyrics_cache_dir() -> Option<PathBuf> {
    cache_dir().map(|d| d.join(names::LYRICS))
}

pub fn covers_dir() -> Option<PathBuf> {
    cache_dir().map(|d| d.join(names::COVERS))
}

pub fn logs_dir() -> Option<PathBuf> {
    local_data_dir().map(|d| d.join(names::LOGS))
}

pub fn tools_dir() -> Option<PathBuf> {
    local_data_dir().map(|d| d.join(names::TOOLS))
}

/// Tout ce que l'application écrit en dehors de son dossier d'installation, pour
/// la désinstallation avec « ne pas garder mes données ».
///
/// Les dossiers de réglages et de données sont à nous en entier. Les dossiers
/// locaux et de cache peuvent être le dossier d'installation lui-même (c'est le
/// cas par défaut sous Windows) : on n'en nomme donc que les entrées connues.
pub fn user_data_entries() -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = [config_dir(), data_dir()].into_iter().flatten().collect();
    entries.extend(
        [
            artwork_dir(),
            artwork_index_file(),
            avatars_dir(),
            lyrics_cache_dir(),
            covers_dir(),
            logs_dir(),
            tools_dir(),
        ]
        .into_iter()
        .flatten(),
    );
    entries.sort();
    entries.dedup();
    entries
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn every_location_lives_under_the_app_folder() {
        let all = [
            config_dir(),
            data_dir(),
            local_data_dir(),
            cache_dir(),
            themes_dir(),
            settings_file(),
            liked_file(),
            avatar_file(),
            resume_file(),
            import_file(),
            playlists_dir(),
            artwork_dir(),
            artwork_index_file(),
            avatars_dir(),
            lyrics_cache_dir(),
            covers_dir(),
            logs_dir(),
            tools_dir(),
        ];
        for path in all.into_iter().flatten() {
            assert!(
                path.components().any(|c| c.as_os_str() == APP_DIR),
                "{} n'est pas sous « {APP_DIR} »",
                path.display()
            );
        }
    }

    #[test]
    fn user_data_entries_cover_what_the_app_writes() {
        let entries = user_data_entries();
        for expected in [settings_file(), playlists_dir(), artwork_dir(), logs_dir(), tools_dir()]
            .into_iter()
            .flatten()
        {
            assert!(
                entries.iter().any(|e| expected.starts_with(e)),
                "{} n'est pas retiré à la désinstallation",
                expected.display()
            );
        }
    }

    /// L'exécutable annoncé ici est bien celui que Cargo produit pour `app-desktop`.
    #[test]
    fn app_exe_matches_the_app_binary() {
        let manifest = include_str!("../../app-desktop/Cargo.toml");
        let bin = manifest
            .lines()
            .skip_while(|l| l.trim() != "[[bin]]")
            .find_map(|l| l.trim().strip_prefix("name = "))
            .map(|n| n.trim_matches('"'));
        assert_eq!(bin, Some(APP_DIR));
        assert_eq!(APP_EXE.trim_end_matches(".exe"), APP_DIR);
    }
}
