use std::fmt;
use std::sync::Arc;

use gpui::prelude::FluentBuilder;
use gpui::*;
use mixtape_motion::{dur, fade, interact, lerp_color};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;
type Content = Box<dyn FnOnce(f32) -> Vec<AnyElement> + 'static>;
type Decorate = Box<dyn FnOnce(Stateful<Div>) -> Stateful<Div> + 'static>;

/// Clickable surface whose background and tint slide between rest, hover and active
/// state (instead of switching at once). Styled like a `div`; a click presses the
/// surface in by one pixel when `sink` is requested.
///
/// For what `Surface` does not cover (tooltip, drag and drop, right click),
/// `decorate` gives access to the underlying element.
#[derive(IntoElement)]
pub struct Surface {
    id: ElementId,
    style: StyleRefinement,
    children: Vec<AnyElement>,
    rest_bg: Option<Hsla>,
    hover_bg: Option<Hsla>,
    active_bg: Option<Hsla>,
    rest_fg: Option<Hsla>,
    hover_fg: Option<Hsla>,
    active_fg: Option<Hsla>,
    active: bool,
    sink: bool,
    lift: f32,
    hover_shadow: Option<Hsla>,
    content: Option<Content>,
    on_click: Option<ClickHandler>,
    decorate: Option<Decorate>,
}

impl fmt::Debug for Surface {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.debug_struct("Surface")
            .field("id", &self.id)
            .field("active", &self.active)
            .finish()
    }
}

impl Surface {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            children: Vec::new(),
            rest_bg: None,
            hover_bg: None,
            active_bg: None,
            rest_fg: None,
            hover_fg: None,
            active_fg: None,
            active: false,
            sink: false,
            lift: 0.0,
            hover_shadow: None,
            content: None,
            on_click: None,
            decorate: None,
        }
    }

    /// Background at rest (transparent by default).
    pub fn rest_bg(
        mut self,
        color: Hsla,
    ) -> Self {
        self.rest_bg = Some(color);
        self
    }

    pub fn hover_bg(
        mut self,
        color: Hsla,
    ) -> Self {
        self.hover_bg = Some(color);
        self
    }

    /// Background of the active state (current page, chosen item).
    pub fn active_bg(
        mut self,
        color: Hsla,
    ) -> Self {
        self.active_bg = Some(color);
        self
    }

    pub fn rest_fg(
        mut self,
        color: Hsla,
    ) -> Self {
        self.rest_fg = Some(color);
        self
    }

    pub fn hover_fg(
        mut self,
        color: Hsla,
    ) -> Self {
        self.hover_fg = Some(color);
        self
    }

    pub fn active_fg(
        mut self,
        color: Hsla,
    ) -> Self {
        self.active_fg = Some(color);
        self
    }

    /// Active state: background and tint slide toward `active_*`, hover fades out.
    pub fn active(
        mut self,
        active: bool,
    ) -> Self {
        self.active = active;
        self
    }

    /// The surface sinks by one pixel while pressed.
    pub fn sink(mut self) -> Self {
        self.sink = true;
        self
    }

    /// On hover, the surface lifts by `px` pixels.
    pub fn lift(
        mut self,
        px: f32,
    ) -> Self {
        self.lift = px;
        self
    }

    /// Drop shadow that appears on hover (in the given color).
    pub fn hover_shadow(
        mut self,
        color: Hsla,
    ) -> Self {
        self.hover_shadow = Some(color);
        self
    }

    /// Content depending on the hover progress (0 to 1): a cover that animates, a
    /// button that appears. Appended after the children already placed.
    pub fn content(
        mut self,
        build: impl FnOnce(f32) -> Vec<AnyElement> + 'static,
    ) -> Self {
        self.content = Some(Box::new(build));
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    /// Access to the underlying element for the rest (tooltip, drag, right click).
    /// `on_hover` is already taken by the surface.
    pub fn decorate(
        mut self,
        f: impl FnOnce(Stateful<Div>) -> Stateful<Div> + 'static,
    ) -> Self {
        self.decorate = Some(Box::new(f));
        self
    }
}

impl Styled for Surface {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Surface {
    fn extend(
        &mut self,
        elements: impl IntoIterator<Item = AnyElement>,
    ) {
        self.children.extend(elements);
    }
}

/// Color from rest to hover, then to active. `None` if nothing is defined.
fn blend(
    rest: Option<Hsla>,
    hover: Option<Hsla>,
    active: Option<Hsla>,
    hover_t: f32,
    active_t: f32,
) -> Option<Hsla> {
    let base = rest.or(hover).or(active)?;
    let with_hover = lerp_color(base, hover.unwrap_or(base), hover_t);
    Some(lerp_color(with_hover, active.unwrap_or(with_hover), active_t))
}

impl RenderOnce for Surface {
    fn render(
        self,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let motion = interact(&self.id, window, cx);
        let active_key = ElementId::NamedChild(Arc::new(self.id.clone()), "active".into());
        let active_t = fade(active_key, f32::from(u8::from(self.active)), dur::BASE, window, cx);
        // An active element no longer reacts to hover.
        let hover_t = motion.hover * (1.0 - active_t);
        let bg = blend(
            Some(self.rest_bg.unwrap_or_else(transparent_black)),
            self.hover_bg,
            self.active_bg,
            hover_t,
            active_t,
        );
        let fg = blend(self.rest_fg, self.hover_fg, self.active_fg, hover_t, active_t);

        let mut el = div().id(self.id);
        el.style().refine(&self.style);
        let sink = if self.sink { motion.press } else { 0.0 };
        let offset = sink - self.lift * hover_t;
        let extra = self.content.map(|build| build(hover_t)).unwrap_or_default();
        let shadow = self.hover_shadow.filter(|_| hover_t > 0.0).map(|color| {
            vec![BoxShadow {
                color: color.opacity(hover_t),
                offset: point(px(0.0), px(8.0)),
                blur_radius: px(24.0),
                spread_radius: px(0.0),
                inset: false,
            }]
        });
        motion
            .attach(el)
            .when_some(bg, |d, c| d.bg(c))
            .when_some(fg, |d, c| d.text_color(c))
            .when(offset != 0.0, |d| d.top(px(offset)))
            .when_some(shadow, |d, s| d.shadow(s))
            .when_some(self.on_click, |d, h| d.on_click(h))
            .when_some(self.decorate, |d, f| f(d))
            .children(self.children)
            .children(extra)
    }
}
