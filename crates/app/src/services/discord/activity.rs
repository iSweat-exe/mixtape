//! Ce que Discord affiche : une activité prête à envoyer, sans rien de l'interface.

use serde_json::{Value, json};

/// Limite de Discord pour `details` et `state` (en caractères) ; en dessous de 2, il refuse.
const TEXT_MAX: usize = 128;
const TEXT_MIN: usize = 2;
/// Adresse d'image acceptée par Discord.
const URL_MAX: usize = 256;
/// Écart de position toléré avant de renvoyer l'activité (secondes) : sous ce seuil,
/// la barre de progression de Discord est déjà juste, et on évite des envois pour rien.
const DRIFT_SECS: u64 = 2;

/// Barre de progression : début de la piste (comme si elle avait démarré à ce moment)
/// et fin si la durée est connue. En secondes depuis l'époque Unix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timeline {
    pub start: u64,
    pub end: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Button {
    pub label: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    pub details: String,
    pub state: Option<String>,
    /// Adresse https, ou clé d'une image déclarée dans l'application Discord.
    pub large_image: Option<String>,
    pub large_text: Option<String>,
    pub small_image: Option<String>,
    pub small_text: Option<String>,
    /// Lecture en pause : l'activité reste affichée, sans barre de progression.
    pub paused: bool,
    pub timeline: Option<Timeline>,
    pub button: Option<Button>,
}

impl Activity {
    /// Deux activités qui s'affichent pareil : la progression peut avoir dérivé de
    /// quelques secondes sans que Discord ait besoin d'une mise à jour.
    pub fn same_as(
        &self,
        other: &Self,
    ) -> bool {
        let timeline = match (self.timeline, other.timeline) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                a.start.abs_diff(b.start) <= DRIFT_SECS
                    && match (a.end, b.end) {
                        (None, None) => true,
                        (Some(x), Some(y)) => x.abs_diff(y) <= DRIFT_SECS,
                        _ => false,
                    }
            }
            _ => false,
        };
        timeline
            && self.details == other.details
            && self.state == other.state
            && self.large_image == other.large_image
            && self.large_text == other.large_text
            && self.small_image == other.small_image
            && self.small_text == other.small_text
            && self.paused == other.paused
            && self.button == other.button
    }

    /// Valeur de `args.activity` de la commande `SET_ACTIVITY`.
    pub(super) fn to_json(&self) -> Value {
        let mut map = serde_json::Map::new();
        // 2 : « Écoute ».
        map.insert("type".into(), 2.into());
        map.insert("details".into(), fit(&self.details).unwrap_or_else(|| "—".into()).into());
        if let Some(state) = self.state.as_deref().and_then(fit) {
            map.insert("state".into(), state.into());
        }
        if let Some(t) = self.timeline {
            let mut stamps = json!({ "start": t.start });
            if let Some(end) = t.end {
                stamps["end"] = end.into();
            }
            map.insert("timestamps".into(), stamps);
        }
        let mut assets = serde_json::Map::new();
        for (key, value) in [
            ("large_image", image(self.large_image.as_deref())),
            ("large_text", self.large_text.as_deref().and_then(fit)),
            ("small_image", image(self.small_image.as_deref())),
            ("small_text", self.small_text.as_deref().and_then(fit)),
        ] {
            if let Some(v) = value {
                assets.insert(key.into(), v.into());
            }
        }
        if !assets.is_empty() {
            map.insert("assets".into(), assets.into());
        }
        if let Some(b) = self.button.as_ref().filter(|b| is_https(&b.url) && b.url.len() <= 512) {
            // Discord limite le libellé d'un bouton à 32 caractères.
            let label: String = b.label.chars().take(32).collect();
            map.insert("buttons".into(), json!([{ "label": label, "url": b.url }]));
        }
        Value::Object(map)
    }
}

fn is_https(s: &str) -> bool {
    s.starts_with("https://")
}

/// Texte tel que Discord l'accepte : espaces rognés, 2 à 128 caractères, jamais vide.
fn fit(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let count = text.chars().count();
    Some(if count > TEXT_MAX {
        let mut clipped: String = text.chars().take(TEXT_MAX - 1).collect();
        clipped.push('…');
        clipped
    } else if count < TEXT_MIN {
        // Une lettre seule : espace insécable pour atteindre le minimum.
        format!("{text}\u{a0}")
    } else {
        text.to_owned()
    })
}

/// Adresse https assez courte, ou clé d'image telle quelle.
fn image(value: Option<&str>) -> Option<String> {
    let v = value?.trim();
    if v.is_empty() || v.len() > URL_MAX {
        return None;
    }
    // Une adresse non sécurisée n'est jamais envoyée ; une clé n'en contient pas.
    (is_https(v) || !v.contains("://")).then(|| v.to_owned())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;

    fn sample() -> Activity {
        Activity {
            details: "Septembre".into(),
            state: Some("Clair".into()),
            large_image: Some("https://example.org/cover.jpg".into()),
            large_text: Some("Album".into()),
            small_image: Some("spotify".into()),
            small_text: Some("Spotify".into()),
            paused: false,
            timeline: Some(Timeline { start: 1_000, end: Some(1_200) }),
            button: Some(Button {
                label: "Écouter sur Spotify".into(),
                url: "https://open.spotify.com/track/x".into(),
            }),
        }
    }

    #[test]
    fn json_has_every_field() {
        let v = sample().to_json();
        assert_eq!(v["type"], 2);
        assert_eq!(v["details"], "Septembre");
        assert_eq!(v["state"], "Clair");
        assert_eq!(v["timestamps"]["start"], 1_000);
        assert_eq!(v["timestamps"]["end"], 1_200);
        assert_eq!(v["assets"]["large_image"], "https://example.org/cover.jpg");
        assert_eq!(v["assets"]["small_text"], "Spotify");
        assert_eq!(v["buttons"][0]["url"], "https://open.spotify.com/track/x");
    }

    #[test]
    fn optional_parts_are_left_out() {
        let a = Activity {
            state: None,
            large_image: None,
            large_text: None,
            small_image: None,
            small_text: None,
            timeline: None,
            button: None,
            ..sample()
        };
        let v = a.to_json();
        for key in ["state", "timestamps", "assets", "buttons"] {
            assert!(v.get(key).is_none(), "{key} ne devrait pas être envoyé");
        }
    }

    #[test]
    fn text_is_clamped_to_discord_limits() {
        assert_eq!(fit("  "), None);
        assert_eq!(fit("a").as_deref(), Some("a\u{a0}"));
        let long = "é".repeat(300);
        let clipped = fit(&long).unwrap();
        assert_eq!(clipped.chars().count(), TEXT_MAX);
        assert!(clipped.ends_with('…'));
    }

    #[test]
    fn insecure_or_long_addresses_are_dropped() {
        assert_eq!(image(Some("http://example.org/a.jpg")), None);
        assert_eq!(image(Some(&format!("https://e.org/{}", "a".repeat(300)))), None);
        assert_eq!(image(Some("mixtape")).as_deref(), Some("mixtape"));
        let mut a = sample();
        a.button.as_mut().unwrap().url = "http://example.org".into();
        assert!(a.to_json().get("buttons").is_none());
    }

    #[test]
    fn small_progress_drift_is_the_same_activity() {
        let a = sample();
        let mut b = a.clone();
        b.timeline = Some(Timeline { start: 1_001, end: Some(1_201) });
        assert!(a.same_as(&b));
        b.timeline = Some(Timeline { start: 1_030, end: Some(1_230) });
        assert!(!a.same_as(&b), "un saut dans la piste doit être renvoyé");
        let mut c = a.clone();
        c.paused = true;
        c.timeline = None;
        assert!(!a.same_as(&c));
    }
}
