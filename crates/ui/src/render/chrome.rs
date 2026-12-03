//! Custom title bar, following the "per-platform window chrome" mockup.
//!
//! The bar content is the same everywhere; only the height, the place of the window
//! buttons and their behavior change:
//!
//! - macOS: native buttons, 78 px reserved on the left;
//! - Windows: three 46 px buttons on the right, handled by the system via
//!   `WindowControlArea` (drag, double-click, system menu, snap);
//! - Linux: client-side decorations, 46 px bar, buttons drawn by the app.
//!
//! **Interactive elements in the bar**: call `.occlude()` on them, otherwise the
//! system considers the click to be in the drag area.

use std::fmt;

use gpui::prelude::FluentBuilder;
use gpui::*;

use crate::{ActiveTheme, ToHsla};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    MacOs,
    Windows,
    Linux,
}

impl Platform {
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Linux
        }
    }

    /// Bar height: 38 px, 46 px for GNOME decorations.
    pub fn titlebar_height(self) -> Pixels {
        match self {
            Self::Linux => px(46.0),
            _ => px(38.0),
        }
    }
}

/// Window options to use with [`TitleBar`].
pub fn window_options(title: impl Into<SharedString>) -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(14.0), px(12.0))),
        }),
        window_decorations: Some(WindowDecorations::Client),
        // Below 720 px, the app switches to the narrow layout ("420 px" mockup).
        window_min_size: Some(size(px(360.0), px(480.0))),
        app_owns_titlebar_drag: true,
        ..Default::default()
    }
}

#[derive(IntoElement)]
pub struct TitleBar {
    children: Vec<AnyElement>,
    /// Bar tint (same glass as the sidebar over an image background).
    background: Option<Hsla>,
    border: Option<Hsla>,
}

impl fmt::Debug for TitleBar {
    fn fmt(
        &self,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.debug_struct("TitleBar").field("children", &self.children.len()).finish()
    }
}

impl TitleBar {
    pub fn new() -> Self {
        Self { children: Vec::new(), background: None, border: None }
    }

    /// Bar background; without a call, the bar stays transparent.
    pub fn background(
        mut self,
        color: Hsla,
    ) -> Self {
        self.background = Some(color);
        self
    }

    pub fn border(
        mut self,
        color: Hsla,
    ) -> Self {
        self.border = Some(color);
        self
    }
}

impl Default for TitleBar {
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for TitleBar {
    fn extend(
        &mut self,
        elements: impl IntoIterator<Item = AnyElement>,
    ) {
        self.children.extend(elements);
    }
}

impl RenderOnce for TitleBar {
    fn render(
        self,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let platform = Platform::current();
        let active = window.is_window_active();
        let maximized = window.is_maximized();
        // Inactive window: content at 70 %, as in the mockup.
        let content_opacity = if active { 1.0 } else { 0.7 };

        let bar = div()
            .id("titlebar")
            .flex()
            .flex_row()
            .flex_none()
            .items_center()
            .w_full()
            .h(platform.titlebar_height())
            .gap(px(theme.space.md))
            .window_control_area(WindowControlArea::Drag)
            .when_some(self.background, |d, bg| d.bg(bg))
            .when_some(self.border, |d, c| d.border_b_1().border_color(c))
            .when(platform == Platform::MacOs, |d| d.pl(px(78.0)))
            .when(platform != Platform::MacOs, |d| d.pl(px(theme.space.md)))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(px(theme.space.md))
                    .opacity(content_opacity)
                    .children(self.children),
            );

        match platform {
            // Windows handles dragging, double-click and the system menu itself in the Drag area.
            Platform::Windows => bar.child(windows_controls(maximized, &theme)),
            Platform::MacOs => bar.on_mouse_down(MouseButton::Left, |event, window, _| {
                if event.click_count == 2 {
                    window.titlebar_double_click();
                } else {
                    window.start_window_move();
                }
            }),
            Platform::Linux => bar
                .on_mouse_down(MouseButton::Left, |event, window, _| {
                    if event.click_count == 2 {
                        window.zoom_window();
                    } else {
                        window.start_window_move();
                    }
                })
                .on_mouse_down(MouseButton::Right, |event, window, _| {
                    window.show_window_menu(event.position);
                })
                .child(linux_controls(maximized, &theme)),
        }
    }
}

/// Glyphs from the Segoe Fluent Icons font, like Windows 11 apps.
fn windows_controls(
    maximized: bool,
    theme: &mixtape_theme::Theme,
) -> impl IntoElement {
    let button = |id: &'static str, glyph: &'static str, area: WindowControlArea| {
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .w(px(46.0))
            .h_full()
            .font_family("Segoe Fluent Icons")
            .text_size(px(10.0))
            .text_color(theme.colors.text_primary.hsla())
            .occlude()
            .window_control_area(area)
            .child(glyph)
    };
    let hover = theme.colors.text_primary.alpha(0.08);
    div()
        .flex()
        .flex_row()
        .h_full()
        .flex_none()
        .child(button("win-min", "\u{e921}", WindowControlArea::Min).hover(move |s| s.bg(hover)))
        .child(
            button(
                "win-max",
                if maximized { "\u{e923}" } else { "\u{e922}" },
                WindowControlArea::Max,
            )
            .hover(move |s| s.bg(hover)),
        )
        .child(
            button("win-close", "\u{e8bb}", WindowControlArea::Close)
                .hover(|s| s.bg(rgb(0xC42B1C)).text_color(rgb(0xFFFFFF))),
        )
}

fn linux_controls(
    maximized: bool,
    theme: &mixtape_theme::Theme,
) -> impl IntoElement {
    let fg = theme.colors.text_primary.hsla();
    let hover = theme.colors.text_primary.alpha(0.12);
    let button = move |id: &'static str, label: &'static str| {
        div()
            .id(id)
            .flex()
            .items_center()
            .justify_center()
            .size(px(24.0))
            .rounded_full()
            .text_color(fg)
            .text_size(px(12.0))
            .occlude()
            .hover(move |s| s.bg(hover))
            .child(label)
    };
    div()
        .flex()
        .flex_row()
        .gap(px(8.0))
        .pr(px(12.0))
        .child(button("lx-min", "–").on_click(|_, window, _| window.minimize_window()))
        .child(
            button("lx-max", if maximized { "❐" } else { "□" })
                .on_click(|_, window, _| window.zoom_window()),
        )
        .child(button("lx-close", "✕").on_click(|_, window, _| window.remove_window()))
}
