//! Import Spotify vers YouTube Music (milestone 8, maquette « Import »).
//!
//! 1. **Fichiers** : fichiers JSON de l'export Spotify glissés sur la fenêtre
//!    ou choisis, ou lien d'une playlist publique ; choix des playlists.
//! 2. **Correspondance** : chaque piste est cherchée sur YouTube Music en
//!    arrière-plan, requêtes espacées, délai croissant après une erreur ;
//!    l'état est enregistré à chaque piste et l'import reprend au lancement.
//! 3. **Révision** : candidats des pistes incertaines, extrait, choix au
//!    clavier (1 à 3, Entrée, S), recherche manuelle.
//! 4. **Terminé** : playlists Mixtape (locales, partageables) avec la
//!    référence Spotify d'origine de chaque piste ; en option, copie dans la
//!    bibliothèque YouTube Music.

use std::path::PathBuf;

use mixtape_core::ProviderId;
use mixtape_provider::import::{
    Decision, Found, FoundKind, ImportJob, Step, decide, delay, parse_export,
};
use mixtape_provider::matching::{Candidate, query_for};
use mixtape_provider::{Item, Kind, Provider};
use mixtape_sync::PlaylistId;
use mixtape_ui::components::{
    Badge, Banner, Button, ButtonSize, ButtonVariant, DialogFrame, Icon, TextField, Tone,
    format_duration,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, InputState, ToHsla, icons};

use super::overlay::Modal;
use super::widgets::{card, note};
use super::{AppShell, Screen};
use crate::dialogs::{Emit, Event};

/// Origine notée sur les playlists créées par cet import.
const ORIGIN: &str = "spotify-import";

pub struct ImportState {
    pub job: ImportJob,
    /// Une recherche est en cours (une seule à la fois).
    busy: bool,
    /// La correspondance tourne (étape 2, ou reprise).
    running: bool,
    /// Extrait en lecture : identifiant YouTube Music.
    preview: Option<String>,
    /// Recherche manuelle ouverte pour cette piste.
    searching: Option<(usize, usize)>,
    message: Option<(bool, String)>,
    /// Playlists créées à la fin, pour les ouvrir.
    created: Vec<(PlaylistId, String)>,
    pub link: Entity<InputState>,
    pub query: Entity<InputState>,
}

fn path() -> Option<PathBuf> {
    dirs::data_dir().map(|d| d.join("mixtape").join("import.json"))
}

impl ImportState {
    pub fn new(window: &mut Window, cx: &mut Context<AppShell>) -> Self {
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
            // Interrompu pendant la correspondance : on reprendra.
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

fn dur(ms: Option<u32>) -> String {
    ms.map(|d| format_duration(u64::from(d)))
        .unwrap_or_else(|| "–".into())
}

/// Candidats YouTube Music d'une recherche.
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
    // ── Sources ───────────────────────────────────────────────────────────

    /// Fichiers JSON de l'export Spotify (glissés ou choisis).
    pub(super) fn import_files(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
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

    fn pick_import_files(&mut self, cx: &mut Context<Self>) {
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

    /// Lien d'une playlist publique.
    fn import_link(&mut self, cx: &mut Context<Self>) {
        let link = self.import.link.read(cx).value().to_string();
        let Some(id) = mixtape_spotify::public::playlist_id(&link) else {
            self.import.message = Some((false, t!("import-bad-link")));
            cx.notify();
            return;
        };
        self.import.busy = true;
        self.import.message = None;
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { mixtape_spotify::public::playlist(&id) });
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
                        shell
                            .import
                            .job
                            .add(vec![mixtape_provider::import::SourcePlaylist {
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

    // ── Correspondance en arrière-plan ────────────────────────────────────

    fn start_matching(&mut self, cx: &mut Context<Self>) {
        self.import.job.step = Step::Matching;
        self.import.running = true;
        self.import.save();
        self.import_step(cx);
        cx.notify();
    }

    /// Cherche la prochaine piste ; se relance après un délai.
    pub(super) fn import_step(&mut self, cx: &mut Context<Self>) {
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
        let yt = self.ytmusic.clone();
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

    /// Recherche manuelle (« Chercher autrement… ») pour une piste.
    fn import_search(&mut self, at: (usize, usize), cx: &mut Context<Self>) {
        let query = self.import.query.read(cx).value().trim().to_owned();
        let Some(item) = self.import.job.item(at).cloned() else {
            return;
        };
        if query.is_empty() {
            return;
        }
        let yt = self.ytmusic.clone();
        let source = item.source.clone();
        let task = cx.background_executor().spawn(async move {
            yt.search(&query, Kind::Track).await.map(|items| {
                // Proposer les trois premiers, même loin : c'est l'utilisateur qui cherche.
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

    fn import_preview(&mut self, found: &Found, cx: &mut Context<Self>) {
        if self.import.preview.as_deref() == Some(found.id.as_str()) {
            if let Some(p) = &self.player {
                p.pause();
            }
            self.import.preview = None;
        } else {
            self.import.preview = Some(found.id.clone());
            self.play_track_ref(&found.track(ProviderId::YtMusic), cx);
        }
        cx.notify();
    }

    /// Clavier de la révision : 1 à 3 choisir, Entrée confirmer, S ignorer.
    pub(super) fn import_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        if self.screen != Screen::Import
            || self.import.job.step != Step::Review
            || self.import.searching.is_some()
            || self.modal.is_some()
        {
            return false;
        }
        let Some(at) = self.import.job.reviews().first().copied() else {
            return false;
        };
        match key {
            "1" | "2" | "3" => self
                .import
                .job
                .choose(at, key.parse::<usize>().unwrap_or(1) - 1),
            "enter" => self.import.job.confirm(at),
            "s" => self.import.job.skip(at),
            _ => return false,
        }
        self.import.save();
        cx.notify();
        true
    }

    // ── Fin ───────────────────────────────────────────────────────────────

    /// Introuvables restants : le dialogue les montre avant de terminer.
    fn ask_finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.import.job.not_found().is_empty() {
            self.finish_import(cx);
        } else {
            self.open_modal(Modal::ImportMissing, window, cx);
        }
    }

    fn finish_import(&mut self, cx: &mut Context<Self>) {
        let Some(service) = self.sharing.service_handle() else {
            self.import.message = Some((false, t!("share-not-ready")));
            cx.notify();
            return;
        };
        // Les révisions non tranchées prennent leur premier candidat.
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
                    let urls: Vec<String> = tracks
                        .iter()
                        .filter_map(|(t, _)| crate::artwork::url_of(t))
                        .collect();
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
        if self.import.job.to_youtube && self.ytmusic.is_signed_in() {
            let yt = self.ytmusic.clone();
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

    /// Réessaie les pistes introuvables (nouvelle recherche en arrière-plan).
    fn retry_missing(&mut self, cx: &mut Context<Self>) {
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

    fn reset_import(&mut self, cx: &mut Context<Self>) {
        self.import.job = ImportJob::default();
        self.import.running = false;
        self.import.created.clear();
        self.import.message = None;
        self.import.save();
        cx.notify();
    }

    pub(super) fn import_modal_event(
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
                // Chercher : retour à la révision, recherche manuelle ouverte.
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

    pub(super) fn import_dialog(&self, emit: &Emit, cx: &mut Context<Self>) -> AnyElement {
        let on = |ev: Event| {
            let emit = emit.clone();
            move |_: &ClickEvent, window: &mut Window, cx: &mut App| emit(ev.clone(), window, cx)
        };
        let c = cx.theme().colors.clone();
        let missing = self.import.job.not_found();
        let total = self.import.job.counts().total;
        DialogFrame::new("dlg-import-missing")
            .title(t!("import-missing-title", count = missing.len()))
            .subtitle(t!(
                "import-missing-body",
                found = total - missing.len(),
                total = total
            ))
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

    // ── Écran ─────────────────────────────────────────────────────────────

    pub(super) fn import_page(&self, cx: &mut Context<Self>) -> AnyElement {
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
                .when(!on, |d| {
                    d.bg(c.surface_raised.hsla())
                        .text_color(c.text_secondary.hsla())
                })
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
                    .child(
                        div()
                            .text_size(px(28.0))
                            .font_weight(FontWeight::BOLD)
                            .child(title),
                    )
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
                    .child(step_chip(
                        1,
                        t!("import-step-matching"),
                        step == Step::Matching,
                    ))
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

    fn import_files_step(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = cx.theme().colors.clone();
        let job = &self.import.job;
        let drop = card(cx)
            .items_center()
            .gap(px(12.0))
            .py(px(32.0))
            .border_dashed()
            .border_color(c.text_primary.alpha(0.18))
            .child(
                Icon::new(IconName::Import)
                    .size(px(28.0))
                    .color(c.accent.hsla()),
            )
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
            .when(job.playlists.is_empty(), |d| {
                d.child(note(t!("import-found-none"), cx))
            })
            .children(job.playlists.iter().enumerate().map(|(i, p)| {
                let name = if p.liked {
                    t!("import-liked-name")
                } else {
                    p.name.clone()
                };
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

    fn import_destination(&self, cx: &mut Context<Self>) -> Div {
        let c = cx.theme().colors.clone();
        let to_youtube = self.import.job.to_youtube;
        let signed_in = self.ytmusic.is_signed_in();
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
                .border_color(if on {
                    c.accent.hsla()
                } else {
                    c.text_primary.alpha(0.07)
                })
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

    fn import_review_step(&self, cx: &mut Context<Self>) -> AnyElement {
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
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!(
                                "{} · {} / {}",
                                if self.import.running {
                                    t!("import-matching")
                                } else {
                                    t!("import-matched")
                                },
                                counts.done,
                                counts.total
                            )),
                    )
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
                        div()
                            .h_full()
                            .bg(c.success.hsla())
                            .w(relative(counts.auto as f32 / total)),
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
                            .child(
                                div()
                                    .truncate()
                                    .child(format!("{} · {}", s.title, s.artist)),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_color(c.text_secondary.hsla())
                                    .child(dur(s.duration_ms)),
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
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap(px(24.0))
                    .child(list)
                    .child(aside),
            )
            .into_any_element()
    }

    fn import_stat(&self, label: String, value: usize, color: Hsla, framed: bool, cx: &App) -> Div {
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
            .child(
                div()
                    .text_size(px(24.0))
                    .font_weight(FontWeight::BOLD)
                    .child(value.to_string()),
            )
    }

    fn import_review_card(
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
            let score_color = if f.score >= 0.7 {
                c.warning.hsla()
            } else {
                c.text_secondary.hsla()
            };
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
                            Icon::new(if playing {
                                IconName::Pause
                            } else {
                                IconName::Play
                            })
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
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(13.0))
                        .child(format!("{} · {}", f.title, f.artists.join(", "))),
                )
                .child(Badge::new(kind_label(f.kind())))
                .child(
                    div()
                        .w(px(52.0))
                        .text_right()
                        .font_family(cx.theme().typography.font_mono.clone())
                        .text_size(px(12.0))
                        .text_color(if dur_ok {
                            c.success.hsla()
                        } else {
                            c.text_secondary.hsla()
                        })
                        .child(dur(f.duration_ms)),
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
                            .child(dur(s.duration_ms)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .p(px(8.0))
                    .children(rows),
            )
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

    fn import_search_card(&self, at: (usize, usize), cx: &mut Context<Self>) -> AnyElement {
        let Some(item) = self.import.job.item(at) else {
            return div().into_any_element();
        };
        card(cx)
            .gap(px(10.0))
            .child(
                div()
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t!(
                        "import-search-for",
                        title = item.source.title.clone(),
                        artist = item.source.artist.clone()
                    )),
            )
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
                        Button::new("import-search-go")
                            .label(t!("import-search"))
                            .on_click(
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

    fn import_done_step(&self, cx: &mut Context<Self>) -> AnyElement {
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
                t!(
                    "import-done-body",
                    found = counts.auto,
                    missing = counts.not_found
                ),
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
            .children(
                self.import
                    .created
                    .iter()
                    .enumerate()
                    .map(|(i, (id, name))| {
                        let id = *id;
                        Button::new(("import-open", i))
                            .label(name.clone())
                            .icon(IconName::List)
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.navigate(Screen::Shared(id), cx)
                            }))
                    }),
            )
            .child(
                Button::new("import-again")
                    .label(t!("import-again"))
                    .variant(ButtonVariant::Ghost)
                    .on_click(cx.listener(|this, _, _, cx| this.reset_import(cx))),
            )
            .into_any_element()
    }
}
