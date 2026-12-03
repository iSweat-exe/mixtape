//! First-launch onboarding flow.

use super::*;

impl AppShell {
    pub(super) fn finish_onboarding(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.settings.app.onboarded = true;
        self.settings.app.last_version = update::CURRENT.to_owned();
        self.persist_settings();
        cx.notify();
    }

    /// Name chosen in step 1: saved, and sharing restarts with it.
    pub(super) fn save_onboarding_name(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let name = self.sharing.pseudo_input().read(cx).value().trim().to_owned();
        if name != self.settings.network.pseudo {
            self.settings.network.pseudo = name;
            self.persist_settings();
            self.start_sharing(cx);
        }
    }

    pub(in crate::shell) fn onboarding(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let c = theme.colors.clone();
        let step = self.polish.onboarding_step;
        let check = |text: String| {
            div()
                .flex()
                .items_start()
                .gap(px(14.0))
                .child(
                    div()
                        .size(px(32.0))
                        .flex_none()
                        .rounded(px(8.0))
                        .bg(c.accent.alpha(0.14))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::new(IconName::Check).size(px(16.0)).color(c.accent.hsla())),
                )
                .child(
                    div()
                        .text_size(px(15.0))
                        .line_height(relative(1.5))
                        .text_color(c.text_secondary.hsla())
                        .child(text),
                )
        };
        let left = div()
            .flex()
            .flex_col()
            .justify_between()
            .gap(px(48.0))
            .p(px(64.0))
            .flex_grow(1.0)
            .flex_basis(px(480.0))
            .min_w_0()
            .child(Logo::new().size(40.0).wordmark("mixtape"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(28.0))
                    .max_w(px(520.0))
                    .child(
                        div()
                            .text_size(px(52.0))
                            .line_height(relative(1.05))
                            .font_weight(FontWeight::BOLD)
                            .child(t!("ob-headline")),
                    )
                    .child(check(t!("ob-point-accounts")))
                    .child(check(t!("ob-point-sync")))
                    .child(check(t!("ob-point-private"))),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .child(t!("ob-version", version = update::CURRENT)),
            );

        let bar = |on: bool| {
            div().flex_1().h(px(4.0)).rounded(px(2.0)).bg(if on {
                c.accent.hsla()
            } else {
                c.text_primary.alpha(0.12)
            })
        };
        let content: AnyElement = match step {
            0 => {
                let chosen = self.settings.app.color;
                let name = self.my_name();
                let initial = name.chars().next().unwrap_or('?').to_uppercase().to_string();
                let color = color_u32(AVATAR_COLORS[chosen % AVATAR_COLORS.len()]);
                div()
                    .flex()
                    .flex_col()
                    .gap(px(18.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(16.0))
                            .child(
                                div()
                                    .size(px(64.0))
                                    .flex_none()
                                    .rounded_full()
                                    .bg(color.hsla())
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(px(26.0))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(c.surface.hsla())
                                    .child(initial),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .line_height(relative(1.5))
                                    .text_color(c.text_secondary.hsla())
                                    .child(t!("ob-name-note")),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t!("ob-name-label")),
                    )
                    .child(TextField::new(self.sharing.pseudo_input()))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t!("ob-color")),
                    )
                    .child(div().flex().gap(px(8.0)).children(
                        AVATAR_COLORS.iter().enumerate().map(|(i, rgb)| {
                            let on = i == chosen;
                            div()
                                .id(("ob-color", i))
                                .size(px(44.0))
                                .rounded_full()
                                .border_3()
                                .border_color(if on {
                                    c.text_primary.hsla()
                                } else {
                                    transparent_black()
                                })
                                .bg(color_u32(*rgb).hsla())
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.settings.app.color = i;
                                    this.persist_settings();
                                    cx.notify();
                                }))
                        }),
                    ))
                    .into_any_element()
            }
            1 => {
                let row = |id: &'static str,
                           provider: ProviderId,
                           name: &str,
                           sub: String,
                           ready: bool,
                           cx: &mut Context<Self>| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(14.0))
                        .p(px(14.0))
                        .rounded(px(12.0))
                        .border_2()
                        .border_color(if ready {
                            c.success.alpha(0.5)
                        } else {
                            c.text_primary.alpha(0.08)
                        })
                        .when(ready, |d| d.bg(c.success.alpha(0.05)))
                        .child(
                            div()
                                .size(px(40.0))
                                .flex_none()
                                .rounded(px(10.0))
                                .bg(c.text_primary.alpha(0.06))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(icons::service_icon_sized(provider, 20.0)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .flex_1()
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(name.to_owned()),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(c.text_secondary.hsla())
                                        .child(sub),
                                ),
                        )
                        .child(if ready {
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .text_size(px(12.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c.success.hsla())
                                .child(
                                    Icon::new(IconName::Check)
                                        .size(px(14.0))
                                        .color(c.success.hsla()),
                                )
                                .child(t!("ob-ready"))
                                .into_any_element()
                        } else if provider == ProviderId::SoundCloud {
                            div()
                                .text_size(px(12.0))
                                .text_color(c.text_secondary.hsla())
                                .child(t!("ob-enabled"))
                                .into_any_element()
                        } else {
                            Button::new(id)
                                .label(t!("ob-connect"))
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Secondary)
                                .on_click(cx.listener(move |this, _, _, cx| match provider {
                                    ProviderId::Spotify => this.sign_in_spotify(cx),
                                    _ => this.sign_in_google(cx),
                                }))
                                .into_any_element()
                        })
                };
                let sp = self.services.spotify.is_connected();
                let yt = self.services.ytmusic.is_signed_in();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(row(
                        "ob-spotify",
                        ProviderId::Spotify,
                        "Spotify",
                        t!("ob-spotify-sub"),
                        sp,
                        cx,
                    ))
                    .child(row(
                        "ob-yt",
                        ProviderId::YtMusic,
                        "YouTube Music",
                        if yt { t!("ob-connected") } else { t!("ob-yt-sub") },
                        yt,
                        cx,
                    ))
                    .child(row(
                        "ob-sc",
                        ProviderId::SoundCloud,
                        "SoundCloud",
                        t!("ob-sc-sub"),
                        false,
                        cx,
                    ))
                    .into_any_element()
            }
            _ => {
                let choice = |i: usize,
                              icon: IconName,
                              title: String,
                              body: String,
                              button: String,
                              cx: &mut Context<Self>| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(14.0))
                        .p(px(14.0))
                        .rounded(px(12.0))
                        .border_2()
                        .border_color(c.text_primary.alpha(0.08))
                        .child(
                            div()
                                .size(px(40.0))
                                .flex_none()
                                .rounded(px(10.0))
                                .bg(c.accent.alpha(0.14))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(Icon::new(icon).size(px(18.0)).color(c.accent.hsla())),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .flex_1()
                                .child(
                                    div()
                                        .text_size(px(14.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(c.text_secondary.hsla())
                                        .child(body),
                                ),
                        )
                        .child(
                            Button::new(("ob-start", i))
                                .label(button)
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Secondary)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.finish_onboarding(cx);
                                    match i {
                                        0 => this.open_modal(
                                            Modal::NewPlaylist { color: 0, shared: false },
                                            window,
                                            cx,
                                        ),
                                        1 => this.open_join(window, cx),
                                        _ => this.navigate(Screen::Import, cx),
                                    }
                                })),
                        )
                };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(choice(
                        0,
                        IconName::Plus,
                        t!("ob-create"),
                        t!("ob-create-body"),
                        t!("ob-create-button"),
                        cx,
                    ))
                    .child(choice(
                        1,
                        IconName::Link,
                        t!("ob-join"),
                        t!("ob-join-body"),
                        t!("ob-join-button"),
                        cx,
                    ))
                    .child(choice(
                        2,
                        IconName::Import,
                        t!("ob-import"),
                        t!("ob-import-body"),
                        t!("ob-import-button"),
                        cx,
                    ))
                    .into_any_element()
            }
        };
        let (title, sub) = match step {
            0 => (t!("ob-step1-title"), t!("ob-step1-sub")),
            1 => (t!("ob-step2-title"), t!("ob-step2-sub")),
            _ => (t!("ob-step3-title"), t!("ob-step3-sub")),
        };
        let panel = div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .w_full()
            .max_w(px(520.0))
            .p(px(28.0))
            .rounded(px(18.0))
            .bg(c.surface_raised.alpha(0.86))
            .border_1()
            .border_color(c.text_primary.alpha(0.08))
            .shadow_lg()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(c.text_secondary.hsla())
                                    .child(t!("ob-step", n = step + 1).to_uppercase()),
                            )
                            .child(
                                div()
                                    .id("ob-skip")
                                    .text_size(px(12.0))
                                    .text_color(c.text_secondary.hsla())
                                    .cursor_pointer()
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.finish_onboarding(cx)),
                                    )
                                    .child(t!("ob-skip")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(6.0))
                            .child(bar(true))
                            .child(bar(step >= 1))
                            .child(bar(step >= 2)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(div().text_size(px(24.0)).font_weight(FontWeight::BOLD).child(title))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .line_height(relative(1.5))
                            .text_color(c.text_secondary.hsla())
                            .child(sub),
                    ),
            )
            .child(content)
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .pt(px(4.0))
                    .child(if step > 0 {
                        Button::new("ob-back")
                            .label(t!("ob-back"))
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.polish.onboarding_step =
                                    this.polish.onboarding_step.saturating_sub(1);
                                cx.notify();
                            }))
                            .into_any_element()
                    } else {
                        div().into_any_element()
                    })
                    .child(
                        Button::new("ob-next")
                            .label(if step >= 2 { t!("ob-finish") } else { t!("ob-continue") })
                            .icon(IconName::ChevronRight)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if step == 0 {
                                    this.save_onboarding_name(cx);
                                }
                                if step >= 2 {
                                    this.finish_onboarding(cx);
                                } else {
                                    this.polish.onboarding_step += 1;
                                    cx.notify();
                                }
                            })),
                    ),
            );
        div()
            .size_full()
            .flex()
            .flex_wrap()
            .overflow_y_hidden()
            .child(left)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(px(48.0))
                    .flex_grow(1.0)
                    .flex_basis(px(520.0))
                    .min_w_0()
                    .child(panel),
            )
            .into_any_element()
    }
}
