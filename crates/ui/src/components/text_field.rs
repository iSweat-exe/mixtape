use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_kit::base::input::InputState;

use super::Icon;
use crate::assets::IconName;
use crate::{ActiveTheme, ToHsla};

/// Taille d'un champ de saisie.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FieldSize {
    /// 40 px, réglages et formulaires.
    #[default]
    Medium,
    /// 48 px, barre de recherche.
    Large,
}

/// Champ de saisie d'une ligne, à l'apparence du design system.
///
/// L'édition (curseur, sélection, copier-coller, saisie IME) vient de
/// `gpui-base` ; l'état (`InputState`) appartient à la vue, qui s'abonne à ses
/// événements (`InputEvent::Change`, `PressEnter`).
#[derive(IntoElement)]
pub struct TextField {
    state: Entity<InputState>,
    size: FieldSize,
    icon: Option<IconName>,
    hint: Option<SharedString>,
    /// Bouton œil pour afficher ou masquer la valeur (champ créé masqué).
    reveal: Option<(SharedString, SharedString)>,
}

impl std::fmt::Debug for TextField {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextField")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl TextField {
    pub fn new(state: &Entity<InputState>) -> Self {
        Self {
            state: state.clone(),
            size: FieldSize::Medium,
            icon: None,
            hint: None,
            reveal: None,
        }
    }

    pub fn size(mut self, size: FieldSize) -> Self {
        self.size = size;
        self
    }

    /// Icône à gauche (loupe pour la recherche).
    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Bouton œil à droite, pour une valeur confidentielle. L'état doit être
    /// créé masqué (`InputState::masked(true)`) : la valeur reste cachée tant
    /// que l'utilisateur ne demande pas à la voir. Les libellés servent à
    /// l'info-bulle et aux lecteurs d'écran.
    pub fn revealable(
        mut self,
        show: impl Into<SharedString>,
        hide: impl Into<SharedString>,
    ) -> Self {
        self.reveal = Some((show.into(), hide.into()));
        self
    }

    /// Indication de touche à droite (« Échap », « Ctrl K »).
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

impl RenderOnce for TextField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let focus_handle = self.state.read(cx).focus_handle(cx);
        let focused = focus_handle.is_focused(window);
        let (height, radius, font, pad) = match self.size {
            FieldSize::Medium => (40.0, 8.0, 14.0, 12.0),
            FieldSize::Large => (48.0, 12.0, 16.0, 16.0),
        };
        div()
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(12.0))
            .h(px(height))
            .w_full()
            .px(px(pad))
            .rounded(px(radius))
            .bg(c.surface_raised.hsla())
            .border_1()
            .border_color(if focused {
                c.accent.hsla()
            } else {
                c.text_primary.alpha(0.07)
            })
            .text_color(c.text_secondary.hsla())
            .cursor_text()
            // Un clic n'importe où dans le cadre donne le focus au champ.
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.focus(&focus_handle, cx);
            })
            // Halo de 4 px autour du cadre quand le champ a le focus (maquette).
            .when(focused, |d| {
                d.child(
                    div()
                        .absolute()
                        .top(px(-4.0))
                        .left(px(-4.0))
                        .right(px(-4.0))
                        .bottom(px(-4.0))
                        .rounded(px(radius + 4.0))
                        .border_4()
                        .border_color(c.accent.alpha(0.14)),
                )
            })
            .children(self.icon.map(|i| Icon::new(i).size(px(18.0))))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(font))
                    .text_color(c.text_primary.hsla())
                    .child(gpui_kit::base::Input::new(&self.state)),
            )
            .children(self.reveal.map(|(show, hide)| {
                let masked = self.state.read(cx).presentation().is_masked();
                let state = self.state.clone();
                let hover = c.text_primary.hsla();
                div()
                    .id((
                        "text-field-reveal",
                        self.state.entity_id().as_u64() as usize,
                    ))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(28.0))
                    .rounded(px(6.0))
                    .cursor_pointer()
                    .hover(move |s| s.text_color(hover))
                    .tooltip(move |_, cx| {
                        let label = if masked { show.clone() } else { hide.clone() };
                        cx.new(|_| RevealTip(label)).into()
                    })
                    // Ne pas déplacer le focus ni le curseur du champ.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        state.update(cx, |s, cx| s.toggle_masked(window, cx));
                    })
                    .child(
                        Icon::new(if masked {
                            IconName::Eye
                        } else {
                            IconName::EyeOff
                        })
                        .size(px(18.0)),
                    )
            }))
            .children(self.hint.map(|h| {
                div()
                    .flex_none()
                    .font_family(theme.typography.font_mono.clone())
                    .text_size(px(11.0))
                    .px(px(6.0))
                    .py(px(2.0))
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(c.text_primary.alpha(0.07))
                    .child(h)
            }))
    }
}

/// Info-bulle du bouton œil.
struct RevealTip(SharedString);

impl Render for RevealTip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(6.0))
            .bg(theme.colors.surface_raised.hsla())
            .border_1()
            .border_color(theme.colors.border.hsla())
            .text_size(px(12.0))
            .text_color(theme.colors.text_primary.hsla())
            .font_family(theme.typography.font_ui.clone())
            .child(self.0.clone())
    }
}
