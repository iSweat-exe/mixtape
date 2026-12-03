//! Chemin jusqu'au client Discord : tube nommé sous Windows, socket Unix ailleurs.
//! Discord ouvre `discord-ipc-0` à `discord-ipc-9` ; on prend le premier qui répond.

use std::io;

/// Nombre de tubes que Discord peut ouvrir (une instance par numéro).
const SLOTS: u8 = 10;

#[cfg(windows)]
pub type Conn = std::fs::File;

#[cfg(windows)]
pub fn connect() -> io::Result<Conn> {
    let mut last = io::Error::new(io::ErrorKind::NotFound, "Discord n'est pas lancé");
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

    // Dossiers où Discord pose sa socket : natif, Snap et Flatpak.
    let mut bases: Vec<PathBuf> = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .iter()
        .filter_map(|var| std::env::var_os(var).map(PathBuf::from))
        .collect();
    bases.push("/tmp".into());
    let mut last = io::Error::new(io::ErrorKind::NotFound, "Discord n'est pas lancé");
    for base in &bases {
        for sub in ["", "snap.discord", "app/com.discordapp.Discord"] {
            for slot in 0..SLOTS {
                let path = base.join(sub).join(format!("discord-ipc-{slot}"));
                match std::os::unix::net::UnixStream::connect(&path) {
                    Ok(stream) => {
                        // Un Discord qui ne répond plus ne doit pas figer le fil pour toujours.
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
    Err(io::Error::new(io::ErrorKind::Unsupported, "Discord RPC indisponible sur cette plateforme"))
}
