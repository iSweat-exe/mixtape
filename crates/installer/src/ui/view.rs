//! Coque de la fenêtre : barre de titre, barre latérale avec le rail des étapes,
//! zone centrale où les écrans glissent l'un vers l'autre.

use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt, AnyElement, Context, CursorStyle, ElementId, FontWeight, ImageSource,
    KeyDownEvent, MouseButton, SharedString, Window, WindowControlArea, div, img, px, svg,
};

use super::app::Installer;
use super::palette::{self as p, c, ca, mix, veil};
use super::screens::Screen;
use super::widgets::{TitleButton, hover_state, logo};
use mixtape_installer::flow::{Mode, Step, rail_len};
use mixtape_motion::{out_back, out_cubic, out_quint, tween};

/// Largeur de la zone de contenu (fenêtre 760 − barre latérale 220 − marges 2 × 32).
pub const CONTENT_W: f32 = 476.0;

fn eid(name: String) -> ElementId {
    ElementId::Name(SharedString::from(name))
}

impl gpui::Render for Installer {
    fn render(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let titlebar = self.titlebar(window, cx);
        let sidebar = self.sidebar(window, cx);
        let main = self.main_area(window, cx);
        let menu = if self.lang_open { Some(self.language_menu(cx)) } else { None };

        div()
            .id("installer")
            .key_context("Installer")
            .track_focus(&self.focus)
            .on_action(|_: &super::FocusNext, window, cx| window.focus_next(cx))
            .on_action(|_: &super::FocusPrevious, window, cx| window.focus_prev(cx))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                // Un bouton ou le champ du dossier a le focus : ils gèrent leurs touches.
                let free = match window.focused(cx) {
                    None => true,
                    Some(handle) => handle == this.focus,
                };
                if !free {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "enter" => this.on_enter(window, cx),
                    "escape" => this.on_escape(window, cx),
                    _ => {}
                }
            }))
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .bg(c(p::WINDOW))
            .border_1()
            .border_color(veil(0.10))
            .font_family("Inter")
            .text_size(px(13.0))
            .text_color(c(p::TEXT))
            .child(titlebar)
            .child(div().flex().flex_1().min_h_0().child(sidebar).child(main))
            .children(menu)
    }
}

impl Installer {
    // ----- barre de titre ---------------------------------------------------

    fn titlebar(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = window.is_window_active();
        let windows = cfg!(windows);
        let bar = div()
            .id("titlebar")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.0))
            .h(px(40.0))
            .pl(px(14.0))
            .bg(c(p::CHROME))
            .border_b_1()
            .border_color(veil(0.06))
            .window_control_area(WindowControlArea::Drag)
            .opacity(if active { 1.0 } else { 0.75 })
            .child(logo(18.0))
            .child(
                div()
                    .flex_1()
                    .text_size(px(12.0))
                    .text_color(c(p::TEXT_MUTED))
                    .child(self.window_title()),
            )
            .child(self.language_button(window, cx))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .child(
                        TitleButton::new("win-min", "minimize.svg", WindowControlArea::Min)
                            .on_click(|_, window, _| window.minimize_window()),
                    )
                    .child(
                        TitleButton::new("win-close", "window-close.svg", WindowControlArea::Close)
                            .danger()
                            // La croix système suit le même chemin (annuler d'abord).
                            .on_click(
                                cx.listener(|this, _, window, cx| this.close_window(window, cx)),
                            ),
                    ),
            );
        if windows {
            bar.into_any_element()
        } else {
            bar.on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
                .into_any_element()
        }
    }

    fn language_button(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = tween("lang-open", f32::from(self.lang_open), 160, window, cx);
        let (hover_entity, hovered) =
            hover_state(&ElementId::Name("lang-hover".into()), window, cx);
        let glow = tween("lang-glow", f32::from(hovered), 120, window, cx).max(open);
        let fg = mix(c(p::TEXT_MUTED), c(p::TEXT), glow);
        div()
            .id("language")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.0))
            .h(px(28.0))
            .px(px(8.0))
            .mr(px(4.0))
            .rounded(px(6.0))
            .text_size(px(12.0))
            .text_color(fg)
            .bg(ca(p::TEXT, 0.08 * glow))
            .cursor(CursorStyle::PointingHand)
            .occlude()
            .on_hover(move |hovered, _, cx| {
                hover_entity.update(cx, |value, cx| {
                    *value = *hovered;
                    cx.notify();
                });
            })
            .on_click(cx.listener(|this, _, _, cx| this.toggle_language_menu(cx)))
            .child(svg().path("globe.svg").size(px(14.0)).text_color(fg))
            .child(self.texts.language_name())
            .child(svg().path("chevron-down.svg").size(px(12.0)).text_color(fg))
            .into_any_element()
    }

    fn language_menu(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let current = self.texts.id();
        let items = self.languages.iter().enumerate().map(|(i, (id, name))| {
            let id: &'static str = id;
            let selected = id == current;
            div()
                .id(("language-item", i))
                .flex()
                .items_center()
                .h(px(32.0))
                .px(px(10.0))
                .rounded(px(7.0))
                .cursor(CursorStyle::PointingHand)
                .text_color(if selected { c(p::TEXT) } else { c(p::TEXT_SOFT) })
                .font_weight(if selected { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .hover(|s| s.bg(veil(0.06)))
                .on_click(cx.listener(move |this, _, window, cx| this.set_language(id, window, cx)))
                .child(div().flex_1().child(name.clone()))
                .when(selected, |d| {
                    d.child(svg().path("check.svg").size(px(14.0)).text_color(c(p::ACCENT)))
                })
        });
        div()
            .id("language-layer")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            // Un clic ailleurs referme le menu.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.lang_open = false;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .absolute()
                    .top(px(44.0))
                    .right(px(100.0))
                    .w(px(176.0))
                    .p(px(4.0))
                    .rounded(px(10.0))
                    .bg(c(p::CARD))
                    .border_1()
                    .border_color(veil(0.12))
                    .shadow_lg()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .children(items)
                    .with_animation(
                        eid(format!("language-menu-{}", self.lang_toggles)),
                        Animation::new(Duration::from_millis(180)),
                        |el, t| {
                            let t = out_quint(t);
                            el.opacity(t).top(px(44.0 - 8.0 * (1.0 - t)))
                        },
                    ),
            )
            .into_any_element()
    }

    // ----- barre latérale ---------------------------------------------------

    fn sidebar(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let arch = match std::env::consts::ARCH {
            "x86_64" => "x64",
            "aarch64" => "arm64",
            other => other,
        };
        let channel = self.channel();
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(28.0))
            .w(px(220.0))
            .h_full()
            .px(px(20.0))
            .pt(px(28.0))
            .pb(px(20.0))
            .overflow_hidden()
            .bg(c(p::CHROME))
            .border_r_1()
            .border_color(veil(0.06))
            .when_some(self.glow.clone(), |d, glow| {
                d.child(
                    img(ImageSource::Render(glow))
                        .absolute()
                        .top_0()
                        .left_0()
                        .w(px(super::glow::WIDTH as f32))
                        .h(px(super::glow::HEIGHT as f32)),
                )
            })
            .child(
                div()
                    .relative()
                    .text_size(px(22.0))
                    .font_weight(FontWeight::BOLD)
                    .line_height(px(22.0))
                    .child("mixtape"),
            )
            .child(self.rail(window, cx))
            .child(
                div()
                    .relative()
                    .mt_auto()
                    .flex()
                    .flex_col()
                    .gap(px(3.0))
                    .text_size(px(11.0))
                    .text_color(c(p::TEXT_DIM))
                    .child(
                        div()
                            .font_family("JetBrains Mono")
                            .child(format!("v{} · {arch}", self.version)),
                    )
                    .child(self.texts.t(if self.signed {
                        "sidebar-signed"
                    } else {
                        "sidebar-unsigned"
                    }))
                    .when(channel != mixtape_core::version::Channel::Stable, |d| {
                        d.child(
                            div()
                                .text_color(c(p::ACCENT))
                                .child(self.texts.t(&format!("channel-{}", channel.label()))),
                        )
                    }),
            )
            .into_any_element()
    }

    fn rail(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        const ROW: f32 = 34.0;
        const GAP: f32 = 4.0;
        let mode = self.mode;
        let current = self.step.rail_index(mode);
        let failed = self.step == Step::Error;
        let prefix = match mode {
            Mode::Install => "rail-install-",
            Mode::Uninstall => "rail-uninstall-",
        };
        let (from, to) = (self.rail_from as f32, current as f32);
        let error = tween("rail-error", f32::from(failed), 220, window, cx);

        let rows: Vec<AnyElement> = (0..rail_len(mode))
            .map(|i| {
                let done =
                    tween(eid(format!("rail-done-{i}")), f32::from(i < current), 320, window, cx);
                let now =
                    tween(eid(format!("rail-now-{i}")), f32::from(i == current), 260, window, cx);
                let marker = mix(c(p::ACCENT), c(p::DANGER), error);
                let dot_bg = mix(mix(ca(p::ACCENT, 0.0), marker, now), c(p::SUCCESS), done);
                let ring = mix(c(p::OUTLINE), ca(p::OUTLINE, 0.0), now.max(done));
                let label = mix(mix(c(p::TEXT_DIM), c(p::TEXT), now), c(p::TEXT_SOFT), done);
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .h(px(ROW))
                    .px(px(10.0))
                    .text_size(px(13.0))
                    .font_weight(if i == current {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(label)
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(20.0))
                            .rounded_full()
                            .border_1()
                            .border_color(ring)
                            .bg(dot_bg)
                            .text_size(px(11.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(mix(c(p::TEXT_DIM), c(p::CHROME), now.max(done)))
                            .child(if i < current {
                                svg()
                                    .path("check.svg")
                                    .size(px(11.0 * out_back(done).max(0.0)))
                                    .text_color(c(p::CHROME))
                                    .into_any_element()
                            } else {
                                (i + 1).to_string().into_any_element()
                            }),
                    )
                    .child(self.texts.t(&format!("{prefix}{i}")))
                    .into_any_element()
            })
            .collect();

        div()
            .relative()
            .flex()
            .flex_col()
            .gap(px(GAP))
            // Le surlignage glisse d'une étape à l'autre.
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .h(px(ROW))
                    .rounded(px(8.0))
                    .bg(ca(p::ACCENT, 0.10))
                    .top(px(from * (ROW + GAP)))
                    .with_animation(
                        eid(format!("rail-pill-{}", self.nav)),
                        Animation::new(Duration::from_millis(520)),
                        move |el, t| {
                            let at = from + (to - from) * out_quint(t);
                            el.top(px(at * (ROW + GAP)))
                        },
                    ),
            )
            .children(rows)
            .into_any_element()
    }

    // ----- zone centrale ----------------------------------------------------

    fn main_area(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let leaving = self.leaving.map(|step| self.pane(step, false, window, cx));
        let entering = self.pane(self.step, true, window, cx);
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .children(leaving)
            .child(entering)
            .into_any_element()
    }

    /// Un écran. Entrant : ses blocs apparaissent l'un après l'autre. Sortant : il
    /// s'efface en glissant du côté opposé.
    fn pane(
        &mut self,
        step: Step,
        entering: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Screen { top, gap, scroll, footer_border, children, footer } =
            self.screen(step, window, cx);
        let sign = self.direction.sign();
        let nav = self.nav;

        let blocks: Vec<AnyElement> = if entering {
            children
                .into_iter()
                .enumerate()
                .map(|(i, child)| mixtape_motion::rise(child, i, nav, sign, cx))
                .collect()
        } else {
            children
        };
        let body = div()
            .id(eid(format!("body-{step:?}-{entering}")))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .px(px(32.0))
            .pt(px(top))
            .gap(px(gap))
            .when(scroll, |d| d.overflow_y_scroll())
            .children(blocks);
        let footer = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.0))
            .px(px(32.0))
            .pt(px(if footer_border { 16.0 } else { 20.0 }))
            .pb(px(24.0))
            .when(footer_border, |d| d.border_t_1().border_color(veil(0.06)))
            .child(footer);

        let inner = div()
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .child(body)
            .child(footer.when(entering && !window.is_maximized(), |d| d));
        let inner: AnyElement = if entering {
            if cx.reduce_motion() {
                inner.into_any_element()
            } else {
                // Le pied de page et ses boutons n'attendent pas la fin de l'échelonnement.
                inner
                    .with_animation(
                        eid(format!("enter-{nav}")),
                        Animation::new(Duration::from_millis(180)),
                        |el, t| el.opacity(0.4 + 0.6 * out_cubic(t)),
                    )
                    .into_any_element()
            }
        } else {
            inner
                .with_animation(
                    eid(format!("leave-{nav}")),
                    Animation::new(Duration::from_millis(220)),
                    move |el, t| {
                        let t = out_cubic(t);
                        el.opacity(1.0 - t).left(px(-sign * 26.0 * t))
                    },
                )
                .into_any_element()
        };
        div()
            .id(eid(format!("pane-{step:?}-{entering}")))
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            // Rien ne doit atteindre l'écran qui part, ni celui du dessous.
            .occlude()
            .child(inner)
            .into_any_element()
    }
}
