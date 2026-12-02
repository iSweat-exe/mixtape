//! Décodage d'un fichier WAV généré : durée, rééchantillonnage, déplacement, HTTP.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::time::Duration;

use mixtape_audio::{Decoder, SourceSpec, probe};

/// WAV PCM 16 bits, sinusoïde à 440 Hz.
fn wav_bytes(rate: u32, channels: u16, seconds: f32) -> Vec<u8> {
    let frames = (rate as f32 * seconds) as u32;
    let data_len = frames * channels as u32 * 2;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * channels as u32 * 2).to_le_bytes());
    out.extend_from_slice(&(channels * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..frames {
        let s = ((i as f32 / rate as f32) * 440.0 * std::f32::consts::TAU).sin();
        let v = (s * 0.5 * i16::MAX as f32) as i16;
        for _ in 0..channels {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out
}

fn write_wav(dir: &Path, rate: u32, channels: u16, seconds: f32) -> SourceSpec {
    let path = dir.join(format!("test-{rate}-{channels}.wav"));
    std::fs::write(&path, wav_bytes(rate, channels, seconds)).unwrap();
    SourceSpec::File(path)
}

fn decode_all(decoder: &mut Decoder) -> Vec<f32> {
    let mut out = Vec::new();
    while decoder.decode_into(&mut out).unwrap() {}
    out
}

/// Étiquette ID3v2.4 (titre, artiste) placée devant le fichier, comme pour un MP3.
///
/// Note : symphonia 0.6.1 lit les blocs LIST/INFO des WAV mais les abandonne
/// (`WavReader::try_new` ne garde que les métadonnées externes) ; on teste donc
/// le chemin ID3, celui des MP3.
fn with_id3(audio: Vec<u8>, title: &str, artist: &str) -> Vec<u8> {
    let syncsafe = |n: u32| {
        [
            (n >> 21 & 0x7F) as u8,
            (n >> 14 & 0x7F) as u8,
            (n >> 7 & 0x7F) as u8,
            (n & 0x7F) as u8,
        ]
    };
    let frame = |id: &[u8], text: &str| {
        let mut payload = vec![3u8]; // UTF-8
        payload.extend_from_slice(text.as_bytes());
        let mut out = id.to_vec();
        out.extend_from_slice(&syncsafe(payload.len() as u32));
        out.extend_from_slice(&[0, 0]);
        out.extend(payload);
        out
    };
    let mut frames = frame(b"TIT2", title);
    frames.extend(frame(b"TPE1", artist));
    let mut out = b"ID3".to_vec();
    out.extend_from_slice(&[4, 0, 0]);
    out.extend_from_slice(&syncsafe(frames.len() as u32));
    out.extend(frames);
    out.extend(audio);
    out
}

#[test]
fn probe_reads_tags() {
    let dir = tempdir();
    let path = dir.path().join("tagged.wav");
    std::fs::write(
        &path,
        with_id3(
            wav_bytes(44_100, 2, 0.2),
            "Lumière de verre",
            "Les Quais Bleus",
        ),
    )
    .unwrap();
    let info = probe(&SourceSpec::File(path)).unwrap();
    assert_eq!(info.title.as_deref(), Some("Lumière de verre"));
    assert_eq!(info.artist.as_deref(), Some("Les Quais Bleus"));
}

#[test]
fn probe_reads_duration() {
    let dir = tempdir();
    let spec = write_wav(dir.path(), 44_100, 2, 1.0);
    let info = probe(&spec).unwrap();
    let d = info.duration.expect("durée connue");
    assert!((d.as_secs_f32() - 1.0).abs() < 0.01, "{d:?}");
}

#[test]
fn same_rate_is_passthrough() {
    let dir = tempdir();
    let spec = write_wav(dir.path(), 48_000, 2, 0.5);
    let mut decoder = Decoder::open(&spec, 48_000, 2).unwrap();
    let samples = decode_all(&mut decoder);
    assert_eq!(samples.len(), 24_000 * 2);
    // Le signal n'est pas silencieux et reste dans [-1, 1].
    let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    assert!(peak > 0.4 && peak <= 1.0, "{peak}");
}

#[test]
fn resamples_44k_to_48k_and_mono_to_stereo() {
    let dir = tempdir();
    let spec = write_wav(dir.path(), 44_100, 1, 1.0);
    let mut decoder = Decoder::open(&spec, 48_000, 2).unwrap();
    let samples = decode_all(&mut decoder);
    let frames = samples.len() / 2;
    // Une seconde, à quelques blocs près (délai du rééchantillonneur).
    assert!((frames as i64 - 48_000).abs() < 2_048, "{frames} trames");
    // Mono copié sur les deux canaux.
    let mid = (samples.len() / 2) & !1;
    assert!((samples[mid] - samples[mid + 1]).abs() < 1e-6);
}

#[test]
fn seek_skips_audio() {
    let dir = tempdir();
    let spec = write_wav(dir.path(), 48_000, 2, 1.0);
    let mut decoder = Decoder::open(&spec, 48_000, 2).unwrap();
    let actual = decoder.seek(Duration::from_millis(500)).unwrap();
    assert!((actual.as_secs_f32() - 0.5).abs() < 0.02, "{actual:?}");
    let frames = decode_all(&mut decoder).len() / 2;
    assert!((frames as i64 - 24_000).abs() < 1_200, "{frames} trames");
}

#[test]
fn unsupported_file_is_an_error() {
    let dir = tempdir();
    let path = dir.path().join("pas-audio.wav");
    std::fs::write(&path, b"ceci n'est pas un fichier audio").unwrap();
    assert!(Decoder::open(&SourceSpec::File(path), 48_000, 2).is_err());
    let missing = SourceSpec::File(dir.path().join("absent.mp3"));
    assert!(probe(&missing).is_err());
}

#[test]
fn http_stream_decodes() {
    let body = wav_bytes(48_000, 2, 0.5);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut conn, _) = listener.accept().unwrap();
        let mut request = [0u8; 1024];
        let _ = conn.read(&mut request);
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: audio/wav\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        conn.write_all(header.as_bytes()).unwrap();
        conn.write_all(&body).unwrap();
    });
    let spec = SourceSpec::Http {
        url: format!("http://{addr}/piste.wav"),
        headers: vec![("User-Agent".into(), "mixtape-test".into())],
    };
    let mut decoder = Decoder::open(&spec, 48_000, 2).unwrap();
    let samples = decode_all(&mut decoder);
    assert_eq!(samples.len(), 24_000 * 2);
    server.join().unwrap();
}

#[test]
fn hls_stream_concatenates_segments() {
    // Un WAV coupé en deux segments, servi par une liste HLS.
    let body = wav_bytes(48_000, 2, 0.5);
    let (a, b) = body.split_at(body.len() / 2);
    let (a, b) = (a.to_vec(), b.to_vec());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        for _ in 0..3 {
            let (mut conn, _) = listener.accept().unwrap();
            let mut request = [0u8; 2048];
            let n = conn.read(&mut request).unwrap();
            let line = String::from_utf8_lossy(&request[..n])
                .lines()
                .next()
                .unwrap_or("")
                .to_owned();
            let payload: Vec<u8> = if line.contains("list.m3u8") {
                b"#EXTM3U
#EXT-X-TARGETDURATION:1
#EXTINF:0.25,
seg0.wav
#EXTINF:0.25,
seg1.wav
#EXT-X-ENDLIST
"
                .to_vec()
            } else if line.contains("seg0") {
                a.clone()
            } else {
                b.clone()
            };
            let header = format!(
                "HTTP/1.1 200 OK
Content-Length: {}
Connection: close

",
                payload.len()
            );
            conn.write_all(header.as_bytes()).unwrap();
            conn.write_all(&payload).unwrap();
        }
    });
    let spec = SourceSpec::Hls {
        url: format!("http://{addr}/piste/list.m3u8"),
        headers: Vec::new(),
        container: Some("wav".into()),
    };
    let mut decoder = Decoder::open(&spec, 48_000, 2).unwrap();
    // Le premier segment ne dit pas la durée du flux entier : on ne la devine pas.
    assert_eq!(decoder.info().duration, None);
    let samples = decode_all(&mut decoder);
    assert_eq!(samples.len(), 24_000 * 2);
    server.join().unwrap();
}

/// Régression : revenir en arrière dans un flux HLS (SoundCloud) était refusé,
/// la source sans longueur annoncée se disant non repositionnable.
#[test]
fn hls_stream_seeks_back_once_downloaded() {
    let body = wav_bytes(48_000, 2, 0.5);
    let (a, b) = body.split_at(body.len() / 2);
    let (a, b) = (a.to_vec(), b.to_vec());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        for _ in 0..3 {
            let (mut conn, _) = listener.accept().unwrap();
            let mut request = [0u8; 2048];
            let n = conn.read(&mut request).unwrap();
            let line = String::from_utf8_lossy(&request[..n])
                .lines()
                .next()
                .unwrap_or("")
                .to_owned();
            let payload: Vec<u8> = if line.contains("list.m3u8") {
                b"#EXTM3U\n#EXTINF:0.25,\nseg0.wav\n#EXTINF:0.25,\nseg1.wav\n#EXT-X-ENDLIST\n"
                    .to_vec()
            } else if line.contains("seg0") {
                a.clone()
            } else {
                b.clone()
            };
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                payload.len()
            );
            conn.write_all(header.as_bytes()).unwrap();
            conn.write_all(&payload).unwrap();
        }
    });
    let spec = SourceSpec::Hls {
        url: format!("http://{addr}/piste/list.m3u8"),
        headers: Vec::new(),
        container: Some("wav".into()),
    };
    let mut decoder = Decoder::open(&spec, 48_000, 2).unwrap();
    // Tout lu : le téléchargement est terminé.
    let _ = decode_all(&mut decoder);
    server.join().unwrap();
    let reached = decoder
        .seek(Duration::from_millis(100))
        .expect("retour en arrière permis une fois le flux reçu");
    assert!(reached <= Duration::from_millis(110));
    let rest = decode_all(&mut decoder);
    // Reste ≈ 0,4 s de son stéréo à 48 kHz.
    assert!(rest.len() > 30_000, "relecture après le saut : {}", rest.len());
}

/// Dossier temporaire minimal (évite une dépendance pour quelques tests).
struct TempDir(std::path::PathBuf);

impl TempDir {
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn tempdir() -> TempDir {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "mixtape-audio-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    TempDir(dir)
}
