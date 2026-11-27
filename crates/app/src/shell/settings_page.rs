//! Écran Réglages : apparence, langue, comptes (SoundCloud).

use std::sync::Arc;

use mixtape_soundcloud::SoundCloud;
use mixtape_theme::ThemeChoice;
use mixtape_ui::components::{Badge, Banner, Button, ButtonSize, ButtonVariant, TextField, Tone};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, InputState, ToHsla, icons};

use super::AppShell;
use crate::settings::{self, Settings, SoundCloudMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Appearance,
    Language,
    Accounts,
}

/// Formulaire du compte SoundCloud (valeurs non encore enregistrées).
pub struct SettingsForm {
    mode: SoundCloudMode,
    client_id: Entity<InputState>,
    secret: Entity<InputState>,
    /// Résultat du dernier enregistrement : (réussi, message).
    message: Option<(bool, String)>,
    testing: bool,
}

impl SettingsForm {
    pub fn new(settings: &Settings, window: &mut Window, cx: &mut Context<AppShell>) -> Self {
        let id_value = settings.soundcloud.client_id.clone();
        let client_id = cx.new(|cx| InputState::new(window, cx).default_value(id_value));
        // Le secret n'est jamais réaffiché : on montre seulement s'il existe.
        let has_secret = settings::load_secret().is_some();
        let secret = cx.new(|cx| {
            let state = InputState::new(window, cx).masked(true);
            if has_secret {
                state.placeholder("••••••••••••")
            } else {
                state
            }
        });
        Self {
            mode: settings.soundcloud.mode,
            client_id,
            secret,
            message: None,
            testing: false,
        }
    }
}

impl AppShell {
    fn save_soundcloud(&mut self, cx: &mut Context<Self>) {
        let form = &self.settings_form;
        let client_id = form.client_id.read(cx).value().trim().to_owned();
        let secret = form.secret.read(cx).value().to_string();
        self.settings.soundcloud.mode = form.mode;
        self.settings.soundcloud.client_id = client_id;

        let result = (|| {
            if form.mode == SoundCloudMode::Official && !secret.is_empty() {
                settings::store_secret(&secret)?;
            }
            self.settings.save()
        })();
        if let Err(e) = result {
            self.settings_form.message = Some((false, t!("sc-save-failed", error = e)));
            cx.notify();
            return;
        }

        // Nouveau provider avec les nouveaux identifiants.
        self.soundcloud = Arc::new(SoundCloud::new(self.settings.soundcloud_credentials()));
        if !self.soundcloud.is_configured() {
            self.settings_form.message = Some((true, t!("sc-saved-off")));
            cx.notify();
            return;
        }
        // Essai réel : une petite recherche.
        self.settings_form.testing = true;
        self.settings_form.message = None;
        cx.notify();
        let soundcloud = self.soundcloud.clone();
        let task = cx
            .background_executor()
            .spawn(async move { soundcloud.search_tracks("music", 5) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.settings_form.testing = false;
                shell.settings_form.message = Some(match result {
                    Ok(tracks) => (true, t!("sc-test-ok", count = tracks.len())),
                    Err(e) => (false, t!("sc-test-failed", error = e.to_string())),
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn settings_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let content: AnyElement = match self.settings_tab {
            SettingsTab::Appearance => self.appearance_tab(cx).into_any_element(),
            SettingsTab::Language => self.language_tab(cx).into_any_element(),
            SettingsTab::Accounts => self.accounts_tab(cx).into_any_element(),
        };
        let theme = cx.theme();
        let c = &theme.colors;
        let tab = self.settings_tab;
        let tab_button = |id: &'static str, label: String, value: SettingsTab| {
            let active = tab == value;
            div()
                .id(id)
                .px(px(14.0))
                .py(px(8.0))
                .rounded(px(8.0))
                .cursor_pointer()
                .text_size(px(14.0))
                .font_weight(if active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .when(active, |d| {
                    d.bg(c.surface_raised.mix(c.text_primary, 0.04).hsla())
                        .text_color(c.text_primary.hsla())
                })
                .when(!active, |d| d.text_color(c.text_secondary.hsla()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settings_tab = value;
                    cx.notify();
                }))
                .child(label)
        };

        div()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .max_w(px(760.0))
            .child(
                div()
                    .text_size(px(theme.typography.size_xl))
                    .font_weight(FontWeight::BOLD)
                    .child(t!("nav-settings")),
            )
            .child(
                div()
                    .flex()
                    .gap(px(4.0))
                    .pb(px(12.0))
                    .border_b_1()
                    .border_color(c.text_primary.alpha(0.07))
                    .child(tab_button(
                        "tab-appearance",
                        t!("settings-tab-appearance"),
                        SettingsTab::Appearance,
                    ))
                    .child(tab_button(
                        "tab-language",
                        t!("settings-tab-language"),
                        SettingsTab::Language,
                    ))
                    .child(tab_button(
                        "tab-accounts",
                        t!("settings-tab-accounts"),
                        SettingsTab::Accounts,
                    )),
            )
            .child(content)
    }

    fn appearance_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let manager = mixtape_ui::theme::manager(cx);
        let choice = manager.choice().clone();
        let themes: Vec<(String, String)> = manager
            .registry()
            .list()
            .map(|t| (t.id.to_owned(), t.name.to_owned()))
            .collect();
        let pick = |on: bool| {
            if on {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            }
        };
        let mut row = div().flex().flex_wrap().gap(px(8.0)).child(
            Button::new("set-theme-system")
                .label(t!("theme-follow-system"))
                .size(ButtonSize::Small)
                .variant(pick(choice == ThemeChoice::default()))
                .on_click(|_, _, cx| mixtape_ui::theme::set_choice(ThemeChoice::default(), cx)),
        );
        for (id, name) in themes {
            row = row.child(
                Button::new(SharedString::from(format!("set-theme-{id}")))
                    .label(name)
                    .size(ButtonSize::Small)
                    .variant(pick(choice == ThemeChoice::Fixed(id.clone())))
                    .on_click(move |_, _, cx| {
                        mixtape_ui::theme::set_choice(ThemeChoice::Fixed(id.clone()), cx)
                    }),
            );
        }
        settings_section(t!("settings-theme"), cx).child(row)
    }

    fn language_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let current = mixtape_i18n::current();
        let mut row = div().flex().flex_wrap().gap(px(8.0));
        for lang in mixtape_i18n::available_languages() {
            let on = current.languages().first() == Some(&lang);
            row = row.child(
                Button::new(SharedString::from(format!("set-lang-{lang}")))
                    .label(mixtape_i18n::language_name(&lang))
                    .size(ButtonSize::Small)
                    .variant(if on {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Secondary
                    })
                    .on_click(move |_, _, cx| {
                        mixtape_ui::i18n::set_languages(std::slice::from_ref(&lang), cx)
                    }),
            );
        }
        settings_section(t!("settings-language-ui"), cx).child(row)
    }

    fn accounts_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let form = &self.settings_form;
        let mode = form.mode;
        let saved = self.settings.soundcloud.mode;
        let status = match (saved, self.soundcloud.is_configured()) {
            (SoundCloudMode::Official, true) => Badge::new(t!("sc-status-official"))
                .tone(Tone::Success)
                .dot(),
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
            div()
                .text_size(px(12.0))
                .text_color(c.text_secondary.hsla())
                .child(text)
        };

        let fields: AnyElement = match mode {
            SoundCloudMode::Off => div().into_any_element(),
            SoundCloudMode::Official => div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(note(t!("sc-official-note")))
                .child(label(t!("sc-client-id")))
                .child(TextField::new(&form.client_id))
                .child(label(t!("sc-secret")))
                .child(TextField::new(&form.secret))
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
                .child(TextField::new(&form.client_id))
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
                    .child(mode_button(
                        "sc-off",
                        t!("sc-mode-off"),
                        SoundCloudMode::Off,
                    ))
                    .child(mode_button(
                        "sc-official",
                        t!("sc-mode-official"),
                        SoundCloudMode::Official,
                    ))
                    .child(mode_button(
                        "sc-web",
                        t!("sc-mode-web"),
                        SoundCloudMode::WebClientId,
                    )),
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
                            .text_color(if ok {
                                c.success.hsla()
                            } else {
                                c.danger.hsla()
                            })
                            .child(text)
                    })),
            );
        settings_section(t!("settings-tab-accounts"), cx).child(card)
    }
}

fn settings_section(title: String, cx: &App) -> Div {
    let theme = cx.theme();
    div().flex().flex_col().gap(px(12.0)).child(
        div()
            .text_size(px(13.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.colors.text_secondary.hsla())
            .child(title.to_uppercase()),
    )
}
