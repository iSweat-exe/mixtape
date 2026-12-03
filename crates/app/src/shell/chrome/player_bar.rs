//! Player bar (84 px) and the mini player of the narrow layout.

use mixtape_core::{ProviderId, RepeatMode};
use mixtape_theme::Color;
use mixtape_ui::components::{
    Button, ButtonSize, ButtonVariant, Cover, Equalizer, Icon, IconButton, PlayToggle, Slider,
    format_duration,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::motion::{RiseSpec, Slot, rise_on};
use mixtape_ui::{ActiveTheme, IconName, ToHsla, icons};

use crate::shell::{AppShell, Layout, Screen};
use mixtape_p2p::Command;

/// Entry animation of the cover and title on each new track.
const TRACK_RISE: RiseSpec = RiseSpec {
    base_ms: 0.0,
    step_ms: 55.0,
    duration_ms: 380.0,
    distance: 16.0,
};

pub(in crate::shell) fn provider_name(p: ProviderId) -> String {
    match p {
        ProviderId::Spotify => "Spotify".into(),
        ProviderId::YtMusic => "YouTube Music".into(),
        ProviderId::SoundCloud => "SoundCloud".into(),
        ProviderId::AppleMusic => "Apple Music".into(),
        ProviderId::Deezer => "Deezer".into(),
        ProviderId::Tidal => "Tidal".into(),
        ProviderId::Local => t!("provider-local"),
    }
}

impl AppShell {
    fn play_button(
        &self,
        size: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let playing = self.is_playing();
        let enabled = self.playback.player.is_some()
            && !self.queue.is_empty()
            && !self.guest_denied(&Command::Pause);
        let label = if playing { t!("player-pause") } else { t!("player-play") };
        PlayToggle::new(if size > 42.0 { "play" } else { "play-mini" }, size, playing, label)
            .enabled(enabled)
            .on_click(cx.listener(|this, _, _, cx| this.toggle_play(cx)))
    }

    fn repeat_label(&self) -> String {
        match self.queue.repeat() {
            RepeatMode::Off => t!("player-repeat"),
            RepeatMode::All => t!("player-repeat-all"),
            RepeatMode::One => t!("player-repeat-one"),
        }
    }

    pub(in crate::shell) fn player_bar(
        &self,
        layout: Layout,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let now = self.now_playing();
        let sage = Color::rgb(0x8F, 0xB8, 0xA8);
        let mono = theme.typography.font_mono.clone();
        let show_extras = layout == Layout::Wide;
        // Guest without the right to change track: the queue belongs to the host, so next,
        // shuffle and repeat are greyed out.
        let deny_skip = self.guest_denied(&Command::Skip);

        let left = self.player_bar_left(&now, show_extras, cx);

        let (position, duration) = now
            .as_ref()
            .map_or((0, 0), |n| (n.position_ms.min(n.duration_ms), n.duration_ms));
        let controls = self.player_bar_controls(deny_skip, duration, &mono, position, cx);

        let extras = self.player_bar_extras(show_extras, cx);

        div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(px(24.0))
            .h(px(84.0))
            .px(px(20.0))
            .map(|d| {
                if self.visuals.current.is_some() {
                    // Image background: the veil thickens downward, without a line.
                    d.bg(linear_gradient(
                        180.0,
                        linear_color_stop(c.surface.mix(Color::BLACK, 0.3).alpha(0.18), 0.0),
                        linear_color_stop(c.surface.mix(Color::BLACK, 0.3).alpha(0.5), 1.0),
                    ))
                    .border_t_1()
                    .border_color(c.text_primary.alpha(0.04))
                } else {
                    d.bg(c.surface.mix(Color::BLACK, 0.3).alpha(0.8))
                        .border_t_1()
                        .border_color(sage.alpha(0.25))
                }
            })
            .child(left)
            .child(controls)
            .child(extras)
    }

    fn player_bar_left(
        &self,
        now: &Option<crate::shell::playback::NowPlaying>,
        show_extras: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let c = &theme.colors;
        match &now {
            Some(now) => {
                // New track: cover, then title slide in place, one after the other.
                let track_key = {
                    use std::hash::{Hash, Hasher};
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    (&now.title, &now.artist).hash(&mut h);
                    h.finish()
                };
                let slot = |index| Slot { scope: "bar-track", key: track_key, index };
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(12.0))
                    .min_w_0()
                    .flex_1()
                    .child(rise_on(
                        TRACK_RISE,
                        slot(0),
                        div()
                            .id("bar-cover")
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.open_full_player(crate::fullscreen::FullTab::Lyrics, cx)
                            }))
                            .child(
                                Cover::new(now.monogram.clone(), now.color)
                                    .size(px(52.0))
                                    .image(now.image.clone()),
                            ),
                        1.0,
                        cx,
                    ))
                    .child(rise_on(
                        TRACK_RISE,
                        slot(1),
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(3.0))
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .min_w_0()
                                    .when(now.playing, |d| d.child(Equalizer::new("bar-eq")))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(14.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(now.title.clone()),
                                    ),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(now.artist.clone()),
                            )
                            .when(show_extras, |d| {
                                d.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .text_size(px(11.0))
                                        .text_color(c.text_secondary.hsla())
                                        .child(icons::service_icon(now.provider))
                                        .child(match now.fallback_from {
                                            // Track replayed elsewhere: say where it comes from.
                                            Some(origin) => t!(
                                                "player-via-fallback",
                                                service = provider_name(now.provider),
                                                origin = provider_name(origin)
                                            ),
                                            None => provider_name(now.provider),
                                        }),
                                )
                            }),
                        1.0,
                        cx,
                    ))
                    .child(
                        IconButton::new("like", IconName::Heart, t!("player-like"))
                            .ripple()
                            .active(self.is_liked())
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_like(cx))),
                    )
            }
            None => div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(12.0))
                .min_w_0()
                .flex_1()
                .child(
                    div()
                        .text_size(px(13.0))
                        .text_color(c.text_secondary.hsla())
                        .child(t!("player-nothing")),
                )
                .when(self.playback.player.is_some(), |d| {
                    d.child(
                        Button::new("add-files-bar")
                            .label(t!("player-add-files"))
                            .icon(IconName::Plus)
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| this.open_files(cx))),
                    )
                }),
        }
    }

    fn player_bar_controls(
        &self,
        deny_skip: bool,
        duration: u64,
        mono: &str,
        position: u64,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let c = &theme.colors;
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.0))
            .flex_1()
            .min_w(px(320.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        IconButton::new("shuffle", IconName::Shuffle, t!("player-shuffle"))
                            .active(self.queue.shuffle())
                            .disabled(deny_skip)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_shuffle(cx))),
                    )
                    .child(
                        IconButton::new("prev", IconName::Previous, t!("player-previous"))
                            .size(px(40.0), px(20.0))
                            .color(c.text_primary.hsla())
                            .disabled(self.guest_denied(&Command::Previous))
                            .on_click(cx.listener(|this, _, _, cx| this.previous(cx))),
                    )
                    .child(self.play_button(44.0, cx))
                    .child(
                        IconButton::new("next", IconName::Next, t!("player-next"))
                            .size(px(40.0), px(20.0))
                            .color(c.text_primary.hsla())
                            .disabled(deny_skip)
                            .on_click(cx.listener(|this, _, _, cx| this.next(cx))),
                    )
                    .child(
                        div()
                            .relative()
                            .child(
                                IconButton::new("repeat", IconName::Repeat, self.repeat_label())
                                    .active(self.queue.repeat() != RepeatMode::Off)
                                    .disabled(deny_skip)
                                    .on_click(cx.listener(|this, _, _, cx| this.cycle_repeat(cx))),
                            )
                            // Repeat one track: small "1" on the icon.
                            .when(self.queue.repeat() == RepeatMode::One, |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .top(px(4.0))
                                        .right(px(4.0))
                                        .text_size(px(9.0))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(c.accent.hsla())
                                        .child("1"),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .w_full()
                    .max_w(px(520.0))
                    .font_family(mono.to_owned())
                    .text_size(px(11.0))
                    .text_color(c.text_secondary.hsla())
                    .child(format_duration(position))
                    .child(
                        div().flex_1().child(
                            Slider::new(
                                "seek",
                                if duration > 0 { position as f32 / duration as f32 } else { 0.0 },
                            )
                            .emphasized(true)
                            .thumb_always(true)
                            .disabled(self.guest_denied(&Command::Seek(0)))
                            .on_change(cx.listener(|this, v: &f32, _, cx| this.seek_ratio(*v, cx))),
                        ),
                    )
                    .child(format_duration(duration)),
            )
    }

    fn player_bar_extras(
        &self,
        show_extras: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let c = &theme.colors;
        div()
            .flex()
            .flex_row()
            .flex_1()
            .min_w_0()
            .items_center()
            .justify_end()
            .gap(px(6.0))
            .when(show_extras && self.lib.analyzing > 0, |d| {
                d.child(
                    div()
                        .mr(px(6.0))
                        .text_size(px(12.0))
                        .text_color(c.text_secondary.hsla())
                        .child(t!("files-analyzing", count = self.lib.analyzing)),
                )
            })
            .when(show_extras, |d| {
                // Listening session in progress: its participants; otherwise online friends.
                let in_session = self.social.listen.is_some();
                let online = self.listen_participants().unwrap_or_else(|| {
                    self.social
                        .friends
                        .iter()
                        .filter(|f| f.online())
                        .map(|f| {
                            let name = crate::shell::widgets::person(f.pseudo.as_deref(), &f.user);
                            crate::shell::widgets::peer_for(&name, &f.user, Some(true))
                        })
                        .collect()
                });
                d.child(
                    div()
                        .id("bar-session")
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .h(px(32.0))
                        .px(px(12.0))
                        .mr(px(4.0))
                        .rounded_full()
                        .border_1()
                        .border_color(c.text_primary.alpha(0.1))
                        .text_size(px(13.0))
                        .cursor_pointer()
                        .hover(|s| s.bg(gpui::white().opacity(0.05)))
                        .when(in_session, |d| d.border_color(c.accent.alpha(0.5)))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.navigate(
                                if in_session { Screen::Listen } else { Screen::Friends },
                                cx,
                            )
                        }))
                        .child(
                            Icon::new(if in_session {
                                IconName::Headphones
                            } else {
                                IconName::Users
                            })
                            .size(px(15.0)),
                        )
                        .child(t!("player-session", count = online.len())),
                )
                .child(
                    IconButton::new("lyrics", IconName::Message, t!("player-lyrics"))
                        .active(self.full_player.is_some())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.open_full_player(crate::fullscreen::FullTab::Lyrics, cx)
                        })),
                )
            })
            .child(
                IconButton::new("queue", IconName::Queue, t!("player-queue"))
                    .active(self.screen == Screen::Queue)
                    .on_click(cx.listener(|this, _, _, cx| this.navigate(Screen::Queue, cx))),
            )
            .child(IconButton::new("output", IconName::Volume, t!("out-title")).on_click(
                cx.listener(|this, _, window, cx| {
                    this.refresh_outputs();
                    this.open_modal(crate::shell::overlay::Modal::Output, window, cx)
                }),
            ))
            .child(
                div().w(px(96.0)).child(
                    Slider::new("volume", self.playback.volume)
                        .on_change(cx.listener(|this, v: &f32, _, cx| this.set_volume(*v, cx))),
                ),
            )
    }

    /// Floating mini player (narrow layout): cover, title, play, next.
    pub(in crate::shell) fn mini_player(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let now = self.now_playing();
        let progress =
            now.as_ref().map_or(0.0, |n| n.position_ms as f32 / n.duration_ms.max(1) as f32);
        let (title, artist) = now
            .as_ref()
            .map_or((t!("player-nothing"), String::new()), |n| (n.title.clone(), n.artist.clone()));
        div().px(px(10.0)).pb(px(8.0)).child(
            div()
                .relative()
                .flex()
                .items_center()
                .gap(px(12.0))
                .h(px(64.0))
                .px(px(14.0))
                .rounded(px(14.0))
                .overflow_hidden()
                .bg(c.surface.mix(Color::BLACK, 0.3).alpha(0.92))
                .border_1()
                .border_color(c.text_primary.alpha(0.08))
                .children(now.as_ref().map(|n| {
                    Cover::new(n.monogram.clone(), n.color).size(px(40.0)).image(n.image.clone())
                }))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.0))
                                .text_color(c.text_secondary.hsla())
                                .child(artist),
                        ),
                )
                .child(self.play_button(40.0, cx))
                .child(
                    IconButton::new("next-mini", IconName::Next, t!("player-next"))
                        .color(c.text_primary.hsla())
                        .disabled(self.guest_denied(&Command::Skip))
                        .round()
                        .on_click(cx.listener(|this, _, _, cx| this.next(cx))),
                )
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .h(px(2.0))
                        .w(relative(progress.clamp(0.0, 1.0)))
                        .bg(c.accent.hsla()),
                ),
        )
    }
}
