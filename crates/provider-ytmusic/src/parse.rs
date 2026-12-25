//! Reads the responses of YouTube Music's internal web API.
//!
//! The format changes often and without notice. Rather than following exact paths, we
//! look for the known "renderers" everywhere in the response (`musicResponsiveListItemRenderer`,
//! `musicTwoRowItemRenderer`...) and read each one tolerantly: a missing field gives `None`,
//! never an error.

use serde_json::Value;

use crate::model::{
    AlbumPage, AlbumRef, AlbumSummary, ArtistPage, ArtistRef, ArtistSummary, Episodes, HomeItem,
    HomeShelf, PlaylistSummary, PodcastPage, ReleaseKind, Song,
};

/// Separator of subtitles ("Artist • Album • 3:45").
const DOT: &str = " • ";

/// All the `key` objects of the tree, in document order (without descending
/// into a found object).
pub fn collect<'a>(
    v: &'a Value,
    key: &str,
    out: &mut Vec<&'a Value>,
) {
    match v {
        Value::Object(map) => {
            if let Some(found) = map.get(key) {
                out.push(found);
                return;
            }
            for child in map.values() {
                collect(child, key, out);
            }
        }
        Value::Array(items) => {
            for child in items {
                collect(child, key, out);
            }
        }
        _ => {}
    }
}

fn first<'a>(
    v: &'a Value,
    key: &str,
) -> Option<&'a Value> {
    let mut out = Vec::new();
    collect(v, key, &mut out);
    out.into_iter().next()
}

/// Text of a `{ runs: [...] }` or `{ simpleText }` object.
pub fn text(v: &Value) -> Option<String> {
    if let Some(s) = v.get("simpleText").and_then(Value::as_str) {
        return Some(s.to_owned());
    }
    let runs = v.get("runs")?.as_array()?;
    let s: String = runs.iter().filter_map(|r| r.get("text").and_then(Value::as_str)).collect();
    (!s.is_empty()).then_some(s)
}

fn runs(v: &Value) -> &[Value] {
    v.get("runs").and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// Largest thumbnail of an object that contains some.
pub fn thumbnail(v: &Value) -> Option<String> {
    let list = first(v, "thumbnails")?.as_array()?;
    let best = list.iter().max_by_key(|t| {
        t.get("width").and_then(Value::as_u64).unwrap_or(0)
            * t.get("height").and_then(Value::as_u64).unwrap_or(0)
    })?;
    let url = best.get("url")?.as_str()?;
    // URLs without a scheme (`//lh3...`) sometimes arrive.
    Some(if url.starts_with("//") { format!("https:{url}") } else { url.to_owned() })
}

/// `(browseId, pageType)` of a navigation link.
fn browse(v: &Value) -> Option<(String, String)> {
    let ep = v.get("navigationEndpoint")?.get("browseEndpoint")?;
    let id = ep.get("browseId")?.as_str()?.to_owned();
    let page = ep
        .pointer("/browseEndpointContextSupportedConfigs/browseEndpointContextMusicConfig/pageType")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    Some((id, page))
}

/// "3:45" or "1:02:03" in milliseconds.
pub fn parse_duration(s: &str) -> Option<u32> {
    let s = s.trim();
    if s.is_empty() || !s.contains(':') {
        return None;
    }
    let mut total: u32 = 0;
    for part in s.split(':') {
        if part.is_empty() || part.len() > 2 || !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        total = total.checked_mul(60)? + part.parse::<u32>().ok()?;
    }
    total.checked_mul(1000)
}

/// "1 h 5 min" or "12 min 9 s", as podcasts write it, in milliseconds.
pub fn parse_long_duration(s: &str) -> Option<u32> {
    let mut words = s.split_whitespace();
    let mut total: u32 = 0;
    while let Some(number) = words.next() {
        let seconds = match words.next()?.as_bytes().first()? {
            b'h' => 3600,
            b'm' => 60,
            b's' => 1,
            _ => return None,
        };
        total = total.checked_add(number.parse::<u32>().ok()?.checked_mul(seconds)?)?;
    }
    total.checked_mul(1000).filter(|ms| *ms > 0)
}

/// Whether this is the page of a podcast.
pub fn is_podcast(id: &str) -> bool {
    id.starts_with("MPSP")
}

fn flex_column(
    item: &Value,
    i: usize,
) -> Option<&Value> {
    item.get("flexColumns")?
        .as_array()?
        .get(i)?
        .get("musicResponsiveListItemFlexColumnRenderer")?
        .get("text")
}

fn video_id(item: &Value) -> Option<String> {
    let direct = item.pointer("/playlistItemData/videoId").and_then(Value::as_str);
    let from_title = flex_column(item, 0)
        .and_then(|t| runs(t).first())
        .and_then(|r| r.pointer("/navigationEndpoint/watchEndpoint/videoId"))
        .and_then(Value::as_str);
    let from_overlay = first(item, "watchEndpoint")
        .and_then(|w| w.get("videoId"))
        .and_then(Value::as_str);
    direct.or(from_title).or(from_overlay).map(str::to_owned)
}

/// Track of a list row (search, album, playlist, library).
pub fn song(item: &Value) -> Option<Song> {
    let video_id = video_id(item)?;
    let title = flex_column(item, 0).and_then(text)?;
    let mut artists = Vec::new();
    let mut album = None;
    let mut duration_ms = None;

    // Subtitle(s): following columns, split on "•".
    let mut segments: Vec<Vec<&Value>> = vec![Vec::new()];
    let columns = item.get("flexColumns").and_then(Value::as_array).map_or(0, Vec::len);
    for c in 1..columns {
        if let Some(t) = flex_column(item, c) {
            for run in runs(t) {
                if run.get("text").and_then(Value::as_str) == Some(DOT) {
                    segments.push(Vec::new());
                } else if let Some(last) = segments.last_mut() {
                    last.push(run);
                }
            }
            segments.push(Vec::new());
        }
    }
    for run in segments.iter().flatten() {
        let label = run.get("text").and_then(Value::as_str).unwrap_or_default();
        match browse(run) {
            Some((id, page)) if page.contains("ARTIST") || page.contains("USER_CHANNEL") => {
                artists.push(ArtistRef { id: Some(id), name: label.to_owned() })
            }
            Some((id, page)) if page.contains("ALBUM") => {
                album = Some(AlbumRef { id, title: label.to_owned() })
            }
            // An episode: its show stands for the artist, but has no artist page.
            Some((id, _)) if is_podcast(&id) => {
                artists.push(ArtistRef { id: None, name: label.to_owned() })
            }
            _ => {
                if let Some(d) = parse_duration(label) {
                    duration_ms = Some(d);
                }
            }
        }
    }
    // Artist without a link ("Various Artists"): first segment as plain text.
    if artists.is_empty()
        && let Some(seg) = segments.iter().find(|s| !s.is_empty())
    {
        let name: String =
            seg.iter().filter_map(|r| r.get("text").and_then(Value::as_str)).collect();
        let generic = ["Song", "Video", "Titre", "Vidéo", "Episode"];
        if !name.is_empty() && parse_duration(&name).is_none() && !generic.contains(&name.as_str())
        {
            artists.push(ArtistRef { id: None, name });
        }
    }
    // Duration in the fixed column (album and playlist pages).
    if duration_ms.is_none() {
        let mut fixed = Vec::new();
        collect(item, "musicResponsiveListItemFixedColumnRenderer", &mut fixed);
        duration_ms = fixed
            .iter()
            .filter_map(|f| f.get("text").and_then(text))
            .find_map(|s| parse_duration(&s));
    }
    Some(Song {
        video_id,
        title,
        artists,
        album,
        duration_ms,
        thumbnail: item.get("thumbnail").and_then(thumbnail),
    })
}

/// Tracks found anywhere in a response.
pub fn songs(response: &Value) -> Vec<Song> {
    let mut items = Vec::new();
    collect(response, "musicResponsiveListItemRenderer", &mut items);
    let mut out: Vec<Song> = Vec::new();
    for s in items.into_iter().filter_map(song) {
        if !out.iter().any(|o| o.video_id == s.video_id) {
            out.push(s);
        }
    }
    out
}

/// The queue rows of a `next` response. A row may come with its other version (song or
/// video) under `counterpart`, which is left aside so a track is not listed twice.
fn queue_rows<'a>(
    v: &'a Value,
    out: &mut Vec<&'a Value>,
) {
    match v {
        Value::Object(map) => {
            if let Some(row) = map.get("playlistPanelVideoRenderer") {
                out.push(row);
                return;
            }
            for (key, child) in map {
                if key != "counterpart" {
                    queue_rows(child, out);
                }
            }
        }
        Value::Array(items) => {
            for child in items {
                queue_rows(child, out);
            }
        }
        _ => {}
    }
}

/// Track of a queue row (radio).
fn queue_song(row: &Value) -> Option<Song> {
    let video_id = row.get("videoId")?.as_str()?.to_owned();
    let title = row.get("title").and_then(text)?;
    // "Artist & Artist • Album • 2009", artists and album carrying a link to their page.
    let byline = row.get("longBylineText").map(runs).unwrap_or_default();
    let mut artists = Vec::new();
    let mut album = None;
    for run in byline {
        let label = run.get("text").and_then(Value::as_str).unwrap_or_default();
        match browse(run) {
            Some((id, page)) if page.contains("ARTIST") || page.contains("USER_CHANNEL") => {
                artists.push(ArtistRef { id: Some(id), name: label.to_owned() })
            }
            Some((id, page)) if page.contains("ALBUM") => {
                album = Some(AlbumRef { id, title: label.to_owned() })
            }
            _ => {}
        }
    }
    // Artist without a link: the text before the first separator.
    if artists.is_empty() {
        let name: String = byline
            .iter()
            .filter_map(|r| r.get("text").and_then(Value::as_str))
            .take_while(|t| *t != DOT)
            .collect();
        if !name.is_empty() {
            artists.push(ArtistRef { id: None, name });
        }
    }
    Some(Song {
        video_id,
        title,
        artists,
        album,
        duration_ms: row.get("lengthText").and_then(text).and_then(|d| parse_duration(&d)),
        thumbnail: row.get("thumbnail").and_then(thumbnail),
    })
}

/// Tracks of the queue YouTube Music builds around a track (`next`), in its order.
pub fn queue(response: &Value) -> Vec<Song> {
    let mut rows = Vec::new();
    queue_rows(response, &mut rows);
    let mut out: Vec<Song> = Vec::new();
    for s in rows.into_iter().filter_map(queue_song) {
        if !out.iter().any(|o| o.video_id == s.video_id) {
            out.push(s);
        }
    }
    out
}

/// List rows that link to a page (artists, albums in search).
fn browse_items(response: &Value) -> Vec<(String, String, &Value)> {
    let mut items = Vec::new();
    collect(response, "musicResponsiveListItemRenderer", &mut items);
    collect(response, "musicTwoRowItemRenderer", &mut items);
    items
        .into_iter()
        .filter_map(|item| {
            let (id, page) = browse(item).or_else(|| {
                // List rows: the link is on the title.
                flex_column(item, 0).and_then(|t| runs(t).first()).and_then(browse)
            })?;
            Some((id, page, item))
        })
        .collect()
}

fn item_title(item: &Value) -> Option<String> {
    item.get("title").and_then(text).or_else(|| flex_column(item, 0).and_then(text))
}

fn item_subtitle(item: &Value) -> Vec<String> {
    let src = item.get("subtitle").or_else(|| flex_column(item, 1)).map(runs).unwrap_or(&[]);
    let joined: String = src.iter().filter_map(|r| r.get("text").and_then(Value::as_str)).collect();
    joined
        .split(DOT)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

fn is_year(s: &str) -> bool {
    s.len() == 4 && s.bytes().all(|b| b.is_ascii_digit())
}

/// Albums (and singles, EPs) of a response.
pub fn albums(response: &Value) -> Vec<AlbumSummary> {
    let mut out: Vec<AlbumSummary> = Vec::new();
    for (id, page, item) in browse_items(response) {
        if !page.contains("ALBUM") || out.iter().any(|a| a.id == id) {
            continue;
        }
        let Some(title) = item_title(item) else {
            continue;
        };
        let sub = item_subtitle(item);
        let year = sub.iter().find(|s| is_year(s)).cloned();
        let kind = release_kind(&sub);
        // Subtitle: "Album • Artist • 2020" (search) or "2020" (artist page).
        let artist = sub
            .iter()
            .filter(|s| !is_year(s))
            .find(|s| !["Album", "Single", "EP"].contains(&s.as_str()))
            .cloned()
            .unwrap_or_default();
        out.push(AlbumSummary {
            id,
            title,
            artist,
            year,
            thumbnail: item
                .get("thumbnailRenderer")
                .or_else(|| item.get("thumbnail"))
                .and_then(thumbnail),
            kind,
        });
    }
    out
}

/// Album, single or EP, from the first words of a search subtitle ("EP • Artist • 2020").
fn release_kind(subtitle: &[String]) -> ReleaseKind {
    match subtitle.first().map(String::as_str) {
        Some("Single") => ReleaseKind::Single,
        Some("EP") => ReleaseKind::Ep,
        _ => ReleaseKind::Album,
    }
}

/// Artists of a response.
pub fn artists(response: &Value) -> Vec<ArtistSummary> {
    let mut out: Vec<ArtistSummary> = Vec::new();
    for (id, page, item) in browse_items(response) {
        if !page.contains("ARTIST") || out.iter().any(|a| a.id == id) {
            continue;
        }
        let Some(name) = item_title(item) else {
            continue;
        };
        out.push(ArtistSummary {
            id,
            name,
            thumbnail: item
                .get("thumbnailRenderer")
                .or_else(|| item.get("thumbnail"))
                .and_then(thumbnail),
        });
    }
    out
}

/// Playlists of a response (library).
pub fn playlists(response: &Value) -> Vec<PlaylistSummary> {
    let mut out: Vec<PlaylistSummary> = Vec::new();
    for (id, page, item) in browse_items(response) {
        if !page.contains("PLAYLIST") {
            continue;
        }
        let id = id.strip_prefix("VL").unwrap_or(&id).to_owned();
        if out.iter().any(|p| p.id == id) {
            continue;
        }
        let Some(title) = item_title(item) else {
            continue;
        };
        out.push(PlaylistSummary {
            id,
            title,
            subtitle: item_subtitle(item).join(DOT),
            thumbnail: item
                .get("thumbnailRenderer")
                .or_else(|| item.get("thumbnail"))
                .and_then(thumbnail),
        });
    }
    out
}

/// Card of a home carousel: a track, an album, a playlist or an artist.
fn home_card(item: &Value) -> Option<HomeItem> {
    let title = item_title(item)?;
    let thumbnail = item.get("thumbnailRenderer").and_then(thumbnail);
    let watched = item
        .pointer("/navigationEndpoint/watchEndpoint/videoId")
        .and_then(Value::as_str);
    if let Some(video_id) = watched {
        // "Song • Artist • 1.2M views": only the runs linking to an artist are artists.
        let subtitle = item.get("subtitle").map(runs).unwrap_or_default();
        let artists = subtitle
            .iter()
            .filter_map(|run| {
                let (id, page) = browse(run)?;
                let name = run.get("text")?.as_str()?.to_owned();
                (page.contains("ARTIST") || page.contains("USER_CHANNEL"))
                    .then_some(ArtistRef { id: Some(id), name })
            })
            .collect();
        return Some(HomeItem::Song(Song {
            video_id: video_id.to_owned(),
            title,
            artists,
            album: None,
            duration_ms: None,
            thumbnail,
        }));
    }
    let (id, page) = browse(item)?;
    if page.contains("ARTIST") || page.contains("USER_CHANNEL") {
        Some(HomeItem::Artist(ArtistSummary { id, name: title, thumbnail }))
    } else if page.contains("ALBUM") || page.contains("PLAYLIST") || is_podcast(&id) {
        Some(HomeItem::Collection(PlaylistSummary {
            id: id.strip_prefix("VL").unwrap_or(&id).to_owned(),
            title,
            subtitle: item_subtitle(item).join(DOT),
            thumbnail,
        }))
    } else {
        None
    }
}

/// Carousels of the home page, in the service's order. Empty ones are dropped.
pub fn home(response: &Value) -> Vec<HomeShelf> {
    let mut carousels = Vec::new();
    collect(response, "musicCarouselShelfRenderer", &mut carousels);
    carousels
        .into_iter()
        .filter_map(|shelf| {
            let title = shelf
                .pointer("/header/musicCarouselShelfBasicHeaderRenderer/title")
                .and_then(text)?;
            let items: Vec<HomeItem> = shelf
                .get("contents")?
                .as_array()?
                .iter()
                .filter_map(|content| {
                    if let Some(row) = content.get("musicResponsiveListItemRenderer") {
                        song(row).map(HomeItem::Song)
                    } else {
                        content.get("musicTwoRowItemRenderer").and_then(home_card)
                    }
                })
                .collect();
            (!items.is_empty()).then_some(HomeShelf { title, items })
        })
        .collect()
}

/// Token of the page following this home response, if any. Only the list of carousels is
/// looked at: a carousel may have a continuation of its own.
pub fn home_continuation(response: &Value) -> Option<String> {
    let list = first(response, "sectionListContinuation")
        .or_else(|| first(response, "sectionListRenderer"))?;
    list.pointer("/continuations/0/nextContinuationData/continuation")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// Header of a page (album, playlist, artist), whatever its format.
fn header(response: &Value) -> Option<&Value> {
    [
        "musicResponsiveHeaderRenderer",
        "musicDetailHeaderRenderer",
        "musicImmersiveHeaderRenderer",
        "musicVisualHeaderRenderer",
        "musicEditablePlaylistDetailHeaderRenderer",
    ]
    .into_iter()
    .find_map(|k| first(response, k))
}

/// Artist page: name, popular tracks, albums.
pub fn artist_page(
    id: &str,
    response: &Value,
) -> ArtistPage {
    let head = header(response);
    ArtistPage {
        id: id.to_owned(),
        name: head.and_then(|h| h.get("title")).and_then(text).unwrap_or_default(),
        thumbnail: head.and_then(thumbnail),
        songs: songs(response),
        albums: albums(response),
    }
}

/// Album or playlist page: header and tracks.
pub fn album_page(
    id: &str,
    response: &Value,
) -> AlbumPage {
    let head = header(response);
    let title = head.and_then(|h| h.get("title")).and_then(text).unwrap_or_default();
    // Artist: "straplineTextOne" (recent format) or subtitle.
    let strap = head.and_then(|h| h.get("straplineTextOne")).and_then(text);
    let sub: Vec<String> = head
        .and_then(|h| h.get("subtitle"))
        .and_then(text)
        .map(|s| s.split(DOT).map(str::trim).map(str::to_owned).collect::<Vec<_>>())
        .unwrap_or_default();
    let year = sub.iter().find(|s| is_year(s)).cloned();
    let artist = strap
        .or_else(|| {
            sub.iter()
                .filter(|s| !is_year(s))
                .find(|s| !["Album", "Single", "EP", "Playlist"].contains(&s.as_str()))
                .cloned()
        })
        .unwrap_or_default();
    let thumb = head.and_then(thumbnail);
    let mut tracks = songs(response);
    // Album tracks often have neither artist nor cover: take those of the album.
    for t in &mut tracks {
        if t.artists.is_empty() && !artist.is_empty() {
            t.artists.push(ArtistRef { id: None, name: artist.clone() });
        }
        if t.thumbnail.is_none() {
            t.thumbnail = thumb.clone();
        }
        if t.album.is_none() && id.starts_with("MPRE") {
            t.album = Some(AlbumRef { id: id.to_owned(), title: title.clone() });
        }
    }
    AlbumPage {
        id: id.to_owned(),
        title,
        artist,
        year,
        thumbnail: thumb,
        tracks,
    }
}

/// Shows found by a search.
pub fn podcasts(response: &Value) -> Vec<PlaylistSummary> {
    let mut rows = Vec::new();
    collect(response, "musicResponsiveListItemRenderer", &mut rows);
    rows.into_iter()
        .filter_map(|row| {
            let (id, _) = browse(row).filter(|(id, _)| is_podcast(id))?;
            Some(PlaylistSummary {
                id,
                title: flex_column(row, 0).and_then(text)?,
                subtitle: flex_column(row, 1).and_then(text).unwrap_or_default(),
                thumbnail: row.get("thumbnail").and_then(thumbnail),
            })
        })
        .collect()
}

/// Episode of the page of `show`. The ones that cannot be played yet have no video.
fn episode(
    show: &str,
    row: &Value,
) -> Option<Song> {
    let length = row
        .pointer("/playbackProgress/musicPlaybackProgressRenderer/durationText")
        .map(runs)
        .unwrap_or_default();
    Some(Song {
        video_id: row.pointer("/onTap/watchEndpoint/videoId")?.as_str()?.to_owned(),
        title: row.get("title").and_then(text)?,
        artists: vec![ArtistRef { id: None, name: show.to_owned() }],
        album: None,
        duration_ms: length
            .iter()
            .filter_map(|run| run.get("text")?.as_str())
            .find_map(|s| parse_long_duration(s).or_else(|| parse_duration(s))),
        thumbnail: row.get("thumbnail").and_then(thumbnail),
    })
}

/// Episodes of the page of `show`, or of its continuation.
pub fn episodes(
    show: &str,
    response: &Value,
) -> Episodes {
    let mut rows = Vec::new();
    collect(response, "musicMultiRowListItemRenderer", &mut rows);
    let list =
        first(response, "musicShelfContinuation").or_else(|| first(response, "musicShelfRenderer"));
    Episodes {
        episodes: rows.into_iter().filter_map(|row| episode(show, row)).collect(),
        next: list
            .and_then(|l| l.pointer("/continuations/0/nextContinuationData/continuation"))
            .and_then(Value::as_str)
            .map(str::to_owned),
    }
}

/// Page of a podcast: header and latest episodes.
pub fn podcast_page(
    id: &str,
    response: &Value,
) -> PodcastPage {
    let head = header(response);
    let title = head.and_then(|h| h.get("title")).and_then(text).unwrap_or_default();
    PodcastPage {
        id: id.to_owned(),
        author: head.and_then(|h| h.get("straplineTextOne")).and_then(text).unwrap_or_default(),
        thumbnail: head.and_then(|h| h.get("thumbnail")).and_then(thumbnail),
        latest: episodes(&title, response),
        title,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_radio_queue_is_read_in_order_without_counterparts() {
        let page = |id: &str, kind: &str| {
            json!({"browseEndpoint": {"browseId": id, "browseEndpointContextSupportedConfigs":
                {"browseEndpointContextMusicConfig": {"pageType": kind}}}})
        };
        let row = |id: &str, byline: Value| {
            json!({"playlistPanelVideoRenderer": {"videoId": id,
                "title": {"runs": [{"text": id}]}, "longBylineText": {"runs": byline},
                "lengthText": {"runs": [{"text": "3:45"}]},
                "thumbnail": {"thumbnails": [{"url": "//i/x", "width": 1, "height": 1}]}}})
        };
        let linked = json!([
            {"text": "Ana", "navigationEndpoint": page("UC1", "MUSIC_PAGE_TYPE_ARTIST")},
            {"text": " • "},
            {"text": "Disc", "navigationEndpoint": page("MPRE1", "MUSIC_PAGE_TYPE_ALBUM")},
        ]);
        let plain = json!([{"text": "Bob"}, {"text": " • "}, {"text": "2 M views"}]);
        let response = json!({"contents": [
            {"playlistPanelVideoWrapperRenderer": {
                "primaryRenderer": row("first", linked),
                "counterpart": [{"counterpartRenderer": row("video-of-first", json!([]))}]}},
            row("second", plain),
        ]});
        let songs = queue(&response);
        let ids: Vec<&str> = songs.iter().map(|s| s.video_id.as_str()).collect();
        assert_eq!(ids, ["first", "second"]);
        assert_eq!(songs[0].artist(), "Ana");
        assert_eq!(songs[0].album.as_ref().map(|a| a.title.as_str()), Some("Disc"));
        assert_eq!(songs[0].duration_ms, Some(225_000));
        assert_eq!(songs[0].thumbnail.as_deref(), Some("https://i/x"));
        assert_eq!(songs[1].artist(), "Bob");
        assert!(queue(&json!({})).is_empty());
    }

    #[test]
    fn home_carousels_keep_songs_collections_and_artists() {
        let link = |id: &str, page: &str| {
            json!({ "browseEndpoint": { "browseId": id, "browseEndpointContextSupportedConfigs":
                { "browseEndpointContextMusicConfig": { "pageType": page } } } })
        };
        let card = |title: &str, endpoint: Value| {
            json!({ "musicTwoRowItemRenderer": {
                "title": { "runs": [{ "text": title }] },
                "subtitle": { "runs": [
                    { "text": "Daft Punk", "navigationEndpoint": link("UC1", "MUSIC_PAGE_TYPE_ARTIST") }
                ] },
                "navigationEndpoint": endpoint,
            } })
        };
        let shelf = |title: &str, contents: Value| {
            json!({ "musicCarouselShelfRenderer": {
                "header": { "musicCarouselShelfBasicHeaderRenderer":
                    { "title": { "runs": [{ "text": title }] } } },
                "contents": contents,
            } })
        };
        let response = json!([
            shelf(
                "For you",
                json!([
                    card("One More Time", json!({ "watchEndpoint": { "videoId": "abc" } })),
                    card("Discovery", link("MPREb_1", "MUSIC_PAGE_TYPE_ALBUM")),
                    card("Mix", link("VLRDCLAK1", "MUSIC_PAGE_TYPE_PLAYLIST")),
                    card("Daft Punk", link("UC1", "MUSIC_PAGE_TYPE_ARTIST")),
                ])
            ),
            shelf("Nothing playable", json!([])),
        ]);
        let shelves = home(&response);
        assert_eq!(shelves.len(), 1);
        let items = &shelves[0].items;
        assert!(
            matches!(&items[0], HomeItem::Song(s) if s.video_id == "abc" && s.artist() == "Daft Punk")
        );
        assert!(matches!(&items[1], HomeItem::Collection(c) if c.id == "MPREb_1"));
        assert!(matches!(&items[2], HomeItem::Collection(c) if c.id == "RDCLAK1"));
        assert!(matches!(&items[3], HomeItem::Artist(a) if a.id == "UC1"));
    }

    #[test]
    fn the_next_home_page_token_is_the_one_of_the_list() {
        let token = |t: &str| json!([{ "nextContinuationData": { "continuation": t } }]);
        let first = json!({ "contents": { "sectionListRenderer": {
            "contents": [{ "musicCarouselShelfRenderer": { "continuations": token("shelf") } }],
            "continuations": token("page2"),
        } } });
        assert_eq!(home_continuation(&first).as_deref(), Some("page2"));
        let last =
            json!({ "continuationContents": { "sectionListContinuation": { "contents": [] } } });
        assert_eq!(home_continuation(&last), None);
    }

    #[test]
    fn a_podcast_page_gives_its_episodes_and_the_token_of_the_older_ones() {
        let row = json!({ "musicMultiRowListItemRenderer": {
            "title": { "runs": [{ "text": "Episode 2" }] },
            "onTap": { "watchEndpoint": { "videoId": "ep2" } },
            "playbackProgress": { "musicPlaybackProgressRenderer": { "durationText":
                { "runs": [{ "text": " • " }, { "text": "1\u{a0}h 5\u{a0}min" }] } } },
            "thumbnail": { "thumbnails": [{ "url": "//i/2", "width": 1, "height": 1 }] },
        } });
        let announced = json!({ "musicMultiRowListItemRenderer":
            { "title": { "runs": [{ "text": "Soon" }] } } });
        let token = json!([{ "nextContinuationData": { "continuation": "older" } }]);
        let page = podcast_page(
            "MPSPPL1",
            &json!([
                { "musicResponsiveHeaderRenderer": {
                    "straplineTextOne": { "runs": [{ "text": "Ana" }] },
                    "straplineThumbnail": { "thumbnails": [{ "url": "//i/ana", "width": 9, "height": 9 }] },
                    "thumbnail": { "thumbnails": [{ "url": "//i/show", "width": 1, "height": 1 }] },
                    "title": { "runs": [{ "text": "The Show" }] } } },
                { "musicShelfRenderer": { "contents": [row, announced], "continuations": token } },
            ]),
        );
        assert_eq!((page.title.as_str(), page.author.as_str()), ("The Show", "Ana"));
        assert_eq!(page.thumbnail.as_deref(), Some("https://i/show"));
        assert_eq!(page.latest.next.as_deref(), Some("older"));
        let [only] = page.latest.episodes.as_slice() else {
            panic!("one episode can be played: {:?}", page.latest.episodes);
        };
        assert_eq!((only.video_id.as_str(), only.artist().as_str()), ("ep2", "The Show"));
        assert_eq!(only.duration_ms, Some(3_900_000));
        let last = episodes("The Show", &json!({ "musicShelfContinuation": { "contents": [] } }));
        assert_eq!(last, Episodes::default());
    }

    #[test]
    fn a_search_tells_shows_from_episodes() {
        let link = |id: &str| json!({ "browseEndpoint": { "browseId": id } });
        let column = |runs: Value| json!({ "musicResponsiveListItemFlexColumnRenderer": { "text": { "runs": runs } } });
        let show = json!({ "musicResponsiveListItemRenderer": {
            "navigationEndpoint": link("MPSPPL1"),
            "flexColumns": [
                column(json!([{ "text": "The Show" }])),
                column(json!([{ "text": "Ana", "navigationEndpoint": link("UC1") }])),
            ] } });
        let episode = json!({ "musicResponsiveListItemRenderer": {
            "playlistItemData": { "videoId": "ep1" },
            "flexColumns": [
                column(json!([{ "text": "Episode 1", "navigationEndpoint": link("MPEDep1") }])),
                column(json!([
                    { "text": "il y a 9 h" },
                    { "text": " • " },
                    { "text": "The Show", "navigationEndpoint": link("MPSPPL1") },
                ])),
            ] } });
        let found = podcasts(&json!([show, episode]));
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].id.as_str(), found[0].subtitle.as_str()), ("MPSPPL1", "Ana"));
        let heard = songs(&json!([episode]));
        assert_eq!(
            (heard[0].title.as_str(), heard[0].artist().as_str()),
            ("Episode 1", "The Show")
        );
    }

    #[test]
    fn durations() {
        assert_eq!(parse_long_duration("12\u{a0}min 9\u{202f}s"), Some(729_000));
        assert_eq!(parse_long_duration("1 hr 5 min"), Some(3_900_000));
        assert_eq!(parse_long_duration("116 k vues"), None);
        assert_eq!(parse_long_duration(" • "), None);
        assert_eq!(parse_duration("3:45"), Some(225_000));
        assert_eq!(parse_duration("1:02:03"), Some(3_723_000));
        assert_eq!(parse_duration("Album"), None);
        assert_eq!(parse_duration("12"), None);
    }

    #[test]
    fn release_kinds_come_from_the_subtitle() {
        let sub = |s: &[&str]| s.iter().map(|x| (*x).to_owned()).collect::<Vec<_>>();
        assert_eq!(release_kind(&sub(&["EP", "Artist", "2020"])), ReleaseKind::Ep);
        assert_eq!(release_kind(&sub(&["Single", "Artist", "2021"])), ReleaseKind::Single);
        assert_eq!(release_kind(&sub(&["Album", "Artist", "2019"])), ReleaseKind::Album);
        // An artist page only gives the year.
        assert_eq!(release_kind(&sub(&["2018"])), ReleaseKind::Album);
        assert_eq!(release_kind(&[]), ReleaseKind::Album);
    }
}
