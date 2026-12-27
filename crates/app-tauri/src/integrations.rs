//! What reaches outside the window: system notifications and Discord Rich Presence.

use mixtape_engine::TrackDto;
use mixtape_userdata::settings::DiscordSettings;
use serde::{Deserialize, Serialize};
use tauri_plugin_notification::NotificationExt;

use crate::AppHandle;

/// Not on the main thread: a phone waits there for the answer to its permission question.
#[tauri::command]
pub async fn notify(
    app: AppHandle,
    title: String,
    body: String,
) -> Result<(), String> {
    let notifications = app.notification();
    // Phones ask the first time; computers answer "granted" at once.
    let _ = notifications.request_permission();
    notifications
        .builder()
        .title(title)
        .body(body)
        .show()
        .map_err(|e| e.to_string())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Listening {
    track: TrackDto,
    /// Name of the service as shown, and on the button.
    service: String,
    playing: bool,
    position_ms: u64,
    duration_ms: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PresenceTexts {
    hidden_title: String,
    paused: String,
    button: String,
}

/// The activity as Discord shows it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresenceCard {
    details: String,
    state: Option<String>,
    large_text: Option<String>,
    small_text: Option<String>,
    button: Option<String>,
    progress: bool,
    artwork: Option<String>,
}

#[cfg(desktop)]
mod discord {
    use std::sync::OnceLock;
    use std::time::{SystemTime, UNIX_EPOCH};

    use mixtape_core::ProviderId;
    use mixtape_desktop::discord::{Activity, Facts, Presence, Texts, compose};

    use super::{DiscordSettings, Listening, PresenceCard, PresenceTexts};

    fn presence() -> &'static Presence {
        static PRESENCE: OnceLock<Presence> = OnceLock::new();
        PRESENCE.get_or_init(Presence::start)
    }

    pub fn available() -> bool {
        presence().available()
    }

    /// The page of a track, for the services that have one anybody can open.
    fn link(
        provider: ProviderId,
        id: &str,
    ) -> Option<String> {
        match provider {
            ProviderId::Spotify => Some(format!("https://open.spotify.com/track/{id}")),
            ProviderId::YtMusic => Some(format!("https://music.youtube.com/watch?v={id}")),
            ProviderId::Deezer => Some(format!("https://www.deezer.com/track/{id}")),
            _ => None,
        }
    }

    fn activity(
        listening: Listening,
        texts: PresenceTexts,
        settings: &DiscordSettings,
    ) -> Option<Activity> {
        let track = listening.track.to_ref()?;
        let facts = Facts {
            title: listening.track.title,
            artist: listening.track.artist,
            // Tracks do not carry their album through the interface.
            album: None,
            provider: track.provider,
            provider_name: listening.service,
            link: link(track.provider, &track.id),
            artwork_url: track.artwork_url,
            playing: listening.playing,
            position_ms: listening.position_ms,
            duration_ms: listening.duration_ms,
            now_secs: SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()),
        };
        let texts = Texts {
            hidden_title: texts.hidden_title,
            paused: texts.paused,
            button: texts.button,
        };
        compose(&facts, settings, &texts)
    }

    /// Sends what plays to Discord, or with `preview` only says what it would show.
    pub fn show(
        listening: Option<Listening>,
        texts: PresenceTexts,
        mut settings: DiscordSettings,
        preview: bool,
    ) -> Option<PresenceCard> {
        settings.enabled |= preview;
        let activity = listening.and_then(|l| activity(l, texts, &settings));
        if !preview {
            presence().set(activity.clone());
        }
        activity.map(|a| PresenceCard {
            details: a.details,
            state: a.state,
            large_text: a.large_text,
            small_text: a.small_text,
            button: a.button.map(|b| b.label),
            progress: a.timeline.is_some(),
            artwork: a.large_image.filter(|i| i.starts_with("https://")),
        })
    }
}

/// Whether this build can talk to Discord at all.
#[tauri::command]
pub fn discord_available() -> bool {
    #[cfg(desktop)]
    return discord::available();
    #[cfg(mobile)]
    return false;
}

/// `settings` are the interface's, which may not be saved yet.
#[tauri::command]
pub fn discord_presence(
    listening: Option<Listening>,
    texts: PresenceTexts,
    settings: DiscordSettings,
    preview: bool,
) -> Option<PresenceCard> {
    #[cfg(desktop)]
    return discord::show(listening, texts, settings, preview);
    #[cfg(mobile)]
    {
        let _ = (listening, texts, settings, preview);
        None
    }
}
