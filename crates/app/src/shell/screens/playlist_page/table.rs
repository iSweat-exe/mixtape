//! Track table of the playlist page.

use super::*;

impl AppShell {
    pub(super) fn track_table(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let filter = self.inputs.playlist_filter.read(cx).value().to_lowercase();
        let now_title = self.now_playing().map(|n| n.title);
        let playing = self.is_playing();
        let premium = self.services.spotify.can_stream();
        let selecting = !self.lib.selected_rows.is_empty();
        let theme = cx.theme();
        let c = &theme.colors;
        let mono = theme.typography.font_mono.clone();
        // Computed once per render, not once per row.
        let you = t!("you");
        let hover = c.text_primary.alpha(0.04);
        let header = div()
            .flex()
            .items_center()
            .gap(px(14.0))
            .h(px(36.0))
            .px(px(14.0))
            .border_b_1()
            .border_color(c.text_primary.alpha(0.08))
            .child(Self::header_cell("#".into(), cx).w(px(COL_NUM)))
            .child(Self::header_cell(t!("pl-col-title"), cx).flex_1())
            .child(Self::header_cell(t!("pl-col-source"), cx).w(px(COL_SOURCE)))
            .child(Self::header_cell(t!("pl-col-added"), cx).w(px(COL_ADDED)))
            .child(
                Self::header_cell(t!("pl-col-duration"), cx)
                    .w(px(COL_DURATION))
                    .flex()
                    .justify_end(),
            );
        // Multi-selection drag: tracks and label computed once per render, then
        // shared (Arc) across the selected rows.
        let selection: Option<(std::sync::Arc<[_]>, SharedString)> =
            (self.lib.selected_rows.len() > 1).then(|| {
                let tracks: std::sync::Arc<[_]> = self
                    .lib
                    .selected_rows
                    .iter()
                    .filter_map(|r| self.lib.playlist_rows.get(*r))
                    .map(|r| r.track.clone())
                    .collect();
                let label: SharedString = t!("drag-tracks", count = tracks.len()).into();
                (tracks, label)
            });
        let rows = self
            .lib
            .playlist_rows
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                filter.is_empty()
                    || r.title.to_lowercase().contains(&filter)
                    || r.artist.to_lowercase().contains(&filter)
            })
            .map(|(i, r)| {
                let current = now_title.as_deref() == Some(r.title.as_str());
                let unavailable = matches!(r.state, RowState::NeedsPremium { .. }) && !premium;
                let pending = r.state == RowState::PendingOffline;
                let selected = self.lib.selected_rows.contains(&i);
                let added = r.added_by.clone().unwrap_or_else(|| you.clone());
                // Spotify track played elsewhere for lack of Premium.
                let read_via = r.provider == ProviderId::Spotify && !premium && !unavailable;
                let (mono_text, mono_color) = crate::library::placeholder(&r.title, &r.track.id);
                let art = self.row_artwork(&r.track);
                let num: AnyElement = if selecting {
                    checkbox(selected, cx).into_any_element()
                } else if current && playing {
                    Equalizer::new(("pl-eq", i)).into_any_element()
                } else if unavailable {
                    div()
                        .text_color(c.danger.hsla())
                        .child(Icon::new(IconName::AlertCircle).size(px(16.0)))
                        .into_any_element()
                } else {
                    div().child((i + 1).to_string()).into_any_element()
                };
                let title_block = div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.0))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if current {
                                c.accent.hsla()
                            } else if unavailable {
                                c.text_secondary.hsla()
                            } else {
                                c.text_primary.hsla()
                            })
                            .child(if unavailable {
                                format!("{} · {}", r.title, r.artist)
                            } else {
                                r.title.clone()
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(13.0))
                            .line_height(relative(1.35))
                            .text_color(if pending {
                                c.accent.hsla()
                            } else {
                                c.text_secondary.hsla()
                            })
                            .child(if unavailable {
                                let score = match r.state {
                                    RowState::NeedsPremium { score } => score,
                                    _ => 0,
                                };
                                t!("pl-needs-premium", score = score)
                            } else if pending {
                                t!("pl-pending")
                            } else {
                                r.artist.clone()
                            }),
                    )
                    .when(unavailable, |d| {
                        d.child(
                            div()
                                .flex()
                                .gap(px(8.0))
                                .pt(px(6.0))
                                .child(
                                    div()
                                        .id(("pl-use", i))
                                        .flex()
                                        .items_center()
                                        .h(px(26.0))
                                        .px(px(12.0))
                                        .rounded_full()
                                        .bg(c.accent.hsla())
                                        .text_color(c.on_accent.hsla())
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.accept_pending_match(cx);
                                        }))
                                        .child(t!("pl-use")),
                                )
                                .child(
                                    div()
                                        .id(("pl-compare", i))
                                        .flex()
                                        .items_center()
                                        .h(px(26.0))
                                        .px(px(12.0))
                                        .rounded_full()
                                        .border_1()
                                        .border_color(c.text_primary.alpha(0.18))
                                        .text_size(px(13.0))
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            cx.stop_propagation();
                                            this.open_modal(
                                                Modal::Replace { row: i, remember: true },
                                                window,
                                                cx,
                                            )
                                        }))
                                        .child(t!("pl-compare")),
                                ),
                        )
                    });
                // Multi-selection: the payload is built only once (above).
                let dragged = match &selection {
                    Some((tracks, label)) if selected => crate::shell::dragdrop::DraggedTracks {
                        tracks: tracks.clone(),
                        label: label.clone(),
                    },
                    _ => crate::shell::dragdrop::DraggedTracks {
                        tracks: std::sync::Arc::from(vec![r.track.clone()]),
                        label: r.title.clone().into(),
                    },
                };
                div()
                    .id(("pl-row", i))
                    .on_drag(dragged, |d, _, _, cx| {
                        cx.new(|_| crate::shell::pages::DragGhost(d.label.clone()))
                    })
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .min_h(px(60.0))
                    .px(px(14.0))
                    .py(px(if unavailable { 12.0 } else { 6.0 }))
                    .rounded(px(10.0))
                    .border_1()
                    .text_size(px(14.0))
                    .map(|d| {
                        if current {
                            d.bg(c.accent.alpha(0.13)).border_color(c.accent.alpha(0.55))
                        } else if selected {
                            d.bg(c.accent.alpha(0.08)).border_color(c.accent.alpha(0.4))
                        } else if unavailable {
                            d.bg(c.surface_raised.alpha(0.6)).border_color(transparent_black())
                        } else if pending {
                            d.border_dashed().border_color(c.text_primary.alpha(0.22))
                        } else {
                            d.border_color(transparent_black()).hover(move |s| s.bg(hover))
                        }
                    })
                    .on_click(
                        cx.listener(move |this, ev: &ClickEvent, _, cx| this.click_row(i, ev, cx)),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                            let target = if this.lib.selected_rows.len() > 1
                                && this.lib.selected_rows.contains(&i)
                            {
                                MenuTarget::Selection
                            } else {
                                this.lib.selected_rows.clear();
                                MenuTarget::PlaylistRow(i)
                            };
                            this.open_menu(target, ev.position, Anchor::TopLeft, window, cx)
                        }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .w(px(COL_NUM))
                            .text_color(c.text_secondary.hsla())
                            .child(num),
                    )
                    .child(
                        Cover::new(mono_text, mono_color).image(art).size(px(44.0)).radius(px(6.0)),
                    )
                    .child(title_block)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_none()
                            .w(px(COL_SOURCE))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(7.0))
                                    .child(icons::service_icon(r.provider))
                                    .child(crate::shell::provider_label(r.provider)),
                            )
                            .when(read_via, |d| {
                                d.child(
                                    div()
                                        .pl(px(21.0))
                                        .text_size(px(12.0))
                                        .text_color(c.text_secondary.hsla())
                                        .child(t!("pl-read-via", service = "YT Music")),
                                )
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(px(8.0))
                            .w(px(COL_ADDED))
                            .when_some(r.added_by_key, |d, key| {
                                let peer = crate::shell::widgets::peer_for(&added, &key, None);
                                d.child(div().flex_none().child(Avatar::new(peer).diameter(20.0)))
                            })
                            .child(div().min_w_0().truncate().child(added)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .justify_end()
                            .w(px(COL_DURATION))
                            .font_family(mono.clone())
                            .text_size(px(13.0))
                            .child(format_duration(r.duration_ms)),
                    )
            })
            .collect::<Vec<_>>();
        div().flex().flex_col().flex_1().min_w_0().gap(px(4.0)).child(header).children(
            rows.into_iter()
                .enumerate()
                .map(|(i, row)| mixtape_ui::motion::enter("rows", row, i, self.nav_gen, cx)),
        )
    }
}
