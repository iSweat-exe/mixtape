//! Mini-lecteur (maquette « Mini-lecteur et barre de menus ») : une petite
//! fenêtre toujours au premier plan, compacte ou étendue, qui pilote le lecteur
//! de la fenêtre principale.

use mixtape_ui::components::{Cover, Icon, PresenceStack, format_duration};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla};

use super::AppShell;

const WIDTH: f32 = 380.0;
const COMPACT: f32 = 96.0;
const EXTENDED: f32 = 330.0;

pub struct MiniPlayer {
    shell: WeakEntity<AppShell>,
    extended: bool,
    _subscriptions: Vec<Subscription>,
}

impl MiniPlayer {
    fn new(shell: Entity<AppShell>, cx: &mut Context<Self>) -> Self {
        // Redessiné à chaque changement du lecteur principal.
        let sub = cx.observe(&shell, |_, _, cx| cx.notify());
        let mut subs = vec![sub];
        subs.extend(mixtape_ui::observe_design(cx));
        Self {
            shell: shell.downgrade(),
            extended: false,
            _subscriptions: subs,
        }
    }

    fn act(&self, cx: &mut Context<Self>, f: impl FnOnce(&mut AppShell, &mut Context<AppShell>)) {
        if let Some(shell) = self.shell.upgrade() {
            shell.update(cx, f);
        }
    }
}

impl AppShell {
    /// Ouvre ou ferme le mini-lecteur (Ctrl M).
    pub(super) fn toggle_mini_player(&mut self, cx: &mut Context<Self>) {
        if let Some(handle) = self.mini.take() {
            let _ = handle.update(cx, |_, window, _| window.remove_window());
            return;
        }
        let shell = cx.entity();
        let bounds = Bounds::new(point(px(40.0), px(40.0)), size(px(WIDTH), px(COMPACT)));
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            kind: WindowKind::PopUp,
            is_movable: true,
            window_decorations: Some(WindowDecorations::Client),
            ..Default::default()
        };
        match cx.open_window(options, |_, cx| cx.new(|cx| MiniPlayer::new(shell, cx))) {
            Ok(handle) => self.mini = Some(handle),
            Err(e) => self.playback_error = Some(e.to_string()),
        }
        cx.notify();
    }
}

impl Render for MiniPlayer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let c = theme.colors.clone();
        let mono = theme.typography.font_mono.clone();
        let font = theme.typography.font_ui.clone();
        let Some(shell) = self.shell.upgrade() else {
            return div().into_any_element();
        };
        let s = shell.read(cx);
        let now = s.now_playing();
        let playing = s.is_playing();
        let listeners: Vec<_> = s
            .social
            .listen
            .as_ref()
            .map(|v| {
                v.participants
                    .iter()
                    .filter(|p| !p.is_me)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let upcoming: Vec<(String, String, String, mixtape_theme::Color, u64)> = s
            .queue
            .upcoming()
            .take(3)
            .filter_map(|i| s.queue.tracks().get(i))
            .filter_map(|t| s.display(t))
            .map(|d| {
                (
                    d.title.clone(),
                    d.artist.clone(),
                    d.monogram.clone(),
                    d.color,
                    d.duration_ms,
                )
            })
            .collect();
        let extended = self.extended;
        let target = if extended { EXTENDED } else { COMPACT };
        if (f32::from(window.bounds().size.height) - target).abs() > 1.0 {
            window.resize(size(px(WIDTH), px(target)));
        }

        let (title, artist, monogram, color, pos, dur) = match &now {
            Some(n) => (
                n.title.clone(),
                n.artist.clone(),
                n.monogram.clone(),
                n.color,
                n.position_ms,
                n.duration_ms,
            ),
            None => (
                t!("player-nothing"),
                String::new(),
                "♪".into(),
                c.accent,
                0,
                0,
            ),
        };
        let names: Vec<String> = listeners
            .iter()
            .map(|p| super::widgets::person(p.pseudo.as_deref(), &p.user))
            .collect();
        let subtitle = if names.is_empty() {
            artist.clone()
        } else {
            t!(
                "mini-with",
                artist = artist.clone(),
                names = names.join(", ")
            )
        };
        let ratio = if dur > 0 {
            (pos as f32 / dur as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let button = |id: &'static str, icon: IconName, size_px: f32, primary: bool| {
            div()
                .id(id)
                .size(px(size_px))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .rounded_full()
                .cursor_pointer()
                .when(primary, |d| d.bg(c.text_primary.hsla()))
                .when(!primary, |d| d.hover(|s| s.bg(white().opacity(0.06))))
                .child(Icon::new(icon).size(px(size_px * 0.45)).color(if primary {
                    c.surface.hsla()
                } else {
                    c.text_primary.hsla()
                }))
        };
        let top = div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(Cover::new(monogram, color).size(px(52.0)).radius(px(8.0)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.0))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(subtitle),
                    ),
            )
            .child(
                button("mini-prev", IconName::Previous, 32.0, false)
                    .on_click(cx.listener(|this, _, _, cx| this.act(cx, |s, cx| s.previous(cx)))),
            )
            .child(
                button(
                    "mini-play",
                    if playing {
                        IconName::Pause
                    } else {
                        IconName::Play
                    },
                    40.0,
                    true,
                )
                .on_click(cx.listener(|this, _, _, cx| this.act(cx, |s, cx| s.toggle_play(cx)))),
            )
            .child(
                button("mini-next", IconName::Next, 32.0, false)
                    .on_click(cx.listener(|this, _, _, cx| this.act(cx, |s, cx| s.next(cx)))),
            )
            .child(
                button(
                    "mini-expand",
                    if extended {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronUp
                    },
                    28.0,
                    false,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.extended = !this.extended;
                    cx.notify();
                })),
            );
        let progress = div()
            .flex()
            .items_center()
            .gap(px(8.0))
            .font_family(mono)
            .text_size(px(10.0))
            .text_color(c.text_secondary.hsla())
            .child(format_duration(pos))
            .child(
                div()
                    .flex_1()
                    .h(px(3.0))
                    .rounded(px(2.0))
                    .bg(c.text_primary.alpha(0.12))
                    .child(
                        div()
                            .h_full()
                            .rounded(px(2.0))
                            .bg(c.accent.hsla())
                            .w(relative(ratio)),
                    ),
            )
            .child(format_duration(dur));

        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .p(px(12.0))
            .bg(c.surface_raised.hsla())
            .border_1()
            .border_color(c.text_primary.alpha(0.1))
            .rounded(px(14.0))
            .font_family(font)
            .text_color(c.text_primary.hsla())
            // Toute la carte sert de poignée pour déplacer la fenêtre.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
            .child(top)
            .child(progress)
            .when(extended, |d| {
                d.when(!listeners.is_empty(), |d| {
                    let peers = listeners
                        .iter()
                        .map(|p| {
                            let name = super::widgets::person(p.pseudo.as_deref(), &p.user);
                            super::widgets::peer_for(&name, &p.user, Some(true))
                        })
                        .collect::<Vec<_>>();
                    d.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(PresenceStack::new(peers).max(3))
                            .child(t!("mini-listening", count = listeners.len())),
                    )
                })
                .child(
                    div()
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c.text_secondary.hsla())
                        .child(t!("mini-next").to_uppercase()),
                )
                .children(
                    upcoming
                        .into_iter()
                        .map(|(title, artist, mono_text, col, ms)| {
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(Cover::new(mono_text, col).size(px(32.0)).radius(px(6.0)))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .flex_1()
                                        .min_w_0()
                                        .child(div().truncate().text_size(px(13.0)).child(title))
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(11.0))
                                                .text_color(c.text_secondary.hsla())
                                                .child(artist),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .text_color(c.text_secondary.hsla())
                                        .child(format_duration(ms)),
                                )
                        }),
                )
                .child(
                    div()
                        .id("mini-open")
                        .mt_auto()
                        .text_size(px(12.0))
                        .text_color(c.accent.hsla())
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            cx.activate(true);
                            this.act(cx, |s, cx| s.toggle_mini_player(cx));
                        }))
                        .child(t!("mini-open")),
                )
            })
            .into_any_element()
    }
}
