//! Keyboard shortcuts: help dialog and key handling.

use super::*;

impl AppShell {
    pub(in crate::shell) fn shortcuts_dialog(
        &self,
        emit: &Emit,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let on = |ev: Event| {
            let emit = emit.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| emit(ev.clone(), window, cx)
        };
        let theme = cx.theme();
        let c = theme.colors.clone();
        let mono = theme.typography.font_mono.clone();
        let q = norm(self.inputs.palette.read(cx).value().as_ref());
        let groups = shortcut_table();
        DialogFrame::new("dlg-shortcuts")
            .title(t!("keys-title"))
            .subtitle(t!("keys-subtitle"))
            .width(860.0)
            .on_close(t!("dialog-close"), on(Event::Close))
            .child(TextField::new(&self.inputs.palette).icon(IconName::Search))
            .child(div().flex().flex_wrap().gap(px(20.0)).children(groups.into_iter().map(
                |(name, rows)| {
                    let rows: Vec<_> = rows
                        .into_iter()
                        .filter(|(a, k)| {
                            q.is_empty() || norm(a).contains(&q) || norm(k).contains(&q)
                        })
                        .collect();
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .w(px(390.0))
                        .when(!rows.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_size(px(11.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(c.text_secondary.hsla())
                                    .child(name.to_uppercase()),
                            )
                        })
                        .children(rows.into_iter().map(|(action, keys)| {
                            div()
                                .flex()
                                .justify_between()
                                .items_center()
                                .h(px(32.0))
                                .text_size(px(13.0))
                                .child(action)
                                .child(div().flex().gap(px(4.0)).children(keys.split(' ').map(
                                    |k| {
                                        div()
                                            .min_w(px(22.0))
                                            .h(px(22.0))
                                            .px(px(6.0))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .rounded(px(5.0))
                                            .border_1()
                                            .border_b_2()
                                            .border_color(c.text_primary.alpha(0.14))
                                            .bg(c.text_primary.alpha(0.05))
                                            .font_family(mono.clone())
                                            .text_size(px(11.0))
                                            .child(k.to_owned())
                                    },
                                )))
                        }))
                },
            )))
            .into_any_element()
    }

    pub(super) fn invite_shortcut(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = self
            .open_playlist_index()
            .and_then(|i| self.lib.playlists.get(i))
            .filter(|p| p.owner())
            .or_else(|| self.lib.playlists.iter().find(|p| p.owner()))
            .map(|p| p.id);
        match target {
            Some(id) => self.open_share_link(id, window, cx),
            None => self.open_modal(Modal::NewPlaylist { color: 0, shared: true }, window, cx),
        }
    }

    /// Undoes my last undoable change in the open playlist.
    pub(super) fn undo_last(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let Screen::Shared(id) = self.screen else {
            return;
        };
        let Some(s) = self.sharing.service_handle() else {
            return;
        };
        let me = s.node().identity().user();
        if let Some(a) =
            s.node().activity(&id).into_iter().find(|a| a.author == me && a.undo.is_some())
        {
            let _ = s.node().undo(&id, &a.id);
            self.refresh_sharing();
            cx.notify();
        }
    }

    /// A text field has focus: plain keys belong to it.
    pub(super) fn typing(
        &self,
        window: &Window,
        cx: &App,
    ) -> bool {
        window.focused(cx).is_some_and(|f| f != self.layer.overlay_focus)
    }

    /// Global shortcuts. Returns `true` if the key was handled.
    pub(in crate::shell) fn shortcut(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let k = &ev.keystroke;
        let m = k.modifiers;
        let ctrl = m.control || m.platform;
        let key = k.key.as_str();
        if self.layer.modal.is_some() || self.layer.menu.is_some() {
            return false;
        }
        // With Ctrl: always, even in a text field.
        if ctrl {
            match (key, m.shift) {
                ("l", true) => self.navigate(Screen::Listen, cx),
                ("right", _) => self.next(cx),
                ("left", _) => self.previous(cx),
                ("f", _) => self.open_search(window, cx),
                (",", _) => self.navigate(Screen::Settings, cx),
                ("n", _) => {
                    self.open_modal(Modal::NewPlaylist { color: 0, shared: false }, window, cx)
                }
                ("i", _) => self.invite_shortcut(window, cx),
                ("z", _) => self.undo_last(cx),
                ("m", _) => self.toggle_mini_player(cx),
                ("b", _) => {
                    self.sidebar_collapsed = !self.sidebar_collapsed;
                    cx.notify();
                }
                ("a", _)
                    if matches!(self.screen, Screen::Shared(_)) && !self.typing(window, cx) =>
                {
                    self.lib.selected_rows = (0..self.lib.playlist_rows.len()).collect();
                    cx.notify();
                }
                _ => return false,
            }
            return true;
        }
        if m.alt {
            match key {
                "left" => {
                    if let Some(prev) = self.polish.history.pop() {
                        self.navigate_no_history(prev, cx);
                    }
                }
                "up" | "down" if !self.lib.selected_rows.is_empty() => {
                    let mut rows: Vec<usize> = self.lib.selected_rows.iter().copied().collect();
                    rows.sort_unstable();
                    let up = key == "up";
                    let len = self.lib.playlist_rows.len();
                    if (up && rows.first() == Some(&0))
                        || (!up && rows.last().map(|r| r + 1) >= Some(len))
                    {
                        return true;
                    }
                    if !up {
                        rows.reverse();
                    }
                    for r in &rows {
                        self.move_row(*r, if up { r - 1 } else { r + 1 }, cx);
                    }
                    self.lib.selected_rows =
                        rows.iter().map(|r| if up { r - 1 } else { r + 1 }).collect();
                }
                _ => return false,
            }
            return true;
        }
        if key == "f11" {
            window.toggle_fullscreen();
            return true;
        }
        if self.typing(window, cx) {
            return false;
        }
        if let Some(at) = self.polish.pending_g.take()
            && at.elapsed() < Duration::from_millis(1200)
        {
            match key {
                "h" => self.navigate(Screen::Home, cx),
                "l" => self.navigate(Screen::Library, cx),
                "q" => self.navigate(Screen::Queue, cx),
                _ => return false,
            }
            return true;
        }
        let position = self.playback.status.as_ref().map(|s| s.position).unwrap_or_default();
        match key {
            "space" => self.toggle_play(cx),
            "right" => self.seek_to(position + Duration::from_secs(5), cx),
            "left" => self.seek_to(position.saturating_sub(Duration::from_secs(5)), cx),
            "up" => self.set_volume((self.playback.volume + 0.05).min(1.0), cx),
            "down" => self.set_volume((self.playback.volume - 0.05).max(0.0), cx),
            "s" => self.toggle_shuffle(cx),
            "r" => self.cycle_repeat(cx),
            "l" => {
                if self.full_player.is_some() {
                    self.full_player = None;
                    cx.notify();
                } else {
                    self.open_full_player(FullTab::Lyrics, cx);
                }
            }
            "g" => self.polish.pending_g = Some(std::time::Instant::now()),
            "?" | "/" if key == "?" || m.shift => self.open_modal(Modal::Shortcuts, window, cx),
            "a" => {
                let target = if self.lib.selected_rows.is_empty() {
                    None
                } else {
                    Some(crate::shell::overlay::MenuTarget::Selection)
                };
                let tracks = match target {
                    Some(t) => self.target_tracks(t),
                    None => self.queue.current().and_then(|t| self.enrich(t)).into_iter().collect(),
                };
                if tracks.is_empty() {
                    return false;
                }
                let label = if tracks.len() == 1 {
                    tracks[0].title.clone().unwrap_or_default()
                } else {
                    t!("menu-selected", count = tracks.len())
                };
                self.add_to_playlist_dialog(label, tracks, window, cx);
            }
            "delete" | "backspace" if !self.lib.selected_rows.is_empty() => {
                let rows: Vec<usize> = self.lib.selected_rows.iter().copied().collect();
                self.remove_rows(rows, cx);
                self.lib.selected_rows.clear();
            }
            _ => return false,
        }
        true
    }
}
