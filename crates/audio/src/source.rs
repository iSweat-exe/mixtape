//! Sources audio : fichier local ou flux HTTP(S).
//!
//! Le flux HTTP est téléchargé en mémoire par un thread d'arrière-plan pendant la
//! lecture. Rien n'est écrit sur disque : on ne garde pas de copie durable de l'audio.

use std::io::{self, Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::{Arc, Condvar, Mutex};
use std::thread;

use symphonia::core::io::MediaSource;

use crate::Error;

/// D'où vient l'audio d'une piste.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceSpec {
    File(PathBuf),
    Http {
        url: String,
        headers: Vec<(String, String)>,
    },
}

impl SourceSpec {
    /// Extension probable, pour aider la détection du format.
    pub(crate) fn extension_hint(&self) -> Option<String> {
        let path = match self {
            SourceSpec::File(p) => p.to_string_lossy().into_owned(),
            SourceSpec::Http { url, .. } => url.split(['?', '#']).next().unwrap_or("").to_owned(),
        };
        let ext = path.rsplit_once('.')?.1;
        (ext.len() <= 5 && !ext.contains('/')).then(|| ext.to_ascii_lowercase())
    }

    pub(crate) fn open(&self) -> Result<Box<dyn MediaSource>, Error> {
        match self {
            SourceSpec::File(path) => {
                let file = std::fs::File::open(path)
                    .map_err(|e| Error::Open(format!("{}: {e}", path.display())))?;
                Ok(Box::new(file))
            }
            SourceSpec::Http { url, headers } => Ok(Box::new(HttpSource::start(url, headers)?)),
        }
    }
}

#[derive(Default)]
struct Download {
    data: Vec<u8>,
    done: bool,
    error: Option<String>,
}

/// Flux HTTP lisible et repositionnable dans la partie déjà reçue. Une lecture
/// au-delà attend que le téléchargement l'atteigne.
pub(crate) struct HttpSource {
    shared: Arc<(Mutex<Download>, Condvar)>,
    len: Option<u64>,
    pos: u64,
}

impl HttpSource {
    pub(crate) fn start(url: &str, headers: &[(String, String)]) -> Result<Self, Error> {
        let mut request = ureq::get(url);
        for (k, v) in headers {
            request = request.header(k.as_str(), v.as_str());
        }
        let response = request
            .call()
            .map_err(|e| Error::Open(format!("{url}: {e}")))?;
        let len = response.body().content_length();
        let mut reader = response
            .into_body()
            .into_with_config()
            .limit(u64::MAX)
            .reader();

        let shared = Arc::new((Mutex::new(Download::default()), Condvar::new()));
        let writer = Arc::clone(&shared);
        thread::Builder::new()
            .name("mixtape-http".into())
            .spawn(move || {
                let mut chunk = vec![0u8; 64 * 1024];
                loop {
                    let result = reader.read(&mut chunk);
                    let (lock, cvar) = &*writer;
                    let mut dl = lock.lock().unwrap_or_else(|e| e.into_inner());
                    match result {
                        Ok(0) => dl.done = true,
                        Ok(n) => dl.data.extend_from_slice(&chunk[..n]),
                        Err(e) => {
                            dl.error = Some(e.to_string());
                            dl.done = true;
                        }
                    }
                    let finished = dl.done;
                    drop(dl);
                    cvar.notify_all();
                    // Plus personne ne lit : on arrête le téléchargement.
                    if finished || Arc::strong_count(&writer) == 1 {
                        break;
                    }
                }
            })
            .map_err(|e| Error::Open(e.to_string()))?;

        Ok(Self {
            shared,
            len,
            pos: 0,
        })
    }
}

impl Read for HttpSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let (lock, cvar) = &*self.shared;
        let mut dl = lock.lock().unwrap_or_else(|e| e.into_inner());
        let pos = self.pos as usize;
        while dl.data.len() <= pos && !dl.done {
            dl = cvar.wait(dl).unwrap_or_else(|e| e.into_inner());
        }
        if dl.data.len() <= pos {
            return match &dl.error {
                Some(e) => Err(io::Error::other(e.clone())),
                None => Ok(0),
            };
        }
        let n = buf.len().min(dl.data.len() - pos);
        buf[..n].copy_from_slice(&dl.data[pos..pos + n]);
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for HttpSource {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let target = match to {
            SeekFrom::Start(p) => p as i128,
            SeekFrom::Current(d) => self.pos as i128 + d as i128,
            SeekFrom::End(d) => {
                let len = match self.len {
                    Some(len) => len,
                    None => {
                        // Longueur inconnue : on attend la fin du téléchargement.
                        let (lock, cvar) = &*self.shared;
                        let mut dl = lock.lock().unwrap_or_else(|e| e.into_inner());
                        while !dl.done {
                            dl = cvar.wait(dl).unwrap_or_else(|e| e.into_inner());
                        }
                        dl.data.len() as u64
                    }
                };
                len as i128 + d as i128
            }
        };
        if target < 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "position négative",
            ));
        }
        self.pos = target as u64;
        Ok(self.pos)
    }
}

impl MediaSource for HttpSource {
    fn is_seekable(&self) -> bool {
        self.len.is_some()
    }

    fn byte_len(&self) -> Option<u64> {
        self.len
    }
}
