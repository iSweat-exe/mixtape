use std::fmt;
use std::sync::Arc;

use gpui::prelude::FluentBuilder;
use gpui::*;
use mixtape_motion::{
    Interact, dur, fade, interact, lerp_color, out_back, ripple_click, ripple_clicks, ripple_ring,
};

use crate::assets::IconName;
use crate::components::inputs::icon_button::TooltipText;
use crate::{ActiveTheme, ToHsla};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Bouton rond lecture / pause : l'icône se transforme (les deux glyphes se
/// fondent, le nouveau arrive en rebondissant), le fond s'éclaircit au survol, le
/// bouton s'enfonce à l'appui et une ondulation part au clic.
#[derive(IntoElement)]
pub struct PlayToggle {
    id: ElementId,
    size: f32,
    playing: bool,
    enabled: bool,
    label: SharedString,
    glow: Option<Hsla>,
    on_click: Option<ClickHandler>,
}

impl fmt::Debug for PlayToggle {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.debug_struct("PlayToggle").field("id", &self.id).field("playing", &self.playing).finish()
    }
}

impl PlayToggle {
    pub fn new(
        id: impl Into<ElementId>,
        size: f32,
        playing: bool,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            size,
            playing,
            enabled: true,
            label: label.into(),
            glow: None,
            on_click: None,
        }
    }

    pub fn enabled(
        mut self,
        enabled: bool,
    ) -> Self {
        self.enabled = enabled;
        self
    }

    /// Halo coloré sous le bouton (lecteur plein écran).
    pub fn glow(
        mut self,
        color: Hsla,
    ) -> Self {
        self.glow = Some(color);
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for PlayToggle {
    fn render(
        self,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let motion = interact(&self.id, window, cx);
        let clicks = self.enabled.then(|| ripple_clicks(&self.id, window, cx));
        let wave = clicks.as_ref().and_then(|n| {
            ripple_ring(
                &self.id,
                *n.read(cx),
                (self.size * 0.9, self.size * 1.6),
                c.accent.alpha(0.8),
                cx,
            )
        });
        let t = fade(
            ElementId::NamedChild(Arc::new(self.id.clone()), "glyph".into()),
            f32::from(u8::from(self.playing)),
            dur::BASE,
            window,
            cx,
        );
        let hover = if self.enabled { motion.hover } else { 0.0 };
        let press = if self.enabled { motion.press } else { 0.0 };
        let bg = lerp_color(c.accent.hsla(), c.accent.mix(mixtape_theme::Color::WHITE, 0.14).hsla(), hover);
        let glyph_size = self.size * 0.41;
        let reduced = cx.reduce_motion();
        // Le glyphe qui arrive grossit en rebondissant ; celui qui part rétrécit.
        let scale_in = |p: f32| if reduced { 1.0 } else { 0.6 + 0.4 * out_back(p) };
        let scale_out = |p: f32| if reduced { 1.0 } else { 1.0 - 0.3 * p };
        let glyph = |name: IconName, opacity: f32, scale: f32| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .opacity(opacity)
                .child(svg().path(name.path()).size(px(glyph_size * scale)).flex_none().text_color(c.on_accent.hsla()))
        };
        let label = self.label;

        let button = div()
            .id(self.id)
            .relative()
            .top(px(press))
            .flex_none()
            .size(px(self.size))
            .rounded_full()
            .bg(bg)
            .when_some(self.glow, |d, color| {
                d.shadow(vec![BoxShadow {
                    color,
                    offset: point(px(0.0), px(8.0)),
                    blur_radius: px(26.0),
                    spread_radius: px(0.0),
                    inset: false,
                }])
            })
            .when(!self.enabled, |d| d.opacity(0.45))
            .when(self.enabled, |d| Interact::attach(&motion, d.cursor_pointer()))
            .tooltip(move |_, cx| cx.new(|_| TooltipText(label.clone())).into())
            .when_some(self.on_click.filter(|_| self.enabled), |d, handler| {
                d.on_click(move |ev, window, cx| {
                    if let Some(n) = &clicks {
                        ripple_click(n, cx);
                    }
                    handler(ev, window, cx);
                })
            })
            .child(glyph(IconName::Play, 1.0 - t, scale_out(t)))
            .child(glyph(IconName::Pause, t, scale_in(t)))
            .children(wave);
        button
    }
}
