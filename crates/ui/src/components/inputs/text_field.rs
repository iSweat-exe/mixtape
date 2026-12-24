use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_kit::base::input::InputState;
use mixtape_motion::interact;
use mixtape_theme::tokens::Colors;

use crate::assets::IconName;
use crate::components::Icon;
use crate::{ActiveTheme, ToHsla};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FieldSize {
    /// 40 px, settings and forms.
    #[default]
    Medium,
    /// 48 px, search bar.
    Large,
}

/// Single-line input field, styled as part of the design system.
///
/// Editing (cursor, selection, copy-paste, IME input) comes from `gpui-base`; the
/// state (`InputState`) belongs to the view, which subscribes to its events
/// (`InputEvent::Change`, `PressEnter`).
#[derive(IntoElement)]
pub struct TextField {
    state: Entity<InputState>,
    size: FieldSize,
    icon: Option<IconName>,
    hint: Option<SharedString>,
    /// Eye button to show or hide the value (field created masked).
    reveal: Option<(SharedString, SharedString)>,
}

impl std::fmt::Debug for TextField {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("TextField").field("size", &self.size).finish_non_exhaustive()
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

    pub fn size(
        mut self,
        size: FieldSize,
    ) -> Self {
        self.size = size;
        self
    }

    /// Icon on the left (magnifier for search).
    pub fn icon(
        mut self,
        icon: IconName,
    ) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Eye button on the right, for a confidential value. The state must be created
    /// masked (`InputState::masked(true)`): the value stays hidden until the user
    /// asks to see it. The labels serve the tooltip and screen readers.
    pub fn revealable(
        mut self,
        show: impl Into<SharedString>,
        hide: impl Into<SharedString>,
    ) -> Self {
        self.reveal = Some((show.into(), hide.into()));
        self
    }

    /// Key hint on the right ("Esc", "Ctrl K").
    pub fn hint(
        mut self,
        hint: impl Into<SharedString>,
    ) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

impl RenderOnce for TextField {
    fn render(
        self,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let focus_handle = self.state.read(cx).focus_handle(cx);
        let (height, radius, font, pad) = match self.size {
            FieldSize::Medium => (40.0, 10.0, 14.0, 12.0),
            FieldSize::Large => (48.0, 14.0, 16.0, 16.0),
        };
        let id = ElementId::from(("text-field", self.state.entity_id().as_u64() as usize));
        let ix = interact(&id, window, cx);
        let hover = ix.hover;
        frame(ix.attach(div().id(id)), c, radius, hover)
            .relative()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(12.0))
            .h(px(height))
            .w_full()
            .px(px(pad))
            .rounded(px(radius))
            .text_color(c.text_secondary.mix(c.text_primary, 0.5 * hover).hsla())
            .cursor_text()
            // A click anywhere in the frame gives focus to the field.
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                window.focus(&focus_handle, cx);
            })
            .children(self.icon.map(|i| {
                div()
                    .flex_none()
                    .text_color(c.text_secondary.mix(c.text_primary, 0.5 * hover).hsla())
                    .child(Icon::new(i).size(px(18.0)))
            }))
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
                    .id(("text-field-reveal", self.state.entity_id().as_u64() as usize))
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
                    // Do not move the field's focus or cursor.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| {
                        state.update(cx, |s, cx| s.toggle_masked(window, cx));
                    })
                    .child(
                        Icon::new(if masked { IconName::Eye } else { IconName::EyeOff })
                            .size(px(18.0)),
                    )
            }))
            .children(self.hint.map(|h| hint_chip(h, &theme, hover)))
    }
}

struct RevealTip(SharedString);

impl Render for RevealTip {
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
            .text_size(px(12.0))
            .text_color(theme.colors.text_primary.hsla())
            .font_family(theme.typography.font_ui.clone())
            .child(self.0.clone())
    }
}

/// Translucent frame shared by every field and search bar: the background lets the
/// window backdrop show through, and the frame gets more opaque on hover; the edge
/// stays the classic one.
pub(crate) fn frame<E: Styled>(
    el: E,
    c: &Colors,
    radius: f32,
    hover: f32,
) -> E {
    let bg = c.surface_raised.mix(c.text_primary, 0.05 * hover).alpha(0.5 + 0.2 * hover);
    el.rounded(px(radius))
        .bg(bg)
        .border_1()
        .border_color(c.text_primary.alpha(0.08))
}

/// Key hint ("Ctrl K", "Esc"): a translucent pill with no border, in the UI font.
pub(crate) fn hint_chip(
    text: impl Into<SharedString>,
    theme: &mixtape_theme::Theme,
    hover: f32,
) -> Div {
    let c = &theme.colors;
    div()
        .flex_none()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(7.0))
        .bg(c.text_primary.alpha(0.05 + 0.05 * hover))
        .font_family(theme.typography.font_ui.clone())
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(12.0))
        .text_color(c.text_secondary.mix(c.text_primary, 0.6 * hover).hsla())
        .child(text.into())
}

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// Search bar that is only a button (opens the search screen): same look and
/// reactions as a focused-on-hover field.
#[derive(IntoElement)]
pub struct SearchLauncher {
    id: ElementId,
    label: SharedString,
    hint: Option<SharedString>,
    on_click: Option<ClickHandler>,
}

impl std::fmt::Debug for SearchLauncher {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("SearchLauncher")
            .field("label", &self.label)
            .finish_non_exhaustive()
    }
}

impl SearchLauncher {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            hint: None,
            on_click: None,
        }
    }

    pub fn hint(
        mut self,
        hint: impl Into<SharedString>,
    ) -> Self {
        self.hint = Some(hint.into());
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

impl RenderOnce for SearchLauncher {
    fn render(
        self,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let ix = interact(&self.id, window, cx);
        let hover = ix.hover;
        let press = ix.press.clamp(0.0, 1.0);
        // Pressing dims the frame back, like a field about to take focus.
        let lit = (hover - 0.4 * press).max(0.0);
        let tone = c.text_secondary.mix(c.text_primary, 0.5 * lit);
        frame(ix.attach(div().id(self.id.clone())), c, 14.0, lit)
            .flex()
            .items_center()
            .gap(px(12.0))
            .w_full()
            .h(px(44.0))
            .px(px(16.0))
            .text_color(tone.hsla())
            .cursor_text()
            .when_some(self.on_click, |d, f| d.on_click(f))
            .child(
                div()
                    .flex_none()
                    .text_color(tone.mix(c.accent, 0.7 * lit).hsla())
                    .child(Icon::new(IconName::Search).size(px(18.0))),
            )
            .child(div().flex_1().min_w_0().truncate().text_size(px(15.0)).child(self.label))
            .children(self.hint.map(|h| hint_chip(h, &theme, lit)))
    }
}
