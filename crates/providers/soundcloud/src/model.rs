//! Pistes SoundCloud telles que renvoyées par les deux API (champs communs).

use mixtape_provider::{ProviderId, TrackMeta, TrackRef};
use serde::Deserialize;

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct User {
    #[serde(default)]
    pub username: String,
    /// Avatar du compte : SoundCloud le montre à la place d'une pochette absente.
    #[serde(default)]
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Format {
    pub protocol: String,
    pub mime_type: String,
}

/// Une version encodée d'une piste (API v2).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Transcoding {
    pub url: String,
    #[serde(default)]
    pub preset: String,
    /// Extrait de 30 s seulement.
    #[serde(default)]
    pub snipped: bool,
    pub format: Format,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct Media {
    #[serde(default)]
    pub transcodings: Vec<Transcoding>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
pub struct PublisherMetadata {
    pub isrc: Option<String>,
    pub artist: Option<String>,
    pub album_title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Track {
    pub id: u64,
    pub title: String,
    /// Durée en millisecondes.
    #[serde(default)]
    pub duration: u64,
    pub artwork_url: Option<String>,
    pub user: Option<User>,
    pub permalink_url: Option<String>,
    #[serde(default)]
    pub media: Media,
    pub publisher_metadata: Option<PublisherMetadata>,
    /// Jeton à joindre aux demandes de flux (API v2).
    pub track_authorization: Option<String>,
    /// `ALLOW`, `MONETIZE`, `SNIP` (extrait seulement) ou `BLOCK`.
    pub policy: Option<String>,
}

/// Flux choisi parmi les versions encodées d'une piste.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamChoice {
    pub url: String,
    pub hls: bool,
    /// Extension du contenu (`mp3` ou `m4a`).
    pub container: &'static str,
    /// Description courte (préréglage et protocole), pour les messages d'erreur.
    pub label: String,
}

impl Track {
    pub fn artist(&self) -> String {
        self.publisher_metadata
            .as_ref()
            .and_then(|m| m.artist.clone())
            .filter(|a| !a.trim().is_empty())
            .or_else(|| self.user.as_ref().map(|u| u.username.clone()))
            .unwrap_or_default()
    }

    /// Album déclaré par l'éditeur, s'il y en a un.
    pub fn album(&self) -> Option<String> {
        self.publisher_metadata
            .as_ref()
            .and_then(|m| m.album_title.clone())
            .filter(|a| !a.trim().is_empty())
    }

    /// Pochette en 500×500 (SoundCloud renvoie la taille `large`, 100×100).
    /// Sans pochette propre, l'avatar du compte, comme sur SoundCloud.
    pub fn artwork(&self) -> Option<String> {
        self.artwork_url
            .as_ref()
            .or_else(|| self.user.as_ref().and_then(|u| u.avatar_url.as_ref()))
            .filter(|u| !u.contains("default_avatar"))
            .map(|u| u.replace("-large.", "-t500x500."))
    }

    pub fn track_ref(&self) -> TrackRef {
        TrackRef {
            provider: ProviderId::SoundCloud,
            id: self.id.to_string(),
            isrc: self
                .publisher_metadata
                .as_ref()
                .and_then(|m| m.isrc.clone()),
            title: Some(self.title.clone()),
            artist: Some(self.artist()),
            duration_ms: u32::try_from(self.duration).ok(),
            artwork_url: self.artwork(),
        }
    }

    pub fn meta(&self) -> TrackMeta {
        TrackMeta {
            title: self.title.clone(),
            artists: vec![self.artist()],
            album: self.album(),
            duration_ms: u32::try_from(self.duration).ok(),
            isrc: self
                .publisher_metadata
                .as_ref()
                .and_then(|m| m.isrc.clone()),
            artwork_url: self.artwork(),
        }
    }

    /// Flux lisibles, du préféré au moins bon : MP3 progressif, puis HLS MP3,
    /// puis HLS AAC. Les extraits de 30 s, l'Opus (non décodé) et les flux
    /// chiffrés sont écartés. SoundCloud retire des versions sans prévenir :
    /// l'appelant essaie donc chaque candidat à tour de rôle.
    pub fn stream_candidates(&self) -> Vec<StreamChoice> {
        let rank = |t: &Transcoding| -> Option<(u8, bool, &'static str)> {
            let mime = t.format.mime_type.as_str();
            match (t.format.protocol.as_str(), mime) {
                ("progressive", m) if m.starts_with("audio/mpeg") => Some((0, false, "mp3")),
                ("hls", m) if m.starts_with("audio/mpeg") => Some((1, true, "mp3")),
                ("hls", m) if m.starts_with("audio/mp4") || m.contains("aac") => {
                    Some((2, true, "m4a"))
                }
                _ => None,
            }
        };
        let mut ranked: Vec<(u8, StreamChoice)> = self
            .media
            .transcodings
            .iter()
            .filter(|t| !t.snipped)
            .filter_map(|t| {
                rank(t).map(|(r, hls, container)| {
                    (
                        r,
                        StreamChoice {
                            url: t.url.clone(),
                            hls,
                            container,
                            label: format!("{} {}", t.preset, t.format.protocol),
                        },
                    )
                })
            })
            .collect();
        ranked.sort_by_key(|(r, _)| *r);
        ranked.into_iter().map(|(_, c)| c).collect()
    }

    /// Flux préféré (premier candidat).
    pub fn best_stream(&self) -> Option<StreamChoice> {
        self.stream_candidates().into_iter().next()
    }

    /// Lisible en entier (pas seulement un extrait).
    pub fn is_playable(&self) -> bool {
        !matches!(self.policy.as_deref(), Some("BLOCK" | "SNIP")) && self.best_stream().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRACK: &str = r#"{
        "id": 123456,
        "title": "Tape 04 (live room)",
        "duration": 363000,
        "artwork_url": "https://i1.sndcdn.com/artworks-abc-large.jpg",
        "user": { "username": "odile_ferrant" },
        "publisher_metadata": { "artist": "Odile Ferrant", "isrc": "FR1234567890" },
        "track_authorization": "tok",
        "policy": "ALLOW",
        "media": { "transcodings": [
            { "url": "https://api-v2.example/opus", "preset": "opus_0_0", "snipped": false,
              "format": { "protocol": "hls", "mime_type": "audio/ogg; codecs=\"opus\"" } },
            { "url": "https://api-v2.example/hls-mp3", "preset": "mp3_1_0", "snipped": false,
              "format": { "protocol": "hls", "mime_type": "audio/mpeg" } },
            { "url": "https://api-v2.example/snip", "preset": "mp3_0_0", "snipped": true,
              "format": { "protocol": "progressive", "mime_type": "audio/mpeg" } }
        ] }
    }"#;

    #[test]
    fn parses_track_and_prefers_full_mp3() {
        let t: Track = serde_json::from_str(TRACK).unwrap();
        assert_eq!(
            t.artist(),
            "Odile Ferrant",
            "artiste éditeur avant le pseudo"
        );
        assert_eq!(
            t.artwork().as_deref(),
            Some("https://i1.sndcdn.com/artworks-abc-t500x500.jpg")
        );
        let s = t.best_stream().unwrap();
        assert_eq!(
            s.url, "https://api-v2.example/hls-mp3",
            "l'extrait progressif est écarté"
        );
        assert!(s.hls);
        assert_eq!(s.container, "mp3");
        assert!(t.is_playable());
        assert_eq!(t.stream_candidates().len(), 1, "opus et extrait écartés");
        assert_eq!(s.label, "mp3_1_0 hls");

        let r = t.track_ref();
        assert_eq!(r.id, "123456");
        assert_eq!(r.isrc.as_deref(), Some("FR1234567890"));
        assert_eq!(r.duration_ms, Some(363_000));
    }

    #[test]
    fn opus_only_or_blocked_is_not_playable() {
        let mut t: Track = serde_json::from_str(TRACK).unwrap();
        t.media
            .transcodings
            .retain(|x| x.preset.starts_with("opus"));
        assert!(t.best_stream().is_none());
        assert!(!t.is_playable());

        let mut t: Track = serde_json::from_str(TRACK).unwrap();
        t.policy = Some("BLOCK".into());
        assert!(!t.is_playable());
    }

    #[test]
    fn minimal_track_from_official_api() {
        let json = r#"{ "id": 9, "title": "Ressac", "duration": 201000, "artwork_url": null,
                        "user": { "username": "neon.calme" } }"#;
        let t: Track = serde_json::from_str(json).unwrap();
        assert_eq!(t.artist(), "neon.calme");
        assert!(t.artwork().is_none());
        assert!(
            t.best_stream().is_none(),
            "l'API officielle donne les flux à part"
        );
    }

    #[test]
    fn artwork_falls_back_to_the_uploader_avatar() {
        let json = r#"{ "id": 9, "title": "Ressac", "artwork_url": null,
                        "user": { "username": "x", "avatar_url": "https://i1.sndcdn.com/avatars-1-large.jpg" } }"#;
        let t: Track = serde_json::from_str(json).unwrap();
        assert_eq!(
            t.artwork().as_deref(),
            Some("https://i1.sndcdn.com/avatars-1-t500x500.jpg")
        );
        let json = r#"{ "id": 9, "title": "Ressac", "artwork_url": null,
                        "user": { "username": "x", "avatar_url": "https://a1.sndcdn.com/images/default_avatar_large.png" } }"#;
        let t: Track = serde_json::from_str(json).unwrap();
        assert!(t.artwork().is_none(), "avatar par défaut : monogramme");
    }
}
