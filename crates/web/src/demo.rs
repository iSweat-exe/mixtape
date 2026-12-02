//! Vue de démonstration : quelques composants du design system, avec des données factices.

use mixtape_core::ProviderId;
use mixtape_platform::{Location, Request};
use mixtape_ui::components::{Button, ButtonVariant, Cover, TrackRow, TrackState, format_duration};
use mixtape_ui::gpui::prelude::*;
use mixtape_ui::gpui::{Context, Window, div, px};
use mixtape_ui::{ActiveTheme, ToHsla};

/// Ce que la démo lit et écrit à travers `mixtape-platform`, pour prouver que
/// les réalisations web (localStorage, fetch) tiennent leur contrat.
pub struct Demo {
    /// Nombre d'ouvertures de cette page, gardé dans `Storage` (localStorage).
    launches: u32,
    /// Résultat d'un `fetch` de la page elle-même, par le trait `Http`.
    http: String,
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
        if let Err(e) = platform.storage.write(Location::Data, LAUNCHES_FILE, launches.to_string().as_bytes()) {
            log::warn!("stockage : {e}");
        }

        cx.spawn(async move |this, cx| {
            let reply = platform.http.send(Request::get("index.html").query("spike", "é &")).await;
            let text = match reply {
                Ok(r) => format!("fetch OK · HTTP {} · {} octets", r.status, r.body.len()),
                Err(e) => format!("fetch en échec : {e}"),
            };
            this.update(cx, |this, cx| {
                this.http = text;
                cx.notify();
            })
            .ok();
        })
        .detach();

        Self { launches, http: "fetch en cours…".into() }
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
                            .child(div().text_xl().child("Mixtape sur le web"))
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(colors.text_secondary.hsla())
                                    .child(format!(
                                        "GPUI dans le navigateur · {} titres factices · {}",
                                        TRACKS.len(),
                                        format_duration(TRACKS.iter().map(|t| t.2).sum())
                                    )),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(colors.text_secondary.hsla())
                                    .child(format!(
                                        "Storage : ouverture n°{} · Http : {}",
                                        self.launches, self.http
                                    )),
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(Button::new("play").label("Lecture"))
                    .child(
                        Button::new("shuffle")
                            .label("Aléatoire")
                            .variant(ButtonVariant::Secondary),
                    )
                    .child(Button::new("more").label("Plus").variant(ButtonVariant::Ghost)),
            )
            .child(div().flex().flex_col().children(rows))
    }
}
