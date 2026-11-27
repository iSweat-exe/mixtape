//! Écran Réglages : apparence, langue, comptes (Spotify, YouTube Music, SoundCloud).

use std::sync::Arc;

use mixtape_soundcloud::SoundCloud;
use mixtape_theme::{BackgroundKind, Origin, ThemeChoice, ThemeKind};
use mixtape_ui::components::{
    Badge, Banner, Button, ButtonSize, ButtonVariant, EmptyState, Equalizer, Icon, Slider, Switch,
    Tabs, TextField, Tone,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, InputState, ToHsla, glow, icons};

use super::AppShell;
use crate::demo;
use crate::settings::{self, BackgroundChoice, Settings, SoundCloudMode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Appearance,
    Language,
    Accounts,
    /// Pairs, relais et ports (milestone 9-10).
    Network,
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
        // Masqué par défaut : un client_id donne accès au service en votre nom.
        let client_id = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .default_value(id_value)
        });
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
            SettingsTab::Language => div()
                .max_w(px(603.0))
                .child(self.language_section(cx))
                .into_any_element(),
            SettingsTab::Accounts => div()
                .max_w(px(760.0))
                .child(self.accounts_tab(cx))
                .into_any_element(),
            SettingsTab::Network => div()
                .flex()
                .justify_center()
                .pt(px(48.0))
                .child(
                    EmptyState::new(IconName::Globe, t!("settings-network-title"))
                        .body(t!("settings-network-body")),
                )
                .into_any_element(),
        };
        let theme = cx.theme();
        let index = match self.settings_tab {
            SettingsTab::Appearance => 0,
            SettingsTab::Language => 1,
            SettingsTab::Accounts => 2,
            SettingsTab::Network => 3,
        };
        let tab = |value: SettingsTab| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                this.settings_tab = value;
                cx.notify();
            })
        };
        div()
            .flex()
            .flex_col()
            .gap(px(24.0))
            .child(
                div()
                    .text_size(px(theme.typography.size_xl))
                    .font_weight(FontWeight::BOLD)
                    .child(t!("nav-settings")),
            )
            .child(
                Tabs::new("settings-tabs", index)
                    .tab(t!("settings-tab-appearance"), tab(SettingsTab::Appearance))
                    .tab(t!("settings-tab-language"), tab(SettingsTab::Language))
                    .tab(t!("settings-tab-accounts"), tab(SettingsTab::Accounts))
                    .tab(t!("settings-tab-network"), tab(SettingsTab::Network)),
            )
            .child(content)
    }

    /// Fond effectivement choisi : réglage, sinon celui du thème.
    pub(super) fn background_choice(&self, cx: &App) -> BackgroundChoice {
        self.settings
            .appearance
            .background
            .unwrap_or_else(|| match cx.theme().background.kind {
                BackgroundKind::None => BackgroundChoice::Plain,
                BackgroundKind::Gradient => BackgroundChoice::Gradient,
                BackgroundKind::Image => BackgroundChoice::Image,
                BackgroundKind::Video => BackgroundChoice::Video,
                BackgroundKind::Artwork => BackgroundChoice::Artwork,
            })
    }

    fn update_appearance(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut crate::settings::AppearanceSettings),
    ) {
        change(&mut self.settings.appearance);
        if let Err(e) = self.settings.save() {
            self.playback_error = Some(e);
        }
        self.sync_visuals(cx);
        cx.notify();
    }

    /// Demande le fichier d'une image ou d'une vidéo de fond, puis l'applique.
    fn pick_background_file(&mut self, kind: BackgroundChoice, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(
                if kind == BackgroundChoice::Video {
                    t!("bg-pick-video")
                } else {
                    t!("bg-pick-image")
                }
                .into(),
            ),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(mut paths))) = receiver.await
                && let Some(path) = paths.pop()
            {
                let _ = this.update(cx, |shell, cx| {
                    shell.update_appearance(cx, |a| {
                        if kind == BackgroundChoice::Video {
                            a.video_path = Some(path);
                        } else {
                            a.image_path = Some(path);
                        }
                        a.background = Some(kind);
                    })
                });
            }
        })
        .detach();
    }

    fn theme_cards(&self, cx: &mut Context<Self>) -> Div {
        let manager = mixtape_ui::theme::manager(cx);
        let current = manager.current().id.clone();
        let registry = manager.registry();
        let themes: Vec<(String, String, bool, Option<mixtape_theme::Theme>)> = registry
            .list()
            .map(|t| {
                (
                    t.id.to_owned(),
                    t.name.to_owned(),
                    matches!(t.origin, Origin::User(_)),
                    registry.resolve(t.id).ok(),
                )
            })
            .collect();
        let theme = cx.theme();
        let c = &theme.colors;
        let width = self.settings_left_width();
        let cols = ((width + 12.0) / (130.0 + 12.0)).floor().clamp(1.0, 4.0) as usize;
        let cell = (width - 12.0 * (cols as f32 - 1.0)) / cols as f32;
        div()
            .flex()
            .flex_wrap()
            .gap(px(12.0))
            .children(themes.into_iter().map(|(id, name, user, resolved)| {
                let on = id == current;
                let hover = c.text_primary.alpha(0.18);
                let (kind, preview) = match &resolved {
                    Some(t) => (
                        match t.kind {
                            ThemeKind::Dark => t!("theme-kind-dark"),
                            ThemeKind::Light => t!("theme-kind-light"),
                        },
                        theme_preview(t),
                    ),
                    None => (String::new(), div().h(px(64.0))),
                };
                let sub = if id == "bobine-dark" {
                    t!("theme-sub-default", kind = kind)
                } else if user {
                    t!("theme-sub-user", kind = kind)
                } else {
                    kind
                };
                let choice = ThemeChoice::Fixed(id.clone());
                div()
                    .id(SharedString::from(format!("theme-card-{id}")))
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .w(px(cell))
                    .p(px(10.0))
                    .rounded(px(12.0))
                    .bg(c.surface_raised.alpha(0.8))
                    .cursor_pointer()
                    .when(on, |d| d.border_2().border_color(c.accent.hsla()))
                    .when(!on, |d| {
                        d.border_1()
                            .border_color(c.text_primary.alpha(0.08))
                            .hover(move |s| s.border_color(hover))
                    })
                    .on_click(move |_, _, cx| mixtape_ui::theme::set_choice(choice.clone(), cx))
                    .child(preview)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(1.0))
                            .px(px(2.0))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(name),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .line_height(relative(1.3))
                                    .text_color(c.text_secondary.hsla())
                                    .child(sub),
                            ),
                    )
            }))
    }

    /// Largeur de la colonne de gauche des réglages (cartes, curseurs).
    fn settings_left_width(&self) -> f32 {
        if self.main_width >= 1000.0 {
            self.main_width - 470.0 - 33.0
        } else {
            self.main_width.min(640.0)
        }
    }

    fn appearance_tab(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let cards = self.theme_cards(cx);
        let errors: Vec<(String, String)> = mixtape_ui::theme::manager(cx)
            .file_errors()
            .iter()
            .map(|e| {
                let file = e
                    .path
                    .file_name()
                    .map(|f| f.to_string_lossy().into_owned())
                    .unwrap_or_default();
                (file, e.error.to_string())
            })
            .collect();
        let background = self.background_section(cx).into_any_element();
        let switches = self.appearance_switches(cx).into_any_element();
        let language = self.language_section(cx).into_any_element();
        let preview = self.live_preview(cx).into_any_element();
        let theme = cx.theme();
        let c = &theme.colors;
        let left = div()
            .flex()
            .flex_col()
            .gap(px(32.0))
            .w(px(self.settings_left_width()))
            .flex_none()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(14.0))
                    .child(
                        div()
                            .flex()
                            .items_baseline()
                            .justify_between()
                            .child(heading(t!("settings-theme")))
                            .child(
                                div()
                                    .font_family(theme.typography.font_mono.clone())
                                    .text_size(px(12.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child("~/.config/mixtape/themes/*.toml"),
                            ),
                    )
                    .child(cards)
                    .children(errors.into_iter().map(|(file, error)| {
                        div()
                            .flex()
                            .items_start()
                            .gap(px(10.0))
                            .px(px(16.0))
                            .py(px(13.0))
                            .rounded(px(10.0))
                            .bg(c.danger.alpha(0.08))
                            .border_1()
                            .border_color(c.danger.alpha(0.35))
                            .child(
                                div()
                                    .pt(px(1.0))
                                    .text_color(c.danger.hsla())
                                    .child(Icon::new(IconName::AlertCircle).size(px(16.0))),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(13.0))
                                    .line_height(relative(1.5))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .gap(px(4.0))
                                            .child(
                                                div()
                                                    .font_family(theme.typography.font_mono.clone())
                                                    .child(format!("{file},")),
                                            )
                                            .child(t!("theme-file-error", error = error)),
                                    ),
                            )
                    })),
            )
            .child(background)
            .child(switches)
            .child(language);

        let wide = self.main_width >= 1000.0;
        div()
            .flex()
            .when(wide, |d| d.flex_row().items_start().gap(px(33.0)))
            .when(!wide, |d| d.flex_col().gap(px(32.0)))
            .child(left)
            .child(div().when(wide, |d| d.flex_1().min_w_0()).child(preview))
    }

    fn background_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.background_choice(cx);
        let width = self.settings_left_width();
        let a = &self.settings.appearance;
        let (dim, blur) = (a.dim, a.blur);
        let file_name = |p: &Option<std::path::PathBuf>| {
            p.as_ref()
                .and_then(|p| p.file_name())
                .map(|n| n.to_string_lossy().into_owned())
        };
        let (image_name, video_name) = (file_name(&a.image_path), file_name(&a.video_path));
        let (has_image, has_video) = (a.image_path.is_some(), a.video_path.is_some());
        let error = self.visuals.error.clone();
        let theme = cx.theme();
        let c = &theme.colors;
        let options = [
            (
                BackgroundChoice::Artwork,
                IconName::Image,
                t!("bg-artwork"),
                t!("bg-artwork-sub"),
            ),
            (
                BackgroundChoice::Image,
                IconName::Image,
                t!("bg-image"),
                image_name.clone().unwrap_or_else(|| t!("bg-image-sub")),
            ),
            (
                BackgroundChoice::Video,
                IconName::Video,
                t!("bg-video"),
                video_name.clone().unwrap_or_else(|| t!("bg-video-sub")),
            ),
            (
                BackgroundChoice::Gradient,
                IconName::Gradient,
                t!("bg-gradient"),
                t!("bg-gradient-sub"),
            ),
            (
                BackgroundChoice::Plain,
                IconName::Square,
                t!("bg-plain"),
                t!("bg-plain-sub"),
            ),
        ];
        let cell = (width - 4.0 * 10.0) / 5.0;
        let slider = |id: &'static str,
                      title: String,
                      value: String,
                      ratio: f32,
                      on_change: SliderHandler| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_size(px(14.0))
                        .child(title)
                        .child(
                            div()
                                .font_family(theme.typography.font_mono.clone())
                                .text_size(px(13.0))
                                .text_color(c.text_secondary.hsla())
                                .child(value),
                        ),
                )
                .child(
                    Slider::new(id, ratio)
                        .thumb_always(true)
                        .on_change(on_change),
                )
        };
        let this = cx.entity().downgrade();
        let this2 = this.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(heading(t!("settings-background")))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .line_height(relative(1.45))
                            .text_color(c.text_secondary.hsla())
                            .child(t!("settings-background-body")),
                    ),
            )
            .child(div().flex().gap(px(10.0)).children(options.into_iter().map(
                |(value, icon, title, sub)| {
                    let on = value == current;
                    let hover = c.text_primary.alpha(0.18);
                    div()
                        .id(SharedString::from(format!("bg-{value:?}")))
                        .flex()
                        .flex_col()
                        .justify_between()
                        .w(px(cell))
                        .h(px(100.0))
                        .p(px(11.0))
                        .rounded(px(10.0))
                        .cursor_pointer()
                        .when(on, |d| {
                            d.border_2()
                                .border_color(c.accent.hsla())
                                .bg(c.accent.alpha(0.08))
                        })
                        .when(!on, |d| {
                            d.border_1()
                                .border_color(c.text_primary.alpha(0.1))
                                .bg(c.surface_raised.alpha(0.7))
                                .hover(move |s| s.border_color(hover))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            // Image ou vidéo sans fichier, ou carte déjà choisie : on demande le fichier.
                            let needs_file = match value {
                                BackgroundChoice::Image => !has_image || on,
                                BackgroundChoice::Video => !has_video || on,
                                _ => false,
                            };
                            if needs_file {
                                this.pick_background_file(value, cx);
                            } else {
                                this.update_appearance(cx, |a| a.background = Some(value))
                            }
                        }))
                        .child(Icon::new(icon).size(px(16.0)))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(14.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.5))
                                        .line_height(relative(1.3))
                                        .text_color(c.text_secondary.hsla())
                                        .child(sub),
                                ),
                        )
                },
            )))
            .when_some(error, |d, e| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_size(px(13.0))
                        .text_color(c.danger.hsla())
                        .child(Icon::new(IconName::AlertCircle).size(px(14.0)))
                        .child(e),
                )
            })
            .child(
                div()
                    .flex()
                    .gap(px(28.0))
                    .pt(px(8.0))
                    .child(slider(
                        "bg-dim",
                        t!("bg-dim"),
                        t!("percent", value = (dim * 100.0).round() as i64),
                        dim,
                        Box::new(move |v, _, cx| {
                            let _ =
                                this.update(cx, |s, cx| s.update_appearance(cx, |a| a.dim = *v));
                        }),
                    ))
                    .child(slider(
                        "bg-blur",
                        t!("bg-blur"),
                        t!("pixels", value = blur.round() as i64),
                        blur / 48.0,
                        Box::new(move |v, _, cx| {
                            let _ = this2.update(cx, |s, cx| {
                                s.update_appearance(cx, |a| a.blur = (*v * 48.0).round())
                            });
                        }),
                    )),
            )
    }

    fn appearance_switches(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let a = &self.settings.appearance;
        let follow = mixtape_ui::theme::manager(cx).choice() == &ThemeChoice::default();
        let theme = cx.theme();
        let c = &theme.colors;
        let row = |el: Switch, last: bool| {
            div()
                .px(px(22.0))
                .py(px(8.0))
                .when(!last, |d| {
                    d.border_b_1().border_color(c.text_primary.alpha(0.07))
                })
                .child(el)
        };
        div()
            .flex()
            .flex_col()
            .rounded(px(12.0))
            .bg(c.surface_raised.alpha(0.8))
            .border_1()
            .border_color(c.text_primary.alpha(0.07))
            .child(row(
                Switch::new("sw-accent", a.accent_from_artwork)
                    .label(t!("sw-accent"))
                    .description(t!("sw-accent-body"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.update_appearance(cx, |a| {
                            a.accent_from_artwork = !a.accent_from_artwork
                        })
                    })),
                false,
            ))
            .child(row(
                Switch::new("sw-motion", a.reduce_motion)
                    .label(t!("sw-motion"))
                    .description(t!("sw-motion-body"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.update_appearance(cx, |a| a.reduce_motion = !a.reduce_motion)
                    })),
                false,
            ))
            .child(row(
                Switch::new("sw-system", follow)
                    .label(t!("theme-follow-system"))
                    .description(t!("sw-system-body"))
                    .on_click(move |_, _, cx| {
                        let choice = if follow {
                            ThemeChoice::Fixed(cx.theme().id.clone())
                        } else {
                            ThemeChoice::default()
                        };
                        mixtape_ui::theme::set_choice(choice, cx)
                    }),
                true,
            ))
    }

    fn language_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let current = mixtape_i18n::current();
        let current_lang = current.languages().first().cloned();
        let system = mixtape_i18n::system_languages();
        let detected = system
            .iter()
            .find(|l| {
                mixtape_i18n::available_languages()
                    .iter()
                    .any(|a| a.language == l.language)
            })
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

    /// Aperçu en direct : un petit accueil avec le fond et le thème choisis.
    fn live_preview(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let choice = self.background_choice(cx);
        let a = self.settings.appearance.clone();
        let now = self.now_playing();
        let theme = cx.theme();
        let c = &theme.colors;
        let s = &theme.syntax;
        let mono = theme.typography.font_mono.clone();
        let (title, artist, color) = match &now {
            Some(n) => (n.title.clone(), n.artist.clone(), n.color),
            None => {
                let d = &self.demo_tracks[0];
                (d.title.to_owned(), d.artist.to_owned(), d.color)
            }
        };
        let glow_color = match choice {
            BackgroundChoice::Artwork => Some(color),
            BackgroundChoice::Plain => None,
            _ => Some(mixtape_theme::Color::rgb(0x8F, 0xB8, 0xA8)),
        };
        let skeleton = |w: f32, h: f32, alpha: f32| {
            div()
                .w(px(w))
                .h(px(h))
                .rounded(px(h / 2.0))
                .bg(c.text_primary.alpha(alpha))
        };
        let tiles = self.playlists.iter().take(3).map(|p| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(6.0))
                .p(px(6.0))
                .rounded(px(8.0))
                .bg(c.surface_raised.alpha(theme.background.glass.min(0.85)))
                .child(div().h(px(82.0)).rounded(px(5.0)).bg(p.color.hsla()))
                .child(div().truncate().text_size(px(10.0)).child(p.title))
        });
        let kind = match choice {
            BackgroundChoice::Artwork => "artwork",
            BackgroundChoice::Image => "image",
            BackgroundChoice::Video => "video",
            BackgroundChoice::Gradient => "gradient",
            BackgroundChoice::Plain => "none",
        };
        let key = |k: &str| div().text_color(s.key.hsla()).child(format!("{k:<6}"));
        let punct = |p: &str| div().text_color(s.punct.hsla()).child(p.to_owned());
        let comment = |text: String| {
            div()
                .pl(px(16.0))
                .text_color(s.punct.hsla())
                .child(format!("# {text}"))
        };
        let line = || div().flex().gap(px(6.0));
        let toml = div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .p(px(16.0))
            .rounded(px(12.0))
            .bg(c.surface.mix(mixtape_theme::Color::BLACK, 0.25).hsla())
            .border_1()
            .border_color(c.text_primary.alpha(0.06))
            .font_family(mono)
            .text_size(px(12.5))
            .child(
                div()
                    .flex()
                    .child(punct("["))
                    .child(div().text_color(s.section.hsla()).child("background"))
                    .child(punct("]")),
            )
            .child(
                line()
                    .child(key("kind"))
                    .child(punct("="))
                    .child(
                        div()
                            .text_color(s.string.hsla())
                            .child(format!("\"{kind}\"")),
                    )
                    .child(comment("none | gradient | image | video | artwork".into())),
            )
            .child(
                line()
                    .child(key("dim"))
                    .child(punct("="))
                    .child(
                        div()
                            .text_color(s.number.hsla())
                            .child(format!("{:.2}", a.dim)),
                    )
                    .child(comment(t!("toml-dim"))),
            )
            .child(
                line()
                    .child(key("blur"))
                    .child(punct("="))
                    .child(
                        div()
                            .text_color(s.number.hsla())
                            .child(format!("{}", a.blur.round() as i64)),
                    )
                    .child(comment(t!("toml-blur"))),
            )
            .child(line().child(key("motion")).child(punct("=")).child(
                div().text_color(s.string.hsla()).child(if a.reduce_motion {
                    "\"reduced\""
                } else {
                    "\"full\""
                }),
            ));
        let description = match choice {
            BackgroundChoice::Artwork => t!("preview-artwork"),
            BackgroundChoice::Image => t!("preview-image"),
            BackgroundChoice::Video => t!("preview-video"),
            BackgroundChoice::Gradient => t!("preview-gradient"),
            BackgroundChoice::Plain => t!("preview-plain"),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(
                div()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c.text_secondary.hsla())
                    .child(t!("settings-live-preview").to_uppercase()),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .h(px(360.0))
                    .rounded(px(16.0))
                    .overflow_hidden()
                    .bg(c.surface.hsla())
                    .border_1()
                    .border_color(c.text_primary.alpha(0.08))
                    .children(glow_color.map(|g| {
                        glow::halo(g, 0.45, 640.0, 520.0)
                            .top(px(-120.0))
                            .left(px(60.0))
                    }))
                    .child(div().absolute().top_0().left_0().size_full().bg(hsla(
                        0.0,
                        0.0,
                        0.0,
                        a.dim * 0.5,
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_1()
                            .min_h_0()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(10.0))
                                    .w(px(133.0))
                                    .p(px(12.0))
                                    .bg(c.surface.alpha(0.82))
                                    .child(
                                        div().w(px(68.0)).h(px(6.0)).rounded(px(3.0)).bg(
                                            glow_color.map_or(c.text_primary.alpha(0.3), |g| {
                                                g.alpha(0.8)
                                            }),
                                        ),
                                    )
                                    .child(
                                        div()
                                            .h(px(20.0))
                                            .rounded(px(5.0))
                                            .bg(c.text_primary.alpha(0.1)),
                                    )
                                    .child(skeleton(90.0, 4.0, 0.25))
                                    .child(skeleton(80.0, 4.0, 0.2))
                                    .child(skeleton(86.0, 4.0, 0.2)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .gap(px(12.0))
                                    .p(px(16.0))
                                    .child(
                                        div()
                                            .text_size(px(18.0))
                                            .font_weight(FontWeight::BOLD)
                                            .child(t!(
                                                "greeting-evening",
                                                name = demo::me().name.to_string()
                                            )),
                                    )
                                    .child(div().flex().gap(px(8.0)).children(tiles)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .h(px(61.0))
                            .px(px(14.0))
                            .bg(c.surface.mix(mixtape_theme::Color::BLACK, 0.3).alpha(0.85))
                            .border_t_1()
                            .border_color(c.text_primary.alpha(0.06))
                            .child(div().size(px(36.0)).rounded(px(5.0)).bg(color.hsla()))
                            .child(Equalizer::new("preview-eq"))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(12.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(title),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.5))
                                            .text_color(c.text_secondary.hsla())
                                            .child(artist),
                                    ),
                            )
                            .child(div().size(px(32.0)).rounded_full().bg(
                                if a.accent_from_artwork {
                                    color.hsla()
                                } else {
                                    c.accent.hsla()
                                },
                            )),
                    ),
            )
            .child(
                div()
                    .text_size(px(13.0))
                    .line_height(relative(1.5))
                    .text_color(c.text_secondary.hsla())
                    .child(description),
            )
            .child(toml)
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
        settings_section(t!("settings-tab-accounts"), cx)
            .child(self.spotify_account_card(cx))
            .child(self.ytmusic_account_card(cx))
            .child(card)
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

/// Rappel d'un curseur des réglages.
type SliderHandler = Box<dyn Fn(&f32, &mut Window, &mut App)>;

fn heading(text: String) -> Div {
    div()
        .text_size(px(17.0))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

/// Miniature d'un thème : surface, barre latérale, deux lignes, point d'accent.
fn theme_preview(t: &mixtape_theme::Theme) -> Div {
    let c = &t.colors;
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .h(px(64.0))
        .px(px(10.0))
        .rounded(px(8.0))
        .bg(c.surface.hsla())
        .border_1()
        .border_color(c.text_primary.alpha(0.08))
        .child(
            div()
                .w(px(18.0))
                .h(px(40.0))
                .rounded(px(4.0))
                .bg(c.surface_raised.mix(c.text_primary, 0.06).hsla()),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(5.0))
                .child(
                    div()
                        .w(px(37.0))
                        .h(px(4.0))
                        .rounded(px(2.0))
                        .bg(c.text_primary.hsla()),
                )
                .child(
                    div()
                        .w(px(25.0))
                        .h(px(4.0))
                        .rounded(px(2.0))
                        .bg(c.text_secondary.hsla()),
                ),
        )
        .child(div().size(px(19.0)).rounded_full().bg(c.accent.hsla()))
}

/// Petit drapeau dessiné (les drapeaux emoji ne s'affichent pas partout).
fn flag(code: &str) -> Div {
    let band = |hex: u32| div().flex_1().h_full().bg(rgb(hex));
    let base = div()
        .flex()
        .flex_none()
        .w(px(22.0))
        .h(px(16.0))
        .rounded(px(3.0))
        .overflow_hidden();
    match code {
        "fr" => base
            .child(band(0x0055A4))
            .child(band(0xFFFFFF))
            .child(band(0xEF4135)),
        "en" => base
            .relative()
            .bg(rgb(0x012169))
            .child(
                div()
                    .absolute()
                    .top(px(6.0))
                    .left_0()
                    .w_full()
                    .h(px(4.0))
                    .bg(rgb(0xFFFFFF)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(9.0))
                    .top_0()
                    .h_full()
                    .w(px(4.0))
                    .bg(rgb(0xFFFFFF)),
            )
            .child(
                div()
                    .absolute()
                    .top(px(7.0))
                    .left_0()
                    .w_full()
                    .h(px(2.0))
                    .bg(rgb(0xC8102E)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(10.0))
                    .top_0()
                    .h_full()
                    .w(px(2.0))
                    .bg(rgb(0xC8102E)),
            ),
        _ => base.bg(rgb(0x6B645A)),
    }
}
