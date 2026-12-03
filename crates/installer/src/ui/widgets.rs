//! Composants de l'installeur : boutons, case à cocher, logo, icônes de services.

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, CursorStyle, ElementId, FocusHandle, FontWeight, MouseButton,
    Pixels, SharedString, Window, div, px, svg,
};

use super::palette::{self as p, c, ca, mix, veil};
use mixtape_motion::{out_back, tween};

/// Poignée de focus de l'élément `id`, gardée d'un rendu à l'autre, et vrai si
/// l'anneau doit s'afficher (focus venu du clavier).
fn focus_state(
    id: &ElementId,
    window: &mut Window,
    cx: &mut App,
) -> (FocusHandle, bool) {
    let handle = window
        .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle().tab_stop(true))
        .read(cx)
        .clone();
    let visible = handle.is_focused(window) && window.last_input_was_keyboard();
    (handle, visible)
}

/// Contour de focus, à poser comme enfant d'un élément `relative()`.
pub fn focus_ring(radius: f32) -> impl IntoElement {
    let offset = 3.0;
    div()
        .absolute()
        .top(px(-offset))
        .left(px(-offset))
        .right(px(-offset))
        .bottom(px(-offset))
        .rounded(px(radius + offset))
        .border_2()
        .border_color(c(p::ACCENT))
}

/// Vrai tant que la souris est au-dessus de l'élément `id`.
pub fn hover_state(
    id: &ElementId,
    window: &mut Window,
    cx: &mut App,
) -> (gpui::Entity<bool>, bool) {
    let state = window.use_keyed_state(id.clone(), cx, |_, _| false);
    let hovered = *state.read(cx);
    (state, hovered)
}

type Handler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// Action principale, ambre.
    Primary,
    /// Action principale d'un écran de réussite, verte.
    Success,
    /// Action destructrice.
    Danger,
    /// Action secondaire, contour.
    Outline,
    /// Action discrète, sans fond.
    Ghost,
}

impl ButtonKind {
    /// `(fond, fond survolé, texte, contour, marge intérieure horizontale)`.
    fn look(self) -> (gpui::Hsla, gpui::Hsla, gpui::Hsla, Option<gpui::Hsla>, f32) {
        match self {
            Self::Primary => (c(p::ACCENT), c(p::ACCENT_HOVER), c(p::ON_ACCENT), None, 20.0),
            Self::Success => (c(p::SUCCESS), c(0x92D2A0), c(p::ON_SUCCESS), None, 22.0),
            Self::Danger => (c(p::DANGER), c(p::DANGER_HOVER), c(p::ON_DANGER), None, 20.0),
            Self::Outline => (ca(p::TEXT, 0.0), veil(0.06), c(p::TEXT), Some(c(p::OUTLINE)), 16.0),
            Self::Ghost => (ca(p::TEXT, 0.0), veil(0.06), c(p::TEXT_SOFT), None, 14.0),
        }
    }

    fn weight(self) -> FontWeight {
        match self {
            Self::Primary | Self::Success | Self::Danger => FontWeight::SEMIBOLD,
            Self::Outline | Self::Ghost => FontWeight::NORMAL,
        }
    }
}

/// Bouton de 40 px de la maquette. Le fond glisse vers sa couleur de survol.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    kind: ButtonKind,
    icon: Option<&'static str>,
    enabled: bool,
    height: f32,
    on_click: Option<Handler>,
}

impl std::fmt::Debug for Button {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("Button")
            .field("label", &self.label)
            .field("kind", &self.kind)
            .finish()
    }
}

impl Button {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        kind: ButtonKind,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind,
            icon: None,
            enabled: true,
            height: 40.0,
            on_click: None,
        }
    }

    pub fn icon(
        mut self,
        path: &'static str,
    ) -> Self {
        self.icon = Some(path);
        self
    }

    pub fn enabled(
        mut self,
        enabled: bool,
    ) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn height(
        mut self,
        height: f32,
    ) -> Self {
        self.height = height;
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

impl RenderOnce for Button {
    fn render(
        self,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let (bg, bg_hover, fg, border, pad) = self.kind.look();
        let hover_id = ElementId::Name(format!("{:?}-hover", self.id).into());
        let (hover_state, hovered) = hover_state(&hover_id, window, cx);
        let amount = tween(
            ElementId::Name(format!("{:?}-hover-mix", self.id).into()),
            if hovered && self.enabled { 1.0 } else { 0.0 },
            140,
            window,
            cx,
        );
        let (focus, ring) = focus_state(&self.id, window, cx);
        let enabled = self.enabled;
        let radius = 8.0;

        let mut button = div()
            .id(self.id)
            .track_focus(&focus)
            .relative()
            .flex()
            .flex_none()
            .flex_row()
            .items_center()
            .justify_center()
            .gap(px(8.0))
            .h(px(self.height))
            .px(px(pad))
            .rounded(px(radius))
            .bg(mix(bg, bg_hover, amount))
            .text_size(px(13.0))
            .font_weight(self.kind.weight())
            .text_color(fg)
            .opacity(if enabled { 1.0 } else { 0.45 })
            .cursor(if enabled { CursorStyle::PointingHand } else { CursorStyle::Arrow })
            .when_some(border, |d, color| d.border_1().border_color(color))
            .on_hover(move |hovered, _, cx| {
                hover_state.update(cx, |state, cx| {
                    *state = *hovered;
                    cx.notify();
                });
            })
            .when(enabled, |d| d.active(|s| s.opacity(0.86)))
            .children(
                self.icon.map(|path| svg().path(path).size(px(15.0)).flex_none().text_color(fg)),
            )
            .child(self.label)
            .when(ring, |d| d.child(focus_ring(radius)));
        if let (true, Some(handler)) = (enabled, self.on_click) {
            button = button.on_click(move |event, window, cx| handler(event, window, cx));
        }
        button
    }
}

/// Bouton de la barre de titre (46 × 40). Windows en gère le clic par la zone de
/// contrôle de fenêtre ; ailleurs, c'est `on_click`.
#[derive(IntoElement)]
pub struct TitleButton {
    id: ElementId,
    icon: &'static str,
    area: gpui::WindowControlArea,
    danger: bool,
    on_click: Option<Handler>,
}

impl std::fmt::Debug for TitleButton {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("TitleButton").field("icon", &self.icon).finish_non_exhaustive()
    }
}

impl TitleButton {
    pub fn new(
        id: impl Into<ElementId>,
        icon: &'static str,
        area: gpui::WindowControlArea,
    ) -> Self {
        Self { id: id.into(), icon, area, danger: false, on_click: None }
    }

    /// Survol rouge (fermer).
    pub fn danger(mut self) -> Self {
        self.danger = true;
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

impl RenderOnce for TitleButton {
    fn render(
        self,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let (state, hovered) =
            hover_state(&ElementId::Name(format!("{:?}-hover", self.id).into()), window, cx);
        let amount = tween(
            ElementId::Name(format!("{:?}-mix", self.id).into()),
            f32::from(hovered),
            120,
            window,
            cx,
        );
        let (bg, fg) =
            if self.danger { (c(p::CLOSE_HOVER), c(0xFFFFFF)) } else { (veil(0.08), c(p::TEXT)) };
        let mut button = div()
            .id(self.id)
            .flex()
            .items_center()
            .justify_center()
            .w(px(46.0))
            .h(px(40.0))
            .bg(mix(ca(p::TEXT, 0.0), bg, amount))
            // Interactif dans la zone de glissement : sans `occlude`, un clic déplacerait la fenêtre.
            .occlude()
            .window_control_area(self.area)
            .on_hover(move |hovered, _, cx| {
                state.update(cx, |value, cx| {
                    *value = *hovered;
                    cx.notify();
                });
            })
            .child(svg().path(self.icon).size(px(12.0)).text_color(mix(
                c(p::TEXT_MUTED),
                fg,
                amount,
            )));
        if let Some(handler) = self.on_click {
            button = button.on_click(move |event, window, cx| handler(event, window, cx));
        }
        button
    }
}

/// Case à cocher de 16 px. La coche s'inscrit en grandissant, avec un petit rebond.
pub fn checkbox(
    id: impl Into<ElementId>,
    checked: bool,
    size: f32,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id = id.into();
    let amount = tween(
        ElementId::Name(format!("{id:?}-check").into()),
        if checked { 1.0 } else { 0.0 },
        180,
        window,
        cx,
    );
    let (_, ring) = focus_state(&id, window, cx);
    let radius = 4.0;
    // Rebond de la coche : dépasse sa taille finale avant de s'y poser.
    let mark = size * 0.72 * (0.35 + 0.65 * out_back(amount)).max(0.0);
    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(radius))
        .border_1()
        .border_color(mix(c(p::OUTLINE), c(p::ACCENT), amount))
        .bg(mix(ca(p::ACCENT, 0.0), c(p::ACCENT), amount))
        .child(
            svg()
                .path("check.svg")
                .size(px(mark))
                .flex_none()
                .text_color(ca(p::ON_ACCENT, amount.clamp(0.0, 1.0))),
        )
        .when(ring, |d| d.child(focus_ring(radius)))
        .into_any_element()
}

/// Logo : cassette ambre, comme dans la maquette (grille de 28 px).
pub fn logo(size: f32) -> impl IntoElement {
    let s = size / 28.0;
    let at = |v: f32| px(v * s);
    let rounded = |x: f32, y: f32, w: f32, h: f32, r: f32, color| {
        div()
            .absolute()
            .left(at(x))
            .top(at(y))
            .w(at(w))
            .h(at(h))
            .rounded(at(r))
            .bg(color)
    };
    div()
        .relative()
        .flex_none()
        .size(px(size))
        .child(rounded(2.0, 6.0, 24.0, 16.0, 4.0, c(p::ACCENT)))
        .child(rounded(6.0, 10.0, 16.0, 7.0, 3.5, c(p::CHROME)))
        .child(rounded(8.0, 11.5, 4.0, 4.0, 2.0, c(p::ACCENT)))
        .child(rounded(16.0, 11.5, 4.0, 4.0, 2.0, c(p::ACCENT)))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Service {
    Spotify,
    YouTubeMusic,
    SoundCloud,
}

/// Icône colorée d'un service (même dessin que la maquette).
pub fn service_icon(service: Service) -> AnyElement {
    match service {
        Service::Spotify => div()
            .relative()
            .flex_none()
            .size(px(14.0))
            .rounded_full()
            .bg(c(p::SPOTIFY))
            .child(svg().path("spotify-arcs.svg").size(px(14.0)).text_color(c(p::CHROME)))
            .into_any_element(),
        Service::YouTubeMusic => div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(16.0))
            .h(px(12.0))
            .rounded(px(3.5))
            .bg(c(p::YOUTUBE))
            .child(svg().path("youtube-play.svg").w(px(16.0)).h(px(12.0)).text_color(c(0xFFFFFF)))
            .into_any_element(),
        Service::SoundCloud => svg()
            .path("soundcloud.svg")
            .w(px(20.0))
            .h(px(13.0))
            .flex_none()
            .text_color(c(p::SOUNDCLOUD))
            .into_any_element(),
    }
}

/// Pastille d'une icône dans un carré arrondi (écrans de réussite et d'erreur).
pub fn badge(
    icon: &'static str,
    color: gpui::Hsla,
    size: Pixels,
    glyph: f32,
) -> gpui::Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(size)
        .rounded(px(14.0))
        .bg(ca_of(color, 0.16))
        .child(svg().path(icon).size(px(glyph)).text_color(color))
}

fn ca_of(
    mut color: gpui::Hsla,
    alpha: f32,
) -> gpui::Hsla {
    color.a = alpha;
    color
}

/// Lien souligné de la maquette.
pub fn link(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .cursor(CursorStyle::PointingHand)
        .text_color(c(p::LINK))
        .underline()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(on_click)
        .child(label.into())
}
