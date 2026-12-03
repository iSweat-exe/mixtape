//! Backup to a synchronized cloud folder.
//!
//! Mixtape does not talk to any cloud service: it writes the profile backup (see
//! [`crate::backup`]) into a folder that the service's own desktop client keeps in sync
//! (Google Drive, OneDrive, Dropbox, iCloud Drive…). That works with every service, needs no
//! account in Mixtape and no key to create, and the backup is on the other devices as soon as
//! their client has downloaded it.

use std::path::{Path, PathBuf};

use crate::backup::{Archive, EXTENSION, Error};

/// Sub-folder created in the synchronized folder.
pub const FOLDER: &str = "Mixtape";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Service {
    GoogleDrive,
    OneDrive,
    Dropbox,
    ICloud,
}

/// A synchronized folder found on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detected {
    pub service: Service,
    pub path: PathBuf,
}

/// Direct sub-folders of `dir` whose name starts with `prefix`.
fn children_starting_with(
    dir: &Path,
    prefix: &str,
) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(prefix))
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    found.sort();
    found
}

/// The synchronized folders of the cloud services found in `home` and, for the services
/// that mount a drive (Google Drive on Windows), in `drive_roots`.
pub fn detect_in(
    home: &Path,
    drive_roots: &[PathBuf],
) -> Vec<Detected> {
    let mut found: Vec<Detected> = Vec::new();
    let mut add = |service: Service, path: PathBuf| {
        if path.is_dir() && !found.iter().any(|d| d.path == path) {
            found.push(Detected { service, path });
        }
    };

    // Google Drive for desktop: "My Drive" in a folder of the home (older "Google Drive"
    // folder, "My Drive" stream mode), on a mounted drive (Windows), or under CloudStorage
    // (macOS).
    for name in ["Google Drive", "My Drive"] {
        let base = home.join(name);
        add(Service::GoogleDrive, base.join("My Drive"));
        add(Service::GoogleDrive, base);
    }
    for root in drive_roots {
        add(Service::GoogleDrive, root.join("My Drive"));
    }
    let storage = home.join("Library").join("CloudStorage");
    for drive in children_starting_with(&storage, "GoogleDrive") {
        add(Service::GoogleDrive, drive.join("My Drive"));
    }

    // OneDrive: personal (`OneDrive`), work or school (`OneDrive - Company`), macOS.
    for dir in children_starting_with(home, "OneDrive") {
        add(Service::OneDrive, dir);
    }
    for dir in children_starting_with(&storage, "OneDrive") {
        add(Service::OneDrive, dir);
    }

    add(Service::Dropbox, home.join("Dropbox"));
    for dir in children_starting_with(&storage, "Dropbox") {
        add(Service::Dropbox, dir);
    }

    add(Service::ICloud, home.join("Library/Mobile Documents/com~apple~CloudDocs"));
    add(Service::ICloud, home.join("iCloudDrive"));
    found
}

/// The synchronized folders of this computer.
pub fn detect() -> Vec<Detected> {
    let Some(home) = mixtape_core::layout::home_dir() else {
        return Vec::new();
    };
    // Google Drive for desktop mounts "My Drive" as a virtual drive on Windows.
    let drive_roots: Vec<PathBuf> = if cfg!(windows) {
        ('D'..='Z').map(|letter| PathBuf::from(format!("{letter}:\\"))).collect()
    } else {
        Vec::new()
    };
    detect_in(&home, &drive_roots)
}

/// File name made of letters and digits only, so a profile name never breaks a path.
fn slug(name: &str) -> String {
    let slug: String = name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(16)
        .collect::<String>()
        .to_lowercase();
    if slug.is_empty() { "profile".to_owned() } else { slug }
}

/// Where a profile's backup goes in a synchronized folder: `<folder>/Mixtape/<name>-<id>.mixtape-profile`.
pub fn backup_path(
    folder: &Path,
    archive: &Archive,
) -> PathBuf {
    folder
        .join(FOLDER)
        .join(format!("{}-{}.{EXTENSION}", slug(&archive.name), archive.sync_id))
}

/// Writes the backup of a profile into the synchronized folder, replacing the previous one
/// (also under another name: the profile may have been renamed since). Returns the file.
pub fn write(
    folder: &Path,
    archive: &Archive,
) -> Result<PathBuf, Error> {
    if archive.sync_id.is_empty() {
        return Err(Error::Invalid("the profile has no synchronization identifier".into()));
    }
    if !folder.is_dir() {
        return Err(Error::Io(format!("{} is not a folder", folder.display())));
    }
    let path = backup_path(folder, archive);
    archive.write(&path)?;
    let suffix = format!("-{}.{EXTENSION}", archive.sync_id);
    if let Some(dir) = path.parent()
        && let Ok(entries) = std::fs::read_dir(dir)
    {
        for old in entries.flatten().map(|e| e.path()) {
            let same_profile =
                old.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(&suffix));
            if same_profile && old != path {
                let _ = std::fs::remove_file(old);
            }
        }
    }
    Ok(path)
}

/// A backup found in a synchronized folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub path: PathBuf,
    pub name: String,
    pub sync_id: String,
    /// When it was made, in milliseconds since the Unix epoch.
    pub exported_at: u64,
}

/// The backups in a synchronized folder (in its `Mixtape` sub-folder, or in the folder itself
/// if it is the one that holds them), most recent first. Unreadable files are skipped.
pub fn list(folder: &Path) -> Vec<Found> {
    let mut found = Vec::new();
    for dir in [folder.join(FOLDER), folder.to_owned()] {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for path in entries.flatten().map(|e| e.path()) {
            if path.extension().and_then(|e| e.to_str()) != Some(EXTENSION) {
                continue;
            }
            if let Ok(archive) = Archive::read(&path) {
                found.push(Found {
                    path,
                    name: archive.name,
                    sync_id: archive.sync_id,
                    exported_at: archive.exported_at,
                });
            }
        }
    }
    found.sort_by(|a, b| b.exported_at.cmp(&a.exported_at).then_with(|| a.path.cmp(&b.path)));
    found.dedup_by(|a, b| a.path == b.path);
    found
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn archive(
        name: &str,
        sync_id: &str,
    ) -> Archive {
        let dirs = crate::backup::Dirs {
            config: PathBuf::from("/nonexistent/config"),
            data: PathBuf::from("/nonexistent/data"),
        };
        Archive::capture(&dirs, name, sync_id)
    }

    #[test]
    fn finds_the_common_cloud_folders() {
        let home = tempfile::tempdir().unwrap();
        for dir in [
            "Google Drive/My Drive",
            "OneDrive",
            "OneDrive - Acme",
            "Dropbox",
            "Library/CloudStorage/GoogleDrive-me@example.com/My Drive",
            "Documents",
        ] {
            std::fs::create_dir_all(home.path().join(dir)).unwrap();
        }
        let found = detect_in(home.path(), &[]);
        let of = |s: Service| found.iter().filter(|d| d.service == s).count();
        assert_eq!(of(Service::GoogleDrive), 3, "{found:?}");
        assert_eq!(of(Service::OneDrive), 2);
        assert_eq!(of(Service::Dropbox), 1);
        assert_eq!(of(Service::ICloud), 0);
        assert!(found.iter().all(|d| d.path.is_dir()));
        assert!(detect_in(&home.path().join("missing"), &[]).is_empty());
    }

    #[test]
    fn finds_a_mounted_google_drive() {
        let home = tempfile::tempdir().unwrap();
        let drive = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(drive.path().join("My Drive")).unwrap();
        let found = detect_in(home.path(), &[drive.path().to_owned()]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].service, Service::GoogleDrive);
    }

    #[test]
    fn writes_one_backup_per_profile_and_lists_it() {
        let folder = tempfile::tempdir().unwrap();
        let first = write(folder.path(), &archive("Lea", "s1")).unwrap();
        assert!(first.starts_with(folder.path().join(FOLDER)));
        write(folder.path(), &archive("Tom", "s2")).unwrap();
        // Renamed profile: the old file goes away, the other profile stays.
        let renamed = write(folder.path(), &archive("Lea K.", "s1")).unwrap();
        assert!(!first.exists());
        assert!(renamed.exists());

        let found = list(folder.path());
        assert_eq!(found.len(), 2);
        let names: Vec<_> = found.iter().map(|f| f.name.as_str()).collect();
        assert!(names.contains(&"Lea K.") && names.contains(&"Tom"));
        // Listing also works when the Mixtape folder itself is the one given.
        assert_eq!(list(&folder.path().join(FOLDER)).len(), 2);
    }

    #[test]
    fn refuses_a_missing_folder_and_skips_foreign_files() {
        let folder = tempfile::tempdir().unwrap();
        assert!(write(&folder.path().join("missing"), &archive("A", "s1")).is_err());
        assert!(write(folder.path(), &archive("A", "")).is_err());
        let dir = folder.path().join(FOLDER);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(format!("junk.{EXTENSION}")), b"not a backup").unwrap();
        std::fs::write(dir.join("notes.txt"), b"hello").unwrap();
        assert!(list(folder.path()).is_empty());
    }

    #[test]
    fn file_names_are_safe() {
        let folder = tempfile::tempdir().unwrap();
        let path = backup_path(folder.path(), &archive("../../Lea\\ \u{e9}", "s1"));
        assert_eq!(path.parent().unwrap(), folder.path().join(FOLDER));
        assert_eq!(path.file_name().unwrap().to_str().unwrap(), format!("lea-s1.{EXTENSION}"));
        assert_eq!(slug("\u{e9}\u{e9}"), "profile");
    }
}
