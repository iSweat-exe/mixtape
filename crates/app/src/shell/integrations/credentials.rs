//! Identifiants des services : colle entre les réglages et le coffre de la
//! plateforme (`mixtape-userdata`) d'une part, les types propres à chaque provider
//! d'autre part.
//!
//! Les réglages et le coffre ne connaissent aucun provider : c'est ici, côté
//! interface, qu'on assemble un [`Credentials`] SoundCloud, une [`mixtape_provider_spotify::Config`]
//! ou des cookies YouTube Music à partir de ce qui est enregistré.

use mixtape_userdata::settings::{
    SPOTIFY_PLAYBACK, SPOTIFY_WEB, Settings, SoundCloudMode, SpotifyMode, YTMUSIC_COOKIES,
    load_chunked, load_secret, store_chunked,
};
use mixtape_provider_soundcloud::Credentials;

/// Identifiants SoundCloud complets, secret lu dans le coffre du système.
pub fn soundcloud_credentials(settings: &Settings) -> Option<Credentials> {
    let s = &settings.soundcloud;
    let id = s.client_id.trim();
    if id.is_empty() {
        return None;
    }
    match s.mode {
        SoundCloudMode::Off => None,
        SoundCloudMode::WebClientId => Some(Credentials::WebClientId(id.to_owned())),
        SoundCloudMode::Official => load_secret().map(|client_secret| Credentials::Official {
            client_id: id.to_owned(),
            client_secret,
        }),
    }
}

/// Compte Spotify connecté : Client ID et secrets du coffre.
pub fn spotify_config(settings: &Settings) -> Option<mixtape_provider_spotify::Config> {
    let client_id = match settings.spotify.mode {
        SpotifyMode::Official => {
            let id = settings.spotify.client_id.trim();
            if id.is_empty() {
                return None;
            }
            id.to_owned()
        }
        // Pas d'API Web : aucun Client ID.
        SpotifyMode::Unofficial => String::new(),
    };
    Some(mixtape_provider_spotify::Config {
        client_id,
        secrets: load_spotify_secrets()?,
        // Spotify peut remplacer le jeton de renouvellement : on garde le nouveau.
        on_refresh: Some(std::sync::Arc::new(|token: &str| {
            let _ = store_chunked(SPOTIFY_WEB, Some(token));
        })),
    })
}

// ------------------------------------------------------------ YouTube Music

/// Cookies de la session Google enregistrés, s'il y en a.
pub fn load_ytmusic_cookies() -> Option<mixtape_provider_ytmusic::Cookies> {
    let cookies = mixtape_provider_ytmusic::Cookies(load_chunked(YTMUSIC_COOKIES)?);
    cookies.is_valid().then_some(cookies)
}

/// Enregistre les cookies (ou les efface avec `None`).
pub fn store_ytmusic_cookies(cookies: Option<&mixtape_provider_ytmusic::Cookies>) -> Result<(), String> {
    store_chunked(YTMUSIC_COOKIES, cookies.map(|c| c.0.as_str()))
}

// ------------------------------------------------------------ Spotify

pub fn load_spotify_secrets() -> Option<mixtape_provider_spotify::Secrets> {
    // Connexion non officielle : lecture seule, pas de jeton d'API Web.
    let web_refresh = load_chunked(SPOTIFY_WEB).unwrap_or_default();
    let playback = load_chunked(SPOTIFY_PLAYBACK).map(mixtape_provider_spotify::PlaybackCredentials);
    (!web_refresh.is_empty() || playback.is_some())
        .then_some(mixtape_provider_spotify::Secrets { web_refresh, playback })
}

/// Enregistre les secrets Spotify (ou les efface avec `None`).
pub fn store_spotify_secrets(secrets: Option<&mixtape_provider_spotify::Secrets>) -> Result<(), String> {
    store_chunked(SPOTIFY_WEB, secrets.map(|s| s.web_refresh.as_str()))?;
    store_chunked(SPOTIFY_PLAYBACK, secrets.and_then(|s| s.playback.as_ref()).map(|p| p.0.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mixtape_userdata::settings::SoundCloudSettings;

    #[test]
    fn web_mode_needs_only_the_client_id() {
        let mut s = Settings::default();
        assert!(soundcloud_credentials(&s).is_none());
        s.soundcloud = SoundCloudSettings {
            mode: SoundCloudMode::WebClientId,
            client_id: "  cid  ".into(),
        };
        assert_eq!(soundcloud_credentials(&s), Some(Credentials::WebClientId("cid".into())));
        s.soundcloud.client_id.clear();
        assert!(soundcloud_credentials(&s).is_none());
    }

    #[test]
    fn spotify_needs_a_client_id() {
        let s = Settings::default();
        assert!(spotify_config(&s).is_none());
    }
}
