//! Search results: rows, best result and artist cards.

use super::*;

impl AppShell {
    /// Track row: columns 40 · 1fr · 150 · 56 · 36 · 36, gap 14; the Play and Add
    /// buttons appear on hover.
    pub(in crate::shell) fn result_row(
        &self,
        index: usize,
        track: &RemoteTrack,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let group = SharedString::from(format!("result-{index}"));
        let is_current = self
            .queue
            .current()
            .is_some_and(|q| q.provider == track.provider && q.id == track.id);
        let hover = c.text_primary.alpha(0.05);
        let play_bg = c.surface_raised.mix(c.text_primary, 0.04).hsla();
        let (id_row, id_play, id_add) = (track.id.clone(), track.id.clone(), track.id.clone());
        let id_menu = track.id.clone();
        let playable = track.playable;
        // Guest without control rights: nothing to start, only "+" to propose.
        let pickable = playable && self.can_pick_tracks();
        let underline = c.text_primary.hsla();
        // Artist and album open their page when the service provides one.
        let artist_link = track.artist_id.clone();
        let album_link = track.album_id.clone();
        let artist = div()
            .id(("result-artist", index))
            .truncate()
            .child(track.artist.clone())
            .when_some(artist_link, |d, id| {
                d.cursor_pointer().hover(move |s| s.text_color(underline).underline()).on_click(
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.open_artist(id.clone(), cx);
                    }),
                )
            });
        let album = div()
            .id(("result-album", index))
            .flex_none()
            .w(px(150.0))
            .truncate()
            .text_size(px(12.0))
            .text_color(c.text_secondary.hsla())
            .child(track.album.clone().unwrap_or_default())
            .when_some(album_link, |d, id| {
                d.cursor_pointer().hover(move |s| s.text_color(underline).underline()).on_click(
                    cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.open_album(id.clone(), cx);
                    }),
                )
            });
        div()
            .id(("result-row", index))
            .group(group.clone())
            .flex()
            .items_center()
            .gap(px(14.0))
            .h(px(56.0))
            .px(px(12.0))
            .rounded(px(8.0))
            .hover(move |s| s.bg(hover))
            .when(!playable, |d| d.opacity(0.45))
            .when(pickable, |d| {
                d.cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| this.play_remote(&id_row, cx)))
            })
            // Right click: play, queue, add to a playlist…
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                    this.open_remote_menu(id_menu.clone(), ev.position, window, cx);
                }),
            )
            .child(
                Cover::new(track.monogram.clone(), track.color)
                    .size(px(40.0))
                    .image(self.artwork_for(track)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.0))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::MEDIUM)
                            .when(is_current, |d| d.text_color(c.now_playing.hsla()))
                            .child(track.title.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .min_w_0()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(icons::service_icon_sized(track.provider, 12.0))
                            .child(artist),
                    ),
            )
            .child(album)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .justify_end()
                    .w(px(56.0))
                    .font_family(theme.typography.font_mono.clone())
                    .text_size(px(12.0))
                    .text_color(c.text_secondary.hsla())
                    .child(format_duration(track.duration_ms)),
            )
            .child(
                div()
                    .id(("result-play", index))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(36.0))
                    .rounded_full()
                    .bg(play_bg)
                    .text_color(c.accent.hsla())
                    .invisible()
                    .when(pickable, |d| d.group_hover(group.clone(), |s| s.visible()))
                    .when(pickable, |d| {
                        d.cursor_pointer().on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.play_remote(&id_play, cx);
                        }))
                    })
                    .child(Icon::new(IconName::Play).size(px(14.0))),
            )
            .child(
                div().invisible().group_hover(group, |s| s.visible()).child(
                    IconButton::new(("result-add", index), IconName::Plus, t!("queue-add"))
                        .ripple()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.enqueue_remote(&id_add, cx);
                        })),
                ),
            )
    }

    pub(super) fn best_result(
        &self,
        track: &RemoteTrack,
        width: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let id = track.id.clone();
        let id_menu = track.id.clone();
        let playable = track.playable;
        // Guest without control rights: nothing to start, only "+" to propose.
        let pickable = playable && self.can_pick_tracks();
        let accent_hover = c.accent.mix(Color::WHITE, 0.14).hsla();
        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(12.0))
            .w(px(width))
            .child(
                div()
                    .text_size(px(18.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("search-best")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .p(px(20.0))
                    .rounded(px(14.0))
                    .bg(c.surface_raised.alpha(0.72))
                    .border_1()
                    .border_color(c.text_primary.alpha(0.06))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                            this.open_remote_menu(id_menu.clone(), ev.position, window, cx);
                        }),
                    )
                    .child(
                        Cover::new(track.monogram.clone(), track.color)
                            .size(px(112.0))
                            .radius(px(10.0))
                            .image(self.artwork_for(track)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .text_size(px(26.0))
                                    .font_weight(FontWeight::BOLD)
                                    .line_clamp(2)
                                    .child(track.title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(13.0))
                                    .text_color(c.text_secondary.hsla())
                                    .child(t!(
                                        "search-track-meta",
                                        artist = track.artist.clone(),
                                        duration = format_duration(track.duration_ms)
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .h(px(26.0))
                                    .px(px(10.0))
                                    .rounded(px(13.0))
                                    .bg(c.surface_raised.mix(c.text_primary, 0.04).hsla())
                                    .text_size(px(12.0))
                                    .text_color(c.text_primary.mix(c.text_secondary, 0.35).hsla())
                                    .child(icons::service_icon(track.provider))
                                    .child(crate::shell::player_bar::provider_name(track.provider)),
                            )
                            .child(div().flex_1())
                            .child(
                                div()
                                    .id("best-play")
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(px(52.0))
                                    .rounded_full()
                                    .bg(c.accent.hsla())
                                    .text_color(c.on_accent.hsla())
                                    .when(!pickable, |d| d.opacity(0.45))
                                    .when(pickable, |d| {
                                        d.cursor_pointer()
                                            .hover(move |s| s.bg(accent_hover))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.play_remote(&id, cx)
                                            }))
                                    })
                                    .child(Icon::new(IconName::Play).size(px(20.0))),
                            ),
                    ),
            )
    }

    #[allow(clippy::too_many_arguments, reason = "internal render function")]
    pub(super) fn artist_card(
        &self,
        index: usize,
        name: &str,
        count: usize,
        color: Color,
        cell: f32,
        cx: &App,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let monogram: String = name
            .split_whitespace()
            .filter_map(|w| w.chars().find(|ch| ch.is_alphanumeric()))
            .take(2)
            .flat_map(char::to_uppercase)
            .collect();
        div()
            .id(("artist", index))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(10.0))
            .w(px(cell))
            .px(px(12.0))
            .py(px(16.0))
            .rounded(px(12.0))
            .bg(c.surface_raised.alpha(0.72))
            .border_1()
            .border_color(c.text_primary.alpha(0.06))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(96.0))
                    .rounded_full()
                    .bg(color.hsla())
                    .text_size(px(26.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(c.on_accent.hsla())
                    .child(monogram),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(2.0))
                    .w_full()
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .text_center()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name.to_owned()),
                    )
                    .child(
                        div()
                            .text_center()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(t!("search-artist-meta", count = count)),
                    ),
            )
    }
}
