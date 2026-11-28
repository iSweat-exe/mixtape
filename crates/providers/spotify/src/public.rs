//! Métadonnées publiques d'une piste, sans compte : page d'intégration
//! (`open.spotify.com/embed/track/…`), celle qu'affichent les sites tiers.

use std::time::Duration;

use mixtape_provider::{Error, Result, TrackMeta, TrackRef};
use serde_json::Value;

use crate::ID;

/// Identifiant d'une piste à partir d'un lien (`https://open.spotify.com/intl-fr/track/ID?si=…`)
/// ou d'une URI (`spotify:track:ID`).
pub fn track_id(link: &str) -> Option<String> {
    let link = link.trim();
    let rest = link
        .strip_prefix("spotify:track:")
        .or_else(|| link.split("/track/").nth(1))?;
    let id: String = rest
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect();
    (id.len() == 22).then_some(id)
}

/// Lit les données de la page d'intégration (`__NEXT_DATA__`).
pub fn parse_embed(html: &str) -> Option<TrackMeta> {
    const MARK: &str = "id=\"__NEXT_DATA__\" type=\"application/json\">";
    let start = html.find(MARK)? + MARK.len();
    let end = start + html[start..].find("</script>")?;
    let data: Value = serde_json::from_str(&html[start..end]).ok()?;
    let e = data.pointer("/props/pageProps/state/data/entity")?;
    let title = e
        .get("name")
        .or_else(|| e.get("title"))?
        .as_str()?
        .to_owned();
    let artists = e
        .get("artists")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.get("name")?.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let artwork_url = e
        .pointer("/visualIdentity/image")
        .and_then(Value::as_array)
        .and_then(|imgs| {
            imgs.iter()
                .max_by_key(|i| i.get("maxWidth").and_then(Value::as_u64).unwrap_or(0))
        })
        .and_then(|i| i.get("url")?.as_str().map(str::to_owned));
    Some(TrackMeta {
        title,
        artists,
        album: None,
        duration_ms: e
            .get("duration")
            .and_then(Value::as_u64)
            .and_then(|d| u32::try_from(d).ok()),
        isrc: None,
        artwork_url,
    })
}

/// Identifiant d'une playlist à partir d'un lien ou d'une URI (`spotify:playlist:ID`).
pub fn playlist_id(link: &str) -> Option<String> {
    let link = link.trim();
    let rest = link
        .strip_prefix("spotify:playlist:")
        .or_else(|| link.split("/playlist/").nth(1))?;
    let id: String = rest
        .chars()
        .take_while(char::is_ascii_alphanumeric)
        .collect();
    (id.len() == 22).then_some(id)
}

/// Piste d'une playlist publique : identifiant Spotify et métadonnées.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicTrack {
    pub id: Option<String>,
    pub meta: TrackMeta,
}

/// Lit le nom et les pistes d'une playlist publique dans sa page d'intégration.
pub fn parse_playlist_embed(html: &str) -> Option<(String, Vec<PublicTrack>)> {
    const MARK: &str = "id=\"__NEXT_DATA__\" type=\"application/json\">";
    let start = html.find(MARK)? + MARK.len();
    let end = start + html[start..].find("</script>")?;
    let data: Value = serde_json::from_str(&html[start..end]).ok()?;
    let e = data.pointer("/props/pageProps/state/data/entity")?;
    let name = e
        .get("name")
        .or_else(|| e.get("title"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    let tracks = e
        .get("trackList")
        .and_then(Value::as_array)?
        .iter()
        .filter_map(|t| {
            let title = t.get("title")?.as_str()?.to_owned();
            let artists = t
                .get("subtitle")
                .and_then(Value::as_str)
                .map(|s| s.split(',').map(|a| a.trim().to_owned()).filter(|a| !a.is_empty()).collect())
                .unwrap_or_default();
            let id = t
                .get("uri")
                .and_then(Value::as_str)
                .and_then(|u| u.strip_prefix("spotify:track:"))
                .map(str::to_owned);
            Some(PublicTrack {
                id,
                meta: TrackMeta {
                    title,
                    artists,
                    album: None,
                    duration_ms: t
                        .get("duration")
                        .and_then(Value::as_u64)
                        .and_then(|d| u32::try_from(d).ok()),
                    isrc: None,
                    artwork_url: None,
                },
            })
        })
        .collect();
    Some((name, tracks))
}

/// Nom et pistes d'une playlist publique (bloquant). La page d'intégration
/// liste au plus une centaine de pistes : au-delà, il faut l'export officiel.
pub fn playlist(id: &str) -> Result<(String, Vec<PublicTrack>)> {
    if id.len() != 22 || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(Error::NotFound(id.to_owned()));
    }
    let html = fetch(&format!("https://open.spotify.com/embed/playlist/{id}"))?;
    parse_playlist_embed(&html).ok_or_else(|| Error::Other("page Spotify illisible".into()))
}

fn fetch(url: &str) -> Result<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut response = agent
        .get(url)
        .header("User-Agent", "Mozilla/5.0")
        .call()
        .map_err(|e| Error::Network(e.to_string()))?;
    match response.status().as_u16() {
        200 => {}
        404 => return Err(Error::NotFound(url.to_owned())),
        s => return Err(Error::Network(format!("Spotify a répondu {s}"))),
    }
    response
        .body_mut()
        .read_to_string()
        .map_err(|e| Error::Network(e.to_string()))
}

/// Métadonnées publiques d'une piste (bloquant).
pub fn track(id: &str) -> Result<TrackMeta> {
    if id.len() != 22 || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(Error::NotFound(id.to_owned()));
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .build()
        .into();
    let mut response = agent
        .get(&format!("https://open.spotify.com/embed/track/{id}"))
        .header("User-Agent", "Mozilla/5.0")
        .call()
        .map_err(|e| Error::Network(e.to_string()))?;
    match response.status().as_u16() {
        200 => {}
        404 => return Err(Error::NotFound(format!("spotify:{id}"))),
        s => return Err(Error::Network(format!("Spotify a répondu {s}"))),
    }
    let html = response
        .body_mut()
        .read_to_string()
        .map_err(|e| Error::Network(e.to_string()))?;
    parse_embed(&html).ok_or_else(|| Error::Other("page Spotify illisible".into()))
}

/// Référence complète (métadonnées copiées) pour une piste Spotify.
pub fn track_ref(id: &str, meta: &TrackMeta) -> TrackRef {
    TrackRef {
        provider: ID,
        id: id.to_owned(),
        isrc: meta.isrc.clone(),
        title: Some(meta.title.clone()),
        artist: Some(meta.artists.join(", ")),
        duration_ms: meta.duration_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links() {
        let id = "69kOkLUCkxIZYexIgSG8rq";
        assert_eq!(
            track_id(&format!(
                "https://open.spotify.com/intl-fr/track/{id}?si=abc"
            ))
            .as_deref(),
            Some(id)
        );
        assert_eq!(
            track_id(&format!("spotify:track:{id}")).as_deref(),
            Some(id)
        );
        assert_eq!(track_id("https://open.spotify.com/album/xyz"), None);
        assert_eq!(track_id("get lucky"), None);
    }

    #[test]
    fn embed() {
        let html = r#"<html><script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":
          {"name":"Get Lucky","artists":[{"name":"Daft Punk"},{"name":"Pharrell Williams"}],"duration":369626,
           "visualIdentity":{"image":[{"url":"small","maxWidth":64},{"url":"big","maxWidth":640}]}}}}}}}</script></html>"#;
        let m = parse_embed(html).unwrap();
        assert_eq!(m.title, "Get Lucky");
        assert_eq!(m.artists, ["Daft Punk", "Pharrell Williams"]);
        assert_eq!(m.duration_ms, Some(369_626));
        assert_eq!(m.artwork_url.as_deref(), Some("big"));
    }

    #[test]
    fn playlist_embed() {
        let id = "37i9dQZF1DXcBWIGoYBM5M";
        assert_eq!(playlist_id(&format!("https://open.spotify.com/playlist/{id}?si=x")).as_deref(), Some(id));
        let html = r#"<script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"data":{"entity":
          {"name":"Route","trackList":[{"uri":"spotify:track:abc","title":"Septembre","subtitle":"Clair, Obscur","duration":192000}]}}}}}}</script>"#;
        let (name, tracks) = parse_playlist_embed(html).unwrap();
        assert_eq!(name, "Route");
        assert_eq!(tracks[0].id.as_deref(), Some("abc"));
        assert_eq!(tracks[0].meta.artists, ["Clair", "Obscur"]);
        assert_eq!(tracks[0].meta.duration_ms, Some(192_000));
    }
}
