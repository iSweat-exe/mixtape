//! Command palette: items, execution and dialog.

use super::*;

impl AppShell {
    pub(in crate::shell) fn palette_items(
        &self,
        cx: &App,
    ) -> Vec<PaletteItem> {
        let q = norm(self.inputs.palette.read(cx).value().as_ref());
        let ctrl = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl" };
        let light = cx.theme().kind == mixtape_theme::ThemeKind::Light;
        let mut out = vec![
            PaletteItem {
                group: 0,
                icon: IconName::Plus,
                label: t!("palette-new-playlist"),
                sub: String::new(),
                hint: format!("{ctrl} N"),
                action: PaletteAction::NewPlaylist,
            },
            PaletteItem {
                group: 0,
                icon: IconName::Import,
                label: t!("nav-import"),
                sub: String::new(),
                hint: format!("{ctrl} I"),
                action: PaletteAction::Import,
            },
            PaletteItem {
                group: 0,
                icon: IconName::Link,
                label: t!("palette-invite"),
                sub: String::new(),
                hint: String::new(),
                action: PaletteAction::Invite,
            },
            PaletteItem {
                group: 0,
                icon: IconName::Globe,
                label: t!("palette-diagnostics"),
                sub: String::new(),
                hint: String::new(),
                action: PaletteAction::Diagnostics,
            },
            PaletteItem {
                group: 0,
                icon: IconName::Eye,
                label: if light { t!("palette-dark") } else { t!("palette-light") },
                sub: String::new(),
                hint: String::new(),
                action: PaletteAction::ToggleTheme,
            },
            PaletteItem {
                group: 0,
                icon: IconName::Grid,
                label: t!("palette-shortcuts"),
                sub: String::new(),
                hint: "?".into(),
                action: PaletteAction::Shortcuts,
            },
        ];
        for p in &self.lib.playlists {
            out.push(PaletteItem {
                group: 1,
                icon: IconName::List,
                label: p.title.clone(),
                sub: if p.online > 0 {
                    format!(
                        "{} · {}",
                        t!("friend-tracks", count = p.track_count),
                        t!("lib-online", count = p.online)
                    )
                } else {
                    t!("friend-tracks", count = p.track_count)
                },
                hint: t!("palette-kind-playlist"),
                action: PaletteAction::Playlist(p.id),
            });
        }
        if !q.is_empty() {
            let mut seen = std::collections::HashSet::new();
            for r in self.services.catalog.values() {
                if seen.len() >= 6 {
                    break;
                }
                if (norm(&r.title).contains(&q) || norm(&r.artist).contains(&q))
                    && seen.insert(r.id.clone())
                {
                    out.push(PaletteItem {
                        group: 2,
                        icon: IconName::Album,
                        label: r.title.clone(),
                        sub: r.artist.clone(),
                        hint: t!("palette-kind-track"),
                        action: PaletteAction::Track(r.track_ref()),
                    });
                }
            }
        }
        for f in &self.social.friends {
            out.push(PaletteItem {
                group: 3,
                icon: IconName::User,
                label: crate::shell::widgets::person(f.pseudo.as_deref(), &f.user),
                sub: if f.online() { t!("net-online") } else { t!("net-offline") },
                hint: t!("palette-kind-friend"),
                action: PaletteAction::Friend(f.user),
            });
        }
        let mut items: Vec<PaletteItem> = out
            .into_iter()
            .filter(|it| q.is_empty() || norm(&format!("{} {}", it.label, it.sub)).contains(&q))
            .collect();
        if q.is_empty() {
            // Without a query: the commands and the first four playlists.
            let mut playlists = 0;
            items.retain(|it| match it.group {
                0 => true,
                1 => {
                    playlists += 1;
                    playlists <= 4
                }
                _ => false,
            });
        }
        items.sort_by_key(|it| it.group);
        items
    }

    pub(in crate::shell) fn run_palette(
        &mut self,
        action: PaletteAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_overlays(window, cx);
        match action {
            PaletteAction::NewPlaylist => {
                self.open_modal(Modal::NewPlaylist { color: 0, shared: false }, window, cx)
            }
            PaletteAction::Import => self.navigate(Screen::Import, cx),
            PaletteAction::Invite => self.invite_shortcut(window, cx),
            PaletteAction::Diagnostics => {
                self.settings_tab = crate::shell::settings_page::SettingsTab::Network;
                self.navigate(Screen::Settings, cx);
            }
            PaletteAction::ToggleTheme => {
                let light = cx.theme().kind == mixtape_theme::ThemeKind::Light;
                mixtape_ui::theme::set_choice(
                    ThemeChoice::Fixed(if light { "bobine-dark" } else { "bobine-light" }.into()),
                    cx,
                );
            }
            PaletteAction::Shortcuts => self.open_modal(Modal::Shortcuts, window, cx),
            PaletteAction::Playlist(id) => self.navigate(Screen::Shared(id), cx),
            PaletteAction::Track(t) => self.play_track_ref(&t, cx),
            PaletteAction::Friend(user) => self.navigate(Screen::Friend(user), cx),
        }
        cx.notify();
    }

    pub(in crate::shell) fn palette_dialog(
        &self,
        selected: usize,
        emit: &Emit,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let c = theme.colors.clone();
        let mono = theme.typography.font_mono.clone();
        let items = self.palette_items(cx);
        let q = self.inputs.palette.read(cx).value().to_string();
        let sel = selected.min(items.len().saturating_sub(1));
        let kbd = |text: String| {
            div()
                .flex()
                .items_center()
                .justify_center()
                .min_w(px(22.0))
                .h(px(22.0))
                .px(px(6.0))
                .rounded(px(5.0))
                .border_1()
                .border_b_2()
                .border_color(c.text_primary.alpha(0.14))
                .bg(c.text_primary.alpha(0.05))
                .font_family(mono.clone())
                .text_size(px(11.0))
                .text_color(c.text_secondary.hsla())
                .child(text)
        };
        let groups = [
            t!("palette-commands"),
            t!("palette-playlists"),
            t!("palette-tracks"),
            t!("palette-friends"),
        ];
        let mut list = div()
            .id("palette-list")
            .flex()
            .flex_col()
            .max_h(px(400.0))
            .overflow_y_scroll()
            .p(px(8.0));
        let mut last_group = None;
        for (i, it) in items.iter().enumerate() {
            if last_group != Some(it.group) {
                list = list.child(
                    div()
                        .px(px(10.0))
                        .pt(px(10.0))
                        .pb(px(6.0))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c.text_secondary.hsla())
                        .child(groups[it.group as usize].to_uppercase()),
                );
                last_group = Some(it.group);
            }
            let on = i == sel;
            let emit = emit.clone();
            list = list.child(
                div()
                    .id(("palette-item", i))
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .h(px(44.0))
                    .px(px(10.0))
                    .rounded(px(10.0))
                    .cursor_pointer()
                    .when(on, |d| {
                        d.bg(c.accent.alpha(0.1)).border_1().border_color(c.accent.alpha(0.25))
                    })
                    .on_click(move |_, window, cx| emit(Event::Pick(i), window, cx))
                    .child(
                        div()
                            .size(px(28.0))
                            .rounded(px(8.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .bg(if on { c.accent.alpha(0.16) } else { c.text_primary.alpha(0.06) })
                            .child(Icon::new(it.icon).size(px(16.0)).color(if on {
                                c.accent.hsla()
                            } else {
                                c.text_secondary.hsla()
                            })),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(14.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(it.label.clone()),
                            )
                            .when(!it.sub.is_empty(), |d| {
                                d.child(
                                    div()
                                        .truncate()
                                        .text_size(px(12.0))
                                        .text_color(c.text_secondary.hsla())
                                        .child(it.sub.clone()),
                                )
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(it.hint.clone()),
                    )
                    .when(on, |d| d.child(kbd(t!("key-enter")))),
            );
        }
        if items.is_empty() {
            list = list.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(6.0))
                    .py(px(40.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t!("palette-none", query = q.clone())),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(t!("palette-none-body")),
                    ),
            );
        }
        let ctrl = if cfg!(target_os = "macos") { "⌘" } else { "Ctrl" };
        div()
            .w(px(640.0))
            .rounded(px(16.0))
            .bg(c.surface_raised.alpha(0.96))
            .border_1()
            .border_color(c.text_primary.alpha(0.1))
            .shadow_lg()
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .h(px(56.0))
                    .px(px(18.0))
                    .border_b_1()
                    .border_color(c.text_primary.alpha(0.07))
                    .child(
                        div()
                            .flex_1()
                            .child(TextField::new(&self.inputs.palette).icon(IconName::Search)),
                    )
                    .child(kbd(t!("key-escape"))),
            )
            .child(list)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.0))
                    .h(px(40.0))
                    .px(px(18.0))
                    .border_t_1()
                    .border_color(c.text_primary.alpha(0.07))
                    .text_size(px(11.0))
                    .text_color(c.text_secondary.hsla())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(kbd("↑".into()))
                            .child(kbd("↓".into()))
                            .child(t!("palette-navigate")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(kbd(t!("key-enter")))
                            .child(t!("palette-open")),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .ml_auto()
                            .child(kbd(ctrl.into()))
                            .child(kbd("K".into()))
                            .child(t!("palette-close")),
                    ),
            )
            .into_any_element()
    }
}
