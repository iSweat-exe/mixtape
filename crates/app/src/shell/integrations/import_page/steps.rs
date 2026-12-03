//! Steps of the import wizard: files, destination, review, done.

use super::*;

impl AppShell {
    pub(super) fn import_files_step(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let c = cx.theme().colors.clone();
        let job = &self.import.job;
        let drop = card(cx)
            .items_center()
            .gap(px(12.0))
            .py(px(32.0))
            .border_dashed()
            .border_color(c.text_primary.alpha(0.18))
            .child(Icon::new(IconName::Import).size(px(28.0)).color(c.accent.hsla()))
            .child(
                div()
                    .text_size(px(16.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("import-drop-title")),
            )
            .child(
                div()
                    .max_w(px(520.0))
                    .text_size(px(13.0))
                    .text_color(c.text_secondary.hsla())
                    .child(t!("import-drop-body")),
            )
            .child(
                Button::new("import-choose")
                    .label(t!("import-choose"))
                    .icon(IconName::Import)
                    .variant(ButtonVariant::Secondary)
                    .on_click(cx.listener(|this, _, _, cx| this.pick_import_files(cx))),
            );
        let link = card(cx)
            .child(
                div()
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("import-link-title")),
            )
            .child(note(t!("import-link-body"), cx))
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex_1()
                            .child(TextField::new(&self.import.link).icon(IconName::Link)),
                    )
                    .child(
                        Button::new("import-link-go")
                            .label(t!("import-link-go"))
                            .loading(self.import.busy)
                            .on_click(cx.listener(|this, _, _, cx| this.import_link(cx))),
                    ),
            );
        let lists = card(cx)
            .gap(px(8.0))
            .child(
                div()
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("import-found", count = job.playlists.len())),
            )
            .when(job.playlists.is_empty(), |d| d.child(note(t!("import-found-none"), cx)))
            .children(job.playlists.iter().enumerate().map(|(i, p)| {
                let name = if p.liked { t!("import-liked-name") } else { p.name.clone() };
                let on = p.selected;
                div()
                    .id(("import-pl", i))
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .p(px(8.0))
                    .rounded(px(8.0))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(p) = this.import.job.playlists.get_mut(i) {
                            p.selected = !p.selected;
                        }
                        this.import.save();
                        cx.notify();
                    }))
                    .child(mixtape_ui::components::checkbox(on, cx))
                    .child(div().flex_1().text_size(px(14.0)).child(name))
                    .child(note(t!("friend-tracks", count = p.items.len()), cx))
            }));
        let destination = self.import_destination(cx);
        let can_start = job.playlists.iter().any(|p| p.selected);
        div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap(px(24.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .flex_grow(1.0)
                    .flex_basis(px(560.0))
                    .min_w_0()
                    .child(drop)
                    .child(link)
                    .child(lists),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.0))
                    .flex_basis(px(300.0))
                    .max_w(px(340.0))
                    .child(destination)
                    .child(
                        Button::new("import-start")
                            .label(t!("import-start"))
                            .icon(IconName::Play)
                            .full_width()
                            .disabled(!can_start)
                            .on_click(cx.listener(|this, _, _, cx| this.start_matching(cx))),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn import_destination(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        let c = cx.theme().colors.clone();
        let to_youtube = self.import.job.to_youtube;
        let signed_in = self.services.ytmusic.is_signed_in();
        let option = |i: usize,
                      on: bool,
                      title: String,
                      body: String,
                      enabled: bool,
                      cx: &mut Context<Self>| {
            div()
                .id(("import-dest", i))
                .flex()
                .gap(px(10.0))
                .p(px(12.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(if on { c.accent.hsla() } else { c.text_primary.alpha(0.07) })
                .when(!enabled, |d| d.opacity(0.5))
                .when(enabled, |d| d.cursor_pointer())
                .on_click(cx.listener(move |this, _, _, cx| {
                    if enabled {
                        this.import.job.to_youtube = i == 1;
                        this.import.save();
                        cx.notify();
                    }
                }))
                .child(
                    div()
                        .mt(px(2.0))
                        .size(px(16.0))
                        .rounded_full()
                        .border_1()
                        .border_color(if on {
                            c.accent.hsla()
                        } else {
                            c.text_secondary.alpha(0.6)
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(on, |d| {
                            d.child(div().size(px(8.0)).rounded_full().bg(c.accent.hsla()))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(3.0))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .line_height(relative(1.45))
                                .text_color(c.text_secondary.hsla())
                                .child(body),
                        ),
                )
        };
        card(cx)
            .gap(px(10.0))
            .p(px(16.0))
            .child(
                div()
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("import-destination")),
            )
            .child(option(
                0,
                !to_youtube,
                t!("import-dest-mixtape"),
                t!("import-dest-mixtape-body"),
                true,
                cx,
            ))
            .child(option(
                1,
                to_youtube,
                t!("import-dest-youtube"),
                if signed_in {
                    t!("import-dest-youtube-body")
                } else {
                    t!("import-dest-youtube-signin")
                },
                signed_in,
                cx,
            ))
    }

    pub(super) fn import_review_step(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let c = cx.theme().colors.clone();
        let job = &self.import.job;
        let counts = job.counts();
        let total = counts.total.max(1) as f32;
        let progress = card(cx)
            .gap(px(14.0))
            .p(px(18.0))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_between()
                    .gap(px(12.0))
                    .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child(
                        format!(
                            "{} · {} / {}",
                            if self.import.running {
                                t!("import-matching")
                            } else {
                                t!("import-matched")
                            },
                            counts.done,
                            counts.total
                        ),
                    ))
                    .child(note(t!("import-matching-note"), cx)),
            )
            .child(
                div()
                    .flex()
                    .h(px(8.0))
                    .rounded(px(4.0))
                    .overflow_hidden()
                    .bg(c.text_primary.alpha(0.1))
                    .child(
                        div().h_full().bg(c.success.hsla()).w(relative(counts.auto as f32 / total)),
                    )
                    .child(
                        div()
                            .h_full()
                            .bg(c.warning.hsla())
                            .w(relative(counts.review as f32 / total)),
                    )
                    .child(
                        div()
                            .h_full()
                            .bg(c.danger.hsla())
                            .w(relative(counts.not_found as f32 / total)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(12.0))
                    .child(self.import_stat(
                        t!("import-auto"),
                        counts.auto,
                        c.success.hsla(),
                        false,
                        cx,
                    ))
                    .child(self.import_stat(
                        t!("import-review"),
                        counts.review,
                        c.warning.hsla(),
                        true,
                        cx,
                    ))
                    .child(self.import_stat(
                        t!("import-not-found"),
                        counts.not_found,
                        c.danger.hsla(),
                        false,
                        cx,
                    )),
            );

        let reviews = job.reviews();
        let searching = self.import.searching;
        let mut list = div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .flex_grow(1.0)
            .flex_basis(px(560.0))
            .min_w_0()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(18.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t!("import-review-count", count = reviews.len())),
                    )
                    .child(note(t!("import-keys"), cx)),
            );
        if let Some(at) = searching {
            list = list.child(self.import_search_card(at, cx));
        }
        if reviews.is_empty() && searching.is_none() {
            list = list.child(note(
                if self.import.running {
                    t!("import-review-wait")
                } else {
                    t!("import-review-none")
                },
                cx,
            ));
        }
        for (n, at) in reviews.iter().take(10).enumerate() {
            list = list.child(self.import_review_card(n, *at, cx));
        }

        let missing = job.not_found();
        let aside = div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .flex_basis(px(280.0))
            .max_w(px(340.0))
            .child(self.import_destination(cx))
            .child(
                card(cx)
                    .gap(px(10.0))
                    .p(px(16.0))
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(t!("import-missing", count = missing.len())),
                    )
                    .children(missing.iter().take(8).map(|s| {
                        div()
                            .flex()
                            .justify_between()
                            .gap(px(8.0))
                            .text_size(px(12.0))
                            .child(div().truncate().child(format!("{} · {}", s.title, s.artist)))
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(c.text_secondary.hsla())
                                    .child(duration_label(s.duration_ms)),
                            )
                    }))
                    .child(note(t!("import-missing-note"), cx)),
            )
            .child(
                Button::new("import-finish")
                    .label(t!("import-finish"))
                    .icon(IconName::Check)
                    .full_width()
                    .disabled(self.import.running)
                    .on_click(cx.listener(|this, _, window, cx| this.ask_finish(window, cx))),
            )
            .child(
                Button::new("import-cancel")
                    .label(t!("import-restart"))
                    .variant(ButtonVariant::Ghost)
                    .full_width()
                    .on_click(cx.listener(|this, _, _, cx| this.reset_import(cx))),
            );
        div()
            .flex()
            .flex_col()
            .gap(px(22.0))
            .child(progress)
            .child(div().flex().flex_wrap().items_start().gap(px(24.0)).child(list).child(aside))
            .into_any_element()
    }

    pub(super) fn import_review_card(
        &self,
        n: usize,
        at: (usize, usize),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let c = cx.theme().colors.clone();
        let Some(item) = self.import.job.item(at).cloned() else {
            return div().into_any_element();
        };
        let Decision::Review { options, choice } = item.decision.clone() else {
            return div().into_any_element();
        };
        let s = item.source.clone();
        let want_ms = s.duration_ms;
        let rows = options.iter().enumerate().map(|(k, f)| {
            let checked = k == choice;
            let playing = self.import.preview.as_deref() == Some(f.id.as_str());
            let found = f.clone();
            let dur_ok = match (want_ms, f.duration_ms) {
                (Some(a), Some(b)) => a.abs_diff(b) <= 2000,
                _ => false,
            };
            let score_color =
                if f.score >= 0.7 { c.warning.hsla() } else { c.text_secondary.hsla() };
            div()
                .id(SharedString::from(format!("import-cand-{n}-{k}")))
                .flex()
                .items_center()
                .gap(px(10.0))
                .pl(px(8.0))
                .pr(px(10.0))
                .min_h(px(44.0))
                .rounded(px(8.0))
                .cursor_pointer()
                .when(checked, |d| d.bg(c.accent.alpha(0.1)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.import.job.choose(at, k);
                    this.import.save();
                    cx.notify();
                }))
                .child(
                    div()
                        .id(SharedString::from(format!("import-play-{n}-{k}")))
                        .size(px(32.0))
                        .flex_none()
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .border_1()
                        .border_color(if playing {
                            c.accent.hsla()
                        } else {
                            c.text_primary.alpha(0.2)
                        })
                        .when(playing, |d| d.bg(c.accent.hsla()))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.import_preview(&found, cx);
                        }))
                        .child(
                            Icon::new(if playing { IconName::Pause } else { IconName::Play })
                                .size(px(12.0))
                                .color(if playing {
                                    c.on_accent.hsla()
                                } else {
                                    c.text_primary.hsla()
                                }),
                        ),
                )
                .child(
                    div()
                        .size(px(16.0))
                        .flex_none()
                        .rounded_full()
                        .border_1()
                        .border_color(if checked {
                            c.accent.hsla()
                        } else {
                            c.text_secondary.alpha(0.6)
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(checked, |d| {
                            d.child(div().size(px(8.0)).rounded_full().bg(c.accent.hsla()))
                        }),
                )
                .child(div().flex_1().min_w_0().truncate().text_size(px(13.0)).child(format!(
                    "{} · {}",
                    f.title,
                    f.artists.join(", ")
                )))
                .child(Badge::new(kind_label(f.kind())))
                .child(
                    div()
                        .w(px(52.0))
                        .text_right()
                        .font_family(cx.theme().typography.font_mono.clone())
                        .text_size(px(12.0))
                        .text_color(if dur_ok { c.success.hsla() } else { c.text_secondary.hsla() })
                        .child(duration_label(f.duration_ms)),
                )
                .child(
                    div()
                        .w(px(48.0))
                        .text_right()
                        .font_family(cx.theme().typography.font_mono.clone())
                        .text_size(px(12.0))
                        .text_color(score_color)
                        .child(format!("{} %", (f.score * 100.0).round() as u32)),
                )
        });
        div()
            .rounded(px(12.0))
            .border_1()
            .border_color(c.text_primary.alpha(0.07))
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .px(px(16.0))
                    .py(px(12.0))
                    .bg(c.surface_raised.hsla())
                    .child(icons::service_icon(ProviderId::Spotify))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .text_color(c.text_secondary.hsla())
                            .child("Spotify"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(match &s.album {
                                Some(a) => format!("{} · {} · {}", s.title, s.artist, a),
                                None => format!("{} · {}", s.title, s.artist),
                            }),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(duration_label(s.duration_ms)),
                    ),
            )
            .child(div().flex().flex_col().gap(px(4.0)).p(px(8.0)).children(rows))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(8.0))
                    .px(px(16.0))
                    .pb(px(12.0))
                    .child(
                        Button::new(("import-skip", n))
                            .label(t!("import-ignore"))
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.import.job.skip(at);
                                this.import.save();
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new(("import-other", n))
                            .label(t!("import-search-other"))
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_import_search(at, window, cx)
                            })),
                    )
                    .child(
                        Button::new(("import-confirm", n))
                            .label(t!("import-confirm"))
                            .size(ButtonSize::Small)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.import.job.confirm(at);
                                this.import.save();
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn import_done_step(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let counts = self.import.job.counts();
        card(cx)
            .gap(px(14.0))
            .max_w(px(720.0))
            .child(
                div()
                    .text_size(px(18.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!("import-done-title")),
            )
            .child(div().text_size(px(14.0)).child(t!(
                "import-partial",
                done = counts.auto,
                total = counts.total
            )))
            .child(note(
                t!("import-done-body", found = counts.auto, missing = counts.not_found),
                cx,
            ))
            .when(counts.not_found > 0, |d| {
                d.child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .child(
                            Button::new("import-retry")
                                .label(t!("import-retry"))
                                .icon(IconName::Sync)
                                .size(ButtonSize::Small)
                                .on_click(cx.listener(|this, _, _, cx| this.retry_missing(cx))),
                        )
                        .child(
                            Button::new("import-see")
                                .label(t!("import-see-list"))
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Secondary)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.import.job.step = Step::Review;
                                    cx.notify();
                                })),
                        ),
                )
            })
            .children(self.import.created.iter().enumerate().map(|(i, (id, name))| {
                let id = *id;
                Button::new(("import-open", i))
                    .label(name.clone())
                    .icon(IconName::List)
                    .variant(ButtonVariant::Secondary)
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.navigate(Screen::Shared(id), cx)),
                    )
            }))
            .child(
                Button::new("import-again")
                    .label(t!("import-again"))
                    .variant(ButtonVariant::Ghost)
                    .on_click(cx.listener(|this, _, _, cx| this.reset_import(cx))),
            )
            .into_any_element()
    }
}
