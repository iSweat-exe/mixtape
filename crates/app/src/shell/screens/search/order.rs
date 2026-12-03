//! Search results: what to show (songs, albums, EPs and singles, artists) and in which order.
//!
//! Pure functions, with no screen in them, so the rules are tested on their own.

use std::cmp::Ordering;

use mixtape_provider_ytmusic::{AlbumSummary, ReleaseKind};

use super::RemoteTrack;

/// Which kind of result the page shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchKind {
    /// Everything: top result, songs, artists and albums.
    #[default]
    All,
    Songs,
    Albums,
    /// EPs and singles.
    Singles,
    Artists,
}

impl SearchKind {
    pub const ALL: [Self; 5] = [Self::All, Self::Songs, Self::Albums, Self::Singles, Self::Artists];

    /// The orders that make sense for this kind of result.
    pub fn sorts(self) -> &'static [SearchSort] {
        match self {
            Self::All => &[SearchSort::Relevance, SearchSort::Title, SearchSort::Artist],
            Self::Songs => &[
                SearchSort::Relevance,
                SearchSort::Title,
                SearchSort::Artist,
                SearchSort::Duration,
            ],
            Self::Albums | Self::Singles => {
                &[SearchSort::Relevance, SearchSort::Title, SearchSort::Artist, SearchSort::Year]
            }
            Self::Artists => &[SearchSort::Relevance, SearchSort::Title],
        }
    }

    pub fn shows_songs(self) -> bool {
        matches!(self, Self::All | Self::Songs)
    }

    pub fn shows_artists(self) -> bool {
        matches!(self, Self::All | Self::Artists)
    }

    pub fn shows_albums(self) -> bool {
        matches!(self, Self::All | Self::Albums | Self::Singles)
    }

    /// Whether a release belongs to this kind of result.
    pub fn accepts(
        self,
        release: ReleaseKind,
    ) -> bool {
        match self {
            Self::All => true,
            Self::Albums => release == ReleaseKind::Album,
            Self::Singles => matches!(release, ReleaseKind::Single | ReleaseKind::Ep),
            Self::Songs | Self::Artists => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchSort {
    /// The order the services gave.
    #[default]
    Relevance,
    /// Title A to Z (name, for an artist).
    Title,
    /// Artist A to Z.
    Artist,
    /// Newest first (albums).
    Year,
    /// Shortest first (songs).
    Duration,
}

/// Case-insensitive comparison; empty values go last.
fn text_order(
    a: &str,
    b: &str,
) -> Ordering {
    match (a.is_empty(), b.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => a.to_lowercase().cmp(&b.to_lowercase()),
    }
}

/// Newest first; releases without a year go last.
fn year_order(
    a: Option<&str>,
    b: Option<&str>,
) -> Ordering {
    let year = |y: Option<&str>| y.and_then(|y| y.parse::<u32>().ok());
    match (year(a), year(b)) {
        (Some(a), Some(b)) => b.cmp(&a),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

/// Sorts songs. The sort is stable: equal songs stay in the services' order.
pub fn sort_tracks(
    tracks: &mut [&RemoteTrack],
    sort: SearchSort,
) {
    match sort {
        SearchSort::Relevance | SearchSort::Year => {}
        SearchSort::Title => tracks.sort_by(|a, b| text_order(&a.title, &b.title)),
        SearchSort::Artist => tracks.sort_by(|a, b| text_order(&a.artist, &b.artist)),
        // A duration of zero means "unknown": last.
        SearchSort::Duration => tracks.sort_by(|a, b| match (a.duration_ms, b.duration_ms) {
            (0, 0) => Ordering::Equal,
            (0, _) => Ordering::Greater,
            (_, 0) => Ordering::Less,
            (x, y) => x.cmp(&y),
        }),
    }
}

/// Sorts albums, EPs and singles.
pub fn sort_albums(
    albums: &mut [&AlbumSummary],
    sort: SearchSort,
) {
    match sort {
        SearchSort::Relevance | SearchSort::Duration => {}
        SearchSort::Title => albums.sort_by(|a, b| text_order(&a.title, &b.title)),
        SearchSort::Artist => albums.sort_by(|a, b| text_order(&a.artist, &b.artist)),
        SearchSort::Year => {
            albums.sort_by(|a, b| year_order(a.year.as_deref(), b.year.as_deref()));
        }
    }
}

/// Sorts artists by name; any other order keeps the services' one.
pub fn sort_names<T>(
    items: &mut [T],
    sort: SearchSort,
    name: impl Fn(&T) -> &str,
) {
    if sort == SearchSort::Title || sort == SearchSort::Artist {
        items.sort_by(|a, b| text_order(name(a), name(b)));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use mixtape_core::ProviderId;
    use mixtape_theme::Color;

    fn track(
        title: &str,
        artist: &str,
        duration_ms: u64,
    ) -> RemoteTrack {
        RemoteTrack {
            provider: ProviderId::YtMusic,
            id: format!("{title}-{artist}"),
            title: title.into(),
            artist: artist.into(),
            album: None,
            duration_ms,
            artwork_url: None,
            monogram: String::new(),
            color: Color::rgb(0, 0, 0),
            playable: true,
            artist_id: None,
            album_id: None,
            isrc: None,
        }
    }

    fn album(
        title: &str,
        artist: &str,
        year: Option<&str>,
        kind: ReleaseKind,
    ) -> AlbumSummary {
        AlbumSummary {
            id: title.into(),
            title: title.into(),
            artist: artist.into(),
            year: year.map(str::to_owned),
            thumbnail: None,
            kind,
        }
    }

    fn titles(tracks: &[&RemoteTrack]) -> Vec<String> {
        tracks.iter().map(|t| t.title.clone()).collect()
    }

    #[test]
    fn songs_sort_by_title_artist_and_duration() {
        let data = [
            track("beta", "Zed", 200_000),
            track("Alpha", "yan", 0),
            track("Gamma", "", 90_000),
            track("alpha", "Abe", 300_000),
        ];
        let all = || data.iter().collect::<Vec<_>>();

        let mut v = all();
        sort_tracks(&mut v, SearchSort::Relevance);
        assert_eq!(titles(&v), ["beta", "Alpha", "Gamma", "alpha"]);

        // Case does not matter; equal titles keep the services' order.
        sort_tracks(&mut v, SearchSort::Title);
        assert_eq!(titles(&v), ["Alpha", "alpha", "beta", "Gamma"]);

        let mut v = all();
        sort_tracks(&mut v, SearchSort::Artist);
        assert_eq!(titles(&v), ["alpha", "Alpha", "beta", "Gamma"], "no artist goes last");

        let mut v = all();
        sort_tracks(&mut v, SearchSort::Duration);
        assert_eq!(titles(&v), ["Gamma", "beta", "alpha", "Alpha"], "unknown duration goes last");
    }

    #[test]
    fn albums_sort_newest_first_and_missing_years_go_last() {
        let data = [
            album("B", "x", Some("2019"), ReleaseKind::Album),
            album("A", "y", None, ReleaseKind::Ep),
            album("C", "z", Some("2023"), ReleaseKind::Single),
            album("D", "w", Some("2021"), ReleaseKind::Album),
        ];
        let mut v: Vec<&AlbumSummary> = data.iter().collect();
        sort_albums(&mut v, SearchSort::Year);
        let order: Vec<_> = v.iter().map(|a| a.title.as_str()).collect();
        assert_eq!(order, ["C", "D", "B", "A"]);
        sort_albums(&mut v, SearchSort::Title);
        let order: Vec<_> = v.iter().map(|a| a.title.as_str()).collect();
        assert_eq!(order, ["A", "B", "C", "D"]);
        sort_albums(&mut v, SearchSort::Artist);
        let order: Vec<_> = v.iter().map(|a| a.artist.as_str()).collect();
        assert_eq!(order, ["w", "x", "y", "z"]);
    }

    #[test]
    fn names_only_sort_alphabetically() {
        let mut names = vec!["zoe", "Adam", "bob"];
        sort_names(&mut names, SearchSort::Relevance, |n| n);
        assert_eq!(names, ["zoe", "Adam", "bob"]);
        sort_names(&mut names, SearchSort::Title, |n| n);
        assert_eq!(names, ["Adam", "bob", "zoe"]);
    }

    #[test]
    fn each_kind_shows_what_it_says() {
        use ReleaseKind::{Album, Ep, Single};
        assert!(SearchKind::All.accepts(Album) && SearchKind::All.accepts(Ep));
        assert!(SearchKind::Albums.accepts(Album));
        assert!(!SearchKind::Albums.accepts(Ep) && !SearchKind::Albums.accepts(Single));
        assert!(SearchKind::Singles.accepts(Ep) && SearchKind::Singles.accepts(Single));
        assert!(!SearchKind::Singles.accepts(Album));
        assert!(SearchKind::Songs.shows_songs() && !SearchKind::Songs.shows_albums());
        assert!(SearchKind::Artists.shows_artists() && !SearchKind::Artists.shows_songs());
        assert!(!SearchKind::Albums.shows_artists());
    }

    #[test]
    fn every_kind_offers_relevance_first_and_only_fitting_orders() {
        for kind in SearchKind::ALL {
            assert_eq!(kind.sorts()[0], SearchSort::Relevance);
        }
        assert!(SearchKind::Songs.sorts().contains(&SearchSort::Duration));
        assert!(!SearchKind::Songs.sorts().contains(&SearchSort::Year));
        assert!(SearchKind::Albums.sorts().contains(&SearchSort::Year));
        assert!(!SearchKind::Artists.sorts().contains(&SearchSort::Artist));
    }
}
