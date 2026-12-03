use std::fmt;

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::assets::IconName;
use crate::components::focus::{focus_state, ring};
use crate::components::{ForcedState, Icon, tone::readable};
use crate::{ActiveTheme, ToHsla};
use mixtape_motion::{Interact, interact, lerp_color, ripple_click, ripple_clicks, ripple_ring};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    #[default]
    Primary,
    Secondary,
    /// « Discret » : sans fond au repos.
    Ghost,
    Danger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonSize {
    /// 32 px.
    Small,
    /// 40 px.
    #[default]
    Medium,
    /// 48 px.
    Large,
}

struct Dims {
    height: f32,
    pad_x: f32,
    font: f32,
    radius: f32,
    icon: f32,
}

impl ButtonSize {
    fn dims(self) -> Dims {
        match self {
            Self::Small => Dims {
                height: 32.0,
                pad_x: 12.0,
                font: 12.0,
                radius: 6.0,
                icon: 14.0,
            },
            Self::Medium => Dims {
                height: 40.0,
                pad_x: 16.0,
                font: 13.0,
                radius: 8.0,
                icon: 16.0,
            },
            Self::Large => Dims {
                height: 48.0,
                pad_x: 22.0,
                font: 15.0,
                radius: 10.0,
                icon: 18.0,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IconPosition {
    #[default]
    Start,
    End,
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Bouton du design system : libellé, icône, quatre variantes, trois tailles,
/// focus clavier (Entrée ou Espace), désactivé et chargement.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: Option<SharedString>,
    icon: Option<IconName>,
    icon_position: IconPosition,
    variant: ButtonVariant,
    size: ButtonSize,
    disabled: bool,
    loading: bool,
    full_width: bool,
    ripple: bool,
    forced: Option<ForcedState>,
    on_click: Option<ClickHandler>,
}

impl fmt::Debug for Button {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.debug_struct("Button")
            .field("id", &self.id)
            .field("label", &self.label)
            .field("variant", &self.variant)
            .finish_non_exhaustive()
    }
}

impl Button {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            icon: None,
            icon_position: IconPosition::Start,
            variant: ButtonVariant::Primary,
            size: ButtonSize::Medium,
            disabled: false,
            loading: false,
            full_width: false,
            ripple: false,
            forced: None,
            on_click: None,
        }
    }

    pub fn label(
        mut self,
        label: impl Into<SharedString>,
    ) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn icon(
        mut self,
        icon: IconName,
    ) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn icon_position(
        mut self,
        position: IconPosition,
    ) -> Self {
        self.icon_position = position;
        self
    }

    pub fn variant(
        mut self,
        variant: ButtonVariant,
    ) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(
        mut self,
        size: ButtonSize,
    ) -> Self {
        self.size = size;
        self
    }

    pub fn disabled(
        mut self,
        disabled: bool,
    ) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn loading(
        mut self,
        loading: bool,
    ) -> Self {
        self.loading = loading;
        self
    }

    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    /// Une ondulation part du bouton à chaque clic : pour les actions fortes
    /// (lecture, ajout), pas pour tous les boutons.
    pub fn ripple(mut self) -> Self {
        self.ripple = true;
        self
    }

    /// Montre un état précis (atelier). Désactive l'interaction.
    pub fn forced(
        mut self,
        state: ForcedState,
    ) -> Self {
        self.forced = Some(state);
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

struct Palette {
    bg: Hsla,
    hover: Hsla,
    pressed: Hsla,
    fg: Hsla,
    border: Hsla,
}

fn palette(
    variant: ButtonVariant,
    theme: &mixtape_theme::Theme,
) -> Palette {
    let c = &theme.colors;
    let ink = c.text_primary;
    match variant {
        ButtonVariant::Primary => Palette {
            bg: c.accent.hsla(),
            hover: c.accent.mix(mixtape_theme::Color::WHITE, 0.14).hsla(),
            pressed: c.accent.mix(mixtape_theme::Color::BLACK, 0.08).hsla(),
            fg: c.on_accent.hsla(),
            border: transparent_black(),
        },
        ButtonVariant::Secondary => Palette {
            bg: ink.alpha(0.06),
            hover: ink.alpha(0.10),
            pressed: ink.alpha(0.04),
            fg: ink.hsla(),
            border: ink.alpha(0.12),
        },
        ButtonVariant::Ghost => Palette {
            bg: transparent_black(),
            hover: ink.alpha(0.06),
            pressed: ink.alpha(0.03),
            fg: ink.mix(c.text_secondary, 0.2).hsla(),
            border: transparent_black(),
        },
        ButtonVariant::Danger => Palette {
            bg: c.danger.alpha(0.14),
            hover: c.danger.alpha(0.22),
            pressed: c.danger.alpha(0.10),
            fg: readable(c.danger, theme).hsla(),
            border: c.danger.alpha(0.35),
        },
    }
}

impl RenderOnce for Button {
    fn render(
        self,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let d = self.size.dims();
        let p = palette(self.variant, &theme);
        let (focus, focused) = focus_state(&self.id, window, cx);
        let motion = interact(&self.id, window, cx);
        let clicks = self.ripple.then(|| ripple_clicks(&self.id, window, cx));
        let wave = clicks.as_ref().and_then(|c| {
            let size = f32::from(d.height);
            ripple_ring(
                &self.id,
                *c.read(cx),
                (size * 0.8, size * 1.5),
                theme.colors.accent.alpha(0.8),
                cx,
            )
        });
        let forced = self.forced;
        let loading = self.loading || forced == Some(ForcedState::Loading);
        let disabled = self.disabled || forced == Some(ForcedState::Disabled);
        let interactive = forced.is_none() && !disabled && !loading;
        let icon_only = self.label.is_none();

        let bg = match forced {
            Some(ForcedState::Hover) => p.hover,
            Some(ForcedState::Pressed) => p.pressed,
            // Fond qui glisse vers le survol, puis vers l'appui (enfoncé d'un pixel).
            _ => lerp_color(lerp_color(p.bg, p.hover, motion.hover), p.pressed, motion.press),
        };
        let icon = if loading {
            Some(Icon::new(IconName::Spinner).size(px(d.icon)).spinning())
        } else {
            self.icon.map(|i| Icon::new(i).size(px(d.icon)))
        };
        let (start, end) = match self.icon_position {
            IconPosition::Start => (icon, None),
            IconPosition::End => (None, icon),
        };

        let sink = px(motion.press);
        div()
            .id(self.id)
            .relative()
            .top(sink)
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(8.0))
            .h(px(d.height))
            .when(icon_only, |b| b.w(px(d.height)))
            .when(!icon_only, |b| b.px(px(d.pad_x)))
            .when(self.full_width, |b| b.w_full())
            .rounded(px(d.radius))
            .border_1()
            .border_color(p.border)
            .bg(bg)
            .text_color(p.fg)
            .text_size(px(d.font))
            .font_weight(FontWeight::SEMIBOLD)
            .when(self.variant == ButtonVariant::Primary, |b| {
                b.shadow(vec![BoxShadow {
                    color: theme.colors.accent.alpha(0.21),
                    offset: point(px(0.0), px(6.0)),
                    blur_radius: px(20.0),
                    spread_radius: px(0.0),
                    inset: false,
                }])
            })
            .when(disabled, |b| b.opacity(0.45).cursor_not_allowed())
            .when(interactive, |b| {
                Interact::attach(&motion, b.cursor_pointer().track_focus(&focus)).when_some(
                    self.on_click,
                    |b, handler| {
                        b.on_click(move |ev, window, cx| {
                            if let Some(clicks) = &clicks {
                                ripple_click(clicks, cx);
                            }
                            handler(ev, window, cx);
                        })
                    },
                )
            })
            .children(start)
            .children(self.label)
            .children(end)
            .children(wave)
            .when(focused || forced == Some(ForcedState::Focus), |b| {
                b.child(ring(px(d.radius), cx))
            })
    }
}
