//! Installation folders: default choice, input validation, disk space, formatting of sizes
//! and durations.
//!
//! Application-specific names and locations come from [`mixtape_core::layout`]: this
//! module never writes them itself.

use std::path::{Component, Path, PathBuf};

/// Proposed folder: that of the current installation (update), otherwise the default folder
/// of `mixtape_core::layout`, which requires no administrator rights.
pub fn default_install_dir(existing: Option<PathBuf>) -> PathBuf {
    existing
        .or_else(mixtape_core::layout::default_install_dir)
        .unwrap_or_else(|| PathBuf::from(mixtape_core::layout::APP_DIR))
}

/// Why an entered path cannot be used as an installation folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirIssue {
    Empty,
    NotAbsolute,
    /// The root of a drive: the application would be mixed with the rest.
    Root,
    InvalidChars,
    /// Contains `..`.
    Unnormalized,
    /// A file already exists at this location.
    IsFile,
}

impl DirIssue {
    pub const ALL: [DirIssue; 6] = [
        DirIssue::Empty,
        DirIssue::NotAbsolute,
        DirIssue::Root,
        DirIssue::InvalidChars,
        DirIssue::Unnormalized,
        DirIssue::IsFile,
    ];

    /// Suffix of the translation key (`folder-issue-<key>`).
    pub const fn key(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::NotAbsolute => "not-absolute",
            Self::Root => "root",
            Self::InvalidChars => "invalid-chars",
            Self::Unnormalized => "unnormalized",
            Self::IsFile => "is-file",
        }
    }
}

/// Validates input. Surrounding quotes (copied from Explorer) and edge spaces are removed.
pub fn validate_dir(input: &str) -> Result<PathBuf, DirIssue> {
    let trimmed = input.trim().trim_matches('"').trim();
    if trimmed.is_empty() {
        return Err(DirIssue::Empty);
    }
    // On Windows, `:` is only allowed in the drive letter.
    let forbidden: &[char] = &['<', '>', '"', '|', '?', '*'];
    let rest = trimmed.get(2..).unwrap_or("");
    if trimmed.contains(forbidden) || (cfg!(windows) && rest.contains(':')) {
        return Err(DirIssue::InvalidChars);
    }
    let path = PathBuf::from(trimmed);
    if !path.is_absolute() {
        return Err(DirIssue::NotAbsolute);
    }
    // `Path::components` drops inner `.`: so we check the text instead.
    let dotted = trimmed.split(['\\', '/']).any(|part| part == "." || part == "..");
    if dotted || path.components().any(|c| matches!(c, Component::ParentDir | Component::CurDir)) {
        return Err(DirIssue::Unnormalized);
    }
    // A bare `C:\` splits into prefix + root: no folder below it.
    if path.parent().is_none()
        || path.components().filter(|c| matches!(c, Component::Normal(_))).count() == 0
    {
        return Err(DirIssue::Root);
    }
    if path.is_file() {
        return Err(DirIssue::IsFile);
    }
    Ok(path)
}

/// Free bytes on the volume that will contain `path` (the nearest existing parent).
pub fn free_space(path: &Path) -> Option<u64> {
    let mut probe = path;
    loop {
        if probe.exists() {
            return fs4::available_space(probe).ok();
        }
        probe = probe.parent()?;
    }
}

/// `C:` for `C:\Users\…`, otherwise the root of the path.
pub fn volume_label(path: &Path) -> String {
    match path.components().next() {
        Some(Component::Prefix(p)) => p.as_os_str().to_string_lossy().into_owned(),
        Some(other) => other.as_os_str().to_string_lossy().into_owned(),
        None => String::new(),
    }
}

/// Units and decimal separator of a language.
#[derive(Debug, Clone, Copy)]
pub struct SizeStyle<'a> {
    pub kb: &'a str,
    pub mb: &'a str,
    pub gb: &'a str,
    pub decimal: char,
}

impl SizeStyle<'static> {
    /// Neutral notation (logs, reports): "38.1 MB".
    pub const PLAIN: Self = Self { kb: "KB", mb: "MB", gb: "GB", decimal: '.' };
}

/// "42 Mo", "38,1 Mo", "1,2 Go" depending on the style (French units): one decimal unless the
/// value is round or exceeds 99.
pub fn format_size_with(
    bytes: u64,
    style: &SizeStyle<'_>,
) -> String {
    const KO: f64 = 1024.0;
    let b = bytes as f64;
    let (value, unit) = if b >= KO * KO * KO {
        (b / (KO * KO * KO), style.gb)
    } else if b >= KO * KO {
        (b / (KO * KO), style.mb)
    } else {
        (b / KO, style.kb)
    };
    if value >= 99.5 || (value - value.round()).abs() < 0.05 {
        format!("{} {unit}", value.round() as u64)
    } else {
        format!("{value:.1} {unit}").replace('.', &style.decimal.to_string())
    }
}

/// Size in neutral notation.
pub fn format_size(bytes: u64) -> String {
    format_size_with(bytes, &SizeStyle::PLAIN)
}

/// Remaining time, to be translated by the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Remaining {
    Almost,
    Seconds(u64),
    Minutes(u64),
}

impl Remaining {
    pub fn from_seconds(seconds: f32) -> Self {
        let s = seconds.max(0.0).ceil() as u64;
        match s {
            0..=1 => Self::Almost,
            2..=59 => Self::Seconds(s),
            _ => Self::Minutes(s.div_ceil(60)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1024 * 1024;

    #[test]
    fn plain_sizes() {
        assert_eq!(format_size(42 * MIB), "42 MB");
        assert_eq!(format_size((38.1 * MIB as f64) as u64), "38.1 MB");
        assert_eq!(format_size(118 * 1024 * MIB), "118 GB");
        assert_eq!(format_size(512), "0.5 KB");
        assert_eq!(format_size(0), "0 KB");
        assert_eq!(format_size(1024), "1 KB");
    }

    #[test]
    fn localized_sizes_use_their_own_units_and_separator() {
        let fr = SizeStyle { kb: "Ko", mb: "Mo", gb: "Go", decimal: ',' };
        assert_eq!(format_size_with((38.1 * MIB as f64) as u64, &fr), "38,1 Mo");
        let ru = SizeStyle { kb: "КБ", mb: "МБ", gb: "ГБ", decimal: ',' };
        assert_eq!(format_size_with(3 * 1024 * MIB / 2, &ru), "1,5 ГБ");
        // Above 99, no decimal; a round value neither.
        assert_eq!(format_size_with(150 * MIB, &fr), "150 Mo");
        assert_eq!(format_size_with(40 * MIB, &fr), "40 Mo");
    }

    #[test]
    fn remaining_time_buckets() {
        assert_eq!(Remaining::from_seconds(-5.0), Remaining::Almost);
        assert_eq!(Remaining::from_seconds(0.2), Remaining::Almost);
        assert_eq!(Remaining::from_seconds(1.0), Remaining::Almost);
        assert_eq!(Remaining::from_seconds(14.3), Remaining::Seconds(15));
        assert_eq!(Remaining::from_seconds(59.0), Remaining::Seconds(59));
        assert_eq!(Remaining::from_seconds(61.0), Remaining::Minutes(2));
        assert_eq!(Remaining::from_seconds(600.0), Remaining::Minutes(10));
    }

    #[test]
    fn default_dir_is_under_the_shared_app_folder() {
        let dir = default_install_dir(None);
        assert!(dir.ends_with(mixtape_core::layout::APP_DIR), "{}", dir.display());
        // "Musique" is a French Windows music folder name, used as a plain path fixture.
        let existing = PathBuf::from("D:\\Musique\\mixtape");
        assert_eq!(default_install_dir(Some(existing.clone())), existing);
    }

    #[test]
    fn volume_labels() {
        #[cfg(windows)]
        assert_eq!(volume_label(Path::new("C:\\Users\\x")), "C:");
        #[cfg(unix)]
        assert_eq!(volume_label(Path::new("/home/x")), "/");
    }

    #[test]
    fn free_space_looks_at_the_nearest_existing_parent() {
        let tmp = tempfile::tempdir().unwrap();
        let existing = free_space(tmp.path());
        let deep = free_space(&tmp.path().join("a").join("b").join("c"));
        let (existing, deep) = (existing.expect("readable volume"), deep.expect("readable volume"));
        // Same volume: the gap only comes from disk activity between the two calls.
        assert!(existing.abs_diff(deep) < 256 * 1024 * 1024, "{existing} vs {deep}");
    }

    #[test]
    fn every_issue_has_a_distinct_key() {
        let keys: std::collections::BTreeSet<_> = DirIssue::ALL.iter().map(|i| i.key()).collect();
        assert_eq!(keys.len(), DirIssue::ALL.len());
    }

    #[test]
    fn accepts_good_directories() {
        let tmp = tempfile::tempdir().unwrap();
        let ok = tmp.path().join("mixtape");
        assert_eq!(validate_dir(&ok.display().to_string()), Ok(ok.clone()));
        // Spaces and quotes around (copy-paste from Explorer).
        assert_eq!(validate_dir(&format!("  \"{}\"  ", ok.display())), Ok(ok));
    }

    #[test]
    fn rejects_an_existing_file() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("file.txt");
        std::fs::write(&file, b"x").unwrap();
        assert_eq!(validate_dir(&file.display().to_string()), Err(DirIssue::IsFile));
    }

    #[test]
    fn rejects_relative_and_empty_paths() {
        assert_eq!(validate_dir(""), Err(DirIssue::Empty));
        assert_eq!(validate_dir("   "), Err(DirIssue::Empty));
        assert_eq!(validate_dir("\"\""), Err(DirIssue::Empty));
        assert_eq!(validate_dir("mixtape"), Err(DirIssue::NotAbsolute));
        assert_eq!(validate_dir("folder/subfolder"), Err(DirIssue::NotAbsolute));
    }

    #[cfg(windows)]
    #[test]
    fn rejects_bad_windows_directories() {
        assert_eq!(validate_dir("C:\\"), Err(DirIssue::Root));
        assert_eq!(validate_dir("C:"), Err(DirIssue::NotAbsolute));
        assert_eq!(validate_dir("C:\\a|b"), Err(DirIssue::InvalidChars));
        assert_eq!(validate_dir("C:\\a?b"), Err(DirIssue::InvalidChars));
        assert_eq!(validate_dir("C:\\a*b"), Err(DirIssue::InvalidChars));
        assert_eq!(validate_dir("C:\\a<b>"), Err(DirIssue::InvalidChars));
        assert_eq!(validate_dir("C:\\folder:stream"), Err(DirIssue::InvalidChars));
        assert_eq!(validate_dir("C:\\a\\..\\b"), Err(DirIssue::Unnormalized));
        assert_eq!(validate_dir("C:\\a\\.\\b"), Err(DirIssue::Unnormalized));
        // "Musique" is a French folder name, kept as a plain path fixture.
        assert_eq!(validate_dir("D:\\Musique\\mixtape").ok(), Some("D:\\Musique\\mixtape".into()));
        // Long paths and accents (Unicode test data).
        assert!(validate_dir("C:\\Users\\Zoé\\Data\\mixtape").is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn rejects_the_unix_root() {
        assert_eq!(validate_dir("/"), Err(DirIssue::Root));
    }
}
