//! Barre de lecture (84 px) et mini-lecteur de la disposition étroite.

use mixtape_core::ProviderId;
use mixtape_theme::Color;
use mixtape_ui::components::{Cover, Equalizer, Icon, IconButton, Slider, format_duration};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla, icons};

use super::{AppShell, Layout};

fn provider_name(p: ProviderId) -> &'static str {
    match p {
        ProviderId::Spotify => "Spotify",
        ProviderId::YtMusic => "YouTube Music",
        ProviderId::SoundCloud => "SoundCloud",
    }
}

impl AppShell {
    fn play_button(&self, size: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let playing = self.player.playing;
        let label = if playing {
            t!("player-pause")
        } else {
            t!("player-play")
        };
        let hover = c.accent.mix(Color::WHITE, 0.14).hsla();
        div()
            .id("play")
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(size))
            .rounded_full()
            .bg(c.accent.hsla())
            .text_color(c.on_accent.hsla())
            .cursor_pointer()
            .focusable()
            .hover(move |s| s.bg(hover))
            .active(|s| s.opacity(0.9))
            .shadow(vec![BoxShadow {
                color: c.accent.alpha(0.24),
                offset: point(px(0.0), px(6.0)),
                blur_radius: px(20.0),
                spread_radius: px(0.0),
                inset: false,
            }])
            .tooltip({
                let label = SharedString::from(label);
                move |_, cx| cx.new(|_| super::pages::Tip(label.clone())).into()
            })
            .on_click(cx.listener(|this, _, _, cx| {
                this.player.playing = !this.player.playing;
                cx.notify();
            }))
            .child(
                Icon::new(if playing {
                    IconName::Pause
                } else {
                    IconName::Play
                })
                .size(px(size * 0.41)),
            )
    }

    pub(super) fn player_bar(&self, layout: Layout, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let track = self.current_track().clone();
        let duration = track.duration_ms;
        let position = self.player.position_ms.min(duration);
        let sage = Color::rgb(0x8F, 0xB8, 0xA8);
        let mono = theme.typography.font_mono.clone();
        let show_extras = layout == Layout::Wide;

        let now_playing = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(12.0))
            .min_w_0()
            .flex_1()
            .child(Cover::new(track.monogram, track.color).size(px(52.0)))
            .child(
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
                            .when(self.player.playing, |d| d.child(Equalizer::new("bar-eq")))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(track.title),
                            ),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(track.artist),
                    )
                    .when(track.provider != ProviderId::Spotify && show_extras, |d| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .text_size(px(11.0))
                                .text_color(c.text_secondary.hsla())
                                .child(icons::service_icon(track.provider))
                                .child(t!(
                                    "player-via",
                                    service = provider_name(track.provider),
                                    origin = "Spotify"
                                )),
                        )
                    }),
            )
            .child(
                IconButton::new("like", IconName::Heart, t!("player-like"))
                    .active(self.player.liked)
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.player.liked = !this.player.liked;
                        cx.notify();
                    })),
            );

        let controls = div()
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
                            .active(self.player.shuffle)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.player.shuffle = !this.player.shuffle;
                                cx.notify();
                            })),
                    )
                    .child(
                        IconButton::new("prev", IconName::Previous, t!("player-previous"))
                            .size(px(40.0), px(20.0))
                            .color(c.text_primary.hsla())
                            .on_click(cx.listener(|this, _, _, cx| {
                                // Comme les lecteurs habituels : retour au début d'abord.
                                if this.player.position_ms > 3_000 {
                                    this.player.position_ms = 0;
                                } else {
                                    this.skip(-1);
                                }
                                cx.notify();
                            })),
                    )
                    .child(self.play_button(44.0, cx))
                    .child(
                        IconButton::new("next", IconName::Next, t!("player-next"))
                            .size(px(40.0), px(20.0))
                            .color(c.text_primary.hsla())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.skip(1);
                                cx.notify();
                            })),
                    )
                    .child(
                        IconButton::new("repeat", IconName::Repeat, t!("player-repeat"))
                            .active(self.player.repeat)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.player.repeat = !this.player.repeat;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .w_full()
                    .max_w(px(520.0))
                    .font_family(mono.clone())
                    .text_size(px(11.0))
                    .text_color(c.text_secondary.hsla())
                    .child(format_duration(position))
                    .child(
                        div().flex_1().child(
                            Slider::new("seek", position as f32 / duration.max(1) as f32)
                                .buffered(0.7)
                                .emphasized(self.player.playing)
                                .on_change(cx.listener(move |this, v: &f32, _, cx| {
                                    this.player.position_ms = (*v as f64 * duration as f64) as u64;
                                    cx.notify();
                                })),
                        ),
                    )
                    .child(format_duration(duration)),
            );

        let extras =
            div()
                .flex()
                .flex_row()
                .flex_1()
                .min_w_0()
                .items_center()
                .justify_end()
                .gap(px(6.0))
                .when(show_extras, |d| {
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .h(px(26.0))
                            .px(px(10.0))
                            .mr(px(6.0))
                            .rounded_full()
                            .border_1()
                            .border_color(c.text_primary.alpha(0.07))
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(Icon::new(IconName::Users).size(px(14.0)))
                            .child(t!("player-session", count = 3)),
                    )
                    .child(IconButton::new(
                        "lyrics",
                        IconName::Lyrics,
                        t!("player-lyrics"),
                    ))
                })
                .child(
                    IconButton::new("queue", IconName::Queue, t!("player-queue")).on_click(
                        cx.listener(|this, _, _, cx| this.navigate(super::Screen::Queue, cx)),
                    ),
                )
                .child(
                    div()
                        .ml(px(6.0))
                        .text_color(c.text_secondary.hsla())
                        .child(Icon::new(IconName::Volume)),
                )
                .child(div().w(px(96.0)).child(
                    Slider::new("volume", self.player.volume).on_change(cx.listener(
                        |this, v: &f32, _, cx| {
                            this.player.volume = *v;
                            cx.notify();
                        },
                    )),
                ));

        div()
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .gap(px(24.0))
            .h(px(84.0))
            .px(px(20.0))
            .bg(c.surface.mix(Color::BLACK, 0.3).alpha(0.8))
            .border_t_1()
            .border_color(sage.alpha(0.25))
            .child(now_playing)
            .child(controls)
            .child(extras)
    }

    /// Mini-lecteur flottant (disposition étroite) : pochette, titre, lecture, suivant.
    pub(super) fn mini_player(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let track = self.current_track().clone();
        let progress = self.player.position_ms as f32 / track.duration_ms.max(1) as f32;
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
                .child(Cover::new(track.monogram, track.color).size(px(40.0)))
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
                                .child(track.title),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(px(11.0))
                                .text_color(c.text_secondary.hsla())
                                .child(track.artist),
                        ),
                )
                .child(self.play_button(40.0, cx))
                .child(
                    IconButton::new("next-mini", IconName::Next, t!("player-next"))
                        .color(c.text_primary.hsla())
                        .round()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.skip(1);
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .h(px(2.0))
                        .w(relative(progress))
                        .bg(c.accent.hsla()),
                ),
        )
    }
}
