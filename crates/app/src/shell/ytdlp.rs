//! `yt-dlp` : quand un titre YouTube n'a pas de flux direct et que l'outil manque,
//! une boîte de dialogue propose de le télécharger et de l'installer.
//!
//! Rien n'est téléchargé sans l'accord de l'utilisateur. Une fois accepté, tout
//! est automatique : téléchargement depuis les versions officielles du projet,
//! vérification SHA-256, rangement dans le dossier de données de l'application
//! (voir `mixtape_ytmusic::ytdlp`), puis la piste qui attendait est relancée.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use mixtape_core::TrackRef;
use mixtape_ui::components::{Button, ButtonVariant, DialogFrame};
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, ToHsla};
use mixtape_ytmusic::ytdlp::{self, Progress};

use super::AppShell;
use super::overlay::Modal;
use crate::dialogs::{Emit, Event, on};

/// Où en est l'installation.
#[derive(Debug, Default)]
enum Phase {
    /// La question est posée.
    #[default]
    Asking,
    Downloading(Arc<Progress>),
    Failed(String),
}

#[derive(Debug, Default)]
pub struct YtDlpInstall {
    phase: Phase,
    /// Piste à relancer une fois l'outil installé.
    retry: Option<TrackRef>,
    /// L'utilisateur a refusé : on ne redemande pas avant le prochain lancement
    /// (le bouton des réglages reste là).
    declined: bool,
}

/// Message de l'annulation, renvoyé par `ytdlp::install`.
const CANCELLED: &str = "annulé";

impl AppShell {
    /// Passe une erreur de lecture au crible : si `yt-dlp` manque, ouvre la boîte
    /// de dialogue et renvoie `None` ; sinon renvoie le message à afficher.
    pub(super) fn playback_failure(&mut self, error: String, cx: &mut Context<Self>) -> Option<String> {
        if mixtape_provider::missing_tool(&error) != Some("yt-dlp") {
            return Some(error);
        }
        let retry = self.queue.current().cloned();
        if matches!(self.ytdlp_install.phase, Phase::Downloading(..)) {
            // Déjà en route : la dernière piste demandée sera celle relancée.
            self.ytdlp_install.retry = retry;
            return None;
        }
        if !ytdlp::can_install() {
            return Some(t!("ytdlp-unsupported"));
        }
        if self.ytdlp_install.declined || self.modal.is_some() {
            return Some(t!("ytdlp-missing"));
        }
        self.ytdlp_install = YtDlpInstall {
            phase: Phase::Asking,
            retry,
            declined: false,
        };
        self.modal = Some(Modal::YtDlp);
        cx.notify();
        None
    }

    /// Bouton des réglages : propose l'installation sans piste en attente.
    pub(super) fn offer_ytdlp_install(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.ytdlp_install.phase, Phase::Downloading(..)) {
            self.open_modal(Modal::YtDlp, window, cx);
            return;
        }
        self.ytdlp_install = YtDlpInstall::default();
        self.open_modal(Modal::YtDlp, window, cx);
    }

    /// Le dialogue se ferme (« Pas maintenant », Échap, clic à côté) : sur la
    /// question, c'est un refus ; pendant le téléchargement, il continue.
    pub(super) fn ytdlp_dialog_closed(&mut self) {
        if matches!(self.ytdlp_install.phase, Phase::Asking) {
            self.ytdlp_install.declined = true;
            if self.ytdlp_install.retry.take().is_some() {
                self.playback_error = Some(t!("ytdlp-missing"));
            }
        }
    }

    /// Battement : redessine la barre de progression.
    pub(super) fn ytdlp_tick(&mut self, cx: &mut Context<Self>) {
        if matches!(self.ytdlp_install.phase, Phase::Downloading(..))
            && matches!(self.modal, Some(Modal::YtDlp))
        {
            cx.notify();
        }
    }

    fn start_ytdlp_install(&mut self, cx: &mut Context<Self>) {
        let progress = Arc::new(Progress::default());
        self.ytdlp_install.phase = Phase::Downloading(progress.clone());
        let task = cx
            .background_executor()
            .spawn(async move { ytdlp::install(&progress) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| shell.ytdlp_installed(result, cx));
        })
        .detach();
        cx.notify();
    }

    fn ytdlp_installed(&mut self, result: Result<std::path::PathBuf, String>, cx: &mut Context<Self>) {
        match result {
            Ok(path) => {
                tracing::info!(path = %path.display(), "yt-dlp installé");
                self.yt_dlp = true;
                let retry = self.ytdlp_install.retry.take();
                self.ytdlp_install = YtDlpInstall::default();
                if matches!(self.modal, Some(Modal::YtDlp)) {
                    self.modal = None;
                }
                // La piste qui attendait repart d'elle-même.
                if let Some(track) = retry
                    && self.queue.current().is_some_and(|c| c.same_track(&track))
                {
                    self.playback_error = None;
                    self.load_current(true, cx);
                }
            }
            // Annulé par l'utilisateur : l'état a déjà été remis en place.
            Err(e) if e == CANCELLED => {}
            Err(e) => {
                tracing::warn!("installation de yt-dlp : {e}");
                self.ytdlp_install.phase = Phase::Failed(e);
            }
        }
        cx.notify();
    }

    pub(super) fn ytdlp_event(&mut self, ev: Event, window: &mut Window, cx: &mut Context<Self>) {
        match (&self.ytdlp_install.phase, ev) {
            (Phase::Asking | Phase::Failed(_), Event::Confirm) => self.start_ytdlp_install(cx),
            (Phase::Asking | Phase::Failed(_), Event::Secondary) => self.close_overlays(window, cx),
            (Phase::Downloading(progress), Event::Secondary) => {
                progress.cancel.store(true, Ordering::SeqCst);
                self.ytdlp_install = YtDlpInstall {
                    declined: true,
                    ..YtDlpInstall::default()
                };
                self.close_overlays(window, cx);
            }
            _ => {}
        }
    }

    pub(super) fn ytdlp_dialog(&self, emit: &Emit, cx: &App) -> AnyElement {
        let c = cx.theme().colors.clone();
        let text = |s: String| {
            div()
                .text_size(px(14.0))
                .line_height(relative(1.5))
                .text_color(c.text_secondary.hsla())
                .child(s)
        };
        let frame = DialogFrame::new("dlg-ytdlp").title(t!("ytdlp-title"));
        match &self.ytdlp_install.phase {
            Phase::Asking => frame
                .child(text(t!("ytdlp-body")))
                .child(text(t!("ytdlp-detail")))
                .footer(
                    Button::new("ytdlp-later")
                        .label(t!("ytdlp-later"))
                        .variant(ButtonVariant::Secondary)
                        .on_click(on(emit, Event::Secondary)),
                )
                .footer(
                    Button::new("ytdlp-install")
                        .label(t!("ytdlp-install"))
                        .on_click(on(emit, Event::Confirm)),
                )
                .into_any_element(),
            Phase::Downloading(progress) => {
                let done = progress.done.load(Ordering::SeqCst);
                let total = progress.total.load(Ordering::SeqCst);
                let ratio = if total > 0 {
                    (done as f32 / total as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let mb = |b: u64| {
                    format!("{:.1}", b as f64 / 1_000_000.0).replace('.', &t!("decimal-separator"))
                };
                frame
                    .child(text(t!("ytdlp-downloading")))
                    .child(
                        div()
                            .h(px(6.0))
                            .rounded(px(3.0))
                            .bg(c.text_primary.alpha(0.1))
                            .child(
                                div()
                                    .h_full()
                                    .rounded(px(3.0))
                                    .bg(c.accent.hsla())
                                    .w(relative(ratio)),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(c.text_secondary.hsla())
                            .child(t!(
                                "ytdlp-progress",
                                done = mb(done),
                                total = mb(total),
                                percent = (ratio * 100.0) as u32
                            )),
                    )
                    .footer(
                        Button::new("ytdlp-cancel")
                            .label(t!("dialog-cancel"))
                            .variant(ButtonVariant::Secondary)
                            .on_click(on(emit, Event::Secondary)),
                    )
                    .into_any_element()
            }
            Phase::Failed(error) => frame
                .child(text(t!("ytdlp-failed")))
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(c.danger.hsla())
                        .child(error.clone()),
                )
                .footer(
                    Button::new("ytdlp-close")
                        .label(t!("dialog-close"))
                        .variant(ButtonVariant::Secondary)
                        .on_click(on(emit, Event::Secondary)),
                )
                .footer(
                    Button::new("ytdlp-retry")
                        .label(t!("ytdlp-retry"))
                        .on_click(on(emit, Event::Confirm)),
                )
                .into_any_element(),
        }
    }
}
