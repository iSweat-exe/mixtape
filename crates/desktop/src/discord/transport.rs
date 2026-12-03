//! Path to the Discord client: a named pipe on Windows, a Unix socket elsewhere.
//! Discord opens `discord-ipc-0` to `discord-ipc-9`; we take the first one that answers.

use std::io;

/// Number of pipes Discord may open (one instance per number).
const SLOTS: u8 = 10;

#[cfg(windows)]
pub type Conn = std::fs::File;

#[cfg(windows)]
pub fn connect() -> io::Result<Conn> {
    let mut last = io::Error::new(io::ErrorKind::NotFound, "Discord is not running");
    for slot in 0..SLOTS {
        let path = format!(r"\\.\pipe\discord-ipc-{slot}");
        match std::fs::OpenOptions::new().read(true).write(true).open(path) {
            Ok(pipe) => return Ok(pipe),
            Err(e) => last = e,
        }
    }
    Err(last)
}

#[cfg(unix)]
pub type Conn = std::os::unix::net::UnixStream;

#[cfg(unix)]
pub fn connect() -> io::Result<Conn> {
    use std::path::PathBuf;
    use std::time::Duration;

    // Directories where Discord creates its socket: native, Snap and Flatpak.
    let mut bases: Vec<PathBuf> = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .iter()
        .filter_map(|var| std::env::var_os(var).map(PathBuf::from))
        .collect();
    bases.push("/tmp".into());
    let mut last = io::Error::new(io::ErrorKind::NotFound, "Discord is not running");
    for base in &bases {
        for sub in ["", "snap.discord", "app/com.discordapp.Discord"] {
            for slot in 0..SLOTS {
                let path = base.join(sub).join(format!("discord-ipc-{slot}"));
                match std::os::unix::net::UnixStream::connect(&path) {
                    Ok(stream) => {
                        // A Discord that stops responding must not block the thread forever.
                        let timeout = Some(Duration::from_secs(10));
                        stream.set_read_timeout(timeout)?;
                        stream.set_write_timeout(timeout)?;
                        return Ok(stream);
                    }
                    Err(e) => last = e,
                }
            }
        }
    }
    Err(last)
}

#[cfg(not(any(windows, unix)))]
pub type Conn = std::io::Cursor<Vec<u8>>;

#[cfg(not(any(windows, unix)))]
pub fn connect() -> io::Result<Conn> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "Discord RPC is unavailable on this platform"))
}
