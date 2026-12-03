//! Demo view: a few design system components, with fake data.

use std::io::Cursor;
use std::time::Duration;

use mixtape_audio::{MediaHandle, PlaybackState, Player, SourceSpec, tone_wav};
use mixtape_core::ProviderId;
use mixtape_platform::{Location, Request};
use mixtape_ui::components::{Button, ButtonVariant, Cover, TrackRow, TrackState, format_duration};
use mixtape_ui::gpui::prelude::*;
use mixtape_ui::gpui::{Context, Window, div, px};
use mixtape_ui::{ActiveTheme, ToHsla};

/// What the demo reads and writes through `mixtape-platform`, to prove that the web
/// implementations (localStorage, fetch) honour their contract.
pub struct Demo {
    /// Number of openings of this page, kept in `Storage` (localStorage).
    launches: u32,
    /// Result of a `fetch` of the page itself, through the `Http` trait.
    http: String,
    /// Web Audio engine, created on the first click (the browser requires it).
    player: Option<Player>,
    /// Last audio error message, if any.
    audio_error: Option<String>,
}

const LAUNCHES_FILE: &str = "launches.txt";

impl Demo {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let platform = mixtape_platform::current();
        let launches = platform
            .storage
            .read(Location::Data, LAUNCHES_FILE)
            .ok()
            .flatten()
            .and_then(|b| String::from_utf8(b).ok())
            .and_then(|t| t.trim().parse::<u32>().ok())
            .unwrap_or(0)
            + 1;
        if let Err(e) =
            platform
                .storage
                .write(Location::Data, LAUNCHES_FILE, launches.to_string().as_bytes())
        {
            log::warn!("storage: {e}");
        }

        cx.spawn(async move |this, cx| {
            let reply = platform.http.send(Request::get("index.html").query("spike", "é &")).await;
            let text = match reply {
                Ok(r) => format!("fetch OK · HTTP {} · {} bytes", r.status, r.body.len()),
                Err(e) => format!("fetch failed: {e}"),
            };
            this.update(cx, |this, cx| {
                this.http = text;
                cx.notify();
            })
            .ok();
        })
        .detach();

        // Refreshes the playback state (position, level) ten times per second.
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(100)).await;
                if this.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();

        Self {
            launches,
            http: "fetch in progress…".into(),
            player: None,
            audio_error: None,
        }
    }

    /// Play / pause. The first call creates the engine, from a click.
    fn toggle(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let player = match &self.player {
            Some(p) => p.clone(),
            None => match Player::new() {
                Ok(p) => {
                    self.player = Some(p.clone());
                    p
                }
                Err(e) => {
                    self.audio_error = Some(e.to_string());
                    cx.notify();
                    return;
                }
            },
        };
        match player.status().state {
            PlaybackState::Playing => player.pause(),
            PlaybackState::Paused => player.play(),
            PlaybackState::Loading => {}
            PlaybackState::Idle | PlaybackState::Ended | PlaybackState::Error(_) => {
                // A tone generated in memory, at 44.1 kHz: the browser output is often
                // 48 kHz, which also exercises resampling.
                let wav = tone_wav(&[440.0, 660.0], 6.0, 44_100);
                let len = wav.len() as u64;
                let spec = SourceSpec::Media {
                    media: MediaHandle::new(Box::new(Cursor::new(wav)), len),
                    container: Some("wav".into()),
                };
                player.load(spec, false);
            }
        }
        self.audio_error = None;
        cx.notify();
    }

    fn audio_line(&self) -> String {
        if let Some(e) = &self.audio_error {
            return format!("Audio: error · {e}");
        }
        let Some(player) = &self.player else {
            return "Audio: click Play (the browser requires a user gesture)".into();
        };
        let status = player.status();
        let level = player.spectrum(8).into_iter().fold(0.0f32, f32::max);
        let duration = status.duration.map_or(0.0, |d| d.as_secs_f32());
        format!(
            "Audio: {:?} · {:.1} s / {:.1} s · {} Hz · level {:.2}",
            status.state,
            status.position.as_secs_f32(),
            duration,
            player.sample_rate(),
            level
        )
    }
}

const TRACKS: &[(&str, &str, u64, ProviderId)] = &[
    ("Midnight City", "M83", 244_000, ProviderId::Spotify),
    ("Intro", "The xx", 127_000, ProviderId::YtMusic),
    ("Pyramids", "Frank Ocean", 592_000, ProviderId::SoundCloud),
    ("Teardrop", "Massive Attack", 330_000, ProviderId::YtMusic),
];

impl Render for Demo {
    fn render(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let playing =
            self.player.as_ref().is_some_and(|p| p.status().state == PlaybackState::Playing);
        let audio_line = self.audio_line();
        let theme = cx.theme();
        let colors = &theme.colors;

        let rows = TRACKS.iter().enumerate().map(|(i, (title, artist, ms, provider))| {
            TrackRow::new(("track", i), i, *title, *artist)
                .provider(*provider)
                .duration_ms(*ms)
                .cover(title.chars().take(1).collect::<String>(), colors.accent)
                .state(if i == 1 { TrackState::Playing } else { TrackState::Rest })
        });

        div()
            .size_full()
            .bg(colors.surface.hsla())
            .font_family(theme.typography.font_ui.clone())
            .text_color(colors.text_primary.hsla())
            .flex()
            .flex_col()
            .gap_4()
            .p_8()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_4()
                    .child(Cover::new("M", colors.accent).size(px(64.0)).radius(px(10.0)))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(div().text_xl().child("Mixtape on the web"))
                            .child(div().text_sm().text_color(colors.text_secondary.hsla()).child(
                                format!(
                                    "GPUI in the browser · {} fake tracks · {}",
                                    TRACKS.len(),
                                    format_duration(TRACKS.iter().map(|t| t.2).sum())
                                ),
                            ))
                            .child(div().text_sm().text_color(colors.text_secondary.hsla()).child(
                                format!(
                                    "Storage: opening no. {} · Http: {}",
                                    self.launches, self.http
                                ),
                            ))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(colors.text_secondary.hsla())
                                    .child(audio_line),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        Button::new("play")
                            .label(if playing { "Pause" } else { "Play" })
                            .on_click(cx.listener(|this, _, _, cx| this.toggle(cx))),
                    )
                    .child(
                        Button::new("shuffle").label("Shuffle").variant(ButtonVariant::Secondary),
                    )
                    .child(Button::new("more").label("More").variant(ButtonVariant::Ghost)),
            )
            .child(div().flex().flex_col().children(rows))
    }
}
