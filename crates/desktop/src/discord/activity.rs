//! What Discord displays: a ready-to-send activity, with nothing from the UI.

use serde_json::{Value, json};

/// Discord's limit for `details` and `state` (in characters); below 2, it refuses.
const TEXT_MAX: usize = 128;
const TEXT_MIN: usize = 2;
/// Image address accepted by Discord.
const URL_MAX: usize = 256;
/// Position drift tolerated before resending the activity (seconds). Below this threshold
/// Discord's progress bar is already right, and we avoid pointless sends.
const DRIFT_SECS: u64 = 2;

/// Progress bar: start of the track (as if it had started at that moment) and end if the
/// duration is known. In seconds since the Unix epoch.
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
    /// https address, or key of an image declared in the Discord application.
    pub large_image: Option<String>,
    pub large_text: Option<String>,
    pub small_image: Option<String>,
    pub small_text: Option<String>,
    /// Playback paused: the activity stays shown, without the progress bar.
    pub paused: bool,
    pub timeline: Option<Timeline>,
    pub button: Option<Button>,
}

impl Activity {
    /// Two activities that display the same way: the progress may have drifted by a few
    /// seconds without Discord needing an update.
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

    /// Value of `args.activity` for the `SET_ACTIVITY` command.
    pub(super) fn to_json(&self) -> Value {
        let mut map = serde_json::Map::new();
        // 2: "Listening".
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
            // Discord caps a button label at 32 characters.
            let label: String = b.label.chars().take(32).collect();
            map.insert("buttons".into(), json!([{ "label": label, "url": b.url }]));
        }
        Value::Object(map)
    }
}

fn is_https(s: &str) -> bool {
    s.starts_with("https://")
}

/// Text as Discord accepts it: trimmed, 2 to 128 characters, never empty.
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
        // A single letter: non-breaking space to reach the minimum.
        format!("{text}\u{a0}")
    } else {
        text.to_owned()
    })
}

/// Short-enough https address, or image key as is.
fn image(value: Option<&str>) -> Option<String> {
    let v = value?.trim();
    if v.is_empty() || v.len() > URL_MAX {
        return None;
    }
    // An insecure address is never sent; a key contains none.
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
                label: "Listen on Spotify".into(),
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
            assert!(v.get(key).is_none(), "{key} should not be sent");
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
        assert!(!a.same_as(&b), "a jump in the track must be resent");
        let mut c = a.clone();
        c.paused = true;
        c.timeline = None;
        assert!(!a.same_as(&c));
    }
}
