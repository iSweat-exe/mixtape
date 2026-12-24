//! Narrow layout (< 720 px): compact header, content, mini player and bottom navigation,
//! following the "Narrow window · 420 px" mockup.

use mixtape_theme::Color;
use mixtape_ui::components::{Avatar, Badge, Icon, Logo};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, ToHsla};

use crate::shell::{AppShell, Screen};

impl AppShell {
    pub(in crate::shell) fn narrow(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let current = self.screen;
        let online = self.online_friends().len();
        let tabs = [
            (Screen::Home, IconName::Home, t!("nav-home")),
            (Screen::Search, IconName::Search, t!("nav-search")),
            (Screen::Library, IconName::Library, t!("nav-library")),
            (Screen::Queue, IconName::Queue, t!("nav-queue-short")),
            (Screen::Friends, IconName::Friends, t!("nav-friends")),
        ];

        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .child(Logo::new().size(26.0).wordmark("mixtape"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(Badge::new(t!("friends-online", count = online)).dot())
                    .child(Avatar::new(self.me_peer()).diameter(36.0)),
            );

        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("main-narrow")
                    .track_scroll(&self.browse.scroll)
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap(px(20.0))
                    .overflow_y_scroll()
                    .px(px(18.0))
                    .pt(px(8.0))
                    .pb(px(24.0))
                    .child(header)
                    .child(self.page(cx)),
            )
            .child(self.mini_player(cx))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_none()
                    .h(px(64.0))
                    .px(px(8.0))
                    .pt(px(4.0))
                    .pb(px(6.0))
                    .bg(c.surface.mix(Color::BLACK, 0.3).alpha(0.9))
                    .border_t_1()
                    .border_color(c.text_primary.alpha(0.07))
                    .children(tabs.into_iter().map(|(screen, icon, label)| {
                        let active = current == screen;
                        div()
                            .id(SharedString::from(format!("tab-{screen:?}")))
                            .flex()
                            .flex_col()
                            .flex_1()
                            .items_center()
                            .justify_center()
                            .gap(px(4.0))
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .cursor_pointer()
                            .text_color(if active {
                                c.accent.hsla()
                            } else {
                                c.text_secondary.hsla()
                            })
                            .when(!active, |d| {
                                let fg = c.text_primary.hsla();
                                d.hover(move |s| s.text_color(fg))
                            })
                            .on_click(cx.listener(move |this, _, _, cx| this.navigate(screen, cx)))
                            .child(
                                Icon::new(icon)
                                    .size(px(20.0))
                                    .active(SharedString::from(format!("tabi-{screen:?}")), active),
                            )
                            .child(label)
                    })),
            )
    }
}
