//! De la piste en cours et des choix de l'utilisateur à l'activité Discord.
//! Pure : tout ce qui vient de l'interface (textes traduits, pochette, lien) arrive
//! dans [`Facts`] et [`Texts`], ce qui permet de la tester et d'en faire l'aperçu des réglages.

use mixtape_core::ProviderId;

use super::activity::{Activity, Button, Timeline};
use mixtape_userdata::settings::DiscordSettings;

/// Clé de l'image de l'application Discord, montrée quand il n'y a pas de pochette.
pub const LOGO_KEY: &str = "mixtape";
/// Clé de l'icône « pause » de l'application Discord.
pub const PAUSE_KEY: &str = "pause";

/// Ce qu'on sait de la lecture.
#[derive(Debug, Clone)]
pub struct Facts {
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub provider: ProviderId,
    pub provider_name: String,
    /// Adresse https de la pochette chez le service ; jamais un fichier du disque.
    pub artwork_url: Option<String>,
    /// Page de la piste chez son service.
    pub link: Option<String>,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    /// Heure actuelle, en secondes depuis l'époque Unix.
    pub now_secs: u64,
}

/// Textes traduits.
#[derive(Debug, Clone)]
pub struct Texts {
    /// Montré à la place du titre quand l'utilisateur le cache.
    pub hidden_title: String,
    pub paused: String,
    /// Libellé du bouton (« Écouter sur Spotify »).
    pub button: String,
}

fn service_key(p: ProviderId) -> &'static str {
    match p {
        ProviderId::Spotify => "spotify",
        ProviderId::YtMusic => "ytmusic",
        ProviderId::SoundCloud => "soundcloud",
        ProviderId::AppleMusic => "applemusic",
        ProviderId::Deezer => "deezer",
        ProviderId::Tidal => "tidal",
        ProviderId::Local => "local",
    }
}

fn non_empty(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

/// L'activité à montrer, ou `None` : rien (réglage coupé, fichier local non partagé,
/// pause qu'on ne veut pas montrer).
pub fn compose(
    facts: &Facts,
    settings: &DiscordSettings,
    texts: &Texts,
) -> Option<Activity> {
    if !settings.enabled
        || (facts.provider == ProviderId::Local && !settings.share_local_files)
        || (!facts.playing && !settings.keep_when_paused)
    {
        return None;
    }
    let details = if settings.show_title { non_empty(&facts.title) } else { None }
        .unwrap_or_else(|| texts.hidden_title.clone());
    let state = settings.show_artist.then(|| non_empty(&facts.artist)).flatten();
    let cover = settings
        .show_artwork
        .then(|| facts.artwork_url.clone())
        .flatten()
        .filter(|u| u.starts_with("https://"));
    let large_text = settings.show_album.then(|| facts.album.as_deref().and_then(non_empty));
    let (small_image, small_text) = if !facts.playing {
        (Some(PAUSE_KEY.to_owned()), Some(texts.paused.clone()))
    } else if settings.show_service {
        (Some(service_key(facts.provider).to_owned()), non_empty(&facts.provider_name))
    } else {
        (None, None)
    };
    let timeline = (facts.playing && settings.show_progress).then(|| {
        let start = facts.now_secs.saturating_sub(facts.position_ms / 1000);
        let end = (facts.duration_ms > 0).then(|| start + facts.duration_ms / 1000);
        Timeline { start, end }
    });
    let button = settings
        .show_link
        .then(|| facts.link.clone())
        .flatten()
        .map(|url| Button { label: texts.button.clone(), url });
    Some(Activity {
        details,
        state,
        large_image: Some(cover.unwrap_or_else(|| LOGO_KEY.to_owned())),
        large_text: large_text.flatten(),
        small_image,
        small_text,
        paused: !facts.playing,
        timeline,
        button,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    fn facts() -> Facts {
        Facts {
            title: "Septembre".into(),
            artist: "Clair".into(),
            album: Some("Saison".into()),
            provider: ProviderId::Spotify,
            provider_name: "Spotify".into(),
            artwork_url: Some("https://example.org/c.jpg".into()),
            link: Some("https://open.spotify.com/track/x".into()),
            playing: true,
            position_ms: 30_000,
            duration_ms: 200_000,
            now_secs: 10_000,
        }
    }

    fn texts() -> Texts {
        Texts {
            hidden_title: "Écoute de la musique".into(),
            paused: "En pause".into(),
            button: "Écouter sur Spotify".into(),
        }
    }

    fn on() -> DiscordSettings {
        DiscordSettings { enabled: true, ..Default::default() }
    }

    #[test]
    fn nothing_is_shown_unless_enabled() {
        assert!(compose(&facts(), &DiscordSettings::default(), &texts()).is_none());
    }

    #[test]
    fn everything_on_shows_everything() {
        let a = compose(&facts(), &on(), &texts()).unwrap();
        assert_eq!(a.details, "Septembre");
        assert_eq!(a.state.as_deref(), Some("Clair"));
        assert_eq!(a.large_image.as_deref(), Some("https://example.org/c.jpg"));
        assert_eq!(a.large_text.as_deref(), Some("Saison"));
        assert_eq!(a.small_image.as_deref(), Some("spotify"));
        assert_eq!(a.button.as_ref().map(|b| b.label.as_str()), Some("Écouter sur Spotify"));
        // Début = maintenant moins la position ; fin = début plus la durée.
        assert_eq!(a.timeline, Some(Timeline { start: 9_970, end: Some(10_170) }));
        assert!(!a.paused);
    }

    #[test]
    fn each_choice_hides_its_part() {
        let hidden = DiscordSettings {
            show_title: false,
            show_artist: false,
            show_album: false,
            show_artwork: false,
            show_progress: false,
            show_service: false,
            show_link: false,
            ..on()
        };
        let a = compose(&facts(), &hidden, &texts()).unwrap();
        assert_eq!(a.details, "Écoute de la musique");
        assert_eq!(a.state, None);
        assert_eq!(a.large_text, None);
        assert_eq!(a.large_image.as_deref(), Some(LOGO_KEY));
        assert_eq!(a.small_image, None);
        assert_eq!(a.timeline, None);
        assert_eq!(a.button, None);
    }

    #[test]
    fn pause_keeps_or_clears_the_activity() {
        let paused = Facts { playing: false, ..facts() };
        let a = compose(&paused, &on(), &texts()).unwrap();
        assert!(a.paused);
        assert_eq!(a.timeline, None);
        assert_eq!(a.small_image.as_deref(), Some(PAUSE_KEY));
        assert_eq!(a.small_text.as_deref(), Some("En pause"));
        let drop = DiscordSettings { keep_when_paused: false, ..on() };
        assert!(compose(&paused, &drop, &texts()).is_none());
    }

    #[test]
    fn local_files_can_be_kept_private() {
        let local = Facts { provider: ProviderId::Local, ..facts() };
        assert!(compose(&local, &on(), &texts()).is_some());
        let private = DiscordSettings { share_local_files: false, ..on() };
        assert!(compose(&local, &private, &texts()).is_none());
    }

    #[test]
    fn insecure_cover_falls_back_to_the_logo() {
        let f = Facts {
            artwork_url: Some("http://example.org/c.jpg".into()),
            ..facts()
        };
        let a = compose(&f, &on(), &texts()).unwrap();
        assert_eq!(a.large_image.as_deref(), Some(LOGO_KEY));
    }

    #[test]
    fn unknown_duration_has_no_end() {
        let f = Facts { duration_ms: 0, ..facts() };
        let a = compose(&f, &on(), &texts()).unwrap();
        assert_eq!(a.timeline.map(|t| t.end), Some(None));
    }
}
