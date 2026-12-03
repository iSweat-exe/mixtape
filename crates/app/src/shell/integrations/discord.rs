//! Discord Rich Presence : lien entre la lecture et le service `discord`, et
//! l'onglet Réglages › Discord (quoi montrer, aperçu).

use std::time::{SystemTime, UNIX_EPOCH};

use mixtape_core::ProviderId;
use mixtape_ui::components::{Cover, Switch, format_duration};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, ToHsla};

use crate::discord::{Activity, Facts, Texts, compose};
use crate::settings::DiscordSettings;
use crate::shell::AppShell;
use crate::shell::overlay::track_link;
use crate::shell::player_bar::provider_name;
use crate::shell::widgets::{card, heading, note};

/// Ce que l'aperçu des réglages montre : la piste en cours, ou un exemple.
struct Preview {
    activity: Option<Activity>,
    facts: Facts,
    monogram: String,
    color: mixtape_theme::Color,
    image: Option<std::path::PathBuf>,
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl AppShell {
    /// La lecture en cours, telle que Discord la verra.
    fn presence_facts(&self) -> Option<Facts> {
        let playing = self.now_playing()?;
        let track = self.queue.current()?;
        let artwork_url = self
            .catalog
            .get(&track.id)
            .filter(|r| r.provider == track.provider)
            .and_then(|r| self.artwork.url_for(r.provider, &r.id, r.artwork_url.as_deref()))
            .or_else(|| crate::artwork::url_of(track));
        // Piste rejouée ailleurs par repli : le lien serait celui d'un autre service.
        let link = (playing.fallback_from.is_none()
            && matches!(playing.provider, ProviderId::Spotify | ProviderId::YtMusic))
        .then(|| track_link(track));
        Some(Facts {
            title: playing.title,
            artist: playing.artist,
            album: playing.album,
            provider: playing.provider,
            provider_name: provider_name(playing.provider),
            artwork_url,
            link,
            playing: playing.playing,
            position_ms: playing.position_ms,
            duration_ms: playing.duration_ms,
            now_secs: now_secs(),
        })
    }

    fn presence_texts(facts: &Facts) -> Texts {
        Texts {
            hidden_title: t!("discord-hidden-title"),
            paused: t!("discord-paused"),
            button: t!("discord-button", service = facts.provider_name.clone()),
        }
    }

    /// À chaque battement : met à jour l'activité Discord (sans effet si rien n'a changé).
    pub(in crate::shell) fn sync_presence(&mut self) {
        if !self.settings.discord.enabled {
            self.presence.set(None);
            return;
        }
        let facts = self.presence_facts();
        // La piste reprise au lancement, en pause, n'est pas encore une écoute.
        if facts.as_ref().is_some_and(|f| f.playing) {
            self.presence_armed = true;
        }
        let activity = facts
            .filter(|_| self.presence_armed)
            .and_then(|f| compose(&f, &self.settings.discord, &Self::presence_texts(&f)));
        self.presence.set(activity);
    }

    /// Aperçu : la piste en cours si elle est là, sinon un exemple. Montré même quand
    /// Discord est coupé, pour qu'on voie ce que les réglages donneraient.
    fn discord_preview(
        &self,
        cx: &App,
    ) -> Preview {
        let settings = DiscordSettings { enabled: true, ..self.settings.discord.clone() };
        let (facts, monogram, color, image) = match (self.presence_facts(), self.now_playing()) {
            (Some(facts), Some(np)) => (facts, np.monogram, np.color, np.image),
            _ => (
                Facts {
                    title: t!("discord-sample-title"),
                    artist: t!("discord-sample-artist"),
                    album: Some(t!("discord-sample-album")),
                    provider: ProviderId::Spotify,
                    provider_name: provider_name(ProviderId::Spotify),
                    artwork_url: None,
                    link: Some("https://open.spotify.com".into()),
                    playing: true,
                    position_ms: 83_000,
                    duration_ms: 225_000,
                    now_secs: now_secs(),
                },
                "♪".into(),
                cx.theme().colors.accent,
                None,
            ),
        };
        let activity = compose(&facts, &settings, &Self::presence_texts(&facts));
        Preview { activity, facts, monogram, color, image }
    }

    // ── Réglages › Discord ────────────────────────────────────────────────

    pub(in crate::shell) fn discord_tab(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let c = cx.theme().colors.clone();
        let d = self.settings.discord.clone();
        let usable = self.presence.available();
        let master_on = d.enabled && usable;
        // Tout dépend de l'interrupteur principal.
        let switch = |i: usize, pref: Pref, enabled: bool, cx: &mut Context<Self>| {
            let toggle = pref.toggle;
            Switch::new(("discord-pref", i), pref.on)
                .label(pref.label)
                .description(pref.desc)
                .disabled(!enabled)
                .on_click(cx.listener(move |this, _, _, cx| {
                    toggle(&mut this.settings.discord);
                    this.persist_settings();
                    cx.notify();
                }))
        };
        let shown = show_prefs(&d);
        let behavior = behavior_prefs(&d);
        let first_behavior = shown.len() + 1;
        let master = Pref {
            on: d.enabled,
            label: t!("discord-enable"),
            desc: t!("discord-enable-desc"),
            toggle: |s| s.enabled = !s.enabled,
        };
        let prefs = card(cx)
            .flex_1()
            .min_w(px(340.0))
            .child(switch(0, master, usable, cx))
            .when(!usable, |card| card.child(note(t!("discord-unavailable"), cx)))
            .child(heading(t!("discord-show")))
            .children(shown.into_iter().enumerate().map(|(i, p)| switch(i + 1, p, master_on, cx)))
            .child(heading(t!("discord-behavior")))
            .children(
                behavior
                    .into_iter()
                    .enumerate()
                    .map(|(i, p)| switch(first_behavior + i, p, master_on, cx)),
            );
        let preview = card(cx)
            .flex_1()
            .min_w(px(340.0))
            .child(heading(t!("discord-preview")))
            .child(self.discord_preview_card(&self.discord_preview(cx), master_on, cx));
        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.text_secondary.hsla())
                            .child(t!("discord-eyebrow").to_uppercase()),
                    )
                    .child(
                        div()
                            .text_size(px(22.0))
                            .font_weight(FontWeight::BOLD)
                            .child(t!("discord-title")),
                    )
                    .child(div().max_w(px(620.0)).child(note(t!("discord-intro"), cx))),
            )
            .child(div().flex().flex_wrap().items_start().gap(px(20.0)).child(prefs).child(preview))
            .into_any_element()
    }

    /// Carte « Écoute » comme Discord la dessine, à partir de la même activité que l'envoi.
    fn discord_preview_card(
        &self,
        preview: &Preview,
        live: bool,
        cx: &App,
    ) -> Div {
        let c = &cx.theme().colors;
        let Some(activity) = &preview.activity else {
            return div().child(note(t!("discord-preview-none"), cx));
        };
        let line = |text: String, size: f32, strong: bool| {
            div()
                .text_size(px(size))
                .when(strong, |d| d.font_weight(FontWeight::SEMIBOLD))
                .when(!strong, |d| d.text_color(c.text_secondary.hsla()))
                .overflow_hidden()
                .text_ellipsis()
                .whitespace_nowrap()
                .child(text)
        };
        let progress = activity.timeline.map(|_| {
            let (position, total) = (preview.facts.position_ms, preview.facts.duration_ms);
            let ratio =
                if total > 0 { (position as f32 / total as f32).clamp(0.0, 1.0) } else { 0.0 };
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(11.0))
                .text_color(c.text_secondary.hsla())
                .child(format_duration(position))
                .child(
                    div().flex_1().h(px(4.0)).rounded_full().bg(c.text_primary.alpha(0.12)).child(
                        div().h_full().rounded_full().bg(c.accent.hsla()).w(relative(ratio)),
                    ),
                )
                .when(total > 0, |d| d.child(format_duration(total)))
        });
        div()
            .flex()
            .gap(px(12.0))
            .p(px(14.0))
            .rounded(px(12.0))
            .bg(c.surface.alpha(0.6))
            .when(!live, |d| d.opacity(0.6))
            .child(
                div().flex_none().child(
                    Cover::new(preview.monogram.clone(), preview.color)
                        .size(px(64.0))
                        .radius(px(8.0))
                        .image(preview.image.clone()),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.text_secondary.hsla())
                            .child(t!("discord-preview-listening").to_uppercase()),
                    )
                    .child(line(activity.details.clone(), 14.0, true))
                    .children(activity.state.clone().map(|s| line(s, 12.0, false)))
                    .children(activity.large_text.clone().map(|s| line(s, 12.0, false)))
                    .children(progress)
                    .children(activity.small_text.clone().map(|s| line(s, 11.0, false)))
                    .children(activity.button.as_ref().map(|b| {
                        div()
                            .mt(px(6.0))
                            .px(px(12.0))
                            .py(px(6.0))
                            .rounded(px(6.0))
                            .border_1()
                            .border_color(c.text_primary.alpha(0.2))
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(b.label.clone())
                    })),
            )
    }
}

/// Un interrupteur des réglages : état, textes et ce qu'il bascule.
struct Pref {
    on: bool,
    label: String,
    desc: String,
    toggle: fn(&mut DiscordSettings),
}

fn pref(
    on: bool,
    label: String,
    desc: String,
    toggle: fn(&mut DiscordSettings),
) -> Pref {
    Pref { on, label, desc, toggle }
}

/// Ce qui s'affiche.
fn show_prefs(d: &DiscordSettings) -> Vec<Pref> {
    vec![
        pref(d.show_title, t!("discord-show-title"), t!("discord-show-title-desc"), |s| {
            s.show_title = !s.show_title;
        }),
        pref(d.show_artist, t!("discord-show-artist"), t!("discord-show-artist-desc"), |s| {
            s.show_artist = !s.show_artist;
        }),
        pref(d.show_album, t!("discord-show-album"), t!("discord-show-album-desc"), |s| {
            s.show_album = !s.show_album;
        }),
        pref(d.show_artwork, t!("discord-show-artwork"), t!("discord-show-artwork-desc"), |s| {
            s.show_artwork = !s.show_artwork;
        }),
        pref(d.show_progress, t!("discord-show-progress"), t!("discord-show-progress-desc"), |s| {
            s.show_progress = !s.show_progress
        }),
        pref(d.show_service, t!("discord-show-service"), t!("discord-show-service-desc"), |s| {
            s.show_service = !s.show_service;
        }),
        pref(d.show_link, t!("discord-show-link"), t!("discord-show-link-desc"), |s| {
            s.show_link = !s.show_link;
        }),
    ]
}

/// Comportement : pause, fichiers locaux.
fn behavior_prefs(d: &DiscordSettings) -> Vec<Pref> {
    vec![
        pref(d.keep_when_paused, t!("discord-keep-paused"), t!("discord-keep-paused-desc"), |s| {
            s.keep_when_paused = !s.keep_when_paused
        }),
        pref(d.share_local_files, t!("discord-share-local"), t!("discord-share-local-desc"), |s| {
            s.share_local_files = !s.share_local_files
        }),
    ]
}
