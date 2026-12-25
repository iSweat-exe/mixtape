//! Audio sources: local file, HTTP(S) stream or HLS stream (list of segments).
//!
//! Streams are downloaded into memory by a background thread during playback.
//! Nothing is written to disk: no durable copy of the audio is kept.

use std::io::{self, Read, Seek, SeekFrom};
use std::path::PathBuf;
#[cfg(not(target_family = "wasm"))]
use std::sync::Condvar;
use std::sync::{Arc, Mutex};
#[cfg(not(target_family = "wasm"))]
use std::thread;
#[cfg(not(target_family = "wasm"))]
use std::time::Duration;

use symphonia::core::io::MediaSource;

use crate::Error;

/// Where a track's audio comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceSpec {
    File(PathBuf),
    Http {
        url: String,
        headers: Vec<(String, String)>,
    },
    /// HLS playlist (`.m3u8`): segments are concatenated.
    /// Encrypted streams (`#EXT-X-KEY`) are not supported.
    Hls {
        url: String,
        headers: Vec<(String, String)>,
        /// Segment container extension (`mp3`, `m4a`…), for format detection.
        container: Option<String>,
    },
    /// Seekable stream already opened by a service (file decrypted on the fly).
    /// It can only be opened once.
    Media {
        media: MediaHandle,
        /// Container extension (`ogg`, `mp3`…), for format detection.
        container: Option<String>,
    },
}

pub trait ReadSeek: Read + Seek + Send {}
impl<T: Read + Seek + Send> ReadSeek for T {}

/// Stream handed to the engine. Two handles are equal if they refer to the same
/// stream.
#[derive(Clone)]
pub struct MediaHandle {
    reader: Arc<Mutex<Option<Box<dyn ReadSeek>>>>,
    len: u64,
}

impl MediaHandle {
    pub fn new(
        reader: Box<dyn ReadSeek>,
        len: u64,
    ) -> Self {
        Self { reader: Arc::new(Mutex::new(Some(reader))), len }
    }

    fn take(&self) -> Option<Box<dyn ReadSeek>> {
        self.reader.lock().unwrap_or_else(|e| e.into_inner()).take()
    }
}

impl PartialEq for MediaHandle {
    fn eq(
        &self,
        other: &Self,
    ) -> bool {
        Arc::ptr_eq(&self.reader, &other.reader)
    }
}

impl Eq for MediaHandle {}

impl std::fmt::Debug for MediaHandle {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("MediaHandle").field("len", &self.len).finish_non_exhaustive()
    }
}

/// [`MediaSource`] requires `Sync`: the stream is kept behind a lock.
struct MediaReader {
    inner: Mutex<Box<dyn ReadSeek>>,
    len: u64,
}

impl Read for MediaReader {
    fn read(
        &mut self,
        buf: &mut [u8],
    ) -> io::Result<usize> {
        self.inner.get_mut().unwrap_or_else(|e| e.into_inner()).read(buf)
    }
}

impl Seek for MediaReader {
    fn seek(
        &mut self,
        pos: SeekFrom,
    ) -> io::Result<u64> {
        self.inner.get_mut().unwrap_or_else(|e| e.into_inner()).seek(pos)
    }
}

impl MediaSource for MediaReader {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        Some(self.len)
    }
}

impl SourceSpec {
    /// Likely extension, to help format detection.
    pub(crate) fn extension_hint(&self) -> Option<String> {
        let path = match self {
            SourceSpec::File(p) => p.to_string_lossy().into_owned(),
            SourceSpec::Http { url, .. } => url.split(['?', '#']).next().unwrap_or("").to_owned(),
            SourceSpec::Hls { container, .. } | SourceSpec::Media { container, .. } => {
                return container.clone();
            }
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
            #[cfg(not(target_family = "wasm"))]
            SourceSpec::Http { url, headers } => Ok(Box::new(StreamSource::http(url, headers)?)),
            #[cfg(not(target_family = "wasm"))]
            SourceSpec::Hls { url, headers, .. } => Ok(Box::new(StreamSource::hls(url, headers)?)),
            // The browser can neither block nor open a socket: the stream must be
            // fetched beforehand (fetch), then handed over as `Media`.
            #[cfg(target_family = "wasm")]
            SourceSpec::Http { .. } | SourceSpec::Hls { .. } => Err(Error::Open(
                "network stream unavailable in the browser: provide a SourceSpec::Media".into(),
            )),
            SourceSpec::Media { media, .. } => {
                let reader =
                    media.take().ok_or_else(|| Error::Open("stream already read".into()))?;
                Ok(Box::new(MediaReader { inner: Mutex::new(reader), len: media.len }))
            }
        }
    }
}

/// HTTP client for streams: timeouts on connection, response and each read (a
/// server going silent mid-download fails with an error instead of freezing
/// playback), with no limit on the total duration of a long track.
#[cfg(not(target_family = "wasm"))]
fn agent() -> &'static ureq::Agent {
    static AGENT: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    AGENT.get_or_init(|| {
        ureq::Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_recv_response(Some(Duration::from_secs(20)))
            .timeout_per_read(Some(Duration::from_secs(30)))
            .build()
            .into()
    })
}

/// Beyond this, the download stops with an error rather than exhausting memory.
#[cfg(not(target_family = "wasm"))]
const MAX_BUFFER: usize = 1 << 30;

#[cfg(not(target_family = "wasm"))]
fn get(
    url: &str,
    headers: &[(String, String)],
) -> Result<ureq::http::Response<ureq::Body>, Error> {
    let mut request = agent().get(url);
    for (k, v) in headers {
        request = request.header(k.as_str(), v.as_str());
    }
    request.call().map_err(|e| Error::Open(format!("{url}: {e}")))
}

#[cfg(not(target_family = "wasm"))]
fn get_text(
    url: &str,
    headers: &[(String, String)],
) -> Result<String, Error> {
    get(url, headers)?
        .into_body()
        .read_to_string()
        .map_err(|e| Error::Open(format!("{url}: {e}")))
}

/// YouTube slows a request for more than this down to the speed of the music.
#[cfg(not(target_family = "wasm"))]
const PIECE: u64 = 10 * 1024 * 1024;

/// The length of a file whose address asks for all of it (`&range=0-<last byte>`, as those of
/// YouTube do), and the addresses of its pieces. `None` when it is short enough, or asked
/// for in another way.
#[cfg(not(target_family = "wasm"))]
fn pieces(url: &str) -> Option<(u64, Vec<String>)> {
    let (start, rest) = url.split_once("&range=0-")?;
    let (last, end) = rest.split_at(rest.find('&').unwrap_or(rest.len()));
    let len = last.parse::<u64>().ok()?.checked_add(1)?;
    // Longer than what is kept in memory: it would be refused later anyway.
    if len <= PIECE || len > MAX_BUFFER as u64 {
        return None;
    }
    let piece = |from: u64| {
        let to = (from + PIECE).min(len) - 1;
        format!("{start}&range={from}-{to}{end}")
    };
    Some((len, (0..len).step_by(PIECE as usize).map(piece).collect()))
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HlsPlaylist {
    /// Variants (master playlist): URLs of the segment playlists.
    pub variants: Vec<String>,
    /// Init segment (`#EXT-X-MAP`), for fragmented MP4.
    pub init: Option<String>,
    pub segments: Vec<String>,
    pub encrypted: bool,
}

impl HlsPlaylist {
    /// Parses an HLS playlist. Relative URLs are resolved against `base`.
    pub fn parse(
        text: &str,
        base: &str,
    ) -> Self {
        let mut playlist = HlsPlaylist::default();
        let mut next_is_variant = false;
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
            if let Some(rest) = line.strip_prefix("#EXT-X-MAP:") {
                playlist.init = attribute(rest, "URI").map(|u| resolve(base, &u));
            } else if let Some(rest) = line.strip_prefix("#EXT-X-KEY:") {
                if attribute(rest, "METHOD").is_some_and(|m| m != "NONE") {
                    playlist.encrypted = true;
                }
            } else if line.starts_with("#EXT-X-STREAM-INF") {
                next_is_variant = true;
            } else if !line.starts_with('#') {
                let url = resolve(base, line);
                if next_is_variant {
                    playlist.variants.push(url);
                    next_is_variant = false;
                } else {
                    playlist.segments.push(url);
                }
            }
        }
        playlist
    }
}

/// Value of a `NAME=value` or `NAME="value"` attribute of an HLS line.
fn attribute(
    attrs: &str,
    name: &str,
) -> Option<String> {
    let mut rest = attrs;
    while !rest.is_empty() {
        let (key, after) = rest.split_once('=')?;
        let (value, next) = if let Some(quoted) = after.strip_prefix('"') {
            let end = quoted.find('"')?;
            (&quoted[..end], quoted[end + 1..].trim_start_matches(','))
        } else {
            match after.split_once(',') {
                Some((v, n)) => (v, n),
                None => (after, ""),
            }
        };
        if key.trim() == name {
            return Some(value.to_owned());
        }
        rest = next;
    }
    None
}

/// Resolves a relative URL against the playlist URL.
pub(crate) fn resolve(
    base: &str,
    url: &str,
) -> String {
    if url.starts_with("http://") || url.starts_with("https://") {
        return url.to_owned();
    }
    let base = base.split(['?', '#']).next().unwrap_or(base);
    if let Some(path) = url.strip_prefix('/') {
        // Same origin (scheme + host).
        let origin_end =
            base.find("://").map(|i| i + 3).and_then(|s| base[s..].find('/').map(|p| s + p));
        let origin = origin_end.map_or(base, |e| &base[..e]);
        return format!("{origin}/{path}");
    }
    let dir = base.rsplit_once('/').map_or(base, |(d, _)| d);
    format!("{dir}/{url}")
}

#[cfg(not(target_family = "wasm"))]
#[derive(Default)]
struct Download {
    data: Vec<u8>,
    done: bool,
    error: Option<String>,
}

/// Marks the download finished. If dropped without `done` (thread panic), it
/// finishes with an error so the reader never waits forever. Holds a weak
/// reference so the reader being dropped stays detectable.
#[cfg(not(target_family = "wasm"))]
struct Finish(std::sync::Weak<(Mutex<Download>, Condvar)>);

#[cfg(not(target_family = "wasm"))]
impl Finish {
    fn done(
        &self,
        error: Option<String>,
    ) {
        let Some(shared) = self.0.upgrade() else {
            return;
        };
        let (lock, cvar) = &*shared;
        let mut dl = lock.lock().unwrap_or_else(|e| e.into_inner());
        if !dl.done {
            dl.done = true;
            dl.error = error;
        }
        drop(dl);
        cvar.notify_all();
    }
}

#[cfg(not(target_family = "wasm"))]
impl Drop for Finish {
    fn drop(&mut self) {
        self.done(Some("download interrupted".into()));
    }
}

/// Network stream, readable and seekable within the part already received. A
/// read beyond it waits until the download reaches it.
#[cfg(not(target_family = "wasm"))]
pub(crate) struct StreamSource {
    shared: Arc<(Mutex<Download>, Condvar)>,
    len: Option<u64>,
    pos: u64,
}

#[cfg(not(target_family = "wasm"))]
impl StreamSource {
    fn http(
        url: &str,
        headers: &[(String, String)],
    ) -> Result<Self, Error> {
        if let Some((len, mut pieces)) = pieces(url) {
            let first = get(&pieces.remove(0), headers)?;
            return Ok(Self::spawn(Some(len), Some(first), pieces, headers.to_vec()));
        }
        let response = get(url, headers)?;
        let len = response.body().content_length();
        Ok(Self::spawn(len, Some(response), Vec::new(), headers.to_vec()))
    }

    fn hls(
        url: &str,
        headers: &[(String, String)],
    ) -> Result<Self, Error> {
        let mut playlist = HlsPlaylist::parse(&get_text(url, headers)?, url);
        // Master playlist: use the first variant.
        if let Some(variant) = playlist.variants.first().cloned() {
            playlist = HlsPlaylist::parse(&get_text(&variant, headers)?, &variant);
        }
        if playlist.encrypted {
            return Err(Error::Unsupported("encrypted HLS stream".into()));
        }
        if playlist.segments.is_empty() {
            return Err(Error::Open("HLS playlist without segments".into()));
        }
        let urls: Vec<String> = playlist.init.into_iter().chain(playlist.segments).collect();
        Ok(Self::spawn(None, None, urls, headers.to_vec()))
    }

    /// Downloads `first` (response already open), then each URL in `urls`, in
    /// sequence, into one buffer.
    fn spawn(
        len: Option<u64>,
        first: Option<ureq::http::Response<ureq::Body>>,
        urls: Vec<String>,
        headers: Vec<(String, String)>,
    ) -> Self {
        let shared = Arc::new((Mutex::new(Download::default()), Condvar::new()));
        let writer = Arc::clone(&shared);
        let spawned = thread::Builder::new().name("mixtape-download".into()).spawn(move || {
            // Whatever happens (end, error, panic), the reader is woken up.
            let guard = Finish(Arc::downgrade(&writer));
            let finish = |error: Option<String>| guard.done(error);
            let responses = first.into_iter().map(Ok).chain(urls.iter().map(|u| get(u, &headers)));
            for response in responses {
                let response = match response {
                    Ok(r) => r,
                    Err(e) => return finish(Some(e.to_string())),
                };
                let mut reader = response.into_body().into_with_config().limit(u64::MAX).reader();
                let mut chunk = vec![0u8; 64 * 1024];
                loop {
                    // Nobody is reading anymore: stop the download.
                    if Arc::strong_count(&writer) == 1 {
                        return;
                    }
                    match reader.read(&mut chunk) {
                        Ok(0) => break,
                        Ok(n) => {
                            let (lock, cvar) = &*writer;
                            let mut dl = lock.lock().unwrap_or_else(|e| e.into_inner());
                            if dl.data.len() + n > MAX_BUFFER {
                                drop(dl);
                                return finish(Some("stream too large".into()));
                            }
                            dl.data.extend_from_slice(&chunk[..n]);
                            drop(dl);
                            cvar.notify_all();
                        }
                        Err(e) => return finish(Some(e.to_string())),
                    }
                }
            }
            finish(None);
        });
        if let Err(e) = spawned {
            Finish(Arc::downgrade(&shared)).done(Some(format!("cannot start download: {e}")));
        }
        Self { shared, len, pos: 0 }
    }
}

#[cfg(not(target_family = "wasm"))]
impl Read for StreamSource {
    fn read(
        &mut self,
        buf: &mut [u8],
    ) -> io::Result<usize> {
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

#[cfg(not(target_family = "wasm"))]
impl Seek for StreamSource {
    fn seek(
        &mut self,
        to: SeekFrom,
    ) -> io::Result<u64> {
        let target = match to {
            SeekFrom::Start(p) => p as i128,
            SeekFrom::Current(d) => self.pos as i128 + d as i128,
            SeekFrom::End(d) => {
                let len = match self.len {
                    Some(len) => len,
                    None => {
                        // Unknown length: wait for the download to finish.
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
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "negative position"));
        }
        self.pos = target as u64;
        Ok(self.pos)
    }
}

#[cfg(not(target_family = "wasm"))]
impl MediaSource for StreamSource {
    /// Known length, or download finished: everything is then in memory and the
    /// stream can seek (an HLS stream, with no announced length, becomes seekable
    /// backwards once received). While the length is unknown and the download is
    /// in progress, only forward seeking is possible, and format detection does
    /// not try to read the end of the file.
    fn is_seekable(&self) -> bool {
        self.len.is_some() || self.download_done()
    }

    fn byte_len(&self) -> Option<u64> {
        self.len.or_else(|| {
            let dl = self.shared.0.lock().unwrap_or_else(|e| e.into_inner());
            (dl.done && dl.error.is_none()).then_some(dl.data.len() as u64)
        })
    }
}

#[cfg(not(target_family = "wasm"))]
impl StreamSource {
    fn download_done(&self) -> bool {
        self.shared.0.lock().unwrap_or_else(|e| e.into_inner()).done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_without_length_seeks_once_downloaded() {
        use std::io::Write;
        use std::net::TcpListener;
        // Response without `Content-Length`, close-delimited: like an HLS stream.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = [0u8; 1024];
            let _ = socket.read(&mut request);
            socket
                .write_all(b"HTTP/1.0 200 OK\r\nContent-Type: audio/mpeg\r\n\r\n")
                .unwrap();
            socket.write_all(&[7u8; 4096]).unwrap();
        });
        let mut source =
            StreamSource::http(&format!("http://{addr}/stream"), &[]).expect("local connection");
        server.join().unwrap();
        // Wait for the download to finish.
        let mut all = Vec::new();
        source.read_to_end(&mut all).unwrap();
        assert_eq!(all.len(), 4096);
        assert!(source.is_seekable(), "everything received: seeking backwards allowed");
        assert_eq!(source.byte_len(), Some(4096));
        assert_eq!(source.seek(SeekFrom::Start(10)).unwrap(), 10);
    }

    #[test]
    fn a_running_download_without_length_is_forward_only() {
        let shared = Arc::new((Mutex::new(Download::default()), Condvar::new()));
        let source = StreamSource { shared, len: None, pos: 0 };
        assert!(!source.is_seekable());
        assert_eq!(source.byte_len(), None);
    }

    #[test]
    fn a_failed_download_wakes_the_reader() {
        // Closed port: the connection fails and the read returns an error instead of waiting.
        let mut s =
            StreamSource::spawn(None, None, vec!["http://127.0.0.1:9/x".into()], Vec::new());
        let mut buf = [0u8; 8];
        assert!(s.read(&mut buf).is_err());
    }

    #[test]
    fn a_long_file_is_asked_for_in_pieces() {
        let (len, urls) = pieces("https://g/v?a=1&range=0-20971520&n=2").unwrap();
        assert_eq!(len, 20_971_521);
        assert_eq!(
            urls,
            [
                "https://g/v?a=1&range=0-10485759&n=2",
                "https://g/v?a=1&range=10485760-20971519&n=2",
                "https://g/v?a=1&range=20971520-20971520&n=2",
            ]
        );
        for whole in ["https://g/v?a=1", "https://g/v?a=1&range=0-10485759", "g&range=0-x"] {
            assert_eq!(pieces(whole), None, "{whole}");
        }
    }

    #[test]
    fn media_opens_once() {
        let media = MediaHandle::new(Box::new(io::Cursor::new(vec![1u8, 2, 3])), 3);
        let spec = SourceSpec::Media { media: media.clone(), container: Some("ogg".into()) };
        assert_eq!(spec.extension_hint().as_deref(), Some("ogg"));
        assert_eq!(spec, spec.clone());
        let mut source = spec.open().unwrap();
        assert!(source.is_seekable());
        assert_eq!(source.byte_len(), Some(3));
        source.seek(SeekFrom::Start(2)).unwrap();
        let mut b = [0u8];
        source.read_exact(&mut b).unwrap();
        assert_eq!(b[0], 3);
        assert!(spec.open().is_err(), "a stream can only be opened once");
        assert_ne!(media, MediaHandle::new(Box::new(io::Cursor::new(Vec::new())), 0));
    }

    #[test]
    fn resolves_urls() {
        let base = "https://cdn.example.com/media/a/playlist.m3u8?sig=1";
        assert_eq!(resolve(base, "seg1.mp3"), "https://cdn.example.com/media/a/seg1.mp3");
        assert_eq!(resolve(base, "/x/seg.mp3"), "https://cdn.example.com/x/seg.mp3");
        assert_eq!(resolve(base, "https://other.net/s.mp3"), "https://other.net/s.mp3");
    }

    #[test]
    fn parses_media_playlist() {
        let text = "#EXTM3U\n#EXT-X-VERSION:6\n#EXT-X-MAP:URI=\"init.mp4\",BYTERANGE=\"800@0\"\n#EXTINF:10.0,\nseg-0.m4s\n#EXTINF:10.0,\nseg-1.m4s\n#EXT-X-ENDLIST\n";
        let p = HlsPlaylist::parse(text, "https://h.net/a/list.m3u8");
        assert_eq!(p.init.as_deref(), Some("https://h.net/a/init.mp4"));
        assert_eq!(p.segments, ["https://h.net/a/seg-0.m4s", "https://h.net/a/seg-1.m4s"]);
        assert!(!p.encrypted && p.variants.is_empty());
    }

    #[test]
    fn parses_master_and_encryption() {
        let master =
            "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=128000,CODECS=\"mp4a.40.2\"\nlow/list.m3u8\n";
        let p = HlsPlaylist::parse(master, "https://h.net/master.m3u8");
        assert_eq!(p.variants, ["https://h.net/low/list.m3u8"]);
        assert!(p.segments.is_empty());

        let enc = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"k\"\n#EXTINF:5,\na.ts\n";
        assert!(HlsPlaylist::parse(enc, "https://h.net/l.m3u8").encrypted);
        let clear = "#EXTM3U\n#EXT-X-KEY:METHOD=NONE\n#EXTINF:5,\na.ts\n";
        assert!(!HlsPlaylist::parse(clear, "https://h.net/l.m3u8").encrypted);
    }
}
