//! Flux audio d'une vidéo.
//!
//! On demande la description des flux (`player`) avec des clients d'applications
//! qui renvoient des adresses directes. visionOS d'abord : en novembre 2026, c'est
//! le seul dont googlevideo sert le fichier entier sans jeton anti-robot (même
//! choix que ytm-rs et le client `visionos` de yt-dlp). Les clients Android VR et
//! iOS restent en secours, avant `yt-dlp` (4 à 5 s par titre). On ne déchiffre aucune signature : quand
//! aucun client ne donne d'adresse directe, on passe la main à `yt-dlp`, s'il est
//! installé (secours externe facultatif, jamais embarqué).

use std::process::Command;
use std::time::Duration;

use mixtape_provider::{AudioSource, Error, Result};
use serde_json::{Value, json};

use crate::api::{Endpoints, post_json};

const VISIONOS_UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";

/// Client d'application utilisé pour la requête `player`.
#[derive(Debug, Clone, Copy)]
struct PlayerClient {
    name: &'static str,
    id: &'static str,
    version: &'static str,
    user_agent: &'static str,
    extra: fn() -> Value,
}

const CLIENTS: &[PlayerClient] = &[
    PlayerClient {
        name: "VISIONOS",
        id: "101",
        version: "1.02",
        user_agent: VISIONOS_UA,
        extra: || {
            json!({ "deviceMake": "Apple", "deviceModel": "RealityDevice17,1",
                    "userAgent": VISIONOS_UA, "osName": "visionOS", "osVersion": "26.5.23O471" })
        },
    },
    PlayerClient {
        name: "ANDROID_VR",
        id: "28",
        version: "1.65.10",
        user_agent: "com.google.android.apps.youtube.vr.oculus/1.65.10 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip",
        extra: || {
            json!({ "deviceMake": "Oculus", "deviceModel": "Quest 3", "androidSdkVersion": 32,
                    "osName": "Android", "osVersion": "12L" })
        },
    },
    PlayerClient {
        name: "IOS",
        id: "5",
        version: "20.10.4",
        user_agent: "com.google.ios.youtube/20.10.4 (iPhone16,2; U; CPU iOS 18_3_2 like Mac OS X;)",
        extra: || {
            json!({ "deviceMake": "Apple", "deviceModel": "iPhone16,2",
                    "osName": "iPhone", "osVersion": "18.3.2.22D82" })
        },
    },
];

/// Format audio retenu dans une réponse `player`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Format {
    pub itag: u64,
    pub url: String,
    pub mime: String,
    pub bitrate: u64,
}

/// Raison pour laquelle une réponse `player` n'est pas lisible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unplayable {
    /// Le service refuse (vidéo privée, limitée par l'âge, région…).
    Refused { status: String, reason: String },
    /// Lisible, mais sans adresse directe (signature à déchiffrer).
    NoDirectUrl,
}

/// Meilleur flux audio avec adresse directe. On préfère l'AAC (`audio/mp4`), que le
/// moteur décode partout, à l'Opus en WebM.
pub fn pick_format(response: &Value) -> std::result::Result<Format, Unplayable> {
    let status = response
        .pointer("/playabilityStatus/status")
        .and_then(Value::as_str)
        .unwrap_or("OK");
    if status != "OK" {
        let reason = response
            .pointer("/playabilityStatus/reason")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        return Err(Unplayable::Refused {
            status: status.to_owned(),
            reason,
        });
    }
    let formats = response
        .pointer("/streamingData/adaptiveFormats")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    formats
        .iter()
        .filter_map(|f| {
            let mime = f.get("mimeType")?.as_str()?;
            if !mime.starts_with("audio/mp4") {
                return None;
            }
            Some(Format {
                itag: f.get("itag").and_then(Value::as_u64).unwrap_or(0),
                url: f.get("url")?.as_str()?.to_owned(),
                mime: mime.to_owned(),
                bitrate: f.get("bitrate").and_then(Value::as_u64).unwrap_or(0),
            })
        })
        .max_by_key(|f| f.bitrate)
        .ok_or(Unplayable::NoDirectUrl)
}

/// Durée pendant laquelle un client dont l'adresse a été refusée passe après les autres.
const CLIENT_COOLDOWN: Duration = Duration::from_secs(180);

/// Mémoire des clients d'application : celui qui a réussi en dernier est essayé
/// d'abord, ceux dont l'adresse vient d'être refusée (jeton anti-robot) passent
/// après. Évite de refaire, titre après titre, les mêmes essais voués à l'échec.
#[derive(Debug, Default)]
pub struct ClientHealth {
    inner: std::sync::Mutex<Health>,
}

#[derive(Debug, Default)]
struct Health {
    last_ok: Option<&'static str>,
    failed: std::collections::HashMap<&'static str, std::time::Instant>,
}

impl ClientHealth {
    /// Clients dans l'ordre d'essai. Aucun n'est jamais exclu : en cooldown, un
    /// client passe seulement en dernier.
    fn order(&self) -> Vec<PlayerClient> {
        let health = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let cooling = |c: &PlayerClient| {
            health
                .failed
                .get(c.name)
                .is_some_and(|t| t.elapsed() < CLIENT_COOLDOWN)
        };
        let mut clients: Vec<PlayerClient> = CLIENTS.to_vec();
        // Tri stable : dernier réussi, puis ordre d'origine, puis clients en cooldown.
        clients.sort_by_key(|c| (cooling(c), health.last_ok != Some(c.name)));
        clients
    }

    fn succeeded(&self, client: &PlayerClient) {
        let mut health = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        health.last_ok = Some(client.name);
        health.failed.remove(client.name);
    }

    fn rejected(&self, client: &PlayerClient) {
        let mut health = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        health.failed.insert(client.name, std::time::Instant::now());
        if health.last_ok == Some(client.name) {
            health.last_ok = None;
        }
    }
}

/// Flux audio d'une vidéo : clients d'application, puis `yt-dlp`.
pub fn open(
    endpoints: &Endpoints,
    video_id: &str,
    visitor: Option<&str>,
    cookies: Option<&crate::api::Cookies>,
    health: &ClientHealth,
) -> Result<AudioSource> {
    for client in &health.order() {
        let mut c = json!({
            "clientName": client.name,
            "clientVersion": client.version,
            "hl": "en",
            "gl": "US",
        });
        if let (Value::Object(c), Value::Object(e)) = (&mut c, (client.extra)()) {
            c.extend(e);
        }
        if let Some(v) = visitor {
            c["visitorData"] = json!(v);
        }
        let body = json!({
            "context": { "client": c },
            "videoId": video_id,
            "contentCheckOk": true,
            "racyCheckOk": true,
        });
        let mut headers = vec![
            ("User-Agent", client.user_agent.to_owned()),
            ("X-Youtube-Client-Name", client.id.to_owned()),
            ("X-Youtube-Client-Version", client.version.to_owned()),
        ];
        if let Some(v) = visitor {
            headers.push(("X-Goog-Visitor-Id", v.to_owned()));
        }
        let url = format!("{}/youtubei/v1/player?prettyPrint=false", endpoints.player);
        match post_json(&url, &headers, &body).map(|r| pick_format(&r)) {
            // YouTube coupe souvent ces adresses (jeton anti-robot exigé au-delà du
            // premier mégaoctet, ou dès la première requête) : on vérifie avant.
            Ok(Ok(format)) if direct_url_works(&format.url, client.user_agent) => {
                health.succeeded(client);
                return Ok(AudioSource::Http {
                    url: unthrottled(&format.url),
                    headers: vec![("User-Agent".into(), client.user_agent.into())],
                });
            }
            // Adresse refusée : ce client passe après les autres un moment.
            Ok(Ok(_)) => health.rejected(client),
            // Vidéo refusée ou réponse en erreur : client suivant, puis `yt-dlp`.
            Ok(Err(_)) | Err(_) => {}
        }
    }
    match yt_dlp(video_id, cookies) {
        Ok(source) => Ok(source),
        // L'application propose alors de l'installer (voir `crate::ytdlp`).
        Err(YtDlp::Missing) => Err(Error::ToolMissing("yt-dlp")),
        // YouTube réclame une session pour prouver qu'on n'est pas un robot.
        Err(YtDlp::Failed(e)) if e.contains("Sign in to confirm") && !e.contains("your age") => {
            Err(Error::Other(if cookies.is_some() {
                "YouTube demande une vérification : reconnectez YouTube Music dans Réglages › Comptes".into()
            } else {
                "YouTube demande une connexion : connectez YouTube Music dans Réglages › Comptes"
                    .into()
            }))
        }
        // Vidéo réservée aux adultes : seule une session de compte majeur la lit.
        Err(YtDlp::Failed(e)) if e.contains("age-restricted") || e.contains("confirm your age") => {
            Err(Error::Other(if cookies.is_some() {
                "Titre réservé aux adultes sur YouTube : le compte YouTube Music connecté \
                 n'est pas vérifié majeur (et aucun équivalent trouvé sur SoundCloud)"
                    .into()
            } else {
                "Titre réservé aux adultes sur YouTube : connectez un compte YouTube Music \
                 majeur dans Réglages › Comptes (aucun équivalent trouvé sur SoundCloud)"
                    .into()
            }))
        }
        // Plus aucun flux audio proposé : trop de requêtes depuis cette adresse,
        // ou flux réservé au lecteur officiel (« SABR »). Passager, le plus souvent.
        Err(YtDlp::Failed(e)) if e.contains("Requested format is not available") => {
            Err(Error::Other(
                "YouTube ne fournit aucun flux audio pour ce titre en ce moment (trop de requêtes \
             ou flux protégé) : réessayez plus tard"
                    .into(),
            ))
        }
        Err(YtDlp::Failed(e)) => Err(Error::Other(format!("yt-dlp : {e}"))),
    }
}

/// Vrai si l'adresse sert le fichier au-delà du premier mégaoctet. Une adresse
/// refusée d'emblée échoue aussi : une seule requête, au lieu de deux.
fn direct_url_works(url: &str, user_agent: &str) -> bool {
    crate::api::agent()
        .get(url)
        .header("User-Agent", user_agent)
        .header("Range", "bytes=1500000-1500099")
        .call()
        .is_ok_and(|r| matches!(r.status().as_u16(), 206 | 416))
}

/// Délai laissé à yt-dlp pour trouver l'adresse du flux.
const YT_DLP_TIMEOUT: Duration = Duration::from_secs(45);

#[derive(Debug)]
enum YtDlp {
    Missing,
    Failed(String),
}

/// Vrai si `yt-dlp` répond dans le PATH.
pub fn yt_dlp_available() -> bool {
    let mut cmd = command();
    cmd.arg("--version");
    output_within(cmd, Duration::from_secs(10)).is_ok_and(|o| o.status.success())
}

/// Lance la commande et attend sa sortie, au plus `limit` : au-delà, le
/// processus est tué (un yt-dlp bloqué ne fige pas la lecture).
fn output_within(mut cmd: Command, limit: Duration) -> std::io::Result<std::process::Output> {
    use std::io::Read;
    use std::process::Stdio;
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    // Les sorties sont lues à part : un tuyau plein bloquerait le processus.
    let drain = |pipe: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.read_to_end(&mut buf);
            }
            buf
        })
    };
    let out = drain(
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let err = drain(
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    );
    let deadline = std::time::Instant::now() + limit;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "yt-dlp ne répond plus",
            ));
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    Ok(std::process::Output {
        status,
        stdout: out.join().unwrap_or_default(),
        stderr: err.join().unwrap_or_default(),
    })
}

fn command() -> Command {
    // La copie installée par l'application d'abord, puis celle du PATH.
    let exe = crate::ytdlp::local_path()
        .filter(|p| p.is_file())
        .unwrap_or_else(|| "yt-dlp".into());
    #[allow(unused_mut)]
    let mut cmd = Command::new(exe);
    // Messages en UTF-8 même sur une console Windows (sinon « you�re »).
    cmd.env("PYTHONIOENCODING", "utf-8");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Pas de fenêtre de console qui s'ouvre et se ferme.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Cookies de la session YouTube Music au format Netscape, que yt-dlp lit
/// avec `--cookies` : sans eux, YouTube bloque souvent avec « Sign in to
/// confirm you're not a bot ».
fn netscape_cookies(cookies: &crate::api::Cookies) -> String {
    let mut out = String::from("# Netscape HTTP Cookie File\n");
    for kv in cookies.0.split(';') {
        let Some((name, value)) = kv.trim().split_once('=') else {
            continue;
        };
        if name.is_empty() || name.contains(['\t', '\n']) || value.contains(['\t', '\n']) {
            continue;
        }
        // Domaine, sous-domaines, chemin, HTTPS seulement, expiration, nom, valeur.
        out.push_str(&format!(
            ".youtube.com\tTRUE\t/\tTRUE\t2147483647\t{name}\t{value}\n"
        ));
    }
    out
}

/// Fichier temporaire de cookies, effacé quand il sort de la portée.
struct CookieFile(std::path::PathBuf);

impl CookieFile {
    fn write(cookies: &crate::api::Cookies) -> Option<Self> {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let path =
            std::env::temp_dir().join(format!("mixtape-ytdlp-{}-{nonce}.txt", std::process::id()));
        std::fs::write(&path, netscape_cookies(cookies)).ok()?;
        Some(Self(path))
    }
}

impl Drop for CookieFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn yt_dlp(
    video_id: &str,
    cookies: Option<&crate::api::Cookies>,
) -> std::result::Result<AudioSource, YtDlp> {
    // Identifiant passé seul après `--` : jamais interprété comme une option.
    let url = format!("https://music.youtube.com/watch?v={video_id}");
    let mut cmd = command();
    // Gardé jusqu'à la fin de yt-dlp, puis effacé.
    let cookie_file = cookies.and_then(CookieFile::write);
    if let Some(f) = &cookie_file {
        cmd.arg("--cookies").arg(&f.0);
    }
    cmd.args([
        "--no-warnings",
        "--no-playlist",
        "-f",
        "bestaudio[ext=m4a]/bestaudio[acodec^=mp4a]/bestaudio",
        "--print",
        "urls",
        "--",
        &url,
    ]);
    let output = output_within(cmd, YT_DLP_TIMEOUT).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => YtDlp::Missing,
        _ => YtDlp::Failed(e.to_string()),
    })?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(YtDlp::Failed(
            err.lines().last().unwrap_or("échec").trim().to_owned(),
        ));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let url = stdout
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("http"))
        .ok_or_else(|| YtDlp::Failed("aucune adresse renvoyée".into()))?;
    Ok(AudioSource::Http {
        url: unthrottled(url),
        headers: Vec::new(),
    })
}

/// Sans plage demandée, googlevideo bride le débit à peine au-dessus du temps
/// réel ; le décodeur, qui parcourt tout le conteneur MP4 avant de jouer, attendrait
/// alors des minutes. Avec `range` couvrant le fichier (`clen`), tout arrive d'un coup.
pub fn unthrottled(url: &str) -> String {
    if url.contains("&range=") || url.contains("?range=") {
        return url.to_owned();
    }
    let clen = url
        .split(['?', '&'])
        .find_map(|kv| kv.strip_prefix("clen="))
        .and_then(|v| v.parse::<u64>().ok());
    match clen {
        Some(n) if n > 0 => format!("{url}&range=0-{}", n - 1),
        _ => url.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cookies_are_written_for_yt_dlp() {
        let c = crate::api::Cookies("SAPISID=abc; __Secure-3PSID=x=y; bad; =v".into());
        let text = netscape_cookies(&c);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "# Netscape HTTP Cookie File");
        assert_eq!(
            lines[1],
            ".youtube.com\tTRUE\t/\tTRUE\t2147483647\tSAPISID\tabc"
        );
        // La valeur garde ses « = » ; les morceaux sans nom sont ignorés.
        assert!(lines[2].ends_with("\t__Secure-3PSID\tx=y"));
        assert_eq!(lines.len(), 3);
    }

    #[test]
    fn picks_best_aac_with_url() {
        let r = json!({
            "playabilityStatus": {"status": "OK"},
            "streamingData": {"adaptiveFormats": [
                {"itag": 251, "mimeType": "audio/webm; codecs=\"opus\"", "bitrate": 160000, "url": "https://x/251"},
                {"itag": 139, "mimeType": "audio/mp4; codecs=\"mp4a.40.5\"", "bitrate": 48000, "url": "https://x/139"},
                {"itag": 140, "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": 130000, "url": "https://x/140"},
                {"itag": 141, "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"", "bitrate": 260000, "signatureCipher": "s=..."}
            ]}
        });
        assert_eq!(pick_format(&r).unwrap().itag, 140);
    }

    #[test]
    fn clients_are_ordered_by_health() {
        let health = ClientHealth::default();
        let names = |h: &ClientHealth| h.order().iter().map(|c| c.name).collect::<Vec<_>>();
        assert_eq!(names(&health), ["VISIONOS", "ANDROID_VR", "IOS"]);
        // Le dernier réussi passe en tête.
        health.succeeded(&CLIENTS[1]);
        assert_eq!(names(&health), ["ANDROID_VR", "VISIONOS", "IOS"]);
        // Un client refusé passe en dernier, sans être exclu.
        health.rejected(&CLIENTS[1]);
        assert_eq!(names(&health), ["VISIONOS", "IOS", "ANDROID_VR"]);
        health.succeeded(&CLIENTS[1]);
        assert_eq!(names(&health)[0], "ANDROID_VR");
    }

    #[test]
    fn range_from_clen() {
        assert_eq!(
            unthrottled("https://g/v?a=1&clen=100&b=2"),
            "https://g/v?a=1&clen=100&b=2&range=0-99"
        );
        assert_eq!(
            unthrottled("https://g/v?range=0-5&clen=100"),
            "https://g/v?range=0-5&clen=100"
        );
        assert_eq!(unthrottled("https://g/v?a=1"), "https://g/v?a=1");
    }

    #[test]
    fn refusal_and_cipher() {
        let refused =
            json!({"playabilityStatus": {"status": "LOGIN_REQUIRED", "reason": "Sign in"}});
        assert!(matches!(
            pick_format(&refused),
            Err(Unplayable::Refused { .. })
        ));
        let cipher = json!({"playabilityStatus": {"status": "OK"}, "streamingData": {"adaptiveFormats": [
            {"itag": 140, "mimeType": "audio/mp4", "signatureCipher": "s=..."}]}});
        assert_eq!(pick_format(&cipher), Err(Unplayable::NoDirectUrl));
    }
}
