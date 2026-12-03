//! Petits contrôles des maquettes Réglages, Bibliothèque et dialogues :
//! onglets soulignés, pastilles de filtre, segments, case à cocher, radio,
//! carte d'option, champ de sélection et cadre de dialogue.

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::assets::IconName;
use mixtape_motion::{lerp_color, spring};

use crate::components::{Icon, IconButton};
use crate::{ActiveTheme, ToHsla};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Rangée d'onglets soulignés (Réglages, Bibliothèque).
#[derive(IntoElement)]
pub struct Tabs {
    id: SharedString,
    items: Vec<(SharedString, ClickHandler)>,
    selected: usize,
}

impl Tabs {
    pub fn new(
        id: impl Into<SharedString>,
        selected: usize,
    ) -> Self {
        Self { id: id.into(), items: Vec::new(), selected }
    }

    pub fn tab(
        mut self,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.items.push((label.into(), Box::new(on_click)));
        self
    }
}

impl RenderOnce for Tabs {
    fn render(
        self,
        _: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let c = &cx.theme().colors;
        let selected = self.selected;
        let id = self.id;
        div()
            .flex()
            .gap(px(4.0))
            .border_b_1()
            .border_color(c.text_primary.alpha(0.08))
            .children(self.items.into_iter().enumerate().map(|(i, (label, on_click))| {
                let active = i == selected;
                let fg = c.text_primary.hsla();
                div()
                    .id((id.clone(), i))
                    .px(px(14.0))
                    .pt(px(4.0))
                    .pb(px(10.0))
                    .mb(px(-1.0))
                    .border_b_2()
                    .cursor_pointer()
                    .text_size(px(14.0))
                    .on_click(on_click)
                    .when(active, |d| {
                        d.border_color(c.accent.hsla())
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(fg)
                    })
                    .when(!active, |d| {
                        d.border_color(transparent_black())
                            .text_color(c.text_secondary.hsla())
                            .hover(move |s| s.text_color(fg))
                    })
                    .child(label)
            }))
    }
}

/// Pastille de filtre (« Partagées 5 »). Choisie : fond clair, texte sombre.
#[derive(IntoElement)]
pub struct Chip {
    id: ElementId,
    label: SharedString,
    count: Option<usize>,
    selected: bool,
    on_click: Option<ClickHandler>,
}

impl Chip {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            count: None,
            selected: false,
            on_click: None,
        }
    }

    pub fn count(
        mut self,
        count: usize,
    ) -> Self {
        self.count = Some(count);
        self
    }

    pub fn selected(
        mut self,
        selected: bool,
    ) -> Self {
        self.selected = selected;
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

impl RenderOnce for Chip {
    fn render(
        self,
        _: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let c = &cx.theme().colors;
        let (bg, fg, sub) = if self.selected {
            (c.text_primary.hsla(), c.surface.hsla(), c.surface.alpha(0.6))
        } else {
            (c.surface_raised.alpha(0.6), c.text_primary.hsla(), c.text_secondary.hsla())
        };
        let hover = c.text_primary.alpha(0.08);
        div()
            .id(self.id)
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.0))
            .h(px(32.0))
            .px(px(14.0))
            .line_height(px(16.0))
            .rounded_full()
            .bg(bg)
            .border_1()
            .border_color(if self.selected {
                transparent_black()
            } else {
                c.text_primary.alpha(0.1)
            })
            .text_size(px(13.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .cursor_pointer()
            .when(!self.selected, |d| d.hover(move |s| s.bg(hover)))
            .when_some(self.on_click, |d, h| d.on_click(h))
            .child(self.label)
            .children(self.count.map(|n| {
                div()
                    .flex()
                    .items_center()
                    .h(px(16.0))
                    .text_size(px(11.0))
                    .line_height(px(16.0))
                    .text_color(sub)
                    .child(n.to_string())
            }))
    }
}

/// Contrôle segmenté en pilule (Paroles · File d'attente · Crédits).
#[derive(IntoElement)]
pub struct Segmented {
    id: SharedString,
    items: Vec<(SharedString, ClickHandler)>,
    selected: usize,
}

impl Segmented {
    pub fn new(
        id: impl Into<SharedString>,
        selected: usize,
    ) -> Self {
        Self { id: id.into(), items: Vec::new(), selected }
    }

    pub fn segment(
        mut self,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.items.push((label.into(), Box::new(on_click)));
        self
    }
}

impl RenderOnce for Segmented {
    fn render(
        self,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let c = &cx.theme().colors;
        let id = self.id;
        let selected = self.selected;
        // Segments de même largeur, pour que la pastille sache où aller sans mesure :
        // estimée sur le plus long libellé (14 px, graisse moyenne) plus les marges.
        let longest = self.items.iter().map(|(l, _)| l.chars().count()).max().unwrap_or(1);
        let seg_w = longest as f32 * 7.8 + 40.0;
        let gap = 2.0;
        // Position (en rangs) de la pastille : elle glisse d'un segment à l'autre, avec
        // un très léger dépassement, et garde sa vitesse si on change d'avis en route.
        let at = spring(
            ElementId::Name(format!("{id}-thumb").into()),
            selected as f32,
            300,
            0.82,
            window,
            cx,
        );
        let (on, off) = (c.surface.hsla(), c.text_primary.alpha(0.85));
        let hover = c.text_primary.hsla();
        div()
            .relative()
            .flex()
            .gap(px(gap))
            .p(px(3.0))
            .rounded_full()
            .bg(c.surface.alpha(0.55))
            .border_1()
            .border_color(c.text_primary.alpha(0.1))
            .child(
                div()
                    .absolute()
                    .top(px(3.0))
                    .bottom(px(3.0))
                    .left(px(3.0 + at * (seg_w + gap)))
                    .w(px(seg_w))
                    .rounded_full()
                    .bg(c.text_primary.hsla()),
            )
            .children(self.items.into_iter().enumerate().map(|(i, (label, on_click))| {
                // Le texte s'assombrit à mesure que la pastille arrive dessous.
                let near = (1.0 - (at - i as f32).abs()).clamp(0.0, 1.0);
                let active = i == selected;
                div()
                    .id((id.clone(), i))
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_none()
                    .w(px(seg_w))
                    .py(px(8.0))
                    .rounded_full()
                    .cursor_pointer()
                    .text_size(px(14.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(lerp_color(off, on, near))
                    .on_click(on_click)
                    .when(!active, |d| d.hover(move |s| s.text_color(hover)))
                    .child(label)
            }))
    }
}

/// Case à cocher de 20 px, cochée en accent.
pub fn checkbox(
    checked: bool,
    cx: &App,
) -> Div {
    let c = &cx.theme().colors;
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(16.0))
        .rounded(px(4.0))
        .when(checked, |d| {
            d.bg(c.accent.hsla())
                .text_color(c.on_accent.hsla())
                .child(Icon::new(IconName::Check).size(px(12.0)))
        })
        .when(!checked, |d| {
            d.bg(gpui::white().opacity(0.92))
                .border_1()
                .border_color(c.text_primary.alpha(0.3))
        })
}

/// Bouton radio de 18 px ; `tint` colore l'état choisi (accent ou danger).
pub fn radio(
    selected: bool,
    tint: Hsla,
    cx: &App,
) -> Div {
    let c = &cx.theme().colors;
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(15.0))
        .rounded_full()
        .when(selected, |d| {
            d.border_2()
                .border_color(tint)
                .child(div().size(px(7.0)).rounded_full().bg(tint))
        })
        .when(!selected, |d| {
            d.bg(gpui::white().opacity(0.95))
                .border_1()
                .border_color(c.text_primary.alpha(0.3))
        })
}

/// Carte d'option avec radio, titre et description (Partagée / Locale…).
#[derive(IntoElement)]
pub struct OptionCard {
    id: ElementId,
    title: SharedString,
    description: Option<SharedString>,
    selected: bool,
    danger: bool,
    radio: bool,
    leading: Option<AnyElement>,
    on_click: Option<ClickHandler>,
}

impl OptionCard {
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: None,
            selected: false,
            danger: false,
            radio: true,
            leading: None,
            on_click: None,
        }
    }

    pub fn description(
        mut self,
        text: impl Into<SharedString>,
    ) -> Self {
        self.description = Some(text.into());
        self
    }

    pub fn selected(
        mut self,
        selected: bool,
    ) -> Self {
        self.selected = selected;
        self
    }

    pub fn danger(
        mut self,
        danger: bool,
    ) -> Self {
        self.danger = danger;
        self
    }

    /// Sans radio (cartes « J'ai Premium » de la connexion à un service).
    pub fn without_radio(mut self) -> Self {
        self.radio = false;
        self
    }

    /// Icône posée entre la radio et le texte (sortie audio).
    pub fn leading(
        mut self,
        el: impl IntoElement,
    ) -> Self {
        self.leading = Some(el.into_any_element());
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

impl RenderOnce for OptionCard {
    fn render(
        self,
        _: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let c = &cx.theme().colors;
        let tint = if self.danger { c.danger } else { c.accent };
        let hover = c.text_primary.alpha(0.03);
        div()
            .id(self.id)
            .flex()
            .items_start()
            .gap(px(10.0))
            .px(px(14.0))
            .py(px(11.0))
            .rounded(px(10.0))
            .cursor_pointer()
            .when(self.selected, |d| d.border_2().border_color(tint.hsla()).bg(tint.alpha(0.1)))
            .when(!self.selected, |d| {
                d.border_1()
                    .border_color(c.text_primary.alpha(0.1))
                    .bg(c.surface.alpha(0.4))
                    .hover(move |s| s.bg(hover))
            })
            .when_some(self.on_click, |d, h| d.on_click(h))
            .when(self.radio, |d| {
                d.child(div().pt(px(2.0)).child(radio(self.selected, tint.hsla(), cx)))
            })
            .children(
                self.leading
                    .map(|el| div().pt(px(1.0)).text_color(c.text_secondary.hsla()).child(el)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.title),
                    )
                    .children(self.description.map(|t| {
                        div()
                            .text_size(px(13.0))
                            .line_height(relative(1.45))
                            .text_color(c.text_secondary.hsla())
                            .child(t)
                    })),
            )
    }
}

/// Champ de sélection fermé (« Dans 7 jours ⌄ »).
pub fn select_box(
    id: impl Into<ElementId>,
    value: impl Into<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    let c = &cx.theme().colors;
    let hover = c.text_primary.alpha(0.2);
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_between()
        .h(px(36.0))
        .px(px(12.0))
        .rounded(px(8.0))
        .bg(c.surface.alpha(0.7))
        .border_1()
        .border_color(c.text_primary.alpha(0.08))
        .cursor_pointer()
        .hover(move |s| s.border_color(hover))
        .text_size(px(14.0))
        .child(value.into())
        .child(
            div()
                .text_color(c.text_secondary.hsla())
                .child(Icon::new(IconName::ChevronDown).size(px(16.0))),
        )
}

/// Cadre de dialogue : surface en relief, titre, sous-titre, croix facultative.
#[derive(IntoElement)]
pub struct DialogFrame {
    id: ElementId,
    title: Option<SharedString>,
    subtitle: Option<SharedString>,
    width: Option<f32>,
    on_close: Option<ClickHandler>,
    close_label: SharedString,
    children: Vec<AnyElement>,
    footer: Vec<AnyElement>,
}

impl DialogFrame {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            title: None,
            subtitle: None,
            width: None,
            on_close: None,
            close_label: "Fermer".into(),
            children: Vec::new(),
            footer: Vec::new(),
        }
    }

    pub fn title(
        mut self,
        title: impl Into<SharedString>,
    ) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn subtitle(
        mut self,
        subtitle: impl Into<SharedString>,
    ) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn width(
        mut self,
        width: f32,
    ) -> Self {
        self.width = Some(width);
        self
    }

    pub fn on_close(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.close_label = label.into();
        self.on_close = Some(Box::new(handler));
        self
    }

    pub fn child(
        mut self,
        el: impl IntoElement,
    ) -> Self {
        self.children.push(el.into_any_element());
        self
    }

    /// Boutons alignés à droite en bas du dialogue.
    pub fn footer(
        mut self,
        el: impl IntoElement,
    ) -> Self {
        self.footer.push(el.into_any_element());
        self
    }
}

/// Surface des dialogues, aussi utilisée seule (aperçus de l'atelier).
pub fn dialog_surface(cx: &App) -> Div {
    let theme = cx.theme();
    let c = &theme.colors;
    div()
        .flex()
        .flex_col()
        .gap(px(16.0))
        .p(px(22.0))
        .rounded(px(16.0))
        .bg(c.surface_raised.mix(c.text_primary, 0.015).hsla())
        .border_1()
        .border_color(c.text_primary.alpha(0.08))
        .shadow(vec![BoxShadow {
            color: hsla(0.0, 0.0, 0.0, 0.5),
            offset: point(px(0.0), px(24.0)),
            blur_radius: px(60.0),
            spread_radius: px(0.0),
            inset: false,
        }])
        .text_color(c.text_primary.hsla())
        .font_family(theme.typography.font_ui.clone())
}

impl RenderOnce for DialogFrame {
    fn render(
        self,
        _: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let c = &cx.theme().colors;
        let header = (self.title.is_some() || self.on_close.is_some()).then(|| {
            div()
                .flex()
                .items_start()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(4.0))
                        .children(self.title.map(|t| {
                            div().text_size(px(20.0)).font_weight(FontWeight::BOLD).child(t)
                        }))
                        .children(self.subtitle.map(|t| {
                            div().text_size(px(13.0)).text_color(c.text_secondary.hsla()).child(t)
                        })),
                )
                .children(self.on_close.map(|h| {
                    IconButton::new("dialog-close", IconName::Close, self.close_label.clone())
                        .size(px(32.0), px(18.0))
                        .on_click(h)
                }))
        });
        dialog_surface(cx)
            .id(self.id)
            .when_some(self.width, |d, w| d.w(px(w)))
            .children(header)
            .children(self.children)
            .when(!self.footer.is_empty(), |d| {
                d.child(div().flex().justify_end().gap(px(12.0)).pt(px(8.0)).children(self.footer))
            })
    }
}

macro_rules! opaque_debug {
    ($($t:ident),*) => {$(
        impl std::fmt::Debug for $t {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.debug_struct(stringify!($t)).finish_non_exhaustive()
            }
        }
    )*};
}

opaque_debug!(Tabs, Chip, Segmented, OptionCard, DialogFrame);
