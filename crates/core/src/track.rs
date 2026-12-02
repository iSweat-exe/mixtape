//! Références de pistes : la seule chose qui voyage entre amis.

use std::fmt;
use std::str::FromStr;

/// Service audio d'où vient une piste.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ProviderId {
    Spotify,
    YtMusic,
    SoundCloud,
    // Services prévus : le code les connaît (références de pistes, réglages,
    // repli) mais leur lecture n'est pas encore branchée. Voir `PLANNED` et
    // `docs/providers-futurs.md`.
    AppleMusic,
    Deezer,
    Tidal,
    /// Fichier sur l'ordinateur de l'utilisateur. Jamais partagé avec les amis :
    /// son identifiant est un chemin local.
    Local,
}

impl ProviderId {
    pub const ALL: [ProviderId; 7] = [
        Self::Spotify,
        Self::YtMusic,
        Self::SoundCloud,
        Self::AppleMusic,
        Self::Deezer,
        Self::Tidal,
        Self::Local,
    ];

    /// Les services de streaming, sans les fichiers locaux.
    pub const SERVICES: [ProviderId; 6] = [
        Self::Spotify,
        Self::YtMusic,
        Self::SoundCloud,
        Self::AppleMusic,
        Self::Deezer,
        Self::Tidal,
    ];

    /// Services prévus, pas encore jouables : ni connexion ni lecture. Leurs
    /// pistes (venues d'un ami) passent par le repli vers un service jouable.
    pub const PLANNED: [ProviderId; 3] = [Self::AppleMusic, Self::Deezer, Self::Tidal];

    /// Vrai si le service est prévu mais pas encore intégré.
    pub const fn is_planned(self) -> bool {
        matches!(self, Self::AppleMusic | Self::Deezer | Self::Tidal)
    }

    /// Vrai si une piste de cette source peut voyager dans une playlist partagée.
    pub const fn is_shareable(self) -> bool {
        !matches!(self, Self::Local)
    }

    /// Identifiant stable, utilisé dans les documents partagés.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Spotify => "spotify",
            Self::YtMusic => "ytmusic",
            Self::SoundCloud => "soundcloud",
            Self::AppleMusic => "applemusic",
            Self::Deezer => "deezer",
            Self::Tidal => "tidal",
            Self::Local => "local",
        }
    }
}

impl fmt::Display for ProviderId {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseProviderIdError(pub String);

impl fmt::Display for ParseProviderIdError {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(f, "provider inconnu : {:?}", self.0)
    }
}

impl std::error::Error for ParseProviderIdError {}

impl FromStr for ProviderId {
    type Err = ParseProviderIdError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|p| p.as_str() == s)
            .ok_or_else(|| ParseProviderIdError(s.to_owned()))
    }
}

/// Référence vers une piste chez un service : `{ provider, id }`, plus des
/// métadonnées copiées quand elles sont connues (pour l'affichage et le repli).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TrackRef {
    pub provider: ProviderId,
    pub id: String,
    pub isrc: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub duration_ms: Option<u32>,
    /// Pochette, quand le service la donne : voyage avec la piste (playlists
    /// partagées, écoute à plusieurs) pour que les pairs l'affichent aussi.
    pub artwork_url: Option<String>,
}

impl TrackRef {
    pub fn new(
        provider: ProviderId,
        id: impl Into<String>,
    ) -> Self {
        Self {
            provider,
            id: id.into(),
            isrc: None,
            title: None,
            artist: None,
            duration_ms: None,
            artwork_url: None,
        }
    }

    /// Deux références désignent la même piste si service et identifiant sont égaux,
    /// quelles que soient les métadonnées copiées.
    pub fn same_track(
        &self,
        other: &TrackRef,
    ) -> bool {
        self.provider == other.provider && self.id == other.id
    }
}

impl fmt::Display for TrackRef {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write!(f, "{}:{}", self.provider, self.id)
    }
}

/// Métadonnées complètes d'une piste, obtenues auprès du service.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrackMeta {
    pub title: String,
    pub artists: Vec<String>,
    pub album: Option<String>,
    pub duration_ms: Option<u32>,
    pub isrc: Option<String>,
    pub artwork_url: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn provider_id_round_trip() {
        for p in ProviderId::ALL {
            assert_eq!(p.as_str().parse::<ProviderId>(), Ok(p));
        }
        assert!("napster".parse::<ProviderId>().is_err());
    }

    #[test]
    fn planned_services_are_known_but_not_integrated() {
        for p in ProviderId::PLANNED {
            assert!(p.is_planned() && p.is_shareable());
            assert!(ProviderId::SERVICES.contains(&p));
        }
        assert!(!ProviderId::SoundCloud.is_planned() && !ProviderId::Local.is_planned());
        assert_eq!("tidal".parse(), Ok(ProviderId::Tidal));
    }

    #[test]
    fn same_track_ignores_metadata() {
        let a = TrackRef::new(ProviderId::Spotify, "xyz");
        let mut b = a.clone();
        b.title = Some("Titre".into());
        assert!(a.same_track(&b));
        assert_ne!(a, b);
        assert_eq!(a.to_string(), "spotify:xyz");
    }
}
