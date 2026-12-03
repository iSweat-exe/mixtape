//! Settings › Playback: crossfade, equalizer, loudness, speed and pitch, autoplay.

use mixtape_audio::{EQ_BANDS, EQ_RANGE_DB, EqPreset};
use mixtape_ui::components::{
    Button, ButtonSize, ButtonVariant, Dropdown, Slider, Switch, VSlider,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, ToHsla};

use crate::settings::AudioSettings;
use crate::shell::AppShell;
use crate::shell::widgets::{card, heading, note};

/// Labels under the equalizer bands.
const BAND_LABELS: [&str; EQ_BANDS] =
    ["31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k"];

const SPEED_MIN: f32 = 0.5;
const SPEED_MAX: f32 = 2.0;
const SEMITONES_MAX: f32 = 12.0;

/// Slider position (0 to 1) of a value in `[min, max]`.
fn to_ratio(
    value: f32,
    min: f32,
    max: f32,
) -> f32 {
    ((value - min) / (max - min)).clamp(0.0, 1.0)
}

/// Value of a slider position, rounded to `step`.
fn from_ratio(
    ratio: f32,
    min: f32,
    max: f32,
    step: f32,
) -> f32 {
    let raw = min + ratio.clamp(0.0, 1.0) * (max - min);
    ((raw / step).round() * step).clamp(min, max)
}

/// "+2", "-3", "0".
fn signed(value: f32) -> String {
    if value > 0.0 { format!("+{value}") } else { format!("{value}") }
}

fn preset_label(preset: EqPreset) -> String {
    t!(&format!("eq-preset-{}", preset.id()))
}

impl AppShell {
    /// Applies the audio settings to the engine and saves them.
    pub(in crate::shell) fn audio_settings_changed(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.persist_settings();
        self.apply_audio_settings();
        cx.notify();
    }

    pub(in crate::shell) fn playback_tab(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let c = cx.theme().colors.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .max_w(px(860.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(22.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(c.text_primary.hsla())
                            .child(t!("playback-title")),
                    )
                    .child(note(t!("playback-intro"), cx)),
            )
            .child(self.crossfade_card(cx))
            .child(self.equalizer_card(cx))
            .child(self.sound_card(cx))
            .child(self.speed_card(cx))
            .child(self.radio_card(cx))
            .into_any_element()
    }

    fn crossfade_card(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        let a = &self.settings.audio;
        let secs = a
            .crossfade_secs
            .clamp(AudioSettings::MIN_CROSSFADE_SECS, AudioSettings::MAX_CROSSFADE_SECS);
        card(cx)
            .child(heading(t!("crossfade-title")))
            .child(
                Switch::new("sw-crossfade", a.crossfade)
                    .label(t!("crossfade-enable"))
                    .description(t!("crossfade-enable-desc"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings.audio.crossfade = !this.settings.audio.crossfade;
                        this.audio_settings_changed(cx);
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .when(!a.crossfade, |d| d.opacity(0.5))
                    .child(div().w(px(90.0)).child(note(t!("crossfade-length"), cx)))
                    .child(
                        div().flex_1().child(
                            Slider::new(
                                "crossfade-length",
                                to_ratio(
                                    secs,
                                    AudioSettings::MIN_CROSSFADE_SECS,
                                    AudioSettings::MAX_CROSSFADE_SECS,
                                ),
                            )
                            .disabled(!a.crossfade)
                            .on_change(cx.listener(
                                |this, v: &f32, _, cx| {
                                    this.settings.audio.crossfade_secs = from_ratio(
                                        *v,
                                        AudioSettings::MIN_CROSSFADE_SECS,
                                        AudioSettings::MAX_CROSSFADE_SECS,
                                        1.0,
                                    );
                                    this.audio_settings_changed(cx);
                                },
                            )),
                        ),
                    )
                    .child(
                        div()
                            .w(px(48.0))
                            .text_size(px(13.0))
                            .child(t!("crossfade-seconds", seconds = format!("{secs:.0}"))),
                    ),
            )
    }

    fn equalizer_card(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        let eq = &self.settings.audio.equalizer;
        let on = eq.enabled;
        let current = eq.preset();
        let preset_name = current.map_or_else(|| t!("eq-preset-custom"), preset_label);
        let mut dropdown = Dropdown::new("eq-preset", preset_name)
            .width(220.0)
            .open(self.eq_menu_open)
            .on_toggle(cx.listener(|this, open: &bool, _, cx| {
                this.eq_menu_open = *open;
                cx.notify();
            }))
            .on_select(cx.listener(|this, index: &usize, _, cx| {
                if let Some(preset) = EqPreset::ALL.get(*index) {
                    this.settings.audio.equalizer.apply_preset(*preset);
                    this.audio_settings_changed(cx);
                }
            }));
        for preset in EqPreset::ALL {
            dropdown = dropdown.entry(preset_label(preset), current == Some(preset));
        }

        let bands = div().flex().justify_between().gap(px(2.0)).children(
            eq.gains_db.iter().enumerate().map(|(band, gain)| {
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(cx.theme().colors.text_secondary.hsla())
                            .child(t!("eq-db", db = signed(*gain))),
                    )
                    .child(
                        VSlider::new(("eq-band", band), to_ratio(*gain, -EQ_RANGE_DB, EQ_RANGE_DB))
                            .disabled(!on)
                            .on_change(cx.listener(move |this, v: &f32, _, cx| {
                                let gain = from_ratio(*v, -EQ_RANGE_DB, EQ_RANGE_DB, 0.5);
                                this.settings.audio.equalizer.set_band(band, gain);
                                this.audio_settings_changed(cx);
                            })),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(cx.theme().colors.text_secondary.hsla())
                            .child(BAND_LABELS[band]),
                    )
            }),
        );

        let preamp = div()
            .flex()
            .items_center()
            .gap(px(14.0))
            .child(div().w(px(90.0)).child(note(t!("eq-preamp"), cx)))
            .child(
                div().flex_1().child(
                    Slider::new("eq-preamp", to_ratio(eq.preamp_db, -EQ_RANGE_DB, EQ_RANGE_DB))
                        .disabled(!on)
                        .on_change(cx.listener(|this, v: &f32, _, cx| {
                            this.settings.audio.equalizer.preamp_db =
                                from_ratio(*v, -EQ_RANGE_DB, EQ_RANGE_DB, 0.5);
                            this.audio_settings_changed(cx);
                        })),
                ),
            )
            .child(
                div()
                    .w(px(64.0))
                    .text_size(px(13.0))
                    .child(t!("eq-db", db = signed(eq.preamp_db))),
            );

        card(cx)
            .child(heading(t!("eq-title")))
            .child(
                Switch::new("sw-eq", on)
                    .label(t!("eq-enable"))
                    .description(t!("eq-enable-desc"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let eq = &mut this.settings.audio.equalizer;
                        eq.enabled = !eq.enabled;
                        this.audio_settings_changed(cx);
                    })),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .child(div().w(px(90.0)).child(note(t!("eq-preset"), cx)))
                    .child(dropdown)
                    .child(
                        Button::new("eq-reset")
                            .label(t!("eq-reset"))
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.settings.audio.equalizer.apply_preset(EqPreset::Flat);
                                this.audio_settings_changed(cx);
                            })),
                    ),
            )
            .child(div().when(!on, |d| d.opacity(0.5)).child(bands))
            .child(div().when(!on, |d| d.opacity(0.5)).child(preamp))
    }

    fn sound_card(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        let a = &self.settings.audio;
        card(cx)
            .child(heading(t!("sound-title")))
            .child(
                Switch::new("sw-limiter", a.limiter)
                    .label(t!("limiter-enable"))
                    .description(t!("limiter-enable-desc"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings.audio.limiter = !this.settings.audio.limiter;
                        this.audio_settings_changed(cx);
                    })),
            )
            .child(
                Switch::new("sw-normalize", a.normalize)
                    .label(t!("normalize-enable"))
                    .description(t!("normalize-enable-desc"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings.audio.normalize = !this.settings.audio.normalize;
                        this.audio_settings_changed(cx);
                    })),
            )
    }

    fn speed_card(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        let a = &self.settings.audio;
        let neutral = a.tuning().is_neutral();
        let slider_row = |label: String, slider: Slider, value: String| {
            div()
                .flex()
                .items_center()
                .gap(px(14.0))
                .child(div().w(px(90.0)).child(note(label, cx)))
                .child(div().flex_1().child(slider))
                .child(div().w(px(64.0)).text_size(px(13.0)).child(value))
        };
        card(cx)
            .child(heading(t!("speed-title")))
            .child(slider_row(
                t!("speed-label"),
                Slider::new("speed", to_ratio(a.speed, SPEED_MIN, SPEED_MAX)).on_change(
                    cx.listener(|this, v: &f32, _, cx| {
                        this.settings.audio.speed = from_ratio(*v, SPEED_MIN, SPEED_MAX, 0.05);
                        this.audio_settings_changed(cx);
                    }),
                ),
                t!("speed-value", speed = format!("{:.2}", a.speed)),
            ))
            .child(
                Switch::new("sw-keep-pitch", a.preserve_pitch)
                    .label(t!("speed-keep-pitch"))
                    .description(t!("speed-keep-pitch-desc"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.settings.audio.preserve_pitch = !this.settings.audio.preserve_pitch;
                        this.audio_settings_changed(cx);
                    })),
            )
            .child(slider_row(
                t!("pitch-label"),
                Slider::new("pitch", to_ratio(a.semitones, -SEMITONES_MAX, SEMITONES_MAX))
                    .on_change(cx.listener(|this, v: &f32, _, cx| {
                        this.settings.audio.semitones =
                            from_ratio(*v, -SEMITONES_MAX, SEMITONES_MAX, 1.0);
                        this.audio_settings_changed(cx);
                    })),
                t!("pitch-value", semitones = signed(a.semitones)),
            ))
            .child(
                div().flex().child(
                    Button::new("speed-reset")
                        .label(t!("speed-reset"))
                        .size(ButtonSize::Small)
                        .variant(ButtonVariant::Secondary)
                        .disabled(neutral && a.preserve_pitch)
                        .on_click(cx.listener(|this, _, _, cx| {
                            let a = &mut this.settings.audio;
                            a.speed = 1.0;
                            a.semitones = 0.0;
                            a.preserve_pitch = true;
                            this.audio_settings_changed(cx);
                        })),
                ),
            )
    }

    fn radio_card(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        card(cx).child(heading(t!("radio-title"))).child(
            Switch::new("sw-radio", self.settings.audio.radio)
                .label(t!("radio-enable"))
                .description(t!("radio-enable-desc"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.settings.audio.radio = !this.settings.audio.radio;
                    this.audio_settings_changed(cx);
                })),
        )
    }
}

#[cfg(test)]
mod tests {
    // No `use super::*`: it would bring in the `gpui::test` macro, which shadows `#[test]`.
    use super::{from_ratio, signed, to_ratio};

    #[test]
    fn sliders_map_to_values_and_back() {
        assert_eq!(from_ratio(0.0, -12.0, 12.0, 0.5), -12.0);
        assert_eq!(from_ratio(1.0, -12.0, 12.0, 0.5), 12.0);
        assert_eq!(from_ratio(0.5, -12.0, 12.0, 0.5), 0.0);
        // Rounded to the step, never out of range.
        assert_eq!(from_ratio(0.5 + 0.004, -12.0, 12.0, 0.5), 0.0);
        assert_eq!(from_ratio(7.0, 0.5, 2.0, 0.05), 2.0);
        assert_eq!(from_ratio(-3.0, 0.5, 2.0, 0.05), 0.5);
        for gain in [-12.0, -3.5, 0.0, 6.0, 12.0] {
            let back = from_ratio(to_ratio(gain, -12.0, 12.0), -12.0, 12.0, 0.5);
            assert!((back - gain).abs() < 1e-4, "{gain} -> {back}");
        }
    }

    #[test]
    fn signed_values_show_their_sign() {
        assert_eq!(signed(2.0), "+2");
        assert_eq!(signed(-3.5), "-3.5");
        assert_eq!(signed(0.0), "0");
    }
}
