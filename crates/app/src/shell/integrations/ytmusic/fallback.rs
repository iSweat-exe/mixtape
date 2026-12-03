//! Playing a track through its YouTube Music equivalent: matching and confirmation.

use super::*;

impl AppShell {
    /// Fallback: the track cannot be played by its service, so look for its
    /// equivalent on YouTube Music.
    pub(in crate::shell) fn load_via_fallback(
        &mut self,
        track: TrackRef,
        generation: u64,
        autoplay: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(found) = self.services.matches.get(&track.to_string()).cloned() {
            self.load_ytmusic(found.id, generation, autoplay, cx);
            return;
        }
        if let Some(p) = &self.playback.player {
            p.stop();
        }
        self.playback.resolving = Some(generation);
        cx.notify();
        // Most complete metadata known (catalog) for the search.
        let mut want = track.clone();
        if let Some(r) =
            self.services.catalog.get(&track.id).filter(|r| r.provider == track.provider)
        {
            want.title.get_or_insert_with(|| r.title.clone());
            want.artist.get_or_insert_with(|| r.artist.clone());
            if want.duration_ms.is_none() && r.duration_ms > 0 {
                want.duration_ms = u32::try_from(r.duration_ms).ok();
            }
            want.isrc = want.isrc.or_else(|| r.isrc.clone());
        }
        let yt = self.services.ytmusic.clone();
        let task = cx.background_executor().spawn(async move {
            matching::find_equivalent(yt.as_ref(), &want).await.map_err(|e| e.to_string())
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                if shell.playback.resolve_generation != generation {
                    return;
                }
                match result {
                    Ok(Match::Certain(c)) => {
                        shell.accept_match(&track, *c, generation, autoplay, cx)
                    }
                    Ok(Match::Uncertain(options)) => {
                        shell.playback.resolving = None;
                        shell.services.pending_match =
                            Some(PendingMatch { original: track, options, index: 0, autoplay });
                    }
                    Ok(Match::NotFound) => {
                        shell.playback.resolving = None;
                        shell.playback.playback_error = Some(t!("fallback-not-found"));
                    }
                    Err(e) => {
                        shell.playback.resolving = None;
                        shell.playback.playback_error = Some(e);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn accept_match(
        &mut self,
        original: &TrackRef,
        c: Candidate,
        generation: u64,
        autoplay: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.services.catalog.contains_key(&c.track.id) {
            let r = RemoteTrack::from_meta(&c.track, &c.meta);
            if let Some(url) = r.artwork_url.clone() {
                self.ensure_artwork(&url, cx);
            }
            self.services.catalog.insert(r.id.clone(), r);
        }
        self.services.matches.insert(original.to_string(), c.track.clone());
        self.load_ytmusic(c.track.id, generation, autoplay, cx);
    }

    /// The user's answer to an uncertain match.
    pub(in crate::shell) fn answer_match(
        &mut self,
        accept: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(pending) = self.services.pending_match.take() else {
            return;
        };
        let still_current = self.queue.current().is_some_and(|t| t.same_track(&pending.original));
        if accept && still_current {
            let (c, _) = pending.options[pending.index].clone();
            self.playback.resolve_generation += 1;
            let generation = self.playback.resolve_generation;
            self.accept_match(&pending.original, c, generation, pending.autoplay, cx);
        } else if !accept {
            self.next(cx);
        }
        cx.notify();
    }

    pub(super) fn other_match(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if let Some(p) = &mut self.services.pending_match {
            p.index = (p.index + 1) % p.options.len();
            cx.notify();
        }
    }

    /// Confirmation banner for an uncertain match.
    pub(in crate::shell) fn match_banner(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let p = self.services.pending_match.as_ref()?;
        let (c, score) = &p.options[p.index];
        let original = format!(
            "{} — {}",
            p.original.title.as_deref().unwrap_or("?"),
            p.original.artist.as_deref().unwrap_or("?")
        );
        let candidate = format!(
            "{} — {} ({})",
            c.meta.title,
            c.meta.artists.join(", "),
            format_duration(u64::from(c.meta.duration_ms.unwrap_or(0)))
        );
        let banner = Banner::new(Tone::Warning, t!("fallback-uncertain-title"))
            .description(t!(
                "fallback-uncertain-body",
                original = original,
                service = crate::shell::player_bar::provider_name(p.original.provider),
                candidate = candidate,
                score = format!("{:.0}", score * 100.0)
            ))
            .action(
                Button::new("match-accept")
                    .label(t!("fallback-accept"))
                    .size(ButtonSize::Small)
                    .on_click(cx.listener(|this, _, _, cx| this.answer_match(true, cx))),
            );
        let more = p.options.len() > 1;
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(banner)
                .child(
                    div()
                        .flex()
                        .gap(px(8.0))
                        .justify_end()
                        .when(more, |d| {
                            d.child(
                                Button::new("match-other")
                                    .label(t!(
                                        "fallback-other",
                                        index = p.index + 1,
                                        count = p.options.len()
                                    ))
                                    .size(ButtonSize::Small)
                                    .variant(ButtonVariant::Secondary)
                                    .on_click(cx.listener(|this, _, _, cx| this.other_match(cx))),
                            )
                        })
                        .child(
                            Button::new("match-skip")
                                .label(t!("fallback-skip"))
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Ghost)
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.answer_match(false, cx)),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }

    /// Service that actually plays the current track (YouTube Music after a fallback).
    pub(in crate::shell) fn playing_via(
        &self,
        track: &TrackRef,
    ) -> ProviderId {
        if self.services.matches.contains_key(&track.to_string()) {
            ProviderId::YtMusic
        } else {
            track.provider
        }
    }
}
