//! Polish (milestone 11): first-run onboarding, What's new, update states, the
//! command palette and keyboard shortcuts.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use mixtape_core::{ProviderId, TrackRef};
use mixtape_p2p::{PlaylistId, PublicKey};
use mixtape_theme::ThemeChoice;
use mixtape_ui::components::{
    Banner, Button, ButtonSize, ButtonVariant, DialogFrame, Icon, Logo, TextField, Tone,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla, icons};

use crate::dialogs::{Emit, Event};
use crate::fullscreen::FullTab;
use crate::shell::overlay::Modal;
use crate::shell::{AppShell, Screen};
use crate::update::{self, Progress, Release};

mod onboarding;
mod palette;
mod shortcuts;
mod updates;

pub fn color_u32(rgb: u32) -> mixtape_theme::Color {
    mixtape_theme::Color::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// Colors offered for the user's avatar (mockup "Welcome · step 1").
pub const AVATAR_COLORS: [u32; 6] = [0xF0A23B, 0xE77B6B, 0x8FB8A8, 0xB9A6E0, 0x9DB7D9, 0xE8C25A];

#[derive(Debug, Clone, Default)]
pub enum UpdateState {
    #[default]
    Idle,
    Available(Release),
    Downloading(Release, Arc<Progress>, std::time::Instant),
    Ready(Release, std::path::PathBuf),
    Failed(String),
}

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
    /// Onboarding step (0 to 2).
    pub onboarding_step: usize,
    /// G was pressed: the next key picks the screen (G H, G L, G Q).
    pending_g: Option<std::time::Instant>,
    /// Visited screens, for Alt ←.
    pub history: Vec<Screen>,
}

fn norm(s: &str) -> String {
    mixtape_provider::matching::normalize(s)
}

/// Shortcut table: (group, action, keys).
fn shortcut_table() -> Vec<(String, Vec<(String, String)>)> {
    let ctrl = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl" };
    let alt = if cfg!(target_os = "macos") { "⌥" } else { "Alt" };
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
    /// After an update: What's new opens once.
    pub(in crate::shell) fn maybe_whats_new(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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

    pub(in crate::shell) fn whats_new_dialog(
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
            .child(div().text_size(px(22.0)).font_weight(FontWeight::BOLD).child(title))
            .child(
                div()
                    .text_size(px(14.0))
                    .line_height(relative(1.5))
                    .text_color(c.text_secondary.hsla())
                    .child(body),
            )
            .child(div().flex().flex_col().gap(px(8.0)).children(points.into_iter().map(|p| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .text_size(px(13.0))
                    .child(Icon::new(IconName::Check).size(px(14.0)).color(c.accent.hsla()))
                    .child(p)
            })))
            .child(div().flex().gap(px(6.0)).children((0..slides.len()).map(|k| {
                div()
                    .id(("wn-dot", k))
                    .h(px(8.0))
                    .w(px(if k == i { 24.0 } else { 8.0 }))
                    .rounded(px(4.0))
                    .bg(if k == i { c.accent.hsla() } else { c.text_primary.alpha(0.2) })
                    .cursor_pointer()
                    .on_click(on(Event::Pick(k)))
            })))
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
                    .on_click(on(if last { Event::Close } else { Event::Pick(i + 1) })),
            )
            .into_any_element()
    }
}
