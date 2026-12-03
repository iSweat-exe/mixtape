//! Settings screen: appearance, language, accounts (Spotify, YouTube Music, SoundCloud).

use std::sync::Arc;

use mixtape_provider_soundcloud::SoundCloud;
use mixtape_theme::{BackgroundKind, Origin, ThemeChoice, ThemeKind};
use mixtape_ui::components::{
    Badge, Banner, Button, ButtonSize, ButtonVariant, Equalizer, Icon, Slider, Switch, Tabs,
    TextField, Tone,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, InputState, ToHsla, glow, icons};

use crate::settings::{self, BackgroundChoice, Settings, SoundCloudMode};
use crate::shell::AppShell;
use crate::shell::integrations::credentials;

mod appearance;
mod language;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsTab {
    Appearance,
    Language,
    /// Crossfade, equalizer, loudness, speed and pitch, autoplay.
    Playback,
    /// Media keys, tray icon, global shortcuts, history, Last.fm.
    System,
    Accounts,
    /// Who is listening: name, switching, export and import, cloud backup.
    Profile,
    /// Relay, DNS directory and network diagnostics for P2P sharing.
    Network,
    /// System notifications: when to notify, preview.
    Notifications,
    /// Discord Rich Presence: what to show, preview.
    Discord,
    /// Version, updates, platform, file locations.
    About,
}

/// SoundCloud account form (values not yet saved).
pub struct SettingsForm {
    mode: SoundCloudMode,
    client_id: Entity<InputState>,
    secret: Entity<InputState>,
    /// Result of the last save: (success, message).
    message: Option<(bool, String)>,
    testing: bool,
}

impl SettingsForm {
    pub fn new(
        settings: &Settings,
        window: &mut Window,
        cx: &mut Context<AppShell>,
    ) -> Self {
        let id_value = settings.soundcloud.client_id.clone();
        // Masked by default: a client_id grants access to the service on your behalf.
        let client_id =
            cx.new(|cx| InputState::new(window, cx).masked(true).default_value(id_value));
        // The secret is never shown again: only whether one exists is indicated.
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
    fn save_soundcloud(
        &mut self,
        cx: &mut Context<Self>,
    ) {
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

        self.services.soundcloud =
            Arc::new(SoundCloud::new(credentials::soundcloud_credentials(&self.settings)));
        if !self.services.soundcloud.is_configured() {
            self.settings_form.message = Some((true, t!("sc-saved-off")));
            cx.notify();
            return;
        }
        // Real test: a small search.
        self.settings_form.testing = true;
        self.settings_form.message = None;
        cx.notify();
        let soundcloud = self.services.soundcloud.clone();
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

    pub(in crate::shell) fn settings_page(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let content: AnyElement = match self.settings_tab {
            SettingsTab::Appearance => self.appearance_tab(cx).into_any_element(),
            SettingsTab::Language => {
                div().max_w(px(603.0)).child(self.language_section(cx)).into_any_element()
            }
            SettingsTab::Playback => self.playback_tab(cx),
            SettingsTab::System => self.system_tab(cx),
            SettingsTab::Accounts => {
                div().max_w(px(760.0)).child(self.accounts_tab(cx)).into_any_element()
            }
            SettingsTab::Profile => self.profile_tab(cx),
            SettingsTab::Network => self.network_tab(cx),
            SettingsTab::Notifications => self.notifications_tab(cx),
            SettingsTab::Discord => self.discord_tab(cx),
            SettingsTab::About => self.about_tab(cx),
        };
        let theme = cx.theme();
        let index = match self.settings_tab {
            SettingsTab::Appearance => 0,
            SettingsTab::Language => 1,
            SettingsTab::Playback => 2,
            SettingsTab::System => 3,
            SettingsTab::Accounts => 4,
            SettingsTab::Profile => 5,
            SettingsTab::Network => 6,
            SettingsTab::Notifications => 7,
            SettingsTab::Discord => 8,
            SettingsTab::About => 9,
        };
        let tab = |value: SettingsTab| {
            cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
                this.settings_tab = value;
                if value == SettingsTab::Profile {
                    this.profile_tab_opened(cx);
                }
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
                    .tab(t!("settings-tab-playback"), tab(SettingsTab::Playback))
                    .tab(t!("settings-tab-system"), tab(SettingsTab::System))
                    .tab(t!("settings-tab-accounts"), tab(SettingsTab::Accounts))
                    .tab(t!("settings-tab-profile"), tab(SettingsTab::Profile))
                    .tab(t!("settings-tab-network"), tab(SettingsTab::Network))
                    .tab(t!("settings-tab-notifications"), tab(SettingsTab::Notifications))
                    .tab(t!("settings-tab-discord"), tab(SettingsTab::Discord))
                    .tab(t!("settings-tab-about"), tab(SettingsTab::About)),
            )
            .child(content)
    }

    /// Background actually in use: user setting, otherwise the theme's.
    pub(in crate::shell) fn background_choice(
        &self,
        cx: &App,
    ) -> BackgroundChoice {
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
        self.persist_settings();
        self.sync_visuals(cx);
        cx.notify();
    }

    /// Asks for an image or video background file, then applies it.
    fn pick_background_file(
        &mut self,
        kind: BackgroundChoice,
        cx: &mut Context<Self>,
    ) {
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

    /// Width of the settings left column (cards, sliders).
    fn settings_left_width(&self) -> f32 {
        if self.main_width >= 1000.0 {
            self.main_width - 470.0 - 33.0
        } else {
            self.main_width.min(640.0)
        }
    }

    fn appearance_switches(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let a = &self.settings.appearance;
        let follow = mixtape_ui::theme::manager(cx).choice() == &ThemeChoice::default();
        let theme = cx.theme();
        let c = &theme.colors;
        let row = |el: Switch, last: bool| {
            div()
                .px(px(22.0))
                .py(px(8.0))
                .when(!last, |d| d.border_b_1().border_color(c.text_primary.alpha(0.07)))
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
}

fn settings_section(
    title: String,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    div().flex().flex_col().gap(px(12.0)).child(
        div()
            .text_size(px(13.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.colors.text_secondary.hsla())
            .child(title.to_uppercase()),
    )
}

/// Callback of a settings slider.
type SliderHandler = Box<dyn Fn(&f32, &mut Window, &mut App)>;

fn heading(text: String) -> Div {
    div().text_size(px(17.0)).font_weight(FontWeight::SEMIBOLD).child(text)
}

/// Theme thumbnail: surface, sidebar, two lines, accent dot.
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
                .child(div().w(px(37.0)).h(px(4.0)).rounded(px(2.0)).bg(c.text_primary.hsla()))
                .child(div().w(px(25.0)).h(px(4.0)).rounded(px(2.0)).bg(c.text_secondary.hsla())),
        )
        .child(div().size(px(19.0)).rounded_full().bg(c.accent.hsla()))
}

/// Draws a compact flag.
///
/// Simple flags are built with GPUI elements.
/// Complex flags use SVG assets for accurate geometry.
fn flag(code: &str) -> Div {
    let color = |hex: u32| rgb(hex);

    let base = div()
        .flex()
        .flex_none()
        .relative()
        .w(px(22.0))
        .h(px(16.0))
        .rounded(px(2.0))
        .overflow_hidden();

    match code {
        // France: blue, white, red vertical tricolor.
        "fr" => base
            .child(div().flex_1().h_full().bg(color(0x002395)))
            .child(div().flex_1().h_full().bg(color(0xFFFFFF)))
            .child(div().flex_1().h_full().bg(color(0xED2939))),

        // United Kingdom: accurate Union Jack SVG.
        "en" => base.child(mixtape_ui::icons::flag_gb(22.0)),

        // Unknown flag.
        _ => base.bg(color(0x6B645A)),
    }
}
