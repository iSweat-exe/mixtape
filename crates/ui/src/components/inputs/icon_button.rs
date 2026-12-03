use std::fmt;

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::assets::IconName;
use crate::components::Icon;
use crate::components::focus::{focus_state, ring};
use crate::{ActiveTheme, ToHsla};
use mixtape_motion::{Interact, interact, lerp_color, ripple_click, ripple_clicks, ripple_ring};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Bouton icône sans fond (barre de lecture, en-têtes). Le libellé sert d'info-bulle
/// et de nom accessible : il est obligatoire.
#[derive(IntoElement)]
pub struct IconButton {
    id: ElementId,
    icon: IconName,
    label: SharedString,
    size: Pixels,
    icon_size: Pixels,
    color: Option<Hsla>,
    active: bool,
    round: bool,
    ripple: bool,
    disabled: bool,
    on_click: Option<ClickHandler>,
}

impl fmt::Debug for IconButton {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.debug_struct("IconButton")
            .field("id", &self.id)
            .field("icon", &self.icon)
            .finish_non_exhaustive()
    }
}

impl IconButton {
    pub fn new(
        id: impl Into<ElementId>,
        icon: IconName,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            icon,
            label: label.into(),
            size: px(36.0),
            icon_size: px(18.0),
            color: None,
            active: false,
            round: false,
            ripple: false,
            disabled: false,
            on_click: None,
        }
    }

    pub fn size(
        mut self,
        size: Pixels,
        icon_size: Pixels,
    ) -> Self {
        self.size = size;
        self.icon_size = icon_size;
        self
    }

    pub fn color(
        mut self,
        color: Hsla,
    ) -> Self {
        self.color = Some(color);
        self
    }

    /// État activé (aléatoire, répétition…) : icône en accent.
    pub fn active(
        mut self,
        active: bool,
    ) -> Self {
        self.active = active;
        self
    }

    /// Action indisponible : grisée, sans survol ni clic.
    pub fn disabled(
        mut self,
        disabled: bool,
    ) -> Self {
        self.disabled = disabled;
        self
    }

    /// Une ondulation part du bouton à chaque clic (J'aime, lecture…).
    pub fn ripple(mut self) -> Self {
        self.ripple = true;
        self
    }

    pub fn round(mut self) -> Self {
        self.round = true;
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

impl RenderOnce for IconButton {
    fn render(
        self,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let (focus, focused) = focus_state(&self.id, window, cx);
        let motion = interact(&self.id, window, cx);
        let clicks = (self.ripple && !self.disabled).then(|| ripple_clicks(&self.id, window, cx));
        let wave = clicks.as_ref().and_then(|c| {
            let size = f32::from(self.size);
            ripple_ring(
                &self.id,
                *c.read(cx),
                (size * 0.7, size * 1.4),
                theme.colors.accent.alpha(0.8),
                cx,
            )
        });
        let radius = if self.round { self.size / 2.0 } else { px(8.0) };
        let base = if self.active {
            c.accent.hsla()
        } else {
            self.color.unwrap_or(c.text_secondary.hsla())
        };
        let hover_fg = if self.active { c.accent.hsla() } else { c.text_primary.hsla() };
        let hover_bg = c.text_primary.alpha(0.06);
        let label = self.label.clone();
        let disabled = self.disabled;
        let on_click = self.on_click.filter(|_| !disabled);
        // Survol : teinte et fond en fondu. Appui : l'icône se rétracte de 12 %.
        let hover = if disabled { 0.0 } else { motion.hover };
        let press = if disabled { 0.0 } else { motion.press };
        let fg = lerp_color(base, hover_fg, hover);
        let bg = lerp_color(gpui::transparent_black(), hover_bg, hover);
        let icon_size = self.icon_size * (1.0 - 0.12 * press);

        let icon_id = self.id.clone();
        div()
            .id(self.id)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(self.size)
            .rounded(radius)
            .text_color(fg)
            .bg(bg)
            .track_focus(&focus)
            .when(disabled, |b| b.opacity(0.35).cursor_default())
            .when(!disabled, |b| Interact::attach(&motion, b.cursor_pointer()))
            .tooltip(move |_, cx| cx.new(|_| TooltipText(label.clone())).into())
            .when_some(on_click, |b, h| {
                b.on_click(move |ev, window, cx| {
                    if let Some(clicks) = &clicks {
                        ripple_click(clicks, cx);
                    }
                    h(ev, window, cx);
                })
            })
            .child(Icon::new(self.icon).size(icon_size).active(
                ElementId::NamedChild(std::sync::Arc::new(icon_id), "fill".into()),
                self.active,
            ))
            .children(wave)
            .when(focused, |b| b.child(ring(radius, cx)))
    }
}

/// Info-bulle minimale (libellé seul).
pub(in crate::components) struct TooltipText(pub SharedString);

impl Render for TooltipText {
    fn render(
        &mut self,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(6.0))
            .bg(theme.colors.surface_raised.hsla())
            .border_1()
            .border_color(theme.colors.border.hsla())
            .text_color(theme.colors.text_primary.hsla())
            .text_size(px(12.0))
            .font_family(theme.typography.font_ui.clone())
            .child(self.0.clone())
    }
}
