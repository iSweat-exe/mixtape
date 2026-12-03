use crate::{Error, Result};

/// Where to store a file. Locations are logical: desktop places them in the system
/// folders (see `mixtape_core::layout`), the browser in its own storage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Location {
    /// Settings and preferences.
    Config,
    /// User data: playlists, resume position.
    Data,
    /// Caches, safe to clear.
    Cache,
    /// Data specific to this machine.
    LocalData,
}

impl Location {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Config => "config",
            Self::Data => "data",
            Self::Cache => "cache",
            Self::LocalData => "local",
        }
    }
}

/// Application files, named by a path relative to `/` (`playlists/a.json`) under a
/// [`Location`]. Writes are atomic: never a half-written file.
pub trait Storage: Send + Sync {
    /// File contents, or `None` if it does not exist.
    fn read(
        &self,
        location: Location,
        name: &str,
    ) -> Result<Option<Vec<u8>>>;

    /// Creates or replaces the file (and its folders).
    fn write(
        &self,
        location: Location,
        name: &str,
        data: &[u8],
    ) -> Result<()>;

    /// Removes the file; if it does not exist, that is not an error.
    fn remove(
        &self,
        location: Location,
        name: &str,
    ) -> Result<()>;

    /// Names (without the folder) of the entries directly under `dir` (`""`: the
    /// root). Missing folder: empty list. Order unspecified.
    fn list(
        &self,
        location: Location,
        dir: &str,
    ) -> Result<Vec<String>>;
}

/// Rejects any name that would escape the location or is not portable.
pub fn validate_name(name: &str) -> Result<()> {
    let bad = name.is_empty()
        || name.starts_with('/')
        || name.contains('\\')
        || name.contains(':')
        || name.split('/').any(|part| part.is_empty() || part == "." || part == "..");
    if bad { Err(Error::InvalidName(name.to_owned())) } else { Ok(()) }
}

/// Same rule for a folder, where the root (`""`) is allowed.
pub(crate) fn validate_dir(dir: &str) -> Result<()> {
    if dir.is_empty() { Ok(()) } else { validate_name(dir) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_stay_inside_the_location() {
        for ok in ["a.json", "playlists/a.json", "a b/é.toml"] {
            assert!(validate_name(ok).is_ok(), "{ok}");
        }
        for bad in ["", "/a", "../a", "a/../b", "a//b", "a/", ".", "a\\b", "C:/a"] {
            assert!(validate_name(bad).is_err(), "{bad}");
        }
    }
}
