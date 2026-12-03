//! Spotify to YouTube Music import (milestone 8, "Import" mock-up).
//!
//! 1. **Files**: Spotify export JSON files dropped on the window or picked, or the
//!    link of a public playlist; playlist selection.
//! 2. **Matching**: each track is searched on YouTube Music in the background, with
//!    spaced requests and a growing delay after an error. The state is saved after
//!    each track, and the import resumes at launch.
//! 3. **Review**: candidates for uncertain tracks, preview, choice by keyboard (1 to
//!    3, Enter, S), manual search.
//! 4. **Done**: Mixtape playlists (local, shareable) carrying each track's original
//!    Spotify reference; optionally copied to the YouTube Music library.

use std::path::PathBuf;

use mixtape_core::ProviderId;
use mixtape_p2p::PlaylistId;
use mixtape_provider::import::{
    Decision, Found, FoundKind, ImportJob, Step, decide, delay, parse_export,
};
use mixtape_provider::matching::{Candidate, query_for};
use mixtape_provider::{Item, Kind, Provider};
use mixtape_ui::components::{
    Badge, Banner, Button, ButtonSize, ButtonVariant, DialogFrame, Icon, TextField, Tone,
    format_duration,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, InputState, ToHsla, icons};

use crate::dialogs::{Emit, Event};
use crate::shell::overlay::Modal;
use crate::shell::widgets::{card, note};
use crate::shell::{AppShell, Screen};

mod steps;

/// Origin recorded on the playlists created by this import.
const ORIGIN: &str = "spotify-import";

pub struct ImportState {
    pub job: ImportJob,
    /// A search is running (only one at a time).
    busy: bool,
    /// Matching is running (step 2, or resumed).
    running: bool,
    /// Preview playing: YouTube Music ID.
    preview: Option<String>,
    /// Manual search open for this track.
    searching: Option<(usize, usize)>,
    message: Option<(bool, String)>,
    /// Playlists created at the end, to open them.
    created: Vec<(PlaylistId, String)>,
    pub link: Entity<InputState>,
    pub query: Entity<InputState>,
}

fn path() -> Option<PathBuf> {
    mixtape_core::layout::import_file()
}

impl ImportState {
    pub fn new(
        window: &mut Window,
        cx: &mut Context<AppShell>,
    ) -> Self {
        let job = path()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice::<ImportJob>(&b).ok())
            .unwrap_or_default();
        let link = cx.new(|cx| {
            InputState::new(window, cx).placeholder("https://open.spotify.com/playlist/…")
        });
        let query =
            cx.new(|cx| InputState::new(window, cx).placeholder(t!("import-search-placeholder")));
        Self {
            // Interrupted during matching: will resume.
            running: job.step == Step::Matching,
            job,
            busy: false,
            preview: None,
            searching: None,
            message: None,
            created: Vec::new(),
            link,
            query,
        }
    }

    fn save(&self) {
        if let Some(p) = path() {
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let tmp = p.with_extension("json.tmp");
            if let Ok(bytes) = serde_json::to_vec(&self.job)
                && std::fs::write(&tmp, bytes).is_ok()
            {
                let _ = std::fs::rename(&tmp, &p);
            }
        }
    }
}

fn kind_label(k: FoundKind) -> String {
    match k {
        FoundKind::Album => t!("import-kind-album"),
        FoundKind::Single => t!("import-kind-single"),
        FoundKind::Live => t!("import-kind-live"),
        FoundKind::Video => t!("import-kind-video"),
    }
}

fn duration_label(ms: Option<u32>) -> String {
    ms.map(|d| format_duration(u64::from(d))).unwrap_or_else(|| "–".into())
}

/// YouTube Music candidates for a search.
fn candidates(items: Vec<Item>) -> Vec<Candidate> {
    items
        .into_iter()
        .filter_map(|i| match i {
            Item::Track { track, meta } => Some(Candidate { track, meta }),
            _ => None,
        })
        .collect()
}

impl AppShell {
    /// JSON files from the Spotify export (dropped or picked).
    pub(in crate::shell) fn import_files(
        &mut self,
        paths: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        let mut read = 0;
        let mut errors = Vec::new();
        for p in paths {
            let Ok(text) = std::fs::read_to_string(&p) else {
                errors.push(p.display().to_string());
                continue;
            };
            match parse_export(&text) {
                Ok(lists) => {
                    read += lists.len();
                    self.import.job.add(lists);
                }
                Err(_) => errors.push(p.display().to_string()),
            }
        }
        self.import.message = if !errors.is_empty() {
            Some((false, t!("import-bad-files", files = errors.join(", "))))
        } else if read == 0 {
            Some((false, t!("import-no-tracks")))
        } else {
            None
        };
        self.import.job.step = Step::Files;
        self.import.save();
        self.navigate(Screen::Import, cx);
    }

    fn pick_import_files(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(t!("import-choose").into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = receiver.await {
                let _ = this.update(cx, |shell, cx| shell.import_files(paths, cx));
            }
        })
        .detach();
    }

    /// Link to a public playlist.
    fn import_link(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let link = self.import.link.read(cx).value().to_string();
        let Some(id) = mixtape_provider_spotify::public::playlist_id(&link) else {
            self.import.message = Some((false, t!("import-bad-link")));
            cx.notify();
            return;
        };
        self.import.busy = true;
        self.import.message = None;
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { mixtape_provider_spotify::public::playlist(&id) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.import.busy = false;
                match result {
                    Ok((name, tracks)) => {
                        let tracks = tracks
                            .into_iter()
                            .map(|t| mixtape_provider::import::SourceTrack {
                                title: t.meta.title,
                                artist: t.meta.artists.join(", "),
                                album: t.meta.album,
                                duration_ms: t.meta.duration_ms,
                                spotify_id: t.id,
                            })
                            .collect();
                        shell.import.job.add(vec![mixtape_provider::import::SourcePlaylist {
                            name,
                            liked: false,
                            tracks,
                        }]);
                        shell.import.save();
                    }
                    Err(e) => shell.import.message = Some((false, e.to_string())),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn start_matching(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.import.job.step = Step::Matching;
        self.import.running = true;
        self.import.save();
        self.import_step(cx);
        cx.notify();
    }

    /// Looks up the next track; reschedules itself after a delay.
    pub(in crate::shell) fn import_step(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if !self.import.running || self.import.busy {
            return;
        }
        let Some(at) = self.import.job.next_pending() else {
            self.import.running = false;
            self.import.job.step = Step::Review;
            self.import.save();
            cx.notify();
            return;
        };
        let Some(item) = self.import.job.item(at).cloned() else {
            return;
        };
        let Some(query) = query_for(&item.source.want()) else {
            self.import.job.record(at, Ok(Decision::NotFound));
            self.import.save();
            self.import_step(cx);
            return;
        };
        self.import.busy = true;
        let yt = self.services.ytmusic.clone();
        let wait = delay(item.attempts);
        let source = item.source.clone();
        let task = cx.background_executor().spawn(async move {
            yt.search(&query, Kind::Track)
                .await
                .map(|items| decide(&source, &candidates(items)))
                .map_err(|_| ())
        });
        let timer = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.import.job.record(at, result);
                shell.import.save();
                cx.notify();
            });
            timer.timer(wait).await;
            let _ = this.update(cx, |shell, cx| {
                shell.import.busy = false;
                shell.import_step(cx);
            });
        })
        .detach();
    }

    /// Manual search ("Search differently…") for a track.
    fn import_search(
        &mut self,
        at: (usize, usize),
        cx: &mut Context<Self>,
    ) {
        let query = self.import.query.read(cx).value().trim().to_owned();
        let Some(item) = self.import.job.item(at).cloned() else {
            return;
        };
        if query.is_empty() {
            return;
        }
        let yt = self.services.ytmusic.clone();
        let source = item.source.clone();
        let task = cx.background_executor().spawn(async move {
            yt.search(&query, Kind::Track).await.map(|items| {
                // Offer the first three even if they are far off: the user is the one searching.
                let cands = candidates(items);
                let mut options: Vec<Found> = Vec::new();
                for c in cands.iter().take(3) {
                    let (s, _) = mixtape_provider::matching::score(&source.want(), &c.meta);
                    options.push(Found {
                        id: c.track.id.clone(),
                        title: c.meta.title.clone(),
                        artists: c.meta.artists.clone(),
                        album: c.meta.album.clone(),
                        duration_ms: c.meta.duration_ms,
                        artwork_url: c.meta.artwork_url.clone(),
                        score: s,
                    });
                }
                options
            })
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                match result {
                    Ok(options) if !options.is_empty() => {
                        if let Some(it) = shell.import.job.item_mut(at) {
                            it.decision = Decision::Review { options, choice: 0 };
                        }
                        shell.import.searching = None;
                        shell.import.save();
                    }
                    Ok(_) => shell.import.message = Some((false, t!("import-search-empty"))),
                    Err(e) => shell.import.message = Some((false, e.to_string())),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn import_preview(
        &mut self,
        found: &Found,
        cx: &mut Context<Self>,
    ) {
        if self.import.preview.as_deref() == Some(found.id.as_str()) {
            if let Some(p) = &self.playback.player {
                p.pause();
            }
            self.import.preview = None;
        } else {
            self.import.preview = Some(found.id.clone());
            self.play_track_ref(&found.track(ProviderId::YtMusic), cx);
        }
        cx.notify();
    }

    /// Review keyboard: 1 to 3 choose, Enter confirms, S skips.
    pub(in crate::shell) fn import_key(
        &mut self,
        key: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.screen != Screen::Import
            || self.import.job.step != Step::Review
            || self.import.searching.is_some()
            || self.layer.modal.is_some()
        {
            return false;
        }
        let Some(at) = self.import.job.reviews().first().copied() else {
            return false;
        };
        match key {
            "1" | "2" | "3" => self.import.job.choose(at, key.parse::<usize>().unwrap_or(1) - 1),
            "enter" => self.import.job.confirm(at),
            "s" => self.import.job.skip(at),
            _ => return false,
        }
        self.import.save();
        cx.notify();
        true
    }

    /// Remaining not-found tracks: the dialog lists them before finishing.
    fn ask_finish(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.import.job.not_found().is_empty() {
            self.finish_import(cx);
        } else {
            self.open_modal(Modal::ImportMissing, window, cx);
        }
    }

    fn finish_import(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.sharing.service_handle() else {
            self.import.message = Some((false, t!("share-not-ready")));
            cx.notify();
            return;
        };
        // Unresolved reviews take their first candidate.
        for at in self.import.job.reviews() {
            self.import.job.confirm(at);
        }
        let mut created = Vec::new();
        let mut youtube = Vec::new();
        let mut covers = Vec::new();
        for (pi, p) in self.import.job.playlists.iter().enumerate() {
            if !p.selected {
                continue;
            }
            let name = if p.liked {
                t!("import-liked-name")
            } else if p.name.trim().is_empty() {
                t!("import-untitled")
            } else {
                p.name.clone()
            };
            let tracks = self.import.job.result_tracks(pi, ProviderId::YtMusic);
            match service.node().create_imported(&name, ORIGIN, &tracks) {
                Ok(id) => {
                    created.push((id, name.clone()));
                    let urls: Vec<String> =
                        tracks.iter().filter_map(|(t, _)| crate::artwork::url_of(t)).collect();
                    covers.push((id, urls));
                }
                Err(e) => self.import.message = Some((false, e.to_string())),
            }
            let ids: Vec<String> = tracks
                .iter()
                .filter(|(t, _)| t.provider == ProviderId::YtMusic)
                .map(|(t, _)| t.id.clone())
                .collect();
            youtube.push((name, ids));
        }
        if self.import.job.to_youtube && self.services.ytmusic.is_signed_in() {
            let yt = self.services.ytmusic.clone();
            let task = cx.background_executor().spawn(async move {
                youtube
                    .into_iter()
                    .filter(|(_, ids)| !ids.is_empty())
                    .map(|(name, ids)| yt.create_playlist(&name, &ids).map_err(|e| e.to_string()))
                    .collect::<Result<Vec<_>, _>>()
            });
            cx.spawn(async move |this, cx| {
                let result = task.await;
                let _ = this.update(cx, |shell, cx| {
                    if let Err(e) = result {
                        shell.import.message =
                            Some((false, t!("import-youtube-failed", error = e)));
                    }
                    cx.notify();
                });
            })
            .detach();
        }
        for (id, urls) in covers {
            self.set_mosaic_cover(id, urls, cx);
        }
        self.import.created = created;
        self.import.job.step = Step::Done;
        self.import.save();
        self.refresh_sharing();
        cx.notify();
    }

    /// Retries the not-found tracks (new search in the background).
    fn retry_missing(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        for p in &mut self.import.job.playlists {
            for it in &mut p.items {
                if it.decision == Decision::NotFound {
                    it.decision = Decision::Pending;
                    it.attempts = 0;
                }
            }
        }
        self.start_matching(cx);
    }

    fn reset_import(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.import.job = ImportJob::default();
        self.import.running = false;
        self.import.created.clear();
        self.import.message = None;
        self.import.save();
        cx.notify();
    }

    pub(in crate::shell) fn import_modal_event(
        &mut self,
        ev: Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let missing: Vec<(usize, usize)> = self
            .import
            .job
            .playlists
            .iter()
            .enumerate()
            .filter(|(_, p)| p.selected)
            .flat_map(|(pi, p)| {
                p.items
                    .iter()
                    .enumerate()
                    .filter(|(_, it)| it.decision == Decision::NotFound)
                    .map(move |(ii, _)| (pi, ii))
            })
            .collect();
        match ev {
            Event::Pick(i) => {
                // Search: back to the review, manual search opened.
                if let Some(at) = missing.get(i).copied() {
                    self.close_overlays(window, cx);
                    self.open_import_search(at, window, cx);
                }
            }
            Event::Remove(i) => {
                if let Some(at) = missing.get(i).copied() {
                    self.import.job.skip(at);
                    self.import.save();
                }
            }
            Event::Confirm => {
                self.close_overlays(window, cx);
                self.finish_import(cx);
            }
            _ => {}
        }
        cx.notify();
    }

    fn open_import_search(
        &mut self,
        at: (usize, usize),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(item) = self.import.job.item(at) else {
            return;
        };
        let q = format!("{} {}", item.source.title, item.source.artist);
        self.import.searching = Some(at);
        self.import.job.step = Step::Review;
        self.import.query.update(cx, |i, cx| {
            i.set_value(q, window, cx);
            i.focus(window, cx)
        });
        cx.notify();
    }

    pub(in crate::shell) fn import_dialog(
        &self,
        emit: &Emit,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let on = |ev: Event| {
            let emit = emit.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| emit(ev.clone(), window, cx)
        };
        let c = cx.theme().colors.clone();
        let missing = self.import.job.not_found();
        let total = self.import.job.counts().total;
        DialogFrame::new("dlg-import-missing")
            .title(t!("import-missing-title", count = missing.len()))
            .subtitle(t!("import-missing-body", found = total - missing.len(), total = total))
            .on_close(t!("dialog-close"), on(Event::Close))
            .child(div().flex().flex_col().gap(px(6.0)).children(
                missing.iter().take(8).enumerate().map(|(i, s)| {
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .p(px(8.0))
                        .rounded(px(8.0))
                        .bg(c.surface.alpha(0.6))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(s.title.clone()),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(px(12.0))
                                        .text_color(c.text_secondary.hsla())
                                        .child(s.artist.clone()),
                                ),
                        )
                        .child(
                            Button::new(("missing-search", i))
                                .label(t!("import-search"))
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Secondary)
                                .on_click(on(Event::Pick(i))),
                        )
                        .child(
                            Button::new(("missing-ignore", i))
                                .label(t!("import-ignore"))
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Ghost)
                                .on_click(on(Event::Remove(i))),
                        )
                }),
            ))
            .footer(
                Button::new("missing-finish")
                    .label(t!("import-finish"))
                    .on_click(on(Event::Confirm)),
            )
            .into_any_element()
    }

    pub(in crate::shell) fn import_page(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let c = cx.theme().colors.clone();
        let job = &self.import.job;
        let counts = job.counts();
        let playlists: Vec<_> = job.playlists.iter().filter(|p| p.selected).collect();
        let liked = playlists.iter().any(|p| p.liked);
        let others = playlists.iter().filter(|p| !p.liked).count();
        let title = match (liked, others) {
            (_, _) if job.playlists.is_empty() => t!("import-title-empty"),
            (true, 0) => t!("import-title-liked"),
            (true, n) => t!("import-title-liked-and", count = n),
            (false, n) => t!("import-title-playlists", count = n),
        };
        let step_chip = |i: usize, label: String, on: bool| {
            div()
                .id(("import-step", i))
                .flex()
                .items_center()
                .h(px(28.0))
                .px(px(10.0))
                .rounded(px(14.0))
                .text_size(px(12.0))
                .when(on, |d| {
                    d.bg(c.accent.hsla())
                        .text_color(c.on_accent.hsla())
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .when(!on, |d| d.bg(c.surface_raised.hsla()).text_color(c.text_secondary.hsla()))
                .child(label)
        };
        let step = job.step;
        let header = div()
            .flex()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap(px(16.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c.text_secondary.hsla())
                            .child(t!("import-eyebrow").to_uppercase()),
                    )
                    .child(div().text_size(px(28.0)).font_weight(FontWeight::BOLD).child(title))
                    .child(
                        div()
                            .max_w(px(640.0))
                            .text_size(px(14.0))
                            .text_color(c.text_secondary.hsla())
                            .child(t!("import-intro")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(6.0))
                    .child(step_chip(0, t!("import-step-files"), step == Step::Files))
                    .child(step_chip(1, t!("import-step-matching"), step == Step::Matching))
                    .child(step_chip(2, t!("import-step-review"), step == Step::Review))
                    .child(step_chip(3, t!("import-step-done"), step == Step::Done)),
            );
        let message = self
            .import
            .message
            .clone()
            .map(|(ok, text)| Banner::new(if ok { Tone::Success } else { Tone::Danger }, text));
        let body: AnyElement = match step {
            Step::Files => self.import_files_step(cx),
            Step::Done => self.import_done_step(cx),
            Step::Matching | Step::Review => self.import_review_step(cx),
        };
        let _ = counts;
        div()
            .flex()
            .flex_col()
            .gap(px(22.0))
            .child(header)
            .children(message)
            .child(body)
            .into_any_element()
    }

    fn import_stat(
        &self,
        label: String,
        value: usize,
        color: Hsla,
        framed: bool,
        cx: &App,
    ) -> Div {
        let c = &cx.theme().colors;
        div()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .flex_1()
            .px(px(14.0))
            .py(px(12.0))
            .rounded(px(10.0))
            .bg(c.surface.hsla())
            .when(framed && value > 0, |d| d.border_1().border_color(color))
            .child(div().text_size(px(12.0)).text_color(color).child(label))
            .child(div().text_size(px(24.0)).font_weight(FontWeight::BOLD).child(value.to_string()))
    }

    fn import_search_card(
        &self,
        at: (usize, usize),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(item) = self.import.job.item(at) else {
            return div().into_any_element();
        };
        card(cx)
            .gap(px(10.0))
            .child(div().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child(t!(
                "import-search-for",
                title = item.source.title.clone(),
                artist = item.source.artist.clone()
            )))
            .child(
                div()
                    .flex()
                    .gap(px(10.0))
                    .child(
                        div()
                            .flex_1()
                            .child(TextField::new(&self.import.query).icon(IconName::Search)),
                    )
                    .child(
                        Button::new("import-search-go").label(t!("import-search")).on_click(
                            cx.listener(move |this, _, _, cx| this.import_search(at, cx)),
                        ),
                    )
                    .child(
                        Button::new("import-search-cancel")
                            .label(t!("dialog-cancel"))
                            .variant(ButtonVariant::Ghost)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.import.searching = None;
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }
}
