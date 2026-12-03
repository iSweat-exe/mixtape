use std::fmt;
use std::rc::Rc;

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::components::{Menu, MenuItem, select_box};

type ToggleHandler = Rc<dyn Fn(&bool, &mut Window, &mut App) + 'static>;
type SelectHandler = Rc<dyn Fn(&usize, &mut Window, &mut App) + 'static>;

/// Drop-down list: a closed select box that opens a menu under it.
///
/// The component holds no state: the caller keeps whether it is open (`open`), flips it in
/// `on_toggle` (called with the wanted state: a click on the box, a click outside, Escape)
/// and applies the choice in `on_select` (called with the index of the entry).
#[derive(IntoElement)]
pub struct Dropdown {
    id: ElementId,
    value: SharedString,
    entries: Vec<(SharedString, bool)>,
    open: bool,
    width: f32,
    max_height: f32,
    on_toggle: Option<ToggleHandler>,
    on_select: Option<SelectHandler>,
}

impl fmt::Debug for Dropdown {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.debug_struct("Dropdown")
            .field("id", &self.id)
            .field("value", &self.value)
            .field("open", &self.open)
            .finish_non_exhaustive()
    }
}

impl Dropdown {
    /// `value` is the label shown in the closed box.
    pub fn new(
        id: impl Into<ElementId>,
        value: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            value: value.into(),
            entries: Vec::new(),
            open: false,
            width: 220.0,
            max_height: 320.0,
            on_toggle: None,
            on_select: None,
        }
    }

    /// An entry of the list; `selected` marks the current choice.
    pub fn entry(
        mut self,
        label: impl Into<SharedString>,
        selected: bool,
    ) -> Self {
        self.entries.push((label.into(), selected));
        self
    }

    pub fn open(
        mut self,
        open: bool,
    ) -> Self {
        self.open = open;
        self
    }

    pub fn width(
        mut self,
        width: f32,
    ) -> Self {
        self.width = width;
        self
    }

    pub fn on_toggle(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }

    pub fn on_select(
        mut self,
        handler: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Dropdown {
    fn render(
        self,
        _: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let open = self.open;
        let toggle = self.on_toggle;
        let select = self.on_select;
        let trigger = select_box((self.id.clone(), "box"), self.value, cx)
            .w(px(self.width))
            .when_some(toggle.clone(), |d, toggle| {
                d.on_click(move |_, window, cx| toggle(&!open, window, cx))
            });
        let menu = open.then(|| {
            let mut menu = Menu::new((self.id.clone(), "menu"))
                .width(self.width)
                .max_height(self.max_height);
            for (i, (label, selected)) in self.entries.into_iter().enumerate() {
                let select = select.clone();
                let toggle = toggle.clone();
                menu = menu.item(
                    MenuItem::new(
                        (self.id.clone(), SharedString::from(format!("item-{i}"))),
                        label,
                    )
                    .checked(selected)
                    .on_click(move |_, window, cx| {
                        if let Some(select) = &select {
                            select(&i, window, cx);
                        }
                        if let Some(toggle) = &toggle {
                            toggle(&false, window, cx);
                        }
                    }),
                );
            }
            // Drawn above what follows, and closed by a click anywhere else.
            let close = toggle.clone();
            deferred(
                div()
                    .absolute()
                    .top(px(40.0))
                    .left_0()
                    .occlude()
                    .on_mouse_down_out(move |_, window, cx| {
                        if let Some(close) = &close {
                            close(&false, window, cx);
                        }
                    })
                    .child(menu),
            )
            .with_priority(1)
        });
        div().relative().w(px(self.width)).child(trigger).children(menu)
    }
}
