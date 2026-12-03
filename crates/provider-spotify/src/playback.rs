//! Playback via librespot.
//!
//! librespot connects to Spotify's access point, fetches the track's audio file (usually
//! Ogg Vorbis) and decrypts it on the fly. Mixtape's engine then decodes it like an
//! ordinary file: pause, seeking and the queue work as they do for the other services.
//!
//! librespot's connection is separate from the Web API's: OAuth with librespot's client,
//! then reusable credentials kept in the keychain.

use std::io::{self, Read, Seek, SeekFrom};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use librespot_audio::{AudioDecrypt, AudioFile};
use librespot_core::authentication::Credentials;
use librespot_core::error::ErrorKind;
use librespot_core::{Session, SessionConfig, SpotifyId, SpotifyUri};
use librespot_metadata::audio::{AudioFileFormat, AudioItem};
use librespot_protocol::authentication::AuthenticationType;
use mixtape_provider::{Error, ReadSeek, Result};
use tokio::runtime::Runtime;

use crate::oauth;

/// librespot's OAuth client (the desktop "Spotify Connect" one) and the redirect
/// address it accepts.
const CLIENT_ID: &str = "65b708073fc0480ea92a077233ca87bd";
const REDIRECT_PORT: u16 = 8898;
const REDIRECT_PATH: &str = "/login";
const SCOPES: &[&str] = &["streaming"];
/// Spotify's Ogg files start with a custom header (normalization gain): the actual
/// Ogg stream starts at this byte.
const SPOTIFY_OGG_HEADER_END: u64 = 0xa7;
/// Time given to the server to send the account type after sign-in.
const ACCOUNT_TYPE_WAIT: Duration = Duration::from_secs(5);

/// Reusable librespot credentials (JSON), to keep in the keychain.
#[derive(Clone, PartialEq, Eq)]
pub struct PlaybackCredentials(pub String);

impl std::fmt::Debug for PlaybackCredentials {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.write_str("PlaybackCredentials(..)")
    }
}

impl PlaybackCredentials {
    fn parse(&self) -> Option<Credentials> {
        serde_json::from_str(&self.0).ok()
    }
}

/// Stream the engine can decode: decrypted file, without the Spotify header.
pub struct Stream {
    pub reader: Box<dyn ReadSeek>,
    pub len: u64,
    /// Format extension (`ogg`, `mp3`), used for detection.
    pub container: &'static str,
}

impl std::fmt::Debug for Stream {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Stream")
            .field("len", &self.len)
            .field("container", &self.container)
            .finish_non_exhaustive()
    }
}

pub(crate) fn runtime() -> Result<Arc<Runtime>> {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_name("mixtape-provider-spotify")
        .enable_all()
        .build()
        .map(Arc::new)
        .map_err(|e| Error::Other(format!("Spotify: {e}")))
}

fn map_err(e: librespot_core::Error) -> Error {
    let text = e.to_string();
    if text.to_ascii_lowercase().contains("premium") {
        return Error::PremiumRequired;
    }
    match e.kind {
        ErrorKind::Unauthenticated => Error::NotAuthenticated,
        ErrorKind::PermissionDenied => Error::PremiumRequired,
        ErrorKind::NotFound => Error::NotFound(text),
        _ => Error::Network(format!("Spotify: {text}")),
    }
}

async fn connect(credentials: Credentials) -> Result<Session> {
    let session = Session::new(SessionConfig::default(), None);
    session.connect(credentials, false).await.map_err(map_err)?;
    Ok(session)
}

/// Account type announced by the server (`premium`, `free`...), if it arrives in time.
async fn account_type(session: &Session) -> Option<String> {
    let deadline = tokio::time::Instant::now() + ACCOUNT_TYPE_WAIT;
    loop {
        if let Some(t) = session.get_user_attribute("type") {
            return Some(t);
        }
        if tokio::time::Instant::now() >= deadline {
            return None;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// Result of librespot's sign-in.
#[derive(Debug, Clone)]
pub struct PlaybackLogin {
    pub credentials: PlaybackCredentials,
    /// `Some(false)`: free account, playback refused by Spotify.
    pub premium: Option<bool>,
}

/// librespot sign-in: browser consent, then reusable credentials. Blocking.
pub(crate) fn login(
    rt: &Runtime,
    cancel: &AtomicBool,
) -> Result<PlaybackLogin> {
    let client = oauth::Client {
        client_id: CLIENT_ID,
        port: REDIRECT_PORT,
        path: REDIRECT_PATH,
    };
    let token = oauth::authorize(&client, SCOPES, cancel)?;
    rt.block_on(async {
        let session = connect(Credentials::with_access_token(token.access)).await?;
        let premium = account_type(&session).await.map(|t| t == "premium");
        let credentials = Credentials {
            username: Some(session.username()),
            auth_type: AuthenticationType::AUTHENTICATION_STORED_SPOTIFY_CREDENTIALS,
            auth_data: session.auth_data(),
        };
        session.shutdown();
        let json = serde_json::to_string(&credentials)
            .map_err(|e| Error::Other(format!("Spotify credentials: {e}")))?;
        Ok(PlaybackLogin { credentials: PlaybackCredentials(json), premium })
    })
}

/// librespot session opened on demand, and reopened if it drops.
pub(crate) struct Streamer {
    rt: Arc<Runtime>,
    credentials: Credentials,
    session: Mutex<Option<Session>>,
}

impl std::fmt::Debug for Streamer {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Streamer").finish_non_exhaustive()
    }
}

impl Streamer {
    pub fn new(
        rt: Arc<Runtime>,
        credentials: &PlaybackCredentials,
    ) -> Option<Self> {
        Some(Self {
            rt,
            credentials: credentials.parse()?,
            session: Mutex::new(None),
        })
    }

    async fn session(&self) -> Result<Session> {
        {
            let guard = self.session.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(s) = guard.as_ref().filter(|s| !s.is_invalid()) {
                return Ok(s.clone());
            }
        }
        let session = connect(self.credentials.clone()).await?;
        *self.session.lock().unwrap_or_else(|e| e.into_inner()) = Some(session.clone());
        Ok(session)
    }

    /// Opens the session right away (faster first track). Blocking.
    pub fn warm_up(&self) -> Result<Option<bool>> {
        self.rt.block_on(async {
            let session = self.session().await?;
            Ok(account_type(&session).await.map(|t| t == "premium"))
        })
    }

    /// Opens a track's audio file. Blocking.
    pub fn open(
        &self,
        track_id: &str,
    ) -> Result<Stream> {
        let rt = self.rt.clone();
        self.rt.block_on(async {
            let session = self.session().await?;
            if session.get_user_attribute("type").is_some_and(|t| t != "premium") {
                return Err(Error::PremiumRequired);
            }
            let id = SpotifyId::from_base62(track_id)
                .map_err(|_| Error::NotFound(format!("spotify:track:{track_id}")))?;
            let item =
                AudioItem::get_file(&session, SpotifyUri::Track { id }).await.map_err(map_err)?;
            let item = available(&session, item).await?;
            let (format, file_id) = FORMATS
                .iter()
                .find_map(|f| item.files.get(f).map(|id| (*f, *id)))
                .ok_or_else(|| Error::Other("no playable audio format for this track".into()))?;
            let (kbytes_per_second, container, offset) = format_info(format);
            let file = AudioFile::open(&session, file_id, kbytes_per_second * 1024)
                .await
                .map_err(map_err)?;
            let file_len = file.get_stream_loader_controller().map_err(map_err)?.len() as u64;
            let track_id = SpotifyId::try_from(&item.track_id).map_err(map_err)?;
            // Some files are unencrypted: without a key, read them as they are.
            let key = session.audio_key().request(track_id, file_id).await.ok();
            let reader = Subfile::new(AudioDecrypt::new(key, file), offset, file_len, session, rt)
                .map_err(|e| Error::Network(format!("Spotify: {e}")))?;
            Ok(Stream {
                len: file_len.saturating_sub(offset),
                reader: Box::new(reader),
                container,
            })
        })
    }
}

/// Accepted formats, best first (Ogg Vorbis first).
const FORMATS: &[AudioFileFormat] = &[
    AudioFileFormat::OGG_VORBIS_320,
    AudioFileFormat::OGG_VORBIS_160,
    AudioFileFormat::MP3_320,
    AudioFileFormat::MP3_256,
    AudioFileFormat::MP3_160,
    AudioFileFormat::OGG_VORBIS_96,
    AudioFileFormat::MP3_96,
];

/// Bitrate (KB/s), extension, and start of the audio stream in the file.
fn format_info(format: AudioFileFormat) -> (usize, &'static str, u64) {
    match format {
        AudioFileFormat::OGG_VORBIS_320 => (40, "ogg", SPOTIFY_OGG_HEADER_END),
        AudioFileFormat::OGG_VORBIS_160 => (20, "ogg", SPOTIFY_OGG_HEADER_END),
        AudioFileFormat::OGG_VORBIS_96 => (12, "ogg", SPOTIFY_OGG_HEADER_END),
        AudioFileFormat::MP3_320 => (40, "mp3", 0),
        AudioFileFormat::MP3_256 => (32, "mp3", 0),
        AudioFileFormat::MP3_160 => (20, "mp3", 0),
        _ => (12, "mp3", 0),
    }
}

/// Playable track, or its replacement (same title reissued, another country...).
async fn available(
    session: &Session,
    item: AudioItem,
) -> Result<AudioItem> {
    if let Err(e) = &item.availability {
        return Err(Error::NotFound(format!("track unavailable: {e}")));
    }
    if !item.files.is_empty() {
        return Ok(item);
    }
    for alt in item.alternatives.map(|a| a.0).unwrap_or_default() {
        if let Ok(alt) = AudioItem::get_file(session, alt).await
            && alt.availability.is_ok()
            && !alt.files.is_empty()
        {
            return Ok(alt);
        }
    }
    Err(Error::NotFound("track unavailable in this country".into()))
}

/// Window `[offset, len)` of a stream, seen as a stream starting at 0. Keeps the session
/// and the runtime alive while the engine reads.
struct Subfile<T> {
    inner: T,
    offset: u64,
    len: u64,
    _session: Session,
    _rt: Arc<Runtime>,
}

impl<T: Read + Seek> Subfile<T> {
    fn new(
        mut inner: T,
        offset: u64,
        len: u64,
        session: Session,
        rt: Arc<Runtime>,
    ) -> io::Result<Self> {
        inner.seek(SeekFrom::Start(offset))?;
        Ok(Self { inner, offset, len, _session: session, _rt: rt })
    }
}

impl<T: Read> Read for Subfile<T> {
    fn read(
        &mut self,
        buf: &mut [u8],
    ) -> io::Result<usize> {
        self.inner.read(buf)
    }
}

impl<T: Seek> Seek for Subfile<T> {
    fn seek(
        &mut self,
        pos: SeekFrom,
    ) -> io::Result<u64> {
        let target = match pos {
            SeekFrom::Start(p) => SeekFrom::Start(p + self.offset),
            SeekFrom::End(d) => SeekFrom::Start(
                self.len
                    .checked_add_signed(d)
                    .filter(|&p| p >= self.offset)
                    .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?,
            ),
            SeekFrom::Current(d) => SeekFrom::Current(d),
        };
        let absolute = self.inner.seek(target)?;
        Ok(absolute.saturating_sub(self.offset))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn subfile_hides_the_header() {
        let data: Vec<u8> = (0..=255).collect();
        let len = data.len() as u64;
        let rt = runtime().unwrap();
        let session = rt.block_on(async { Session::new(SessionConfig::default(), None) });
        let mut f = Subfile::new(Cursor::new(data), 0xa7, len, session, rt).unwrap();
        let mut b = [0u8; 2];
        f.read_exact(&mut b).unwrap();
        assert_eq!(b, [0xa7, 0xa8]);
        assert_eq!(f.seek(SeekFrom::Start(0)).unwrap(), 0);
        assert_eq!(f.seek(SeekFrom::End(0)).unwrap(), len - 0xa7);
        assert_eq!(f.seek(SeekFrom::Current(-1)).unwrap(), len - 0xa7 - 1);
        f.read_exact(&mut b[..1]).unwrap();
        assert_eq!(b[0], 255);
        assert!(f.seek(SeekFrom::End(-(len as i64))).is_err(), "before the start");
    }

    #[test]
    fn credentials_round_trip() {
        let c = Credentials {
            username: Some("ana".into()),
            auth_type: AuthenticationType::AUTHENTICATION_STORED_SPOTIFY_CREDENTIALS,
            auth_data: vec![1, 2, 3, 250],
        };
        let p = PlaybackCredentials(serde_json::to_string(&c).unwrap());
        assert_eq!(p.parse(), Some(c));
        assert!(!format!("{p:?}").contains("ana"), "nothing sensitive in Debug");
    }
}
