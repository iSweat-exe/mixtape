//! Language section and the accounts tab.

use super::*;

impl AppShell {
    pub(super) fn language_section(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let current = mixtape_i18n::current();
        let current_lang = current.languages().first().cloned();
        let system = mixtape_i18n::system_languages();
        let detected = system
            .iter()
            .find(|l| mixtape_i18n::available_languages().iter().any(|a| a.language == l.language))
            .map(mixtape_i18n::language_name)
            .unwrap_or_default();
        let open = self.lang_open;
        let follow_system = self.lang_system;
        let theme = cx.theme();
        let c = &theme.colors;
        let shown = match (&current_lang, follow_system) {
            (_, true) | (None, _) => (None, t!("lang-system")),
            (Some(l), false) => (Some(l.clone()), mixtape_i18n::language_name(l)),
        };
        let localized = |code: &str| match code {
            "fr" => t!("lang-fr"),
            "en" => t!("lang-en"),
            other => other.to_owned(),
        };
        let row_hover = c.text_primary.alpha(0.05);
        let mut list = div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .p(px(6.0))
            .rounded(px(12.0))
            .bg(c.surface_raised.mix(c.text_primary, 0.03).hsla())
            .border_1()
            .border_color(c.text_primary.alpha(0.09))
            .child(
                div()
                    .id("lang-system")
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .h(px(44.0))
                    .px(px(12.0))
                    .rounded(px(8.0))
                    .cursor_pointer()
                    .when(follow_system, |d| d.bg(c.accent.alpha(0.12)))
                    .when(!follow_system, |d| d.hover(move |s| s.bg(row_hover)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.lang_system = true;
                        this.lang_open = false;
                        mixtape_ui::i18n::set_languages(&mixtape_i18n::system_languages(), cx);
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_color(c.text_secondary.hsla())
                            .child(Icon::new(IconName::Globe).size(px(18.0))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t!("lang-system")),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(c.text_secondary.hsla())
                            .child(t!("lang-detected", name = detected.clone())),
                    ),
            );
        for lang in mixtape_i18n::available_languages() {
            let on = !follow_system && current_lang.as_ref() == Some(&lang);
            let code = lang.language.as_str().to_owned();
            let target = lang.clone();
            list = list.child(
                div()
                    .id(SharedString::from(format!("lang-{lang}")))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .h(px(44.0))
                    .px(px(12.0))
                    .rounded(px(8.0))
                    .cursor_pointer()
                    .when(on, |d| d.bg(c.accent.alpha(0.12)))
                    .when(!on, |d| d.hover(move |s| s.bg(row_hover)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.lang_system = false;
                        this.lang_open = false;
                        mixtape_ui::i18n::set_languages(std::slice::from_ref(&target), cx);
                        cx.notify();
                    }))
                    .child(flag(&code))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(mixtape_i18n::language_name(&lang)),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(c.text_secondary.hsla())
                            .child(localized(&code)),
                    )
                    .when(on, |d| {
                        d.child(
                            div()
                                .text_color(c.accent.hsla())
                                .child(Icon::new(IconName::Check).size(px(16.0))),
                        )
                    }),
            );
        }
        let field_hover = c.text_primary.alpha(0.2);
        div()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(heading(t!("settings-tab-language")))
            .child(
                div()
                    .text_size(px(13.0))
                    .text_color(c.text_secondary.hsla())
                    .child(t!("settings-language-ui")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .w(px(360.0))
                    .child(
                        div()
                            .id("lang-select")
                            .flex()
                            .items_center()
                            .gap(px(12.0))
                            .h(px(44.0))
                            .px(px(14.0))
                            .rounded(px(10.0))
                            .bg(c.surface.alpha(0.7))
                            .cursor_pointer()
                            .when(open, |d| d.border_2().border_color(c.accent.hsla()))
                            .when(!open, |d| {
                                d.border_1()
                                    .border_color(c.text_primary.alpha(0.1))
                                    .hover(move |s| s.border_color(field_hover))
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.lang_open = !this.lang_open;
                                cx.notify();
                            }))
                            .child(match &shown.0 {
                                Some(l) => flag(l.language.as_str()).into_any_element(),
                                None => div()
                                    .text_color(c.text_secondary.hsla())
                                    .child(Icon::new(IconName::Globe).size(px(18.0)))
                                    .into_any_element(),
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(15.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(shown.1),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(match &shown.0 {
                                        Some(l) => localized(l.language.as_str()),
                                        None => detected.clone(),
                                    }),
                            )
                            .child(
                                div().text_color(c.text_secondary.hsla()).child(
                                    Icon::new(if open {
                                        IconName::ChevronUp
                                    } else {
                                        IconName::ChevronDown
                                    })
                                    .size(px(16.0)),
                                ),
                            ),
                    )
                    .when(open, |d| d.child(list)),
            )
    }

    pub(super) fn accounts_tab(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let form = &self.settings_form;
        let mode = form.mode;
        let saved = self.settings.soundcloud.mode;
        let status = match (saved, self.services.soundcloud.is_configured()) {
            (SoundCloudMode::Official, true) => {
                Badge::new(t!("sc-status-official")).tone(Tone::Success).dot()
            }
            (SoundCloudMode::WebClientId, true) => {
                Badge::new(t!("sc-status-web")).tone(Tone::Warning).dot()
            }
            _ => Badge::new(t!("sc-status-off")),
        };
        let mode_button = |id: &'static str, label: String, value: SoundCloudMode| {
            Button::new(id)
                .label(label)
                .size(ButtonSize::Small)
                .variant(if mode == value {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                })
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings_form.mode = value;
                    this.settings_form.message = None;
                    cx.notify();
                }))
        };
        let label = |text: String| {
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(c.text_primary.hsla())
                .child(text)
        };
        let note = |text: String| {
            div().text_size(px(12.0)).text_color(c.text_secondary.hsla()).child(text)
        };

        let fields: AnyElement = match mode {
            SoundCloudMode::Off => div().into_any_element(),
            SoundCloudMode::Official => div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(note(t!("sc-official-note")))
                .child(label(t!("sc-client-id")))
                .child(
                    TextField::new(&form.client_id).revealable(t!("field-show"), t!("field-hide")),
                )
                .child(label(t!("sc-secret")))
                .child(TextField::new(&form.secret).revealable(t!("field-show"), t!("field-hide")))
                .child(note(t!("sc-secret-note")))
                .into_any_element(),
            SoundCloudMode::WebClientId => div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(
                    Banner::new(Tone::Warning, t!("sc-web-warning-title"))
                        .description(t!("sc-web-warning")),
                )
                .child(label(t!("sc-web-id")))
                .child(
                    TextField::new(&form.client_id).revealable(t!("field-show"), t!("field-hide")),
                )
                .into_any_element(),
        };

        let card = div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .p(px(20.0))
            .rounded(px(theme.shape.radius_md))
            .bg(c.surface_raised.alpha(theme.background.glass))
            .border_1()
            .border_color(c.text_primary.alpha(0.06))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(icons::service_icon(mixtape_core::ProviderId::SoundCloud))
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("SoundCloud"),
                    )
                    .child(div().flex_1())
                    .child(status),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.0))
                    .child(mode_button("sc-off", t!("sc-mode-off"), SoundCloudMode::Off))
                    .child(mode_button(
                        "sc-official",
                        t!("sc-mode-official"),
                        SoundCloudMode::Official,
                    ))
                    .child(mode_button("sc-web", t!("sc-mode-web"), SoundCloudMode::WebClientId)),
            )
            .child(fields)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        Button::new("sc-save")
                            .label(t!("sc-save"))
                            .loading(form.testing)
                            .on_click(cx.listener(|this, _, _, cx| this.save_soundcloud(cx))),
                    )
                    .children(form.message.clone().map(|(ok, text)| {
                        div()
                            .text_size(px(13.0))
                            .text_color(if ok { c.success.hsla() } else { c.danger.hsla() })
                            .child(text)
                    })),
            );
        settings_section(t!("settings-tab-accounts"), cx)
            .child(self.spotify_account_card(cx))
            .child(self.ytmusic_account_card(cx))
            .child(card)
            .child(self.deezer_account_card(cx))
            .children(self.planned_providers_card(cx))
    }

    /// Deezer needs no account: a single switch adds it to the search.
    fn deezer_account_card(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let c = &theme.colors;
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .p(px(20.0))
            .rounded(px(theme.shape.radius_md))
            .bg(c.surface_raised.alpha(theme.background.glass))
            .border_1()
            .border_color(c.text_primary.alpha(0.06))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(icons::service_icon(mixtape_core::ProviderId::Deezer))
                    .child(
                        div().text_size(px(16.0)).font_weight(FontWeight::SEMIBOLD).child("Deezer"),
                    ),
            )
            .child(
                Switch::new("sw-deezer", self.settings.deezer.enabled)
                    .label(t!("deezer-enable"))
                    .description(t!("deezer-enable-desc"))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_deezer(cx))),
            )
    }

    fn toggle_deezer(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.settings.deezer.enabled = !self.settings.deezer.enabled;
        // The chip disappears with the service: do not stay filtered on it.
        if !self.settings.deezer.enabled
            && self.search.filter == Some(mixtape_core::ProviderId::Deezer)
        {
            self.set_search_filter(None, cx);
        }
        if let Err(e) = self.settings.save() {
            tracing::warn!("settings not saved: {e}");
        }
        cx.notify();
    }
}
