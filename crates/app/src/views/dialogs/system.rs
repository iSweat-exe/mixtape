//! Service connection and update dialogs.

use mixtape_core::ProviderId;
use mixtape_ui::components::{Button, ButtonSize, ButtonVariant, Icon, OptionCard, dialog_surface};
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla, icons};

use super::{Emit, Event, on};

pub fn connect_spotify(
    premium: bool,
    emit: &Emit,
    cx: &App,
) -> impl IntoElement {
    let c = &cx.theme().colors;
    dialog_surface(cx)
        .id("dlg-connect")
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
                        .bg(cx.theme().providers.spotify.alpha(0.12))
                        .child(icons::service_icon_sized(ProviderId::Spotify, 22.0)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.0))
                        .child(
                            div()
                                .text_size(px(20.0))
                                .font_weight(FontWeight::BOLD)
                                .child(t!("connect-sp-title")),
                        )
                        .child(
                            div()
                                .text_size(px(14.0))
                                .text_color(c.text_secondary.hsla())
                                .child(t!("connect-sp-sub")),
                        ),
                ),
        )
        .child(
            div()
                .flex()
                .gap(px(12.0))
                .child(
                    div().flex_1().child(
                        OptionCard::new("connect-premium", t!("connect-premium"))
                            .description(t!("connect-premium-body"))
                            .without_radio()
                            .selected(premium)
                            .on_click(on(emit, Event::Set(true))),
                    ),
                )
                .child(
                    div().flex_1().child(
                        OptionCard::new("connect-free", t!("connect-free"))
                            .description(t!("connect-free-body"))
                            .without_radio()
                            .selected(!premium)
                            .on_click(on(emit, Event::Set(false))),
                    ),
                ),
        )
        .child(
            div()
                .pt(px(52.0))
                .text_size(px(13.0))
                .text_color(c.text_secondary.hsla())
                .child(t!("connect-unofficial")),
        )
}

pub fn update_ready(
    version: &str,
    position: &str,
    emit: &Emit,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let c = &theme.colors;
    div()
        .flex()
        .items_start()
        .gap(px(14.0))
        .w(px(424.0))
        .p(px(18.0))
        .rounded(px(14.0))
        .bg(c.surface_raised.mix(c.text_primary, 0.04).hsla())
        .border_1()
        .border_color(c.text_primary.alpha(0.1))
        .shadow_lg()
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(38.0))
                .rounded(px(9.0))
                .bg(c.success.alpha(0.14))
                .text_color(c.success.hsla())
                .child(Icon::new(IconName::Check).size(px(18.0))),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .gap(px(5.0))
                        .text_size(px(16.0))
                        .font_weight(FontWeight::BOLD)
                        .child(t!("update-version"))
                        .child(
                            div()
                                .font_family(theme.typography.font_mono.clone())
                                .child(version.to_owned()),
                        )
                        .child(t!("update-ready")),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .line_height(relative(1.5))
                        .text_color(c.text_secondary.hsla())
                        .child(t!("update-body", position = position.to_owned())),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.0))
                        .pt(px(6.0))
                        .child(
                            Button::new("update-later")
                                .label(t!("update-later"))
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Secondary)
                                .on_click(on(emit, Event::Close)),
                        )
                        .child(
                            div()
                                .id("update-restart")
                                .flex()
                                .items_center()
                                .h(px(32.0))
                                .px(px(14.0))
                                .rounded(px(6.0))
                                .bg(c.success.hsla())
                                .text_color(c.on_accent.hsla())
                                .text_size(px(12.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .cursor_pointer()
                                .on_click(on(emit, Event::Confirm))
                                .child(t!("update-restart")),
                        ),
                ),
        )
}
