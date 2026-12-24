//! `.m3u` lists: links to the services on one side, local files on the other.

use std::path::{Path, PathBuf};

use mixtape_core::{ProviderId, TrackRef};

/// Track from a line: a Spotify or YouTube (Music) link.
fn track_from_line(line: &str) -> Option<TrackRef> {
    if let Some(id) = mixtape_provider_spotify::public::track_id(line) {
        return Some(TrackRef::new(ProviderId::Spotify, id));
    }
    let line = line.trim();
    let youtube = |rest: &str, end: &[char]| {
        let id = rest.split(end).next().unwrap_or_default();
        (!id.is_empty()).then(|| TrackRef::new(ProviderId::YtMusic, id))
    };
    if line.contains("youtube.com/watch") {
        return youtube(line.split("v=").nth(1)?, &['&', '#']);
    }
    youtube(line.strip_prefix("https://youtu.be/")?, &['?', '&', '#'])
}

/// The service tracks and the local files of a list. `#EXTINF:seconds,Artist - Title` lines
/// give the metadata of the link that follows them.
pub fn parse_m3u(
    text: &str,
    base: &Path,
) -> (Vec<TrackRef>, Vec<PathBuf>) {
    let mut tracks = Vec::new();
    let mut files = Vec::new();
    let mut info = None;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(rest) = line.strip_prefix("#EXTINF:") {
            info = Some(rest);
            continue;
        }
        if line.starts_with('#') {
            continue;
        }
        let info = info.take();
        let Some(mut track) = track_from_line(line) else {
            let path = PathBuf::from(line);
            files.push(if path.is_absolute() { path } else { base.join(path) });
            continue;
        };
        if let Some(info) = info {
            let (seconds, name) = info.split_once(',').unwrap_or((info, ""));
            let seconds = seconds.trim().parse::<u32>().ok().filter(|s| *s > 0);
            track.duration_ms = seconds.and_then(|s| s.checked_mul(1000));
            match name.split_once(" - ") {
                Some((artist, title)) => {
                    track.artist = Some(artist.trim().to_owned());
                    track.title = Some(title.trim().to_owned());
                }
                None => track.title = Some(name.trim().to_owned()).filter(|n| !n.is_empty()),
            }
        }
        tracks.push(track);
    }
    (tracks, files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_links_and_files() {
        let text = "#EXTM3U\n#EXTINF:192,Clair - Septembre\n\
            https://open.spotify.com/track/69kOkLUCkxIZYexIgSG8rq\n\
            https://music.youtube.com/watch?v=abc123&list=x\nhttps://youtu.be/def?t=3\nchanson.mp3\n";
        let (tracks, files) = parse_m3u(text, Path::new("/musique"));
        assert_eq!(tracks.len(), 3);
        assert_eq!(tracks[0].provider, ProviderId::Spotify);
        assert_eq!(tracks[0].title.as_deref(), Some("Septembre"));
        assert_eq!(tracks[0].duration_ms, Some(192_000));
        assert_eq!((tracks[1].id.as_str(), tracks[2].id.as_str()), ("abc123", "def"));
        assert_eq!(files, [Path::new("/musique").join("chanson.mp3")]);
    }
}
