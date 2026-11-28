//! Finitions (milestone 11) : accueil de première ouverture, Nouveautés, états
//! de mise à jour, palette de commandes et raccourcis clavier.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use mixtape_core::{ProviderId, TrackRef};
use mixtape_sync::{PlaylistId, PublicKey};
use mixtape_theme::ThemeChoice;
use mixtape_ui::components::{
    Banner, Button, ButtonSize, ButtonVariant, DialogFrame, Icon, Logo, TextField, Tone,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla, icons};

use super::overlay::Modal;
use super::{AppShell, Screen};
use crate::dialogs::{Emit, Event};
use crate::fullscreen::FullTab;
use crate::update::{self, Progress, Release};

pub fn color_u32(rgb: u32) -> mixtape_theme::Color {
    mixtape_theme::Color::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// Couleurs proposées pour son avatar (maquette « Bienvenue · étape 1 »).
pub const AVATAR_COLORS: [u32; 6] = [0xF0A23B, 0xE77B6B, 0x8FB8A8, 0xB9A6E0, 0x9DB7D9, 0xE8C25A];

/// Où en est la mise à jour.
#[derive(Debug, Clone, Default)]
pub enum UpdateState {
    #[default]
    Idle,
    Available(Release),
    Downloading(Release, Arc<Progress>, std::time::Instant),
    Ready(Release, std::path::PathBuf),
    Failed(String),
}

/// Entrée de la palette.
#[derive(Debug, Clone, PartialEq)]
pub enum PaletteAction {
    NewPlaylist,
    Import,
    Invite,
    Diagnostics,
    ToggleTheme,
    Shortcuts,
    Playlist(PlaylistId),
    Track(TrackRef),
    Friend(PublicKey),
}

#[derive(Debug, Clone)]
pub struct PaletteItem {
    pub group: u8,
    pub icon: IconName,
    pub label: String,
    pub sub: String,
    pub hint: String,
    pub action: PaletteAction,
}

#[derive(Default)]
pub struct Polish {
    pub update: UpdateState,
    /// Étape de l'accueil (0 à 2).
    pub onboarding_step: usize,
    /// Touche G appuyée : la suivante choisit l'écran (G H, G L, G Q).
    pending_g: Option<std::time::Instant>,
    /// Écrans visités, pour Alt ←.
    pub history: Vec<Screen>,
}

fn norm(s: &str) -> String {
    mixtape_provider::matching::normalize(s)
}

/// Raccourcis de la maquette « Raccourcis clavier » : (groupe, action, touches).
fn shortcut_table() -> Vec<(String, Vec<(String, String)>)> {
    let ctrl = if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl"
    };
    let alt = if cfg!(target_os = "macos") {
        "⌥"
    } else {
        "Alt"
    };
    let k = |a: &str, b: String| (t!(a), b);
    vec![
        (
            t!("keys-playback"),
            vec![
                k("keys-play-pause", t!("key-space")),
                k("keys-next", format!("{ctrl} →")),
                k("keys-previous", format!("{ctrl} ←")),
                k("keys-forward", "→".into()),
                k("keys-back", "←".into()),
                k("keys-volume", "↑ ↓".into()),
                k("keys-shuffle", "S".into()),
                k("keys-repeat", "R".into()),
            ],
        ),
        (
            t!("keys-navigation"),
            vec![
                k("keys-palette", format!("{ctrl} K")),
                k("keys-search", format!("{ctrl} F")),
                k("keys-home", "G H".into()),
                k("keys-library", "G L".into()),
                k("keys-queue", "G Q".into()),
                k("keys-settings", format!("{ctrl} ,")),
                k("keys-go-back", format!("{alt} ←")),
                k("keys-panel", "?".into()),
            ],
        ),
        (
            t!("keys-playlists"),
            vec![
                k("keys-new-playlist", format!("{ctrl} N")),
                k("keys-add-to", "A".into()),
                k("keys-remove", t!("key-delete")),
                k("keys-move", format!("{alt} ↑ ↓")),
                k("keys-select-all", format!("{ctrl} A")),
                k("keys-invite", format!("{ctrl} I")),
                k("keys-undo", format!("{ctrl} Z")),
            ],
        ),
        (
            t!("keys-window"),
            vec![
                k("keys-mini", format!("{ctrl} M")),
                k("keys-sidebar", format!("{ctrl} B")),
                k("keys-fullscreen", "F11".into()),
                k("keys-lyrics", "L".into()),
                k("keys-listen", format!("{ctrl} {} L", t!("key-shift"))),
            ],
        ),
    ]
}

impl AppShell {
    // ── Mise à jour ───────────────────────────────────────────────────────

    /// Vérifie le flux de mises à jour (au lancement, puis toutes les 6 h).
    pub(super) fn check_update(&mut self, cx: &mut Context<Self>) {
        let Some(url) = update::feed_url() else {
            return;
        };
        if !matches!(
            self.polish.update,
            UpdateState::Idle | UpdateState::Failed(_)
        ) {
            return;
        }
        let task = cx
            .background_executor()
            .spawn(async move { update::check(url) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                if let Ok(Some(release)) = result {
                    shell.polish.update = UpdateState::Available(release);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn download_update(&mut self, cx: &mut Context<Self>) {
        let UpdateState::Available(release) = self.polish.update.clone() else {
            return;
        };
        let progress = Arc::new(Progress::default());
        self.polish.update =
            UpdateState::Downloading(release.clone(), progress.clone(), std::time::Instant::now());
        let r = release.clone();
        let task = cx
            .background_executor()
            .spawn(async move { update::download(&r, progress) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.polish.update = match result {
                    Ok(path) => UpdateState::Ready(release, path),
                    Err(e) => UpdateState::Failed(e),
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn install_update(&mut self, now: bool, cx: &mut Context<Self>) {
        let UpdateState::Ready(_, path) = self.polish.update.clone() else {
            return;
        };
        if now {
            match update::install(&path) {
                Ok(()) => cx.quit(),
                Err(e) => self.polish.update = UpdateState::Failed(e),
            }
        } else {
            // Installé au prochain lancement (voir `install_pending_update`).
            self.settings.app.pending_installer = Some(path.display().to_string());
            self.persist_settings();
            self.polish.update = UpdateState::Idle;
        }
        cx.notify();
    }

    /// Bandeau de mise à jour (maquette « Mise à jour · états »).
    pub(super) fn update_banner(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let c = cx.theme().colors.clone();
        let mono = cx.theme().typography.font_mono.clone();
        let mb = |b: u64| format!("{:.1}", b as f64 / 1_000_000.0).replace('.', ",");
        let card = |title: String, body: AnyElement, actions: Vec<AnyElement>| {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(16.0))
                .p(px(16.0))
                .rounded(px(12.0))
                .bg(c.surface_raised.alpha(0.9))
                .border_1()
                .border_color(c.accent.alpha(0.3))
                .child(
                    Icon::new(IconName::Import)
                        .size(px(20.0))
                        .color(c.accent.hsla()),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .flex_1()
                        .min_w(px(240.0))
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(body),
                )
                .children(actions)
                .into_any_element()
        };
        let text = |s: String| {
            div()
                .text_size(px(12.0))
                .text_color(c.text_secondary.hsla())
                .child(s)
                .into_any_element()
        };
        match &self.polish.update {
            UpdateState::Idle => None,
            UpdateState::Failed(e) => Some(
                Banner::new(Tone::Warning, t!("update-failed"))
                    .description(e.clone())
                    .into_any_element(),
            ),
            UpdateState::Available(r) => Some(card(
                t!("update-available", version = r.version.clone()),
                text(format!(
                    "{}{}",
                    r.notes,
                    if r.asset.size > 0 {
                        format!(" {} Mo.", mb(r.asset.size))
                    } else {
                        String::new()
                    }
                )),
                vec![
                    Button::new("update-download")
                        .label(t!("update-download"))
                        .on_click(cx.listener(|this, _, _, cx| this.download_update(cx)))
                        .into_any_element(),
                ],
            )),
            UpdateState::Downloading(r, p, started) => {
                let done = p.done.load(Ordering::SeqCst);
                let total = p.total.load(Ordering::SeqCst).max(1);
                let ratio = (done as f32 / total as f32).clamp(0.0, 1.0);
                let elapsed = started.elapsed().as_secs_f32().max(0.5);
                let remaining =
                    ((total - done.min(total)) as f32 / (done as f32 / elapsed).max(1.0)) as u64;
                Some(card(
                    t!("update-downloading", version = r.version.clone()),
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(text(t!("update-background")))
                        .child(
                            div()
                                .h(px(6.0))
                                .rounded(px(3.0))
                                .bg(c.text_primary.alpha(0.1))
                                .child(
                                    div()
                                        .h_full()
                                        .rounded(px(3.0))
                                        .bg(c.accent.hsla())
                                        .w(relative(ratio)),
                                ),
                        )
                        .child(
                            div()
                                .font_family(mono)
                                .text_size(px(11.0))
                                .text_color(c.text_secondary.hsla())
                                .child(t!(
                                    "update-progress",
                                    done = mb(done),
                                    total = mb(total),
                                    percent = (ratio * 100.0) as u32,
                                    seconds = remaining
                                )),
                        )
                        .into_any_element(),
                    vec![
                        Button::new("update-cancel")
                            .label(t!("dialog-cancel"))
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let UpdateState::Downloading(r, p, _) = &this.polish.update {
                                    p.cancel.store(true, Ordering::SeqCst);
                                    this.polish.update = UpdateState::Available(r.clone());
                                }
                                cx.notify();
                            }))
                            .into_any_element(),
                    ],
                ))
            }
            UpdateState::Ready(r, _) => Some(card(
                t!("update-ready-title", version = r.version.clone()),
                text(t!("update-ready-body")),
                vec![
                    Button::new("update-later")
                        .label(t!("update-later"))
                        .variant(ButtonVariant::Secondary)
                        .on_click(cx.listener(|this, _, _, cx| this.install_update(false, cx)))
                        .into_any_element(),
                    Button::new("update-restart")
                        .label(t!("update-restart"))
                        .on_click(cx.listener(|this, _, _, cx| this.install_update(true, cx)))
                        .into_any_element(),
                ],
            )),
        }
    }

    // ── Accueil de première ouverture ─────────────────────────────────────

    fn finish_onboarding(&mut self, cx: &mut Context<Self>) {
        self.settings.app.onboarded = true;
        self.settings.app.last_version = update::CURRENT.to_owned();
        self.persist_settings();
        cx.notify();
    }

    /// Pseudo choisi à l'étape 1 : enregistré, et le partage redémarre avec.
    fn save_onboarding_name(&mut self, cx: &mut Context<Self>) {
        let name = self
            .sharing
            .pseudo_input()
            .read(cx)
            .value()
            .trim()
            .to_owned();
        if name != self.settings.network.pseudo {
            self.settings.network.pseudo = name;
            self.persist_settings();
            self.start_sharing(cx);
        }
    }

    pub(super) fn onboarding(&self, cx: &mut Context<Self>) -> AnyElement {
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
                        .child(
                            Icon::new(IconName::Check)
                                .size(px(16.0))
                                .color(c.accent.hsla()),
                        ),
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
                let initial = name
                    .chars()
                    .next()
                    .unwrap_or('?')
                    .to_uppercase()
                    .to_string();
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
                let sp = self.spotify.is_connected();
                let yt = self.ytmusic.is_signed_in();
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
                        if yt {
                            t!("ob-connected")
                        } else {
                            t!("ob-yt-sub")
                        },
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
                                            Modal::NewPlaylist {
                                                color: 0,
                                                shared: false,
                                            },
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
                    .child(
                        div()
                            .text_size(px(24.0))
                            .font_weight(FontWeight::BOLD)
                            .child(title),
                    )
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
                            .label(if step >= 2 {
                                t!("ob-finish")
                            } else {
                                t!("ob-continue")
                            })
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

    // ── Nouveautés ────────────────────────────────────────────────────────

    /// Après une mise à jour : les Nouveautés s'ouvrent une fois.
    pub(super) fn maybe_whats_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let app = &self.settings.app;
        if !app.onboarded || app.last_version == update::CURRENT {
            return;
        }
        let first = app.last_version.is_empty();
        self.settings.app.last_version = update::CURRENT.to_owned();
        self.persist_settings();
        if !first {
            self.open_modal(Modal::WhatsNew { slide: 0 }, window, cx);
        }
    }

    pub(super) fn whats_new_dialog(
        &self,
        slide: usize,
        emit: &Emit,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let on = |ev: Event| {
            let emit = emit.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| emit(ev.clone(), window, cx)
        };
        let c = cx.theme().colors.clone();
        let slides = [
            (
                t!("wn-1-title"),
                t!("wn-1-body"),
                [t!("wn-1-a"), t!("wn-1-b"), t!("wn-1-c")],
                IconName::Headphones,
            ),
            (
                t!("wn-2-title"),
                t!("wn-2-body"),
                [t!("wn-2-a"), t!("wn-2-b"), t!("wn-2-c")],
                IconName::Users,
            ),
            (
                t!("wn-3-title"),
                t!("wn-3-body"),
                [t!("wn-3-a"), t!("wn-3-b"), t!("wn-3-c")],
                IconName::Import,
            ),
        ];
        let i = slide.min(slides.len() - 1);
        let last = i == slides.len() - 1;
        let (title, body, points, icon) = slides[i].clone();
        DialogFrame::new("dlg-whats-new")
            .title(t!("wn-eyebrow", version = update::CURRENT))
            .on_close(t!("dialog-close"), on(Event::Close))
            .child(
                div()
                    .h(px(140.0))
                    .rounded(px(14.0))
                    .bg(c.accent.alpha(0.12))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(Icon::new(icon).size(px(48.0)).color(c.accent.hsla())),
            )
            .child(
                div()
                    .text_size(px(22.0))
                    .font_weight(FontWeight::BOLD)
                    .child(title),
            )
            .child(
                div()
                    .text_size(px(14.0))
                    .line_height(relative(1.5))
                    .text_color(c.text_secondary.hsla())
                    .child(body),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .children(points.into_iter().map(|p| {
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .text_size(px(13.0))
                            .child(
                                Icon::new(IconName::Check)
                                    .size(px(14.0))
                                    .color(c.accent.hsla()),
                            )
                            .child(p)
                    })),
            )
            .child(
                div()
                    .flex()
                    .gap(px(6.0))
                    .children((0..slides.len()).map(|k| {
                        div()
                            .id(("wn-dot", k))
                            .h(px(8.0))
                            .w(px(if k == i { 24.0 } else { 8.0 }))
                            .rounded(px(4.0))
                            .bg(if k == i {
                                c.accent.hsla()
                            } else {
                                c.text_primary.alpha(0.2)
                            })
                            .cursor_pointer()
                            .on_click(on(Event::Pick(k)))
                    })),
            )
            .when(i > 0, |d| {
                d.footer(
                    Button::new("wn-prev")
                        .label(t!("wn-prev"))
                        .variant(ButtonVariant::Secondary)
                        .on_click(on(Event::Pick(i - 1))),
                )
            })
            .footer(
                Button::new("wn-next")
                    .label(if last { t!("wn-go") } else { t!("wn-next") })
                    .on_click(on(if last {
                        Event::Close
                    } else {
                        Event::Pick(i + 1)
                    })),
            )
            .into_any_element()
    }

    // ── Palette de commandes ──────────────────────────────────────────────

    pub(super) fn palette_items(&self, cx: &App) -> Vec<PaletteItem> {
        let q = norm(self.inputs.palette.read(cx).value().as_ref());
        let ctrl = if cfg!(target_os = "macos") {
            "⌘"
        } else {
            "Ctrl"
        };
        let light = cx.theme().kind == mixtape_theme::ThemeKind::Light;
        let mut out = vec![
            PaletteItem {
                group: 0,
                icon: IconName::Plus,
                label: t!("palette-new-playlist"),
                sub: String::new(),
                hint: format!("{ctrl} N"),
                action: PaletteAction::NewPlaylist,
            },
            PaletteItem {
                group: 0,
                icon: IconName::Import,
                label: t!("nav-import"),
                sub: String::new(),
                hint: format!("{ctrl} I"),
                action: PaletteAction::Import,
            },
            PaletteItem {
                group: 0,
                icon: IconName::Link,
                label: t!("palette-invite"),
                sub: String::new(),
                hint: String::new(),
                action: PaletteAction::Invite,
            },
            PaletteItem {
                group: 0,
                icon: IconName::Globe,
                label: t!("palette-diagnostics"),
                sub: String::new(),
                hint: String::new(),
                action: PaletteAction::Diagnostics,
            },
            PaletteItem {
                group: 0,
                icon: IconName::Eye,
                label: if light {
                    t!("palette-dark")
                } else {
                    t!("palette-light")
                },
                sub: String::new(),
                hint: String::new(),
                action: PaletteAction::ToggleTheme,
            },
            PaletteItem {
                group: 0,
                icon: IconName::Grid,
                label: t!("palette-shortcuts"),
                sub: String::new(),
                hint: "?".into(),
                action: PaletteAction::Shortcuts,
            },
        ];
        for p in &self.playlists {
            out.push(PaletteItem {
                group: 1,
                icon: IconName::List,
                label: p.title.clone(),
                sub: if p.online > 0 {
                    format!(
                        "{} · {}",
                        t!("friend-tracks", count = p.track_count),
                        t!("lib-online", count = p.online)
                    )
                } else {
                    t!("friend-tracks", count = p.track_count)
                },
                hint: t!("palette-kind-playlist"),
                action: PaletteAction::Playlist(p.id),
            });
        }
        if !q.is_empty() {
            let mut seen = std::collections::HashSet::new();
            for r in self.catalog.values() {
                if seen.len() >= 6 {
                    break;
                }
                if (norm(&r.title).contains(&q) || norm(&r.artist).contains(&q))
                    && seen.insert(r.id.clone())
                {
                    out.push(PaletteItem {
                        group: 2,
                        icon: IconName::Album,
                        label: r.title.clone(),
                        sub: r.artist.clone(),
                        hint: t!("palette-kind-track"),
                        action: PaletteAction::Track(r.track_ref()),
                    });
                }
            }
        }
        for f in &self.social.friends {
            out.push(PaletteItem {
                group: 3,
                icon: IconName::User,
                label: super::widgets::person(f.pseudo.as_deref(), &f.user),
                sub: if f.online() {
                    t!("net-online")
                } else {
                    t!("net-offline")
                },
                hint: t!("palette-kind-friend"),
                action: PaletteAction::Friend(f.user),
            });
        }
        let mut items: Vec<PaletteItem> = out
            .into_iter()
            .filter(|it| q.is_empty() || norm(&format!("{} {}", it.label, it.sub)).contains(&q))
            .collect();
        if q.is_empty() {
            // Sans recherche : les commandes et les quatre premières playlists.
            let mut playlists = 0;
            items.retain(|it| match it.group {
                0 => true,
                1 => {
                    playlists += 1;
                    playlists <= 4
                }
                _ => false,
            });
        }
        items.sort_by_key(|it| it.group);
        items
    }

    pub(super) fn run_palette(
        &mut self,
        action: PaletteAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_overlays(window, cx);
        match action {
            PaletteAction::NewPlaylist => self.open_modal(
                Modal::NewPlaylist {
                    color: 0,
                    shared: false,
                },
                window,
                cx,
            ),
            PaletteAction::Import => self.navigate(Screen::Import, cx),
            PaletteAction::Invite => self.invite_shortcut(window, cx),
            PaletteAction::Diagnostics => {
                self.settings_tab = super::settings_page::SettingsTab::Network;
                self.navigate(Screen::Settings, cx);
            }
            PaletteAction::ToggleTheme => {
                let light = cx.theme().kind == mixtape_theme::ThemeKind::Light;
                mixtape_ui::theme::set_choice(
                    ThemeChoice::Fixed(if light { "bobine-dark" } else { "bobine-light" }.into()),
                    cx,
                );
            }
            PaletteAction::Shortcuts => self.open_modal(Modal::Shortcuts, window, cx),
            PaletteAction::Playlist(id) => self.navigate(Screen::Shared(id), cx),
            PaletteAction::Track(t) => self.play_track_ref(&t, cx),
            PaletteAction::Friend(user) => self.navigate(Screen::Friend(user), cx),
        }
        cx.notify();
    }

    pub(super) fn palette_dialog(
        &self,
        selected: usize,
        emit: &Emit,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let c = theme.colors.clone();
        let mono = theme.typography.font_mono.clone();
        let items = self.palette_items(cx);
        let q = self.inputs.palette.read(cx).value().to_string();
        let sel = selected.min(items.len().saturating_sub(1));
        let kbd = |text: String| {
            div()
                .flex()
                .items_center()
                .justify_center()
                .min_w(px(22.0))
                .h(px(22.0))
                .px(px(6.0))
                .rounded(px(5.0))
                .border_1()
                .border_b_2()
                .border_color(c.text_primary.alpha(0.14))
                .bg(c.text_primary.alpha(0.05))
                .font_family(mono.clone())
                .text_size(px(11.0))
                .text_color(c.text_secondary.hsla())
                .child(text)
        };
        let groups = [
            t!("palette-commands"),
            t!("palette-playlists"),
            t!("palette-tracks"),
            t!("palette-friends"),
        ];
        let mut list = div()
            .id("palette-list")
            .flex()
            .flex_col()
            .max_h(px(400.0))
            .overflow_y_scroll()
            .p(px(8.0));
        let mut last_group = None;
        for (i, it) in items.iter().enumerate() {
            if last_group != Some(it.group) {
                list = list.child(
                    div()
                        .px(px(10.0))
                        .pt(px(10.0))
                        .pb(px(6.0))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c.text_secondary.hsla())
                        .child(groups[it.group as usize].to_uppercase()),
                );
                last_group = Some(it.group);
            }
            let on = i == sel;
            let emit = emit.clone();
            list = list.child(
                div()
                    .id(("palette-item", i))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .h(px(44.0))
                    .px(px(10.0))
                    .rounded(px(10.0))
                    .cursor_pointer()
                    .when(on, |d| {
                        d.bg(c.accent.alpha(0.1))
                            .border_1()
                            .border_color(c.accent.alpha(0.25))
                    })
                    .on_click(move |_, window, cx| emit(Event::Pick(i), window, cx))
                    .child(
                        div()
                            .size(px(28.0))
                            .rounded(px(8.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(if on {
                                c.accent.alpha(0.16)
                            } else {
                                c.text_primary.alpha(0.06)
                            })
                            .child(Icon::new(it.icon).size(px(16.0)).color(if on {
                                c.accent.hsla()
                            } else {
                                c.text_secondary.hsla()
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(it.label.clone()),
                            )
                            .when(!it.sub.is_empty(), |d| {
                                d.child(
                                    div()
                                        .truncate()
                                        .text_size(px(12.0))
                                        .text_color(c.text_secondary.hsla())
                                        .child(it.sub.clone()),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(it.hint.clone()),
                    )
                    .when(on, |d| d.child(kbd(t!("key-enter")))),
            );
        }
        if items.is_empty() {
            list = list.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.0))
                    .py(px(40.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t!("palette-none", query = q.clone())),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(t!("palette-none-body")),
                    ),
            );
        }
        let ctrl = if cfg!(target_os = "macos") {
            "⌘"
        } else {
            "Ctrl"
        };
        div()
            .w(px(640.0))
            .rounded(px(16.0))
            .bg(c.surface_raised.alpha(0.96))
            .border_1()
            .border_color(c.text_primary.alpha(0.1))
            .shadow_lg()
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .h(px(56.0))
                    .px(px(18.0))
                    .border_b_1()
                    .border_color(c.text_primary.alpha(0.07))
                    .child(
                        div()
                            .flex_1()
                            .child(TextField::new(&self.inputs.palette).icon(IconName::Search)),
                    )
                    .child(kbd(t!("key-escape"))),
            )
            .child(list)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.0))
                    .h(px(40.0))
                    .px(px(18.0))
                    .border_t_1()
                    .border_color(c.text_primary.alpha(0.07))
                    .text_size(px(11.0))
                    .text_color(c.text_secondary.hsla())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(kbd("↑".into()))
                            .child(kbd("↓".into()))
                            .child(t!("palette-navigate")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(kbd(t!("key-enter")))
                            .child(t!("palette-open")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .ml_auto()
                            .child(kbd(ctrl.into()))
                            .child(kbd("K".into()))
                            .child(t!("palette-close")),
                    ),
            )
            .into_any_element()
    }

    // ── Raccourcis ────────────────────────────────────────────────────────

    pub(super) fn shortcuts_dialog(&self, emit: &Emit, cx: &mut Context<Self>) -> AnyElement {
        let on = |ev: Event| {
            let emit = emit.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| emit(ev.clone(), window, cx)
        };
        let theme = cx.theme();
        let c = theme.colors.clone();
        let mono = theme.typography.font_mono.clone();
        let q = norm(self.inputs.palette.read(cx).value().as_ref());
        let groups = shortcut_table();
        DialogFrame::new("dlg-shortcuts")
            .title(t!("keys-title"))
            .subtitle(t!("keys-subtitle"))
            .width(860.0)
            .on_close(t!("dialog-close"), on(Event::Close))
            .child(TextField::new(&self.inputs.palette).icon(IconName::Search))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(20.0))
                    .children(groups.into_iter().map(|(name, rows)| {
                        let rows: Vec<_> = rows
                            .into_iter()
                            .filter(|(a, k)| {
                                q.is_empty() || norm(a).contains(&q) || norm(k).contains(&q)
                            })
                            .collect();
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .w(px(390.0))
                            .when(!rows.is_empty(), |d| {
                                d.child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(c.text_secondary.hsla())
                                        .child(name.to_uppercase()),
                                )
                            })
                            .children(rows.into_iter().map(|(action, keys)| {
                                div()
                                    .flex()
                                    .justify_between()
                                    .items_center()
                                    .h(px(32.0))
                                    .text_size(px(13.0))
                                    .child(action)
                                    .child(div().flex().gap(px(4.0)).children(keys.split(' ').map(
                                        |k| {
                                            div()
                                                .min_w(px(22.0))
                                                .h(px(22.0))
                                                .px(px(6.0))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .rounded(px(5.0))
                                                .border_1()
                                                .border_b_2()
                                                .border_color(c.text_primary.alpha(0.14))
                                                .bg(c.text_primary.alpha(0.05))
                                                .font_family(mono.clone())
                                                .text_size(px(11.0))
                                                .child(k.to_owned())
                                        },
                                    )))
                            }))
                    })),
            )
            .into_any_element()
    }

    fn invite_shortcut(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = self
            .open_playlist_index()
            .and_then(|i| self.playlists.get(i))
            .filter(|p| p.owner())
            .or_else(|| self.playlists.iter().find(|p| p.owner()))
            .map(|p| p.id);
        match target {
            Some(id) => self.open_share_link(id, window, cx),
            None => self.open_modal(
                Modal::NewPlaylist {
                    color: 0,
                    shared: true,
                },
                window,
                cx,
            ),
        }
    }

    /// Annule ma dernière modification annulable de la playlist ouverte.
    fn undo_last(&mut self, cx: &mut Context<Self>) {
        let Screen::Shared(id) = self.screen else {
            return;
        };
        let Some(s) = self.sharing.service_handle() else {
            return;
        };
        let me = s.node().identity().user();
        if let Some(a) = s
            .node()
            .activity(&id)
            .into_iter()
            .find(|a| a.author == me && a.undo.is_some())
        {
            let _ = s.node().undo(&id, &a.id);
            self.refresh_sharing();
            cx.notify();
        }
    }

    /// Un champ de texte a le focus : les touches simples lui reviennent.
    fn typing(&self, window: &Window, cx: &App) -> bool {
        window.focused(cx).is_some_and(|f| f != self.overlay_focus)
    }

    /// Raccourcis globaux. Renvoie `true` si la touche est prise.
    pub(super) fn shortcut(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let k = &ev.keystroke;
        let m = k.modifiers;
        let ctrl = m.control || m.platform;
        let key = k.key.as_str();
        if self.modal.is_some() || self.menu.is_some() {
            return false;
        }
        // Avec Ctrl : toujours, même dans un champ.
        if ctrl {
            match (key, m.shift) {
                ("l", true) => self.navigate(Screen::Listen, cx),
                ("right", _) => self.next(cx),
                ("left", _) => self.previous(cx),
                ("f", _) => self.open_search(window, cx),
                (",", _) => self.navigate(Screen::Settings, cx),
                ("n", _) => self.open_modal(
                    Modal::NewPlaylist {
                        color: 0,
                        shared: false,
                    },
                    window,
                    cx,
                ),
                ("i", _) => self.invite_shortcut(window, cx),
                ("z", _) => self.undo_last(cx),
                ("m", _) => self.toggle_mini_player(cx),
                ("b", _) => {
                    self.sidebar_collapsed = !self.sidebar_collapsed;
                    cx.notify();
                }
                ("a", _)
                    if matches!(self.screen, Screen::Shared(_)) && !self.typing(window, cx) =>
                {
                    self.selected_rows = (0..self.playlist_rows.len()).collect();
                    cx.notify();
                }
                _ => return false,
            }
            return true;
        }
        if m.alt {
            match key {
                "left" => {
                    if let Some(prev) = self.polish.history.pop() {
                        self.navigate_no_history(prev, cx);
                    }
                }
                "up" | "down" if !self.selected_rows.is_empty() => {
                    let mut rows: Vec<usize> = self.selected_rows.iter().copied().collect();
                    rows.sort_unstable();
                    let up = key == "up";
                    let len = self.playlist_rows.len();
                    if (up && rows.first() == Some(&0))
                        || (!up && rows.last().map(|r| r + 1) >= Some(len))
                    {
                        return true;
                    }
                    if !up {
                        rows.reverse();
                    }
                    for r in &rows {
                        self.move_row(*r, if up { r - 1 } else { r + 1 }, cx);
                    }
                    self.selected_rows = rows
                        .iter()
                        .map(|r| if up { r - 1 } else { r + 1 })
                        .collect();
                }
                _ => return false,
            }
            return true;
        }
        if key == "f11" {
            window.toggle_fullscreen();
            return true;
        }
        if self.typing(window, cx) {
            return false;
        }
        // Séquences G H, G L, G Q.
        if let Some(at) = self.polish.pending_g.take()
            && at.elapsed() < Duration::from_millis(1200)
        {
            match key {
                "h" => self.navigate(Screen::Home, cx),
                "l" => self.navigate(Screen::Library, cx),
                "q" => self.navigate(Screen::Queue, cx),
                _ => return false,
            }
            return true;
        }
        let position = self.status.as_ref().map(|s| s.position).unwrap_or_default();
        match key {
            "space" => self.toggle_play(cx),
            "right" => self.seek_to(position + Duration::from_secs(5), cx),
            "left" => self.seek_to(position.saturating_sub(Duration::from_secs(5)), cx),
            "up" => self.set_volume((self.volume + 0.05).min(1.0), cx),
            "down" => self.set_volume((self.volume - 0.05).max(0.0), cx),
            "s" => self.toggle_shuffle(cx),
            "r" => self.cycle_repeat(cx),
            "l" => {
                if self.full_player.is_some() {
                    self.full_player = None;
                    cx.notify();
                } else {
                    self.open_full_player(FullTab::Lyrics, cx);
                }
            }
            "g" => self.polish.pending_g = Some(std::time::Instant::now()),
            "?" | "/" if key == "?" || m.shift => self.open_modal(Modal::Shortcuts, window, cx),
            "a" => {
                let target = if self.selected_rows.is_empty() {
                    None
                } else {
                    Some(super::overlay::MenuTarget::Selection)
                };
                let tracks = match target {
                    Some(t) => self.target_tracks(t),
                    None => self
                        .queue
                        .current()
                        .and_then(|t| self.enrich(t))
                        .into_iter()
                        .collect(),
                };
                if tracks.is_empty() {
                    return false;
                }
                let label = if tracks.len() == 1 {
                    tracks[0].title.clone().unwrap_or_default()
                } else {
                    t!("menu-selected", count = tracks.len())
                };
                self.add_to_playlist_dialog(label, tracks, window, cx);
            }
            "delete" | "backspace" if !self.selected_rows.is_empty() => {
                let rows: Vec<usize> = self.selected_rows.iter().copied().collect();
                self.remove_rows(rows, cx);
                self.selected_rows.clear();
            }
            _ => return false,
        }
        true
    }
}
