//! Installation engine: pure, no GPUI. It runs in a thread and reports through [`Event`]s;
//! the UI only displays them.
//!
//! Guarantees:
//! - nothing is written until the folder has proven it is writable;
//! - a failure or cancellation undoes everything (files, created folders, registry);
//! - uninstallation only removes the files listed in the manifest.

mod install;
mod system;
mod uninstall;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

pub use install::{InstallJob, install, installed_size};
pub use system::{Integration, NoIntegration, Registration, SystemIntegration};
pub use uninstall::{Layout, UninstallJob, find_layout, uninstall};

/// Name of the manifest written in the installation folder.
pub const MANIFEST: &str = "install.manifest";
/// Copy of the installer without payload, which serves as the uninstaller.
pub const UNINSTALLER: &str = "uninstall.exe";
pub use mixtape_core::layout::APP_EXE;

/// Installation steps (their labels are translated by the UI: `task-install-0` to
/// `task-install-4`).
pub const INSTALL_TASK_COUNT: usize = 5;
/// Uninstallation steps (`task-uninstall-0` to `task-uninstall-3`).
pub const UNINSTALL_TASK_COUNT: usize = 4;

/// Services the user ticked (the choice is recorded in the manifest).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Services {
    pub spotify: bool,
    pub ytmusic: bool,
    pub soundcloud: bool,
}

impl Default for Services {
    fn default() -> Self {
        Self { spotify: true, ytmusic: true, soundcloud: true }
    }
}

/// User's choices for an installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    pub dir: PathBuf,
    pub desktop_shortcut: bool,
    pub start_menu_shortcut: bool,
    pub autostart: bool,
    pub protocol: bool,
    pub services: Services,
}

impl Options {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            desktop_shortcut: true,
            start_menu_shortcut: true,
            autostart: false,
            protocol: true,
            services: Services::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskState {
    Todo,
    Active,
    Done,
}

/// Nature of a failure: the UI builds the message from it in the chosen language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureKind {
    /// Folder write-protected.
    AccessDenied,
    /// The folder cannot be created (a file on the path, refused name…).
    BadFolder,
    /// A file is in use (mixtape is open).
    InUse,
    DiskFull,
    /// Payload unsigned, altered or signed by another key.
    Signature,
    /// Payload unreadable or corrupted.
    Payload,
    /// Registry write impossible.
    Registry,
    /// Uninstallation of a folder that is not a mixtape installation.
    NotInstalled,
    Other,
}

impl FailureKind {
    /// Code to give to support.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Payload => "INS-0001",
            Self::Signature => "INS-0002",
            Self::DiskFull => "INS-0003",
            Self::InUse => "INS-0004",
            Self::AccessDenied => "INS-0005",
            Self::Registry => "INS-0006",
            Self::BadFolder => "INS-0007",
            Self::NotInstalled => "INS-0010",
            Self::Other => "INS-0099",
        }
    }

    /// Suffix of the translation keys (`error-message-<key>`, `error-detail-<key>`).
    pub const fn key(self) -> &'static str {
        match self {
            Self::AccessDenied => "access-denied",
            Self::InUse => "in-use",
            Self::DiskFull => "disk-full",
            Self::Signature => "signature",
            Self::Payload => "payload",
            Self::Registry => "registry",
            Self::BadFolder => "bad-folder",
            Self::NotInstalled => "not-installed",
            Self::Other => "other",
        }
    }

    /// The folder is at fault: "Change folder" is then relevant.
    pub const fn folder_related(self) -> bool {
        matches!(self, Self::AccessDenied | Self::DiskFull | Self::BadFolder)
    }
}

/// Failure presented to the user: a kind, the object concerned and the technical detail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub kind: FailureKind,
    /// Folder or file concerned.
    pub path: String,
    /// Technical message of the original error (not translated).
    pub detail: String,
}

impl Failure {
    pub fn new(
        kind: FailureKind,
        path: impl AsRef<Path>,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            path: path.as_ref().display().to_string(),
            detail: detail.into(),
        }
    }

    pub const fn code(&self) -> &'static str {
        self.kind.code()
    }

    /// Classifies an input/output error that occurred on `path`.
    pub fn from_io(
        error: &io::Error,
        path: &Path,
    ) -> Self {
        // 32/33: sharing violation (file opened by mixtape); 112: disk full.
        let raw = error.raw_os_error();
        let kind = if error.kind() == io::ErrorKind::PermissionDenied || raw == Some(5) {
            FailureKind::AccessDenied
        } else if matches!(raw, Some(32 | 33)) {
            FailureKind::InUse
        } else if raw == Some(112) || error.kind() == io::ErrorKind::StorageFull {
            FailureKind::DiskFull
        } else if matches!(raw, Some(3 | 123 | 183 | 267))
            || matches!(
                error.kind(),
                io::ErrorKind::AlreadyExists
                    | io::ErrorKind::NotADirectory
                    | io::ErrorKind::InvalidInput
            )
        {
            // 3: path not found; 123 and 267: refused name; 183: already exists.
            FailureKind::BadFolder
        } else {
            FailureKind::Other
        };
        Self::new(kind, path, error.to_string())
    }

    /// Text to copy to the clipboard ("Copy report").
    pub fn report(
        &self,
        version: &str,
    ) -> String {
        format!(
            "mixtape {version}\ncode {}\n{}: {}\n{}",
            self.code(),
            self.kind.key(),
            self.path,
            self.detail
        )
    }
}

/// End of a job.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Done,
    Cancelled,
    Failed(Failure),
}

/// What the engine tells the UI.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Task(usize, TaskState),
    /// Overall progress, from 0 to 1.
    Progress(f32),
    /// Log line ("Show details").
    Log(String),
    Finished(Outcome),
}

/// Cancellation flag shared with the UI.
#[derive(Debug, Default)]
pub struct Cancel(AtomicBool);

impl Cancel {
    pub fn request(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_requested(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Interruption of a step: cancellation requested, or failure.
#[derive(Debug)]
enum Stop {
    Cancelled,
    Failed(Failure),
}

impl From<Failure> for Stop {
    fn from(f: Failure) -> Self {
        Self::Failed(f)
    }
}

type Step<T = ()> = Result<T, Stop>;

/// Checks the folder before any write: we can create a file in it. Returns the folders
/// created for the occasion, which the caller must remove if it gives up.
fn probe_directory(dir: &Path) -> Result<Vec<PathBuf>, Failure> {
    let created = create_dir_tracked(dir).map_err(|e| Failure::from_io(&e, dir))?;
    let probe = dir.join(".mixtape-write-test");
    let result = std::fs::File::create(&probe).map(|_| ());
    let _ = std::fs::remove_file(&probe);
    match result {
        Ok(()) => Ok(created),
        Err(e) => {
            remove_created(&created);
            Err(Failure::from_io(&e, dir))
        }
    }
}

/// `create_dir_all` that returns the root of what it created (empty if everything existed).
fn create_dir_tracked(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let root = dir.ancestors().take_while(|a| !a.exists()).last().map(Path::to_path_buf);
    std::fs::create_dir_all(dir)?;
    Ok(root.into_iter().collect())
}

/// Removes the folders we created (entirely ours, hence recursively).
fn remove_created(roots: &[PathBuf]) {
    for root in roots {
        let _ = std::fs::remove_dir_all(root);
    }
}

/// Reads an installation's manifest: `(key, value)` per line.
fn read_manifest(dir: &Path) -> Option<Vec<(String, String)>> {
    let text = std::fs::read_to_string(dir.join(MANIFEST)).ok()?;
    Some(
        text.lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn io_errors_are_classified() {
        let path = Path::new(r"C:\Program Files\mixtape");
        let kind = |e: io::Error| Failure::from_io(&e, path).kind;
        assert_eq!(
            kind(io::Error::from(io::ErrorKind::PermissionDenied)),
            FailureKind::AccessDenied
        );
        assert_eq!(kind(io::Error::from_raw_os_error(5)), FailureKind::AccessDenied);
        assert_eq!(kind(io::Error::from_raw_os_error(32)), FailureKind::InUse);
        assert_eq!(kind(io::Error::from_raw_os_error(33)), FailureKind::InUse);
        assert_eq!(kind(io::Error::from_raw_os_error(112)), FailureKind::DiskFull);
        assert_eq!(kind(io::Error::from(io::ErrorKind::StorageFull)), FailureKind::DiskFull);
        assert_eq!(kind(io::Error::from_raw_os_error(183)), FailureKind::BadFolder);
        assert_eq!(kind(io::Error::from_raw_os_error(123)), FailureKind::BadFolder);
        assert_eq!(kind(io::Error::from(io::ErrorKind::NotADirectory)), FailureKind::BadFolder);
        assert_eq!(kind(io::Error::from(io::ErrorKind::UnexpectedEof)), FailureKind::Other);
    }

    #[test]
    fn every_kind_has_a_unique_code_and_key() {
        let kinds = [
            FailureKind::AccessDenied,
            FailureKind::InUse,
            FailureKind::DiskFull,
            FailureKind::Signature,
            FailureKind::Payload,
            FailureKind::Registry,
            FailureKind::BadFolder,
            FailureKind::NotInstalled,
            FailureKind::Other,
        ];
        let codes: std::collections::BTreeSet<_> = kinds.iter().map(|k| k.code()).collect();
        let keys: std::collections::BTreeSet<_> = kinds.iter().map(|k| k.key()).collect();
        assert_eq!(codes.len(), kinds.len());
        assert_eq!(keys.len(), kinds.len());
        assert!(codes.iter().all(|c| c.starts_with("INS-")));
    }

    #[test]
    fn only_folder_problems_suggest_changing_folder() {
        assert!(FailureKind::AccessDenied.folder_related());
        assert!(FailureKind::DiskFull.folder_related());
        assert!(!FailureKind::InUse.folder_related());
        assert!(!FailureKind::Signature.folder_related());
    }

    #[test]
    fn the_report_carries_everything_support_needs() {
        let f = Failure::new(FailureKind::AccessDenied, r"C:\Program Files\mixtape", "os error 5");
        let report = f.report("0.4.0-beta.1");
        assert!(report.contains("0.4.0-beta.1"));
        assert!(report.contains("INS-0005"));
        assert!(report.contains(r"C:\Program Files\mixtape"));
        assert!(report.contains("os error 5"));
    }

    #[test]
    fn probing_creates_then_undoes_new_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("a").join("b");
        let created = probe_directory(&target).unwrap();
        assert_eq!(created, vec![tmp.path().join("a")]);
        assert!(target.is_dir());
        remove_created(&created);
        assert!(!tmp.path().join("a").exists());
    }

    #[test]
    fn probing_an_existing_folder_creates_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(probe_directory(tmp.path()).unwrap().is_empty());
        assert!(!tmp.path().join(".mixtape-write-test").exists());
    }
}
