//! Search: state, background provider queries, and the mockup screen.

use std::time::Duration;

use mixtape_core::{ProviderId, TrackRef};
use mixtape_theme::Color;
use mixtape_ui::components::{Cover, Icon, IconButton, format_duration};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, InputEvent, InputState, ToHsla, icons};

use crate::shell::AppShell;

mod actions;
mod cards;
mod filters;
mod order;
mod page;
mod results;

use order::{SearchKind, SearchSort};

/// An artist found among the tracks of the results.
struct ResultArtist {
    name: String,
    count: usize,
    color: Color,
    /// Their page on the service, when a track says which.
    page: Option<String>,
    /// One of their tracks.
    track: (ProviderId, String),
}

/// Delay after the last keystroke before querying the service.
const DEBOUNCE: Duration = Duration::from_millis(350);
/// A track from a service, as displayed.
#[derive(Debug, Clone)]
pub struct RemoteTrack {
    pub provider: ProviderId,
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_ms: u64,
    pub artwork_url: Option<String>,
    pub monogram: String,
    pub color: Color,
    pub playable: bool,
    /// Artist and album page on the service (YouTube Music).
    pub artist_id: Option<String>,
    pub album_id: Option<String>,
    pub isrc: Option<String>,
}

impl RemoteTrack {
    fn from_soundcloud(t: &mixtape_provider_soundcloud::Track) -> Self {
        let (monogram, color) = crate::library::placeholder(&t.title, &t.id.to_string());
        Self {
            provider: ProviderId::SoundCloud,
            id: t.id.to_string(),
            title: t.title.clone(),
            artist: t.artist(),
            album: t.album(),
            duration_ms: t.duration,
            artwork_url: t.artwork(),
            monogram,
            color,
            // The official API does not describe streams in the track: assume playable.
            playable: !matches!(t.policy.as_deref(), Some("BLOCK" | "SNIP")),
            artist_id: None,
            album_id: None,
            isrc: None,
        }
    }

    fn from_deezer(t: &mixtape_provider_deezer::Track) -> Self {
        let id = t.id.to_string();
        let (monogram, color) = crate::library::placeholder(&t.title, &id);
        Self {
            provider: ProviderId::Deezer,
            id,
            title: t.title.clone(),
            artist: t.artist.name.clone(),
            album: t.album_title(),
            duration_ms: t.duration_ms(),
            artwork_url: t.artwork(),
            monogram,
            color,
            playable: true,
            artist_id: None,
            album_id: None,
            isrc: t.isrc.clone(),
        }
    }

    pub fn track_ref(&self) -> TrackRef {
        TrackRef {
            provider: self.provider,
            id: self.id.clone(),
            isrc: self.isrc.clone(),
            title: Some(self.title.clone()),
            artist: Some(self.artist.clone()),
            duration_ms: u32::try_from(self.duration_ms).ok(),
            artwork_url: self.artwork_url.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SearchStatus {
    Idle,
    Loading,
    Done,
    NotConfigured,
    Error(String),
}

pub struct SearchState {
    pub input: Entity<InputState>,
    query: String,
    /// Result ids (in `AppShell::catalog`), in order.
    results: Vec<String>,
    status: SearchStatus,
    /// YouTube Music albums and artists from the last search.
    yt_albums: Vec<mixtape_provider_ytmusic::AlbumSummary>,
    yt_artists: Vec<mixtape_provider_ytmusic::ArtistSummary>,
    /// Service selected in the chips (`None`: all).
    pub(in crate::shell) filter: Option<ProviderId>,
    /// Kind of result shown (songs, albums, EPs and singles, artists) and their order.
    kind: SearchKind,
    sort: SearchSort,
    generation: u64,
    debounce: Option<Task<()>>,
    _subscription: Option<Subscription>,
}

impl SearchState {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<AppShell>,
    ) -> Self {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t!("search-placeholder"))
                .clean_on_escape()
        });
        let subscription =
            cx.subscribe_in(&input, window, |this, input, event: &InputEvent, _, cx| match event {
                InputEvent::Change => {
                    this.search.query = input.read(cx).value().to_string();
                    this.search.debounce = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(DEBOUNCE).await;
                        let _ = this.update(cx, |shell, cx| shell.run_search(cx));
                    }));
                }
                InputEvent::PressEnter { .. } => {
                    this.search.debounce = None;
                    this.run_search(cx);
                }
                _ => {}
            });
        Self {
            input,
            query: String::new(),
            results: Vec::new(),
            status: SearchStatus::Idle,
            yt_albums: Vec::new(),
            yt_artists: Vec::new(),
            filter: None,
            kind: SearchKind::default(),
            sort: SearchSort::default(),
            generation: 0,
            debounce: None,
            _subscription: Some(subscription),
        }
    }
}
