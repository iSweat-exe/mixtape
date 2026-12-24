//! Playlist dialogs: create, add to, delete, replace a track.

use mixtape_core::ProviderId;
use mixtape_theme::Color;
use mixtape_ui::components::{
    Button, ButtonVariant, Cover, DialogFrame, Icon, OptionCard, TextField, checkbox,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, InputState, ToHsla, icons};

use super::{Emit, Event, SWATCHES, cancel, label, monogram, on, primary};

pub fn new_playlist(
    name: &Entity<InputState>,
    color: usize,
    shared: bool,
    emit: &Emit,
    cx: &App,
) -> impl IntoElement {
    let c = &cx.theme().colors;
    let value = name.read(cx).value().to_string();
    let swatch_ring = c.text_primary.hsla();
    let surface = c.surface_raised.hsla();
    DialogFrame::new("dlg-new-playlist")
        .title(t!("np-title"))
        .on_close(t!("dialog-close"), on(emit, Event::Close))
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(14.0))
                .child(
                    Cover::new(monogram(&value), SWATCHES[color % SWATCHES.len()])
                        .size(px(70.0))
                        .radius(px(10.0)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .gap(px(6.0))
                        .child(label(t!("np-name"), cx))
                        .child(TextField::new(name)),
                ),
        )
        .child(div().flex().flex_col().gap(px(10.0)).child(label(t!("np-color"), cx)).child(
            div().flex().gap(px(9.0)).children(SWATCHES.iter().enumerate().map(|(i, sw)| {
                let on_it = i == color;
                div()
                    .id(("swatch", i))
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(28.0))
                    .rounded_full()
                    .cursor_pointer()
                    .when(on_it, |d| d.border_2().border_color(swatch_ring))
                    .on_click(on(emit, Event::Pick(i)))
                    .child(
                        div()
                            .size(px(if on_it { 20.0 } else { 26.0 }))
                            .rounded_full()
                            .bg(sw.hsla())
                            .when(on_it, |d| d.border_1().border_color(surface)),
                    )
            })),
        ))
        .child(
            div()
                .flex()
                .gap(px(10.0))
                .child(
                    div().flex_1().child(
                        OptionCard::new("np-shared", t!("np-shared"))
                            .description(t!("np-shared-body"))
                            .selected(shared)
                            .on_click(on(emit, Event::Set(true))),
                    ),
                )
                .child(
                    div().flex_1().child(
                        OptionCard::new("np-local", t!("np-local"))
                            .description(t!("np-local-body"))
                            .selected(!shared)
                            .on_click(on(emit, Event::Set(false))),
                    ),
                ),
        )
        .footer(cancel(emit))
        .footer(primary("np-create", t!("np-create"), emit).disabled(value.trim().is_empty()))
}

/// A playlist offered in the add dialog.
#[derive(Debug, Clone)]
pub struct PlaylistChoice {
    pub monogram: String,
    pub color: Color,
    pub title: String,
    pub meta: String,
    /// The playlist's cover (chosen picture or artwork of its first tracks), when cached;
    /// otherwise the monogram holds the place.
    pub image: Option<std::path::PathBuf>,
}

pub fn add_to_playlist(
    track: &str,
    query: &Entity<InputState>,
    choices: &[PlaylistChoice],
    checked: &[bool],
    emit: &Emit,
    cx: &App,
) -> impl IntoElement {
    let c = &cx.theme().colors;
    let filter = query.read(cx).value().to_lowercase();
    let count = checked.iter().filter(|b| **b).count();
    let hover = c.text_primary.alpha(0.04);
    let rows = choices
        .iter()
        .enumerate()
        .filter(|(_, p)| filter.is_empty() || p.title.to_lowercase().contains(&filter))
        .map(|(i, p)| {
            let on_it = checked.get(i).copied().unwrap_or(false);
            div()
                .id(("atp-row", i))
                .flex()
                .items_center()
                .gap(px(12.0))
                .px(px(10.0))
                .py(px(7.0))
                .rounded(px(8.0))
                .cursor_pointer()
                .when(on_it, |d| d.bg(c.accent.alpha(0.1)))
                .when(!on_it, |d| d.hover(move |s| s.bg(hover)))
                .on_click(on(emit, Event::Toggle(i)))
                .child(checkbox(on_it, cx))
                .child(
                    Cover::new(p.monogram.clone(), p.color)
                        .image(p.image.clone())
                        .size(px(30.0))
                        .radius(px(6.0)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::MEDIUM)
                                .child(p.title.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(c.text_secondary.hsla())
                                .child(p.meta.clone()),
                        ),
                )
        })
        .collect::<Vec<_>>();
    DialogFrame::new("dlg-add-to-playlist")
        .title(t!("atp-title"))
        .subtitle(track.to_owned())
        .child(TextField::new(query).icon(IconName::Search))
        .child(
            div()
                .id("atp-new")
                .flex()
                .items_center()
                .gap(px(12.0))
                .px(px(10.0))
                .py(px(8.0))
                .rounded(px(8.0))
                .border_1()
                .border_dashed()
                .border_color(c.text_primary.alpha(0.16))
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(on(emit, Event::Secondary))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(30.0))
                        .rounded(px(6.0))
                        .bg(c.text_primary.alpha(0.05))
                        .text_color(c.accent.hsla())
                        .child(Icon::new(IconName::Plus).size(px(16.0))),
                )
                .child(div().text_size(px(14.0)).child(t!("np-title"))),
        )
        .child(
            div()
                .id("atp-list")
                .flex()
                .flex_col()
                .gap(px(2.0))
                .max_h(px(260.0))
                .overflow_y_scroll()
                .children(rows),
        )
        .footer(cancel(emit))
        .footer(primary("atp-confirm", t!("atp-confirm", count = count), emit).disabled(count == 0))
}

pub fn delete_playlist(
    title: &str,
    others: usize,
    for_all: bool,
    emit: &Emit,
    cx: &App,
) -> impl IntoElement {
    let c = &cx.theme().colors;
    DialogFrame::new("dlg-delete")
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(44.0))
                        .rounded(px(10.0))
                        .bg(c.danger.alpha(0.14))
                        .text_color(c.danger.hsla())
                        .child(Icon::new(IconName::Trash).size(px(18.0))),
                )
                .child(
                    div()
                        .text_size(px(20.0))
                        .font_weight(FontWeight::BOLD)
                        .child(t!("delete-title", title = title.to_owned())),
                ),
        )
        .child(
            OptionCard::new("delete-all", t!("delete-for-all"))
                .description(t!("delete-for-all-body", count = others))
                .danger(true)
                .selected(for_all)
                .on_click(on(emit, Event::Set(true))),
        )
        .child(
            OptionCard::new("delete-me", t!("delete-for-me"))
                .description(t!("delete-for-me-body"))
                .danger(true)
                .selected(!for_all)
                .on_click(on(emit, Event::Set(false))),
        )
        .footer(cancel(emit))
        .footer(
            Button::new("delete-confirm")
                .label(if for_all { t!("delete-confirm-all") } else { t!("delete-confirm-me") })
                .variant(ButtonVariant::Danger)
                .on_click(on(emit, Event::Confirm)),
        )
}

/// A version of a track on a service.
#[derive(Debug, Clone)]
pub struct Version {
    pub provider: ProviderId,
    /// "Premium required" or "94 %".
    pub note: String,
    pub title: String,
    pub artist: String,
    pub duration: String,
}

pub fn replace_track(
    original: &Version,
    candidate: &Version,
    remember: bool,
    emit: &Emit,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let c = &theme.colors;
    let card = |v: &Version, chosen: bool| {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .gap(px(4.0))
            .p(px(14.0))
            .rounded(px(10.0))
            .when(chosen, |d| {
                d.bg(c.accent.alpha(0.08)).border_1().border_color(c.accent.alpha(0.6))
            })
            .when(!chosen, |d| d.bg(c.surface.alpha(0.6)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .child(icons::service_icon(v.provider))
                    .child(format!("{} · {}", crate::shell::provider_label(v.provider), v.note)),
            )
            .child(
                div()
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(v.title.clone()),
            )
            .child(
                div()
                    .flex()
                    .gap(px(4.0))
                    .text_size(px(13.0))
                    .text_color(c.text_secondary.hsla())
                    .child(format!("{} ·", v.artist))
                    .child(
                        div()
                            .font_family(theme.typography.font_mono.clone())
                            .when(chosen, |d| d.text_color(c.success.hsla()))
                            .child(v.duration.clone()),
                    ),
            )
    };
    DialogFrame::new("dlg-replace")
        .title(t!("replace-title"))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(14.0))
                .child(card(original, false))
                .child(
                    div()
                        .text_color(c.text_secondary.hsla())
                        .child(Icon::new(IconName::ChevronRight).size(px(18.0))),
                )
                .child(card(candidate, true)),
        )
        .child(
            div()
                .id("replace-remember")
                .flex()
                .items_center()
                .gap(px(10.0))
                .cursor_pointer()
                .on_click(on(emit, Event::Set(!remember)))
                .child(checkbox(remember, cx))
                .child(div().text_size(px(14.0)).child(t!("replace-remember"))),
        )
        .footer(
            Button::new("replace-skip")
                .label(t!("replace-skip"))
                .variant(ButtonVariant::Secondary)
                .on_click(on(emit, Event::Secondary)),
        )
        .footer(primary("replace-use", t!("replace-use"), emit))
}
