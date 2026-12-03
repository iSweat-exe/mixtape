//! Sidebar, full (240 px) or collapsed (72 px).

use mixtape_theme::{Color, ThemeKind};
use mixtape_ui::components::{Avatar, Cover, Icon, IconButton, Logo, Surface};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla};

use crate::shell::{AppShell, Screen};

impl AppShell {
    fn nav_items() -> [(Screen, IconName, String); 4] {
        [
            (Screen::Home, IconName::Home, t!("nav-home")),
            (Screen::Search, IconName::Search, t!("nav-search")),
            (Screen::Library, IconName::Library, t!("nav-library")),
            (Screen::Queue, IconName::Queue, t!("nav-queue")),
        ]
    }

    pub(in crate::shell) fn sidebar(
        &self,
        collapsed: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        // Slightly darker than the surface in dark theme, barely in light theme.
        let darken = if theme.kind == ThemeKind::Dark { 0.3 } else { 0.03 };
        // Over an image background (cover, image, video), a light veil with no hard edge:
        // the background continues under the bar instead of stopping at it.
        let over_image = self.visuals.current.is_some();
        let bg = if over_image {
            c.surface.mix(Color::BLACK, darken).alpha(0.22)
        } else {
            c.surface.mix(Color::BLACK, darken).alpha(0.62)
        };
        let divider = c.text_primary.alpha(if over_image { 0.03 } else { 0.07 });

        let shell = div()
            .flex()
            .flex_col()
            .flex_none()
            .h_full()
            .overflow_hidden()
            .bg(bg)
            .border_r_1()
            .border_color(divider)
            .pt(px(20.0))
            .pb(px(16.0))
            .gap(px(22.0));

        if collapsed {
            shell.w(px(72.0)).items_center().children(self.sidebar_collapsed(cx))
        } else {
            shell.w(px(240.0)).px(px(12.0)).children(self.sidebar_full(cx))
        }
    }

    fn sidebar_full(
        &self,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let theme = cx.theme();
        let c = &theme.colors;
        let current = self.screen;
        let active_bg = c.surface_raised.mix(c.text_primary, 0.04).hsla();
        let hover_bg = c.text_primary.alpha(0.05);
        let divider = c.text_primary.alpha(0.07);

        let nav = div().flex().flex_col().gap(px(2.0)).children(Self::nav_items().into_iter().map(
            |(screen, icon, label)| {
                let active = current == screen;
                Surface::new(SharedString::from(format!("nav-{screen:?}")))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .h(px(40.0))
                    .px(px(12.0))
                    .rounded(px(8.0))
                    .cursor_pointer()
                    .hover_bg(hover_bg)
                    .active_bg(active_bg)
                    .rest_fg(c.text_secondary.hsla())
                    .hover_fg(c.text_primary.hsla())
                    .active_fg(c.text_primary.hsla())
                    .active(active)
                    .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                    .child({
                        let icon = Icon::new(icon)
                            .active(SharedString::from(format!("navi-{screen:?}")), active);
                        if active { icon.color(c.accent.hsla()) } else { icon }
                    })
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| this.navigate(screen, cx)))
            },
        ));

        let playlists = self.sidebar_full_playlists(active_bg, current, hover_bg, cx);

        let import = Surface::new("import")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.0))
            .px(px(12.0))
            .py(px(10.0))
            .rounded(px(10.0))
            .border_1()
            .border_dashed()
            .border_color(c.text_primary.alpha(0.18))
            .text_size(px(13.0))
            .rest_fg(c.text_secondary.hsla())
            .hover_fg(c.text_primary.hsla())
            .cursor_pointer()
            .hover_bg(hover_bg)
            .on_click(cx.listener(|this, _, _, cx| this.navigate(Screen::Import, cx)))
            .child(Icon::new(IconName::Import).size(px(16.0)))
            .child(t!("nav-import"));

        let me = self.me_peer();
        let footer = self.sidebar_full_footer(current, divider, me, cx);

        vec![
            div().px(px(8.0)).child(Logo::new().wordmark("mixtape")).into_any_element(),
            nav.into_any_element(),
            playlists.into_any_element(),
            import.into_any_element(),
            footer.into_any_element(),
        ]
    }

    fn sidebar_full_playlists(
        &self,
        active_bg: Hsla,
        current: Screen,
        hover_bg: Hsla,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let c = &theme.colors;
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(px(6.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(12.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.text_secondary.hsla())
                            .child(t!("sidebar-shared").to_uppercase()),
                    )
                    .child(div().flex_1())
                    .child(self.join_button(cx))
                    .child(
                        IconButton::new("new-playlist", IconName::Plus, t!("sidebar-new-playlist"))
                            .size(px(28.0), px(16.0))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_modal(
                                    crate::shell::overlay::Modal::NewPlaylist {
                                        color: 3,
                                        shared: true,
                                    },
                                    window,
                                    cx,
                                )
                            })),
                    ),
            )
            .child(
                div()
                    .id("sidebar-playlists")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap(px(2.0))
                    .overflow_y_scroll()
                    .on_drag_move(cx.listener(
                        |this, ev: &DragMoveEvent<crate::shell::dragdrop::DraggedTracks>, _, cx| {
                            let n = ev.drag(cx).tracks.len();
                            if this.drag.count != n {
                                this.drag.count = n;
                                cx.notify();
                            }
                        },
                    ))
                    .children(self.lib.playlists.iter().enumerate().map(|(i, p)| {
                        let active = current == Screen::Shared(p.id);
                        let can_edit = p.can_edit();
                        let group = SharedString::from(format!("sb-pl-{i}"));
                        let accent = c.accent;
                        let drop_label = if can_edit {
                            t!("drop-add", count = self.drag.count.max(1))
                        } else {
                            t!("drop-read-only")
                        };
                        div()
                            .id(("playlist", i))
                            .group(group.clone())
                            .relative()
                            .when(can_edit, |d| {
                                d.drag_over::<crate::shell::dragdrop::DraggedTracks>(
                                    move |s, _, _, _| {
                                        s.border_1()
                                            .border_color(accent.hsla())
                                            .bg(accent.alpha(0.1))
                                    },
                                )
                                .on_drop(cx.listener(
                                    move |this,
                                          d: &crate::shell::dragdrop::DraggedTracks,
                                          _,
                                          cx| {
                                        this.add_tracks_to(i, &d.tracks, cx);
                                    },
                                ))
                                .drag_over::<crate::shell::pages::DraggedRow>(move |s, _, _, _| {
                                    s.border_1().border_color(accent.hsla()).bg(accent.alpha(0.1))
                                })
                                .on_drop(cx.listener(
                                    move |this, d: &crate::shell::pages::DraggedRow, _, cx| {
                                        let tracks = this.target_tracks(
                                            crate::shell::overlay::MenuTarget::QueueRow(d.index),
                                        );
                                        this.add_tracks_to(i, &tracks, cx);
                                    },
                                ))
                            })
                            .when(!can_edit, |d| {
                                d.drag_over::<crate::shell::dragdrop::DraggedTracks>(
                                    |s, _, _, _| s.cursor_not_allowed().opacity(0.55),
                                )
                            })
                            .child(
                                div()
                                    .absolute()
                                    .right(px(8.0))
                                    .top(px(4.0))
                                    .px(px(8.0))
                                    .py(px(2.0))
                                    .rounded(px(6.0))
                                    .bg(c.surface_raised.hsla())
                                    .text_size(px(11.0))
                                    .text_color(if can_edit {
                                        c.accent.hsla()
                                    } else {
                                        c.text_secondary.hsla()
                                    })
                                    .invisible()
                                    .group_drag_over::<crate::shell::dragdrop::DraggedTracks>(
                                        group.clone(),
                                        |s| s.visible(),
                                    )
                                    .child(drop_label),
                            )
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .px(px(12.0))
                            .py(px(6.0))
                            .rounded(px(8.0))
                            .cursor_pointer()
                            .when(active, |d| d.bg(active_bg))
                            .when(!active, |d| d.hover(move |s| s.bg(hover_bg)))
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.open_lib_playlist(i, cx)),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                                    this.open_menu(
                                        crate::shell::overlay::MenuTarget::Playlist(i),
                                        ev.position,
                                        Anchor::TopLeft,
                                        window,
                                        cx,
                                    )
                                }),
                            )
                            .child(
                                Cover::new(p.monogram.clone(), p.color)
                                    .size(px(32.0))
                                    .image(self.playlist_image(p)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .whitespace_nowrap()
                                            .text_size(px(13.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(p.title.clone()),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .whitespace_nowrap()
                                            .text_size(px(12.0))
                                            .text_color(c.text_secondary.hsla())
                                            .child(p.status.clone()),
                                    ),
                            )
                    })),
            )
    }

    fn sidebar_full_footer(
        &self,
        current: Screen,
        divider: Hsla,
        me: mixtape_ui::components::Peer,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = cx.theme();
        let c = &theme.colors;
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.0))
            .px(px(8.0))
            .pt(px(14.0))
            .border_t_1()
            .border_color(divider)
            .child(Avatar::new(me.clone()).diameter(32.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .whitespace_nowrap()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(me.name),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .whitespace_nowrap()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(t!("presence-online-direct")),
                    ),
            )
            .child(
                IconButton::new("switch-profile", IconName::Users, t!("profile-switch"))
                    .size(px(32.0), px(18.0))
                    .on_click(cx.listener(|this, _, _, cx| this.switch_profile(cx))),
            )
            .child(
                IconButton::new("settings", IconName::Settings, t!("nav-settings"))
                    .size(px(32.0), px(18.0))
                    .active(current == Screen::Settings)
                    .on_click(cx.listener(|this, _, _, cx| this.navigate(Screen::Settings, cx))),
            )
    }

    fn sidebar_collapsed(
        &self,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let theme = cx.theme();
        let c = &theme.colors;
        let current = self.screen;
        let active_bg = c.surface_raised.mix(c.text_primary, 0.04).hsla();
        let hover_bg = c.text_primary.alpha(0.05);
        let divider = c.text_primary.alpha(0.07);
        let cell = |id: SharedString| {
            Surface::new(id)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(44.0))
                .rounded(px(10.0))
                .cursor_pointer()
        };

        let nav = div().flex().flex_col().gap(px(4.0)).children(Self::nav_items().into_iter().map(
            |(screen, icon, label)| {
                let active = current == screen;
                let tip = SharedString::from(label);
                cell(SharedString::from(format!("navc-{screen:?}")))
                    .hover_bg(hover_bg)
                    .active_bg(active_bg)
                    .rest_fg(c.text_secondary.hsla())
                    .hover_fg(c.text_primary.hsla())
                    .active_fg(c.accent.hsla())
                    .active(active)
                    .decorate(move |d| d.tooltip(move |_, cx| tooltip(tip.clone(), cx)))
                    .on_click(cx.listener(move |this, _, _, cx| this.navigate(screen, cx)))
                    .child(
                        Icon::new(icon)
                            .size(px(20.0))
                            .active(SharedString::from(format!("navci-{screen:?}")), active),
                    )
            },
        ));

        let playlists = div()
            .id("sidebar-playlists-collapsed")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .items_center()
            .gap(px(4.0))
            .pt(px(14.0))
            .w(px(44.0))
            .border_t_1()
            .border_color(divider)
            .overflow_y_scroll()
            .child(
                IconButton::new("new-playlist-c", IconName::Plus, t!("sidebar-new-playlist"))
                    .size(px(44.0), px(18.0)),
            )
            .children(self.lib.playlists.iter().enumerate().map(|(i, p)| {
                let tip = SharedString::from(p.title.clone());
                cell(SharedString::from(format!("plc-{i}")))
                    .hover_bg(hover_bg)
                    .active_bg(active_bg)
                    .active(current == Screen::Shared(p.id))
                    .decorate(move |d| d.tooltip(move |_, cx| tooltip(tip.clone(), cx)))
                    .on_click(cx.listener(move |this, _, _, cx| this.open_lib_playlist(i, cx)))
                    .child(
                        Cover::new(p.monogram.clone(), p.color)
                            .size(px(32.0))
                            .image(self.playlist_image(p)),
                    )
            }));

        let import_tip = SharedString::from(t!("nav-import"));
        let import = cell("import-c".into())
            .border_1()
            .border_dashed()
            .border_color(c.text_primary.alpha(0.18))
            .rest_fg(c.text_secondary.hsla())
            .hover_fg(c.text_primary.hsla())
            .hover_bg(hover_bg)
            .decorate(move |d| d.tooltip(move |_, cx| tooltip(import_tip.clone(), cx)))
            .on_click(cx.listener(|this, _, _, cx| this.navigate(Screen::Import, cx)))
            .child(Icon::new(IconName::Import));

        let footer = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.0))
            .pt(px(14.0))
            .w(px(44.0))
            .border_t_1()
            .border_color(divider)
            .child(Avatar::new(self.me_peer()).diameter(32.0))
            .child(
                IconButton::new("switch-profile-c", IconName::Users, t!("profile-switch"))
                    .size(px(44.0), px(18.0))
                    .on_click(cx.listener(|this, _, _, cx| this.switch_profile(cx))),
            )
            .child(
                IconButton::new("settings-c", IconName::Settings, t!("nav-settings"))
                    .size(px(44.0), px(18.0))
                    .active(current == Screen::Settings)
                    .on_click(cx.listener(|this, _, _, cx| this.navigate(Screen::Settings, cx))),
            );

        vec![
            cell("logo-c".into())
                .on_click(cx.listener(|this, _, _, cx| this.navigate(Screen::Home, cx)))
                .child(Logo::new())
                .into_any_element(),
            nav.into_any_element(),
            playlists.into_any_element(),
            import.into_any_element(),
            footer.into_any_element(),
        ]
    }
}

fn tooltip(
    text: SharedString,
    cx: &mut App,
) -> AnyView {
    cx.new(|_| crate::shell::pages::Tip(text)).into()
}
