use mixtape_audio::{MediaHandle, SourceSpec};
use mixtape_core::{ProviderId, TrackRef};
use mixtape_provider::matching::{self, Candidate, Match};
use mixtape_provider::{AudioSource, Error as SpotifyError, TrackMeta};
use mixtape_provider_deezer::Deezer;
use mixtape_provider_soundcloud::{Credentials, SoundCloud};
use mixtape_provider_spotify::Spotify;
use mixtape_provider_ytmusic::{Song, YtMusic};
use mixtape_userdata::settings::{self, Settings, SoundCloudMode, SoundCloudSettings};

/// Outcome of looking for the audio of a track.
#[derive(Debug)]
pub enum Resolved {
    /// Ready to play, through `via`.
    Ready { spec: SourceSpec, via: ProviderId },
    /// Only look-alikes were found: the user chooses.
    Confirm(Vec<(TrackRef, f32)>),
}

/// The services, as the controller and the front end need them. Every call blocks.
pub trait Catalog: Send + Sync {
    fn search(
        &self,
        provider: ProviderId,
        query: &str,
    ) -> Result<Vec<TrackRef>, String>;

    fn resolve(
        &self,
        track: &TrackRef,
    ) -> Result<Resolved, String>;
}

/// The real services.
#[derive(Debug)]
pub struct Services {
    pub ytmusic: YtMusic,
    deezer: Deezer,
    soundcloud: SoundCloud,
    pub(crate) spotify: Spotify,
}

impl Default for Services {
    fn default() -> Self {
        Self {
            ytmusic: YtMusic::new(None),
            deezer: Deezer::new(),
            soundcloud: SoundCloud::new(None),
            spotify: Spotify::disconnected(),
        }
    }
}

impl Services {
    /// With the Google session saved by a previous sign-in, if there is one: home
    /// recommendations are then the account's.
    pub fn from_saved_session() -> Self {
        let cookies = settings::load_chunked(settings::YTMUSIC_COOKIES)
            .map(mixtape_provider_ytmusic::Cookies);
        let saved = Settings::load();
        let soundcloud =
            SoundCloud::new(credentials(&saved.soundcloud, settings::load_secret()));
        Self {
            ytmusic: YtMusic::new(cookies),
            deezer: Deezer::new(),
            soundcloud,
            spotify: crate::spotify::open(&saved),
        }
    }

    /// Asks SoundCloud for a few tracks: how many came back, to check what was typed.
    pub fn try_soundcloud(&self) -> Result<usize, String> {
        self.soundcloud
            .search_tracks("music", 5)
            .map(|t| t.len())
            .map_err(|e| e.to_string())
    }
}

/// What SoundCloud is opened with, when the user has given enough for their mode.
fn credentials(
    given: &SoundCloudSettings,
    secret: Option<String>,
) -> Option<Credentials> {
    let id = given.client_id.trim().to_owned();
    if id.is_empty() {
        return None;
    }
    match given.mode {
        SoundCloudMode::Off => None,
        SoundCloudMode::WebClientId => Some(Credentials::WebClientId(id)),
        SoundCloudMode::Official => {
            secret.map(|client_secret| Credentials::Official { client_id: id, client_secret })
        }
    }
}

fn reference(
    provider: ProviderId,
    id: String,
    meta: TrackMeta,
) -> TrackRef {
    TrackRef {
        provider,
        id,
        isrc: meta.isrc,
        title: Some(meta.title),
        artist: Some(meta.artists.join(", ")),
        duration_ms: meta.duration_ms,
        artwork_url: meta.artwork_url,
    }
}

pub(crate) fn song_ref(song: &Song) -> TrackRef {
    reference(ProviderId::YtMusic, song.video_id.clone(), song.meta())
}

fn candidate_ref(c: Candidate) -> TrackRef {
    reference(c.track.provider, c.track.id, c.meta)
}

fn to_spec(source: AudioSource) -> Result<SourceSpec, String> {
    match source {
        AudioSource::Http { url, headers } => Ok(SourceSpec::Http { url, headers }),
        AudioSource::Hls { url, headers, container } => {
            Ok(SourceSpec::Hls { url, headers, container })
        }
        AudioSource::Media { reader, len, container } => {
            Ok(SourceSpec::Media { media: MediaHandle::new(Box::new(reader), len), container })
        }
        AudioSource::Reader(_) => Err("unsupported source".into()),
    }
}

impl Services {
    /// Audio of `video_id`, which stands for the track `want`.
    fn youtube(
        &self,
        video_id: &str,
        want: &TrackRef,
    ) -> Result<Resolved, String> {
        let refused = match self.ytmusic.stream(video_id) {
            Ok(source) => {
                return Ok(Resolved::Ready { spec: to_spec(source)?, via: ProviderId::YtMusic });
            }
            Err(e) => e.to_string(),
        };
        // YouTube refuses some tracks: a very close match on SoundCloud is better than
        // silence, when the user has connected it.
        self.on_soundcloud(want).ok_or(refused)
    }

    fn on_soundcloud(
        &self,
        want: &TrackRef,
    ) -> Option<Resolved> {
        want.title.as_ref().filter(|title| !title.is_empty())?;
        let found = futures::executor::block_on(matching::find_equivalent(&self.soundcloud, want));
        let Ok(Match::Certain(candidate)) = found else {
            return None;
        };
        let source = self.soundcloud.stream(candidate.track.id.parse().ok()?).ok()?;
        Some(Resolved::Ready { spec: to_spec(source).ok()?, via: ProviderId::SoundCloud })
    }
}

impl Catalog for Services {
    fn search(
        &self,
        provider: ProviderId,
        query: &str,
    ) -> Result<Vec<TrackRef>, String> {
        match provider {
            ProviderId::YtMusic => Ok(self
                .ytmusic
                .search_songs(query)
                .map_err(|e| e.to_string())?
                .iter()
                .map(song_ref)
                .collect()),
            ProviderId::Deezer => Ok(self
                .deezer
                .search_tracks(query, 30)
                .map_err(|e| e.to_string())?
                .iter()
                .map(mixtape_provider_deezer::Track::track_ref)
                .collect()),
            ProviderId::SoundCloud => Ok(self
                .soundcloud
                .search_tracks(query, 30)
                .map_err(|e| e.to_string())?
                .iter()
                .map(mixtape_provider_soundcloud::Track::track_ref)
                .collect()),
            ProviderId::Spotify => Ok(self
                .spotify
                .search_tracks(query, 30)
                .map_err(|e| e.to_string())?
                .iter()
                .map(mixtape_provider_spotify::Track::track_ref)
                .collect()),
            other => Err(format!("search is not available yet for {}", other.as_str())),
        }
    }

    fn resolve(
        &self,
        track: &TrackRef,
    ) -> Result<Resolved, String> {
        if track.provider == ProviderId::YtMusic {
            return self.youtube(&track.id, track);
        }
        if track.provider == ProviderId::Local {
            // The identifier of a local track is its path.
            let path = std::path::PathBuf::from(&track.id);
            if !path.is_file() {
                return Err("file not found".into());
            }
            return Ok(Resolved::Ready { spec: SourceSpec::File(path), via: ProviderId::Local });
        }
        // Spotify plays its own tracks with a Premium account; a free one, or a track that is
        // gone, is looked for on YouTube Music like the others.
        if track.provider == ProviderId::Spotify && self.spotify.can_stream() {
            match self.spotify.stream(&track.id) {
                Ok(source) => {
                    return Ok(Resolved::Ready {
                        spec: to_spec(source)?,
                        via: ProviderId::Spotify,
                    });
                }
                Err(SpotifyError::PremiumRequired | SpotifyError::NotFound(_)) => {}
                Err(e) => return Err(format!("Spotify: {e}")),
            }
        }
        // Its own audio first; what SoundCloud keeps to itself is looked for on YouTube Music.
        if track.provider == ProviderId::SoundCloud
            && let Some(spec) = track
                .id
                .parse()
                .ok()
                .and_then(|id| self.soundcloud.stream(id).ok())
                .and_then(|source| to_spec(source).ok())
        {
            return Ok(Resolved::Ready { spec, via: ProviderId::SoundCloud });
        }
        match futures::executor::block_on(matching::find_equivalent(&self.ytmusic, track))
            .map_err(|e| e.to_string())?
        {
            Match::Certain(c) => self.youtube(&c.track.id, track),
            Match::Uncertain(options) => Ok(Resolved::Confirm(
                options.into_iter().map(|(c, score)| (candidate_ref(c), score)).collect(),
            )),
            Match::NotFound => Err("no equivalent found on YouTube Music".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soundcloud_opens_only_with_what_its_mode_needs() {
        let with = |mode, id: &str| SoundCloudSettings { mode, client_id: id.into() };
        let secret = || Some("s".to_owned());
        assert!(credentials(&with(SoundCloudMode::Off, "id"), secret()).is_none());
        assert!(credentials(&with(SoundCloudMode::WebClientId, "  "), None).is_none());
        assert_eq!(
            credentials(&with(SoundCloudMode::WebClientId, " id "), None),
            Some(Credentials::WebClientId("id".into()))
        );
        assert!(credentials(&with(SoundCloudMode::Official, "id"), None).is_none());
        assert!(credentials(&with(SoundCloudMode::Official, "id"), secret()).is_some());
    }
}
