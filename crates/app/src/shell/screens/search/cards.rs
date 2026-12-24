//! Artist and album cards of the search results.

use mixtape_core::ProviderId;
use mixtape_ui::components::Cover;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, ToHsla};

use crate::shell::AppShell;

use super::{RemoteTrack, ResultArtist, SearchSort, order};

impl AppShell {
    /// Artists in the results, in order of appearance, with their track count and one of
    /// their tracks (to find their photo).
    pub(super) fn result_artists(tracks: &[&RemoteTrack]) -> Vec<ResultArtist> {
        let mut artists: Vec<ResultArtist> = Vec::new();
        for t in tracks {
            if t.artist.is_empty() {
                continue;
            }
            match artists.iter_mut().find(|a| a.name == t.artist) {
                Some(a) => a.count += 1,
                None => artists.push(ResultArtist {
                    name: t.artist.clone(),
                    count: 1,
                    color: t.color,
                    page: t.artist_id.clone(),
                    track: (t.provider, t.id.clone()),
                }),
            }
        }
        artists
    }

    /// Photo of an artist, if it is already on disk. Otherwise it is looked up in the
    /// background (their page, the SoundCloud avatar of the uploader, a search) and the
    /// card shows it as soon as it arrives.
    pub(super) fn artist_photo_path(
        &self,
        name: &str,
        page: Option<&str>,
        track: Option<(ProviderId, String)>,
    ) -> Option<std::path::PathBuf> {
        self.artwork
            .artist_url(crate::artwork::ArtistQuery {
                name: name.to_owned(),
                page: page.map(str::to_owned),
                track,
            })
            .and_then(|url| self.artwork.lookup(&url))
    }

    pub(super) fn album_card(
        &self,
        index: usize,
        track: &RemoteTrack,
        cell: f32,
        cx: &App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let side = (cell - 24.0).max(40.0);
        div()
            .id(("album", index))
            .flex()
            .flex_col()
            .gap(px(10.0))
            .w(px(cell))
            .p(px(12.0))
            .rounded(px(12.0))
            .bg(c.surface_raised.alpha(0.72))
            .border_1()
            .border_color(c.text_primary.alpha(0.06))
            .child(
                Cover::new(track.monogram.clone(), track.color)
                    .size(px(side))
                    .radius(px(8.0))
                    .image(self.artwork_for(track)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(track.album.clone().unwrap_or_default()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(track.artist.clone()),
                    ),
            )
    }

    /// Artist cards: the service's artists when it gives some, otherwise the artists of the
    /// tracks. Every card shows the artist's photo.
    pub(super) fn search_artist_cards(
        &self,
        tracks: &[&RemoteTrack],
        show_yt: bool,
        max: usize,
        cell: f32,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let sort = self.search.sort;
        if show_yt && !self.search.yt_artists.is_empty() {
            let mut artists: Vec<&mixtape_provider_ytmusic::ArtistSummary> =
                self.search.yt_artists.iter().collect();
            order::sort_names(&mut artists, sort, |a| a.name.as_str());
            return artists
                .into_iter()
                .take(max)
                .enumerate()
                .map(|(i, a)| {
                    let id = a.id.clone();
                    // The photo of the search result, or the one found for this artist.
                    let url = a.thumbnail.clone().or_else(|| {
                        self.artwork.artist_url(crate::artwork::ArtistQuery {
                            name: a.name.clone(),
                            page: Some(a.id.clone()),
                            track: None,
                        })
                    });
                    self.collection_card(
                        ("yt-artist", i),
                        &a.name,
                        "YouTube Music",
                        url.as_deref(),
                        true,
                        cell,
                        move |this, cx| this.open_artist(id.clone(), cx),
                        cx,
                    )
                })
                .collect();
        }
        let mut artists = Self::result_artists(tracks);
        order::sort_names(&mut artists, sort, |a| a.name.as_str());
        artists
            .iter()
            .take(max)
            .enumerate()
            .map(|(i, a)| {
                let photo =
                    self.artist_photo_path(&a.name, a.page.as_deref(), Some(a.track.clone()));
                self.artist_card(i, &a.name, a.count, a.color, photo, cell, cx)
                    .into_any_element()
            })
            .collect()
    }

    /// Album, EP and single cards: the service's when it gives some, otherwise the albums of
    /// the tracks.
    pub(super) fn search_album_cards(
        &self,
        tracks: &[&RemoteTrack],
        show_yt: bool,
        max: usize,
        cell: f32,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        use mixtape_provider_ytmusic::ReleaseKind;
        let (kind, sort) = (self.search.kind, self.search.sort);
        if show_yt && !self.search.yt_albums.is_empty() {
            let mut albums: Vec<&mixtape_provider_ytmusic::AlbumSummary> =
                self.search.yt_albums.iter().filter(|a| kind.accepts(a.kind)).collect();
            order::sort_albums(&mut albums, sort);
            return albums
                .into_iter()
                .take(max)
                .enumerate()
                .map(|(i, a)| {
                    let id = a.id.clone();
                    let release = match a.kind {
                        ReleaseKind::Album => None,
                        ReleaseKind::Single => Some(t!("search-release-single")),
                        ReleaseKind::Ep => Some(t!("search-release-ep")),
                    };
                    let parts: Vec<String> = release
                        .into_iter()
                        .chain((!a.artist.is_empty()).then(|| a.artist.clone()))
                        .chain(a.year.clone())
                        .collect();
                    self.collection_card(
                        ("yt-album", i),
                        &a.title,
                        &parts.join(" · "),
                        a.thumbnail.as_deref(),
                        false,
                        cell,
                        move |this, cx| this.open_album(id.clone(), cx),
                        cx,
                    )
                })
                .collect();
        }
        // Without the service's albums, the tracks' ones are plain albums.
        if !kind.accepts(ReleaseKind::Album) {
            return Vec::new();
        }
        let mut seen: Vec<String> = Vec::new();
        let mut album_tracks: Vec<&RemoteTrack> = tracks
            .iter()
            .copied()
            .filter(|t| match &t.album {
                Some(a) if !seen.contains(a) => {
                    seen.push(a.clone());
                    true
                }
                _ => false,
            })
            .collect();
        match sort {
            SearchSort::Title => {
                album_tracks.sort_by_key(|t| t.album.as_deref().unwrap_or_default().to_lowercase())
            }
            SearchSort::Artist => album_tracks.sort_by_key(|t| t.artist.to_lowercase()),
            _ => {}
        }
        album_tracks
            .iter()
            .take(max)
            .enumerate()
            .map(|(i, t)| self.album_card(i, t, cell, cx).into_any_element())
            .collect()
    }
}
