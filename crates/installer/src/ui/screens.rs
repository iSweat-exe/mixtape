//! Les six écrans de la maquette : accueil, options, progression, réussite,
//! erreur, et la confirmation de désinstallation (l'accueil du mode désinstallation).

// Interface déclarative : un écran est un seul arbre d'éléments, long par nature.
#![allow(clippy::too_many_lines)]

use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt, AnyElement, Context, CursorStyle, ElementId, Focusable, FontWeight,
    SharedString, Window, div, linear_color_stop, linear_gradient, px, relative, svg,
};

use super::app::Installer;
use mixtape_motion::{out_back, out_cubic, out_quint, shake, tween};
use super::palette::{self as p, c, ca, mix, veil};
use super::view::CONTENT_W;
use super::widgets::{Button, ButtonKind, Service, badge, checkbox, link, service_icon};
use mixtape_installer::engine::{FailureKind, TaskState};
use mixtape_installer::flow::{Kind, Mode, Step};
use mixtape_installer::paths::Remaining;

/// Ce qu'un écran fournit à la coque : blocs du corps (entrée échelonnée) et pied de page.
pub struct Screen {
    /// Marge au-dessus du premier bloc.
    pub top: f32,
    /// Espace entre les blocs.
    pub gap: f32,
    /// Le corps défile s'il dépasse (écran d'options).
    pub scroll: bool,
    pub footer_border: bool,
    pub children: Vec<AnyElement>,
    pub footer: AnyElement,
}

fn eid(name: String) -> ElementId {
    ElementId::Name(SharedString::from(name))
}

fn title(
    text: impl Into<SharedString>,
    size: f32,
) -> impl IntoElement {
    div()
        .text_size(px(size))
        .font_weight(FontWeight::BOLD)
        .line_height(relative(1.15))
        .child(text.into())
}

fn paragraph(
    text: impl Into<SharedString>,
    size: f32,
    color: gpui::Hsla,
) -> impl IntoElement {
    div()
        .text_size(px(size))
        .line_height(relative(1.55))
        .text_color(color)
        .child(text.into())
}

/// Titre suivi d'un paragraphe (en-tête de chaque écran).
fn heading(
    heading: impl Into<SharedString>,
    size: f32,
    body: impl Into<SharedString>,
    body_size: f32,
    body_color: gpui::Hsla,
    gap: f32,
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(px(gap))
        .child(title(heading, size))
        .child(paragraph(body, body_size, body_color))
        .into_any_element()
}

fn mono(text: impl Into<SharedString>) -> gpui::Div {
    div().font_family("JetBrains Mono").child(text.into())
}

/// Bouton « poussé » à droite du pied de page (tout ce qui le suit l'est aussi).
fn spacer() -> impl IntoElement {
    div().flex_1()
}

impl Installer {
    pub fn screen(
        &mut self,
        step: Step,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Screen {
        match (self.mode, step) {
            (Mode::Install, Step::Welcome) => self.welcome(window, cx),
            (Mode::Uninstall, Step::Welcome | Step::Options) => self.confirm_uninstall(window, cx),
            (Mode::Install, Step::Options) => self.options_screen(window, cx),
            (_, Step::Progress) => self.progress(window, cx),
            (_, Step::Done) => self.done(window, cx),
            (_, Step::Error) => self.error(window, cx),
        }
    }

    fn kind_key(
        &self,
        base: &str,
    ) -> String {
        format!("{base}{}", self.kind.suffix())
    }

    // ----- accueil ----------------------------------------------------------

    fn welcome(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Screen {
        let t = &self.texts;
        let heading_text = t.t(&self.kind_key("welcome-title"));
        let installed = self.installed.as_ref().map_or("", |l| l.version.as_str());
        let body = match self.kind {
            Kind::Fresh => t.t("welcome-body"),
            Kind::Update | Kind::Downgrade => {
                t.tr(&self.kind_key("welcome-body"), &[("from", installed), ("to", &self.version)])
            }
            Kind::Reinstall => t.tr("welcome-body-reinstall", &[("version", &self.version)]),
        };
        let stat = |label: String, value: String| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.0))
                .p(px(12.0))
                .rounded(px(10.0))
                .bg(c(p::CARD))
                .border_1()
                .border_color(veil(0.06))
                .child(div().text_size(px(11.0)).text_color(c(p::TEXT_MUTED)).child(label))
                .child(div().text_size(px(15.0)).font_weight(FontWeight::SEMIBOLD).child(value))
        };
        let stats = div()
            .flex()
            .gap(px(10.0))
            .child(div().flex_1().child(stat(t.t("stat-size"), t.size(self.payload_size))))
            .child(div().flex_1().child(stat(t.t("stat-duration"), t.t("stat-duration-value"))))
            .child(div().flex_1().child(stat(t.t("stat-updates"), t.t("stat-updates-value"))));
        let facts = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .text_size(px(12.0))
            .text_color(c(p::TEXT_MUTED))
            .child(
                div().flex().gap(px(5.0)).child(t.t("welcome-folder")).child(
                    mono(self.options.dir.display().to_string())
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .text_color(c(p::TEXT_SOFT)),
                ),
            )
            .child(t.t("welcome-shortcuts"));

        let accepted = self.accepted;
        let accept = div()
            .id("accept")
            .flex()
            .items_center()
            .gap(px(10.0))
            .text_size(px(13.0))
            .cursor(CursorStyle::PointingHand)
            .on_click(cx.listener(|this, _, _, cx| {
                this.accepted = !this.accepted;
                cx.notify();
            }))
            .child(checkbox("accept-box", accepted, 16.0, window, cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    // Espace insécable : le point final colle au lien, pas de coupure avant.
                    .child(format!("{}\u{a0}", t.t("accept-before")))
                    .child(link(
                        "license-link",
                        t.t("accept-link"),
                        cx.listener(|this, _, _, cx| this.open_license(cx)),
                    ))
                    .child(t.t("accept-after")),
            )
            .into_any_element();

        let footer = div()
            .flex()
            .flex_1()
            .items_center()
            .gap(px(8.0))
            .child(
                Button::new("customize", t.t("btn-customize"), ButtonKind::Ghost)
                    .icon("sliders.svg")
                    .on_click(cx.listener(|this, _, _, cx| this.go(Step::Options, cx))),
            )
            .child(spacer())
            .child(
                Button::new("cancel", t.t("btn-cancel"), ButtonKind::Outline)
                    .on_click(|_, window, _| window.remove_window()),
            )
            .child(
                Button::new("install", t.t(self.kind.button_key()), ButtonKind::Primary)
                    .enabled(accepted)
                    .on_click(cx.listener(|this, _, _, cx| this.start_run(cx))),
            )
            .into_any_element();

        Screen {
            top: 32.0,
            gap: 18.0,
            scroll: false,
            footer_border: false,
            children: vec![
                heading(heading_text, 26.0, body, 14.0, c(p::TEXT_SOFT), 8.0),
                stats.into_any_element(),
                facts.into_any_element(),
                accept,
            ],
            footer,
        }
    }

    // ----- options ----------------------------------------------------------

    fn options_screen(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Screen {
        let t = &self.texts;
        let issue = self.dir_issue;
        let focused = self.dir_input.read(cx).focus_handle(cx).is_focused(window);
        let border = tween(
            "dir-border",
            if issue.is_some() { 2.0 } else { f32::from(focused) },
            160,
            window,
            cx,
        );
        let border_color = if border > 1.0 {
            mix(c(p::ACCENT), c(p::DANGER), border - 1.0)
        } else {
            mix(c(p::INPUT_BORDER), c(p::ACCENT), border)
        };
        let field = div()
            .flex()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .h(px(38.0))
                    .px(px(12.0))
                    .rounded(px(8.0))
                    .bg(c(p::INPUT))
                    .border_1()
                    .border_color(border_color)
                    .font_family("JetBrains Mono")
                    .text_size(px(12.0))
                    .text_color(c(p::TEXT))
                    .cursor(CursorStyle::IBeam)
                    .child(
                        div().flex_1().min_w_0().child(gpui_kit::base::Input::new(&self.dir_input)),
                    ),
            )
            .child(
                Button::new("browse", t.t("btn-browse"), ButtonKind::Outline)
                    .height(38.0)
                    .on_click(cx.listener(|this, _, window, cx| this.browse(window, cx))),
            );
        let note = match (issue, &self.space) {
            (Some(issue), _) => div()
                .text_size(px(11.0))
                .text_color(c(p::DANGER))
                .child(t.t(&format!("folder-issue-{}", issue.key()))),
            (None, Some((free, volume))) => {
                div().text_size(px(11.0)).text_color(c(p::TEXT_MUTED)).child(t.tr(
                    "options-space",
                    &[
                        ("size", &t.size(self.payload_size)),
                        ("free", &t.size(*free)),
                        ("volume", volume),
                    ],
                ))
            }
            (None, None) => div()
                .text_size(px(11.0))
                .text_color(c(p::TEXT_MUTED))
                .child(t.tr("options-space-unknown", &[("size", &t.size(self.payload_size))])),
        };
        let folder = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t.t("options-folder")),
            )
            .child(field)
            .child(note)
            .into_any_element();

        let o = self.options.clone();
        let rows: [(&'static str, bool, &'static str, &'static str); 4] = [
            ("desktop", o.desktop_shortcut, "opt-desktop", ""),
            ("start", o.start_menu_shortcut, "opt-start", ""),
            ("boot", o.autostart, "opt-boot", "opt-boot-hint"),
            ("protocol", o.protocol, "opt-protocol", "opt-protocol-hint"),
        ];
        let mut system = div().flex().flex_col().gap(px(2.0)).child(
            div()
                .mb(px(6.0))
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(t.t("options-system")),
        );
        for (i, (key, on, label, hint)) in rows.into_iter().enumerate() {
            let hint_text = if hint.is_empty() { String::new() } else { t.t(hint) };
            system = system.child(
                div()
                    .id(("system-option", i))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .min_h(px(30.0))
                    .px(px(8.0))
                    .mx(px(-8.0))
                    .rounded(px(8.0))
                    .cursor(CursorStyle::PointingHand)
                    .hover(|s| s.bg(veil(0.04)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        match key {
                            "desktop" => this.options.desktop_shortcut ^= true,
                            "start" => this.options.start_menu_shortcut ^= true,
                            "boot" => this.options.autostart ^= true,
                            _ => this.options.protocol ^= true,
                        }
                        cx.notify();
                    }))
                    .child(checkbox(eid(format!("opt-box-{key}")), on, 16.0, window, cx))
                    .child(div().flex_1().text_size(px(13.0)).child(t.t(label)))
                    .child(div().text_size(px(11.0)).text_color(c(p::TEXT_MUTED)).child(hint_text)),
            );
        }

        let services: [(Service, &'static str, &'static str, &'static str, bool); 3] = [
            (Service::Spotify, "spotify", "Spotify", "svc-spotify-hint", o.services.spotify),
            (
                Service::YouTubeMusic,
                "ytmusic",
                "YouTube Music",
                "svc-ytmusic-hint",
                o.services.ytmusic,
            ),
            (
                Service::SoundCloud,
                "soundcloud",
                "SoundCloud",
                "svc-soundcloud-hint",
                o.services.soundcloud,
            ),
        ];
        let mut cards = div().flex().gap(px(8.0));
        for (service, key, name, hint, on) in services {
            let amount = tween(eid(format!("service-{key}")), f32::from(on), 200, window, cx);
            cards = cards.child(
                div()
                    .id(eid(format!("service-card-{key}")))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(6.0))
                    .p(px(10.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(mix(c(p::INPUT_BORDER), ca(p::ACCENT, 0.45), amount))
                    .bg(ca(p::ACCENT, 0.06 * amount))
                    .cursor(CursorStyle::PointingHand)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let s = &mut this.options.services;
                        match key {
                            "spotify" => s.spotify ^= true,
                            "ytmusic" => s.ytmusic ^= true,
                            _ => s.soundcloud ^= true,
                        }
                        cx.notify();
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(checkbox(eid(format!("svc-box-{key}")), on, 14.0, window, cx))
                            .child(service_icon(service))
                            .child(
                                div()
                                    .text_size(px(12.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(name),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .line_height(relative(1.4))
                            .text_color(c(p::TEXT_MUTED))
                            .child(t.t(hint)),
                    ),
            );
        }
        let services = div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .pb(px(8.0))
            .child(
                div()
                    .mb(px(6.0))
                    .text_size(px(12.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t.t("options-services")),
            )
            .child(cards);

        let footer = div()
            .flex()
            .flex_1()
            .items_center()
            .gap(px(8.0))
            .child(
                Button::new("back", t.t("btn-back"), ButtonKind::Outline)
                    .on_click(cx.listener(|this, _, _, cx| this.go(Step::Welcome, cx))),
            )
            .child(spacer())
            .child(
                Button::new("install", t.t(self.kind.button_key()), ButtonKind::Primary)
                    .enabled(issue.is_none())
                    .on_click(cx.listener(|this, _, _, cx| this.start_run(cx))),
            )
            .into_any_element();

        Screen {
            top: 24.0,
            gap: 12.0,
            scroll: true,
            footer_border: true,
            children: vec![
                title(t.t("options-title"), 22.0).into_any_element(),
                folder,
                system.into_any_element(),
                services.into_any_element(),
            ],
            footer,
        }
    }

    // ----- progression ------------------------------------------------------

    fn progress(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Screen {
        if self.run.advance_display(Instant::now()) || self.run.active {
            window.request_animation_frame();
        }
        let shown = self.run.shown;
        let active = self.run.active;
        let t = &self.texts;
        let (title_key, task_prefix) = match self.mode {
            Mode::Install => ("progress-title-install", "task-install-"),
            Mode::Uninstall => ("progress-title-uninstall", "task-uninstall-"),
        };

        let fill_w = CONTENT_W * shown;
        let mut fill = div()
            .relative()
            .h(px(8.0))
            .w(px(fill_w))
            .rounded(px(4.0))
            .bg(c(p::ACCENT))
            .overflow_hidden();
        if active && fill_w > 24.0 && !cx.reduce_motion() {
            // Reflet qui parcourt la partie remplie.
            let half = |from: f32, to: f32| {
                div().w(px(28.0)).h_full().bg(linear_gradient(
                    90.0,
                    linear_color_stop(ca(0xFFFFFF, from), 0.0),
                    linear_color_stop(ca(0xFFFFFF, to), 1.0),
                ))
            };
            fill = fill.child(
                div()
                    .absolute()
                    .top_0()
                    .h_full()
                    .flex()
                    .child(half(0.0, 0.30))
                    .child(half(0.30, 0.0))
                    .with_animation(
                        "progress-sheen",
                        Animation::new(Duration::from_millis(1500)).repeat().with_max_fps(30.0),
                        move |el, t| el.left(px(-56.0 + t * (fill_w + 56.0))),
                    ),
            );
        }
        let bar = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .h(px(8.0))
                    .w(px(CONTENT_W))
                    .rounded(px(4.0))
                    .bg(c(p::INPUT_BORDER))
                    .child(fill),
            )
            .child(
                div()
                    .font_family("JetBrains Mono")
                    .flex()
                    .justify_between()
                    .text_size(px(11.0))
                    .text_color(c(p::TEXT_MUTED))
                    .child(format!("{}\u{a0}%", (shown * 100.0).round() as u32))
                    .child(match self.run.remaining() {
                        Some(Remaining::Almost) => t.t("time-almost"),
                        Some(Remaining::Seconds(n)) => {
                            t.tr("time-seconds", &[("n", &n.to_string())])
                        }
                        Some(Remaining::Minutes(n)) => {
                            t.tr("time-minutes", &[("n", &n.to_string())])
                        }
                        None => String::new(),
                    }),
            )
            .into_any_element();

        let mut list = div().flex().flex_col().gap(px(10.0));
        for (i, state) in self.run.tasks.clone().into_iter().enumerate() {
            list = list.child(task_row(i, state, t.t(&format!("{task_prefix}{i}")), window, cx));
        }

        let lines: Vec<String> = self.run.logs.iter().rev().take(6).rev().cloned().collect();
        let details = self.run.details;
        let toggle = div()
            .id("details-toggle")
            .flex()
            .items_center()
            .gap(px(5.0))
            .cursor(CursorStyle::PointingHand)
            .text_size(px(12.0))
            .text_color(c(p::TEXT_MUTED))
            .hover(|s| s.text_color(c(p::TEXT_SOFT)))
            .on_click(cx.listener(|this, _, _, cx| this.toggle_details(cx)))
            .child(
                svg()
                    .path(if details { "chevron-up.svg" } else { "chevron-down.svg" })
                    .size(px(12.0))
                    .flex_none()
                    .text_color(c(p::TEXT_MUTED)),
            )
            .child(t.t(if details { "details-hide" } else { "details-show" }));
        let log = details.then(|| {
            mono(lines.join("\n"))
                .mt(px(8.0))
                .p(px(10.0))
                .rounded(px(8.0))
                .bg(c(p::INPUT))
                .border_1()
                .border_color(c(p::LOG_BORDER))
                .text_size(px(11.0))
                .line_height(relative(1.6))
                .text_color(c(p::TEXT_SOFT))
                .whitespace_nowrap()
                .overflow_hidden()
        });

        let footer = div()
            .flex()
            .flex_1()
            .items_center()
            .gap(px(8.0))
            .when(self.mode == Mode::Install, |d| {
                d.child(
                    Button::new("cancel", t.t("btn-cancel"), ButtonKind::Outline)
                        .enabled(self.can_cancel())
                        .on_click(cx.listener(|this, _, _, cx| this.cancel(cx))),
                )
            })
            .child(spacer())
            .child(Button::new("finish", t.t("btn-finish"), ButtonKind::Primary).enabled(false))
            .into_any_element();

        Screen {
            top: 32.0,
            gap: 18.0,
            scroll: false,
            footer_border: false,
            children: vec![
                heading(
                    t.t(title_key),
                    22.0,
                    t.t("progress-subtitle"),
                    13.0,
                    c(p::TEXT_MUTED),
                    6.0,
                ),
                bar,
                list.into_any_element(),
                div().child(toggle).children(log).into_any_element(),
            ],
            footer,
        }
    }

    // ----- fin --------------------------------------------------------------

    fn done(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Screen {
        let t = &self.texts;
        let install = self.mode == Mode::Install;
        let (heading_text, body) = if install {
            let key =
                if self.kind == Kind::Update { "done-title-update" } else { "done-title-install" };
            (t.t(key), t.t("done-body"))
        } else {
            (
                t.t("done-title-uninstall"),
                t.t(if self.keep_data {
                    "done-body-uninstall-kept"
                } else {
                    "done-body-uninstall"
                }),
            )
        };

        let mut children = vec![
            success_badge(self.nav, cx),
            heading(heading_text, 26.0, body, 14.0, c(p::TEXT_SOFT), 8.0),
        ];
        if install {
            let on = self.launch_after;
            children.push(
                div()
                    .id("launch-row")
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .min_h(px(36.0))
                    .px(px(8.0))
                    .mx(px(-8.0))
                    .rounded(px(8.0))
                    .text_size(px(13.0))
                    .cursor(CursorStyle::PointingHand)
                    .hover(|s| s.bg(veil(0.04)))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.launch_after = !this.launch_after;
                        cx.notify();
                    }))
                    .child(checkbox("launch-box", on, 16.0, window, cx))
                    .child(t.t("done-launch"))
                    .into_any_element(),
            );
        }
        let footer = div()
            .flex()
            .flex_1()
            .items_center()
            .child(spacer())
            .child(
                Button::new("finish", t.t("btn-finish"), ButtonKind::Success)
                    .on_click(cx.listener(|this, _, window, cx| this.finish(window, cx))),
            )
            .into_any_element();
        Screen {
            top: 40.0,
            gap: 18.0,
            scroll: false,
            footer_border: false,
            children,
            footer,
        }
    }

    fn error(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Screen {
        let t = &self.texts;
        let install = self.mode == Mode::Install;
        let (kind, path, code) = match &self.failure {
            Some(f) => (f.kind, f.path.clone(), f.code()),
            None => (FailureKind::Other, String::new(), FailureKind::Other.code()),
        };
        let key = kind.key();
        let detail = div()
            .p(px(10.0))
            .rounded(px(8.0))
            .bg(c(p::DANGER_SURFACE))
            .border_1()
            .border_color(c(p::DANGER_BORDER))
            .font_family("JetBrains Mono")
            .text_size(px(11.0))
            .line_height(relative(1.6))
            .text_color(c(p::DANGER_TEXT))
            .child(div().child(t.tr(&format!("error-detail-{key}"), &[("path", &path)])))
            .child(div().child(t.tr("error-code", &[("code", code)])))
            .into_any_element();

        let nav = self.nav;
        let alert = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(52.0))
            .child(
                div()
                    .relative()
                    .child(badge("alert-circle.svg", c(p::DANGER), px(52.0), 24.0))
                    .with_animation(
                        eid(format!("shake-{nav}")),
                        Animation::new(Duration::from_millis(520)),
                        |el, t| el.left(px(shake(t))),
                    ),
            )
            .into_any_element();

        let copy_label = t.t(if self.copied { "btn-copied" } else { "btn-copy-report" });
        let footer = div()
            .flex()
            .flex_1()
            .items_center()
            .gap(px(8.0))
            .child(
                Button::new("copy", copy_label, ButtonKind::Ghost)
                    .icon("copy.svg")
                    .on_click(cx.listener(|this, _, _, cx| this.copy_report(cx))),
            )
            .child(spacer())
            .when(install && kind.folder_related(), |d| {
                d.child(
                    Button::new("change-folder", t.t("btn-change-folder"), ButtonKind::Outline)
                        .on_click(cx.listener(|this, _, _, cx| this.go(Step::Options, cx))),
                )
            })
            .child(
                Button::new("retry", t.t("btn-retry"), ButtonKind::Primary)
                    .on_click(cx.listener(|this, _, _, cx| this.retry(cx))),
            )
            .into_any_element();

        Screen {
            top: 40.0,
            gap: 16.0,
            scroll: false,
            footer_border: false,
            children: vec![
                alert,
                heading(
                    t.t(if install { "error-title-install" } else { "error-title-uninstall" }),
                    22.0,
                    t.t(&format!("error-message-{key}")),
                    14.0,
                    c(p::TEXT_SOFT),
                    8.0,
                ),
                detail,
            ],
            footer,
        }
    }

    // ----- désinstallation --------------------------------------------------

    fn confirm_uninstall(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Screen {
        let t = &self.texts;
        let keep = self.keep_data;
        let amount = tween("keep-card", f32::from(keep), 200, window, cx);
        let drop_amount = tween("drop-alert", f32::from(!keep), 220, window, cx);
        let card = div()
            .id("keep-card")
            .flex()
            .gap(px(10.0))
            .p(px(12.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(mix(c(p::DANGER_BORDER), ca(p::ACCENT, 0.45), amount))
            .bg(ca(p::ACCENT, 0.06 * amount))
            .cursor(CursorStyle::PointingHand)
            .on_click(cx.listener(|this, _, _, cx| {
                this.keep_data = !this.keep_data;
                cx.notify();
            }))
            .child(div().mt(px(2.0)).child(checkbox("keep-box", keep, 16.0, window, cx)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t.t("keep-title")),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .line_height(relative(1.45))
                            .text_color(c(p::TEXT_MUTED))
                            .child(t.t("keep-body")),
                    ),
            )
            .into_any_element();

        let mut children = vec![
            heading(
                t.t("uninstall-title"),
                22.0,
                t.t("uninstall-body"),
                14.0,
                c(p::TEXT_SOFT),
                8.0,
            ),
            card,
        ];
        if drop_amount > 0.01 {
            children.push(
                div()
                    .relative()
                    .top(px((1.0 - out_cubic(drop_amount)) * -6.0))
                    .opacity(drop_amount.clamp(0.0, 1.0))
                    .child(
                        div()
                            .flex()
                            .gap(px(10.0))
                            .p(px(10.0))
                            .rounded(px(8.0))
                            .bg(c(p::DANGER_SURFACE))
                            .border_1()
                            .border_color(c(p::DANGER_BORDER))
                            .text_size(px(12.0))
                            .line_height(relative(1.5))
                            .text_color(c(p::DANGER_TEXT))
                            .child(
                                svg()
                                    .path("alert-circle.svg")
                                    .size(px(16.0))
                                    .flex_none()
                                    .mt(px(1.0))
                                    .text_color(c(p::DANGER)),
                            )
                            .child(div().flex_1().min_w_0().child(t.t("keep-warning"))),
                    )
                    .into_any_element(),
            );
        }
        let footer = div()
            .flex()
            .flex_1()
            .items_center()
            .gap(px(8.0))
            .child(spacer())
            .child(
                Button::new("cancel", t.t("btn-cancel"), ButtonKind::Outline)
                    .on_click(|_, window, _| window.remove_window()),
            )
            .child(
                Button::new("uninstall", t.t("btn-uninstall"), ButtonKind::Danger)
                    .on_click(cx.listener(|this, _, _, cx| this.start_run(cx))),
            )
            .into_any_element();
        Screen {
            top: 32.0,
            gap: 16.0,
            scroll: false,
            footer_border: false,
            children,
            footer,
        }
    }
}

/// Une ligne de la liste des tâches : pastille (vide, active qui pulse, cochée) et libellé.
fn task_row(
    index: usize,
    state: TaskState,
    label: String,
    window: &mut Window,
    cx: &mut Context<Installer>,
) -> AnyElement {
    let done = tween(
        eid(format!("task-done-{index}")),
        f32::from(state == TaskState::Done),
        320,
        window,
        cx,
    );
    let started = tween(
        eid(format!("task-started-{index}")),
        f32::from(state != TaskState::Todo),
        260,
        window,
        cx,
    );
    let active = state == TaskState::Active;
    let ring = mix(mix(c(p::OUTLINE), c(p::ACCENT), started), ca(p::SUCCESS, 0.0), done);
    let mut dot = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(18.0))
        .rounded_full()
        .bg(ca(p::SUCCESS, done))
        .border_1()
        .border_color(ring);
    if active {
        dot = dot.child(
            div().size(px(6.0)).rounded_full().bg(c(p::ACCENT)).with_animation(
                "task-pulse",
                Animation::new(Duration::from_millis(1100))
                    .repeat()
                    .with_easing(gpui::pulsating_between(0.35, 1.0))
                    .with_max_fps(30.0),
                |el, v| el.opacity(v),
            ),
        );
    }
    div()
        .flex()
        .items_center()
        .gap(px(10.0))
        .text_size(px(13.0))
        .text_color(mix(c(p::TEXT_DIM), c(p::TEXT), started))
        .child(
            dot.child(
                svg()
                    .path("check.svg")
                    .size(px(10.0 * out_back(done).max(0.0)))
                    .text_color(c(p::ON_SUCCESS)),
            ),
        )
        .child(label)
        .into_any_element()
}

/// Pastille de réussite : surgit avec un rebond, et une onde s'en échappe.
fn success_badge(
    nav: u64,
    cx: &Context<Installer>,
) -> AnyElement {
    let motion = !cx.reduce_motion();
    let core = badge("check.svg", c(p::SUCCESS), px(52.0), 26.0);
    let core = if motion {
        div()
            .relative()
            .child(core)
            .with_animation(
                eid(format!("pop-{nav}")),
                Animation::new(Duration::from_millis(620)),
                |el, t| {
                    let s = out_back(mixtape_motion::staggered(t, 80.0, 540.0));
                    el.opacity(out_quint(mixtape_motion::staggered(t, 80.0, 200.0)))
                        .top(px((1.0 - s.min(1.0)) * 14.0))
                },
            )
            .into_any_element()
    } else {
        core.into_any_element()
    };
    let ripple = motion.then(|| {
        div()
            .absolute()
            .size(px(52.0))
            .rounded(px(14.0))
            .border_2()
            .border_color(c(p::SUCCESS))
            .opacity(0.0)
            .with_animation(
                eid(format!("ripple-{nav}")),
                Animation::new(Duration::from_millis(1100)),
                |el, t| {
                    let grow = out_cubic(mixtape_motion::staggered(t, 250.0, 850.0));
                    let size = 52.0 + 44.0 * grow;
                    el.size(px(size))
                        .left(px((52.0 - size) / 2.0))
                        .top(px((52.0 - size) / 2.0))
                        .rounded(px(14.0 + 20.0 * grow))
                        .opacity(if grow <= 0.0 { 0.0 } else { 0.55 * (1.0 - grow) })
                },
            )
    });
    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(52.0))
        .children(ripple)
        .child(core)
        .into_any_element()
}
