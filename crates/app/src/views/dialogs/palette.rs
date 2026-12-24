//! Command palette and audio output picker.

use mixtape_ui::components::{Cover, DialogFrame, Icon, OptionCard, TextField, dialog_surface};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, InputState, ToHsla};

use super::{Emit, Event, PlaylistChoice, on};

pub fn palette(
    query: &Entity<InputState>,
    playlists: &[PlaylistChoice],
    selected: usize,
    emit: &Emit,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let c = &theme.colors;
    let q = query.read(cx).value().to_string();
    let kbd = |text: String| {
        div()
            .px(px(6.0))
            .py(px(2.0))
            .rounded(px(4.0))
            .border_1()
            .border_color(c.text_primary.alpha(0.12))
            .font_family(theme.typography.font_mono.clone())
            .text_size(px(11.0))
            .text_color(c.text_secondary.hsla())
            .child(text)
    };
    let heading = |text: String| {
        div()
            .px(px(12.0))
            .pt(px(10.0))
            .pb(px(6.0))
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(c.text_secondary.hsla())
            .child(text.to_uppercase())
    };
    let hover = c.text_primary.alpha(0.05);
    let row = |id: usize, lead: AnyElement, text: String, active: bool| {
        div()
            .id(("palette-row", id))
            .flex()
            .items_center()
            .gap(px(12.0))
            .h(px(40.0))
            .px(px(10.0))
            .rounded(px(8.0))
            .cursor_pointer()
            .when(active, |d| d.bg(c.accent.alpha(0.14)))
            .when(!active, |d| d.hover(move |s| s.bg(hover)))
            .on_click(on(emit, Event::Pick(id)))
            .child(lead)
            .child(div().flex_1().truncate().text_size(px(14.0)).child(text))
            .when(active, |d| {
                d.child(
                    div()
                        .font_family(theme.typography.font_mono.clone())
                        .text_size(px(11.0))
                        .text_color(c.text_secondary.hsla())
                        .child(t!("key-enter")),
                )
            })
    };
    let action_icon = |icon: IconName| {
        div()
            .flex()
            .items_center()
            .justify_center()
            .size(px(26.0))
            .rounded(px(6.0))
            .bg(c.text_primary.alpha(0.05))
            .text_color(c.text_secondary.hsla())
            .child(Icon::new(icon).size(px(14.0)))
            .into_any_element()
    };
    let n = playlists.len();
    dialog_surface(cx)
        .id("dlg-palette")
        .gap(px(0.0))
        .p(px(0.0))
        .w(px(560.0))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .px(px(16.0))
                .py(px(12.0))
                .border_b_1()
                .border_color(c.text_primary.alpha(0.07))
                .child(div().flex_1().child(TextField::new(query).icon(IconName::Search)))
                .child(kbd(t!("key-escape"))),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .p(px(8.0))
                .when(n > 0, |d| d.child(heading(t!("palette-playlists"))))
                .children(playlists.iter().enumerate().map(|(i, p)| {
                    row(
                        i,
                        Cover::new(p.monogram.clone(), p.color)
                            .image(p.image.clone())
                            .size(px(26.0))
                            .radius(px(6.0))
                            .into_any_element(),
                        p.title.clone(),
                        i == selected,
                    )
                }))
                .child(heading(t!("palette-actions")))
                .child(row(
                    n,
                    action_icon(IconName::Plus),
                    t!("palette-create", query = q.clone()),
                    selected == n,
                ))
                .child(row(
                    n + 1,
                    action_icon(IconName::Search),
                    t!("palette-search", query = q),
                    selected == n + 1,
                )),
        )
}

/// An audio output offered in the dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputChoice {
    pub icon: IconName,
    pub title: String,
    pub sub: String,
}

impl OutputChoice {
    /// The row for a real output: its name, and "System default" or its format.
    pub fn of(device: &mixtape_audio::OutputDevice) -> Self {
        let lower = device.name.to_lowercase();
        // Device-name keywords, matched as the OS reports them (French included).
        let has = |words: &[&str]| words.iter().any(|w| lower.contains(w));
        let icon = if has(&["headphone", "headset", "casque", "airpods", "buds", "écouteur"]) {
            IconName::Headphones
        } else if has(&["hdmi", "displayport", "display", "écran", "monitor", "tv"]) {
            IconName::Monitor
        } else {
            IconName::Speaker
        };
        let khz = f64::from(device.sample_rate) / 1000.0;
        let khz = if khz.fract() == 0.0 { format!("{khz:.0}") } else { format!("{khz:.1}") };
        let format = t!("out-format", khz = khz, channels = u32::from(device.channels));
        let sub =
            if device.is_default { format!("{} · {format}", t!("out-default")) } else { format };
        Self { icon, title: device.name.clone(), sub }
    }
}

pub fn audio_output(
    outputs: &[OutputChoice],
    selected: Option<usize>,
    emit: &Emit,
) -> impl IntoElement {
    let mut frame = DialogFrame::new("dlg-output")
        .title(t!("out-title"))
        .on_close(t!("dialog-close"), on(emit, Event::Close));
    if outputs.is_empty() {
        frame = frame.child(div().text_size(px(14.0)).child(t!("out-none")));
    }
    for (i, o) in outputs.iter().enumerate() {
        frame = frame.child(
            OptionCard::new(("out", i), o.title.clone())
                .description(o.sub.clone())
                .leading(Icon::new(o.icon).size(px(16.0)))
                .selected(Some(i) == selected)
                .on_click(on(emit, Event::Pick(i))),
        );
    }
    frame
}
