//! Sharing dialogs: share a playlist, invitation, received theme.

use mixtape_theme::Color;
use mixtape_ui::components::{
    Avatar, Button, ButtonVariant, Cover, DialogFrame, Peer, dialog_surface, select_box,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla};

use super::{Emit, Event, label, on, primary};

/// Member shown in the share dialog: (peer, role, removable).
pub type ShareMember = (Peer, String, bool);

#[allow(clippy::too_many_arguments, reason = "internal rendering function")]
pub fn share_playlist(
    title: &str,
    link: &str,
    expiry: &str,
    role: &str,
    members: &[ShareMember],
    emit: &Emit,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let c = &theme.colors;
    let field_col = |id: &'static str, title: String, value: &str| {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .gap(px(6.0))
            .child(label(title, cx))
            .child(select_box(id, value.to_owned(), cx))
    };
    DialogFrame::new("dlg-share")
        .title(t!("share-title", title = title.to_owned()))
        .on_close(t!("dialog-close"), on(emit, Event::Close))
        .child(
            div()
                .flex()
                .gap(px(10.0))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .items_center()
                        .h(px(40.0))
                        .px(px(12.0))
                        .rounded(px(8.0))
                        .bg(c.surface.alpha(0.7))
                        .border_1()
                        .border_color(c.text_primary.alpha(0.08))
                        .font_family(theme.typography.font_mono.clone())
                        .text_size(px(13.0))
                        .child(link.to_owned()),
                )
                .child(
                    Button::new("share-copy")
                        .label(t!("share-copy"))
                        .icon(IconName::Copy)
                        .on_click(on(emit, Event::Copy(link.to_owned()))),
                ),
        )
        .child(
            div()
                .flex()
                .gap(px(10.0))
                .child(field_col("share-expiry", t!("share-expiry"), expiry))
                .child(field_col("share-role", t!("share-role"), role)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .pt(px(14.0))
                .border_t_1()
                .border_color(c.text_primary.alpha(0.07))
                .child(label(t!("share-members", count = members.len()), cx))
                .children(members.iter().enumerate().map(|(i, (peer, role, removable))| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .child(Avatar::new(Peer { online: None, ..peer.clone() }).diameter(26.0))
                        .child(div().flex_1().text_size(px(14.0)).child(peer.name.clone()))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(c.text_secondary.hsla())
                                .child(role.clone()),
                        )
                        .child(div().w(px(22.0)).when(*removable, |d| {
                            d.child(
                                mixtape_ui::components::IconButton::new(
                                    ("share-remove", i),
                                    IconName::Close,
                                    t!("share-remove"),
                                )
                                .size(px(22.0), px(14.0))
                                .on_click(on(emit, Event::Remove(i))),
                            )
                        }))
                })),
        )
}

/// Invitation to a shared playlist.
#[derive(Debug, Clone)]
pub struct Invitation {
    pub from: String,
    pub playlist: String,
    pub monogram: String,
    pub color: Color,
    pub tracks: u32,
    pub members: u32,
    pub role: String,
}

pub fn invitation(
    inv: &Invitation,
    emit: &Emit,
    cx: &App,
) -> impl IntoElement {
    let c = &cx.theme().colors;
    dialog_surface(cx)
        .id("dlg-invite")
        .relative()
        .overflow_hidden()
        .child(
            mixtape_ui::glow::halo(inv.color, 0.28, 460.0, 360.0)
                .top(px(-160.0))
                .left(px(-140.0)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(14.0))
                .child(Cover::new(inv.monogram.clone(), inv.color).size(px(62.0)).radius(px(10.0)))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .child(div().text_size(px(20.0)).font_weight(FontWeight::BOLD).child(t!(
                            "invite-title",
                            name = inv.from.clone(),
                            playlist = inv.playlist.clone()
                        )))
                        .child(
                            div().text_size(px(14.0)).text_color(c.text_secondary.hsla()).child(
                                t!(
                                    "invite-meta",
                                    tracks = inv.tracks,
                                    members = inv.members,
                                    role = inv.role.clone()
                                ),
                            ),
                        ),
                ),
        )
        .child(div().text_size(px(14.0)).line_height(relative(1.5)).child(t!("invite-body")))
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(12.0))
                .pt(px(36.0))
                .child(
                    Button::new("invite-decline")
                        .label(t!("invite-decline"))
                        .variant(ButtonVariant::Secondary)
                        .on_click(on(emit, Event::Close)),
                )
                .child(primary("invite-join", t!("invite-join"), emit)),
        )
}

/// Theme offered by a friend.
#[derive(Debug, Clone)]
pub struct SharedTheme {
    pub from: String,
    pub name: String,
    pub dark: bool,
    pub contrast: f64,
    pub image: String,
    pub size: String,
    pub swatches: [Color; 4],
    /// Two colors of the preview gradient (top, bottom).
    pub gradient: (Color, Color),
}

pub fn theme_received(
    theme_in: &SharedTheme,
    emit: &Emit,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let c = &theme.colors;
    let mono = theme.typography.font_mono.clone();
    let line = |content: AnyElement| {
        div()
            .flex()
            .items_center()
            .gap(px(4.0))
            .text_size(px(14.0))
            .text_color(c.text_primary.alpha(0.85))
            .child(content)
    };
    let contrast = format!("{:.1}", theme_in.contrast).replace('.', &t!("decimal-separator"));
    dialog_surface(cx)
        .id("dlg-theme")
        .flex_row()
        .gap(px(0.0))
        .p(px(0.0))
        .overflow_hidden()
        .min_h(px(320.0))
        .child(
            div()
                .flex()
                .flex_col()
                .justify_end()
                .gap(px(10.0))
                .w(px(224.0))
                .p(px(18.0))
                .bg(linear_gradient(
                    180.0,
                    linear_color_stop(theme_in.gradient.0.hsla(), 0.0),
                    linear_color_stop(theme_in.gradient.1.hsla(), 1.0),
                ))
                .child(div().flex().gap(px(6.0)).children(theme_in.swatches.iter().map(|s| {
                    div()
                        .size(px(24.0))
                        .rounded(px(6.0))
                        .bg(s.hsla())
                        .border_1()
                        .border_color(white().opacity(0.12))
                })))
                .child(
                    div()
                        .text_size(px(22.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(white())
                        .child(theme_in.name.clone()),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(10.0))
                .p(px(24.0))
                .child(div().text_size(px(20.0)).font_weight(FontWeight::BOLD).mb(px(4.0)).child(
                    t!(
                        "theme-shared-title",
                        name = theme_in.from.clone(),
                        theme = theme_in.name.clone()
                    ),
                ))
                .child(line(
                    div()
                        .child(t!(
                            "theme-shared-kind",
                            kind = if theme_in.dark {
                                t!("theme-kind-dark")
                            } else {
                                t!("theme-kind-light")
                            },
                            contrast = contrast
                        ))
                        .into_any_element(),
                ))
                .child(line(
                    div()
                        .flex()
                        .gap(px(4.0))
                        .child(t!("theme-shared-image"))
                        .child(div().font_family(mono).child(theme_in.image.clone()))
                        .child(format!(", {}", theme_in.size))
                        .into_any_element(),
                ))
                .child(line(div().child(t!("theme-shared-safe")).into_any_element()))
                .child(div().flex_1())
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(10.0))
                        .child(
                            Button::new("theme-ignore")
                                .label(t!("theme-shared-ignore"))
                                .variant(ButtonVariant::Secondary)
                                .on_click(on(emit, Event::Close)),
                        )
                        .child(
                            Button::new("theme-try")
                                .label(t!("theme-shared-try"))
                                .variant(ButtonVariant::Secondary)
                                .on_click(on(emit, Event::Secondary)),
                        )
                        .child(primary("theme-install", t!("theme-shared-install"), emit)),
                ),
        )
}
