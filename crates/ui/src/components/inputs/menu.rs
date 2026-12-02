//! Menu contextuel : un seul composant pour tous les contextes (titre, playlist,
//! ami, file, sélection multiple). L'ordre reste le même : lire, organiser,
//! partager, puis les actions destructrices en bas, séparées et en rouge.
//!
//! Mesures de la maquette « Menus contextuels » : entrée de 32 px, rayon 7,
//! icône 16, surface de clic sur toute la largeur.

use std::fmt;

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::assets::IconName;
use crate::components::{ForcedState, Icon};
use crate::{ActiveTheme, ToHsla};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;
type HoverHandler = Box<dyn Fn(&bool, &mut Window, &mut App) + 'static>;

/// Une entrée de menu.
#[derive(IntoElement)]
pub struct MenuItem {
    id: ElementId,
    icon: Option<IconName>,
    label: SharedString,
    /// Seconde ligne discrète (« Sera ajouté à vos titres likés »).
    detail: Option<SharedString>,
    /// Raccourci affiché à droite, en chasse fixe (« Alt Entrée »).
    shortcut: Option<SharedString>,
    submenu: bool,
    checked: bool,
    disabled: bool,
    danger: bool,
    /// Sous-menu ouvert depuis cette entrée : reste en surbrillance.
    open: bool,
    forced: Option<ForcedState>,
    on_click: Option<ClickHandler>,
    on_hover: Option<HoverHandler>,
}

impl fmt::Debug for MenuItem {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.debug_struct("MenuItem")
            .field("id", &self.id)
            .field("label", &self.label)
            .finish_non_exhaustive()
    }
}

impl MenuItem {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            icon: None,
            label: label.into(),
            detail: None,
            shortcut: None,
            submenu: false,
            checked: false,
            disabled: false,
            danger: false,
            open: false,
            forced: None,
            on_click: None,
            on_hover: None,
        }
    }

    pub fn icon(
        mut self,
        icon: IconName,
    ) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn detail(
        mut self,
        detail: impl Into<SharedString>,
    ) -> Self {
        self.detail = Some(detail.into());
        self
    }

    pub fn shortcut(
        mut self,
        shortcut: impl Into<SharedString>,
    ) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn submenu(
        mut self,
        submenu: bool,
    ) -> Self {
        self.submenu = submenu;
        self
    }

    pub fn checked(
        mut self,
        checked: bool,
    ) -> Self {
        self.checked = checked;
        self
    }

    pub fn disabled(
        mut self,
        disabled: bool,
    ) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn danger(
        mut self,
        danger: bool,
    ) -> Self {
        self.danger = danger;
        self
    }

    pub fn open(
        mut self,
        open: bool,
    ) -> Self {
        self.open = open;
        self
    }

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

    pub fn on_hover(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_hover = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for MenuItem {
    fn render(
        self,
        _: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let disabled = self.disabled || self.forced == Some(ForcedState::Disabled);
        let fg = if self.danger { c.danger.hsla() } else { c.text_primary.hsla() };
        let icon_fg = if self.danger { c.danger.hsla() } else { c.text_secondary.hsla() };
        let hover_bg = if self.danger { c.danger.alpha(0.14) } else { c.text_primary.alpha(0.06) };
        let forced_hover = matches!(self.forced, Some(ForcedState::Hover | ForcedState::Pressed));
        let focus = self.forced == Some(ForcedState::Focus);

        div()
            .id(self.id)
            .flex()
            .items_center()
            .gap(px(10.0))
            .min_h(px(32.0))
            .px(px(10.0))
            .py(px(if self.detail.is_some() { 5.0 } else { 0.0 }))
            .rounded(px(7.0))
            .border_1()
            .border_color(if focus { c.focus_ring.hsla() } else { transparent_black() })
            .text_size(px(13.0))
            .text_color(fg)
            .when(self.open || forced_hover, |d| d.bg(hover_bg))
            .when(disabled, |d| d.opacity(0.42))
            .when(!disabled, |d| {
                d.cursor_pointer()
                    .hover(move |s| s.bg(hover_bg))
                    .when_some(self.on_click, |d, h| d.on_click(h))
                    .when_some(self.on_hover, |d, h| d.on_hover(h))
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .w(px(16.0))
                    .text_color(icon_fg)
                    .children(self.icon.map(|i| Icon::new(i).size(px(16.0)))),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().font_weight(FontWeight::MEDIUM).child(self.label))
                    .children(self.detail.map(|d| {
                        div()
                            .truncate()
                            .text_size(px(11.0))
                            .text_color(c.text_secondary.hsla())
                            .child(d)
                    })),
            )
            .children(self.shortcut.map(|s| {
                div()
                    .flex_none()
                    .font_family(theme.typography.font_mono.clone())
                    .text_size(px(11.0))
                    .text_color(c.text_secondary.alpha(0.8))
                    .child(s)
            }))
            .when(self.checked, |d| {
                d.child(
                    div()
                        .flex_none()
                        .text_color(c.accent.hsla())
                        .child(Icon::new(IconName::Check).size(px(14.0))),
                )
            })
            .when(self.submenu, |d| {
                d.child(
                    div()
                        .flex_none()
                        .text_color(c.text_secondary.hsla())
                        .child(Icon::new(IconName::ChevronRight).size(px(14.0))),
                )
            })
    }
}

enum Entry {
    Item(MenuItem),
    Separator,
    Element(AnyElement),
}

/// Panneau de menu : entrées, séparateurs et en-têtes.
#[derive(IntoElement)]
pub struct Menu {
    id: ElementId,
    entries: Vec<Entry>,
    width: f32,
    max_height: Option<f32>,
}

impl fmt::Debug for Menu {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.debug_struct("Menu")
            .field("id", &self.id)
            .field("entries", &self.entries.len())
            .finish_non_exhaustive()
    }
}

impl Menu {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            entries: Vec::new(),
            width: 240.0,
            max_height: None,
        }
    }

    pub fn width(
        mut self,
        width: f32,
    ) -> Self {
        self.width = width;
        self
    }

    /// Hauteur au-delà de laquelle le menu défile (70 % de la fenêtre).
    pub fn max_height(
        mut self,
        height: f32,
    ) -> Self {
        self.max_height = Some(height);
        self
    }

    pub fn item(
        mut self,
        item: MenuItem,
    ) -> Self {
        self.entries.push(Entry::Item(item));
        self
    }

    pub fn separator(mut self) -> Self {
        self.entries.push(Entry::Separator);
        self
    }

    /// En-tête libre (identité d'un ami, champ de recherche…).
    pub fn element(
        mut self,
        element: impl IntoElement,
    ) -> Self {
        self.entries.push(Entry::Element(element.into_any_element()));
        self
    }

    /// En-tête de texte discret (« 3 titres sélectionnés »).
    pub fn header(
        self,
        text: impl Into<SharedString>,
    ) -> Self {
        let text = text.into();
        self.element(MenuHeader(text))
    }

    /// Avertissement en tête de menu (« Indisponible sur Spotify… »).
    pub fn notice(
        self,
        text: impl Into<SharedString>,
    ) -> Self {
        self.element(MenuNotice(text.into()))
    }
}

#[derive(IntoElement)]
struct MenuHeader(SharedString);

impl RenderOnce for MenuHeader {
    fn render(
        self,
        _: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let c = &cx.theme().colors;
        div()
            .px(px(10.0))
            .pt(px(4.0))
            .pb(px(6.0))
            .text_size(px(12.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(c.text_primary.hsla())
            .child(self.0)
    }
}

#[derive(IntoElement)]
struct MenuNotice(SharedString);

impl RenderOnce for MenuNotice {
    fn render(
        self,
        _: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let c = &cx.theme().colors;
        div()
            .flex()
            .items_start()
            .gap(px(8.0))
            .mb(px(4.0))
            .p(px(10.0))
            .rounded(px(7.0))
            .bg(c.warning.alpha(0.12))
            .text_size(px(12.0))
            .line_height(relative(1.4))
            .child(
                div()
                    .flex_none()
                    .mt(px(1.0))
                    .text_color(c.warning.hsla())
                    .child(Icon::new(IconName::Warning).size(px(14.0))),
            )
            .child(div().flex_1().min_w_0().child(self.0))
    }
}

/// Surface commune aux menus et sous-menus.
pub fn menu_surface(cx: &App) -> Div {
    let theme = cx.theme();
    let c = &theme.colors;
    div()
        .flex()
        .flex_col()
        .p(px(6.0))
        .rounded(px(10.0))
        .bg(c.surface_raised.mix(c.text_primary, 0.03).hsla())
        .border_1()
        .border_color(c.text_primary.alpha(0.09))
        .shadow(vec![BoxShadow {
            color: hsla(0.0, 0.0, 0.0, 0.45),
            offset: point(px(0.0), px(12.0)),
            blur_radius: px(32.0),
            spread_radius: px(0.0),
            inset: false,
        }])
        .text_color(c.text_primary.hsla())
        .font_family(theme.typography.font_ui.clone())
}

impl RenderOnce for Menu {
    fn render(
        self,
        _: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let divider = cx.theme().colors.text_primary.alpha(0.08);
        let body = div()
            .id(self.id)
            .flex()
            .flex_col()
            .gap(px(1.0))
            .when_some(self.max_height, |d, h| d.max_h(px(h)).overflow_y_scroll())
            .children(self.entries.into_iter().map(|e| match e {
                Entry::Item(item) => item.into_any_element(),
                Entry::Separator => {
                    div().my(px(5.0)).mx(px(6.0)).h(px(1.0)).bg(divider).into_any_element()
                }
                Entry::Element(el) => el,
            }));
        menu_surface(cx).w(px(self.width)).child(body)
    }
}
