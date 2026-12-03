//! `yt-dlp`: when a YouTube track has no direct stream and the tool is missing,
//! a dialog offers to download and install it.
//!
//! Nothing is downloaded without the user's consent. Once accepted, the rest is
//! automatic: download from the project's official releases, SHA-256 check,
//! install into the app data directory (see `mixtape_provider_ytmusic::ytdlp`),
//! then the waiting track is retried.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use mixtape_core::TrackRef;
use mixtape_provider_ytmusic::ytdlp::{self, Progress};
use mixtape_ui::components::{Button, ButtonVariant, DialogFrame};
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, ToHsla};

use crate::dialogs::{Emit, Event, on};
use crate::shell::AppShell;
use crate::shell::overlay::Modal;

#[derive(Debug, Default)]
enum Phase {
    #[default]
    Asking,
    Downloading(Arc<Progress>),
    Failed(String),
}

#[derive(Debug, Default)]
pub struct YtDlpInstall {
    phase: Phase,
    /// Track to retry once the tool is installed.
    retry: Option<TrackRef>,
    /// The user declined: do not ask again before the next launch
    /// (the settings button stays available).
    declined: bool,
}

/// Message `ytdlp::install` returns on cancellation. It is compared as text, so it must
/// match the producer exactly.
const CANCELLED: &str = "cancelled";

impl AppShell {
    /// Checks a playback error: if `yt-dlp` is missing, opens the dialog and
    /// returns `None`; otherwise returns the message to display.
    pub(in crate::shell) fn playback_failure(
        &mut self,
        error: String,
        cx: &mut Context<Self>,
    ) -> Option<String> {
        if mixtape_provider::missing_tool(&error) != Some("yt-dlp") {
            return Some(error);
        }
        let retry = self.queue.current().cloned();
        if matches!(self.services.ytdlp_install.phase, Phase::Downloading(..)) {
            // Already running: the last requested track will be the one retried.
            self.services.ytdlp_install.retry = retry;
            return None;
        }
        if !ytdlp::can_install() {
            return Some(t!("ytdlp-unsupported"));
        }
        if self.services.ytdlp_install.declined || self.layer.modal.is_some() {
            return Some(t!("ytdlp-missing"));
        }
        self.services.ytdlp_install = YtDlpInstall { phase: Phase::Asking, retry, declined: false };
        self.layer.modal = Some(Modal::YtDlp);
        cx.notify();
        None
    }

    /// Settings button: offers the install with no track waiting.
    pub(in crate::shell) fn offer_ytdlp_install(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.services.ytdlp_install.phase, Phase::Downloading(..)) {
            self.open_modal(Modal::YtDlp, window, cx);
            return;
        }
        self.services.ytdlp_install = YtDlpInstall::default();
        self.open_modal(Modal::YtDlp, window, cx);
    }

    /// The dialog closes ("Not now", Escape, click outside): on the question this
    /// is a refusal; during the download it keeps going.
    pub(in crate::shell) fn ytdlp_dialog_closed(&mut self) {
        if matches!(self.services.ytdlp_install.phase, Phase::Asking) {
            self.services.ytdlp_install.declined = true;
            if self.services.ytdlp_install.retry.take().is_some() {
                self.playback.playback_error = Some(t!("ytdlp-missing"));
            }
        }
    }

    /// Tick: redraws the progress bar.
    pub(in crate::shell) fn ytdlp_tick(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if matches!(self.services.ytdlp_install.phase, Phase::Downloading(..))
            && matches!(self.layer.modal, Some(Modal::YtDlp))
        {
            cx.notify();
        }
    }

    fn start_ytdlp_install(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let progress = Arc::new(Progress::default());
        self.services.ytdlp_install.phase = Phase::Downloading(progress.clone());
        let task = cx.background_executor().spawn(async move { ytdlp::install(&progress) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| shell.ytdlp_installed(result, cx));
        })
        .detach();
        cx.notify();
    }

    fn ytdlp_installed(
        &mut self,
        result: Result<std::path::PathBuf, String>,
        cx: &mut Context<Self>,
    ) {
        match result {
            Ok(path) => {
                tracing::info!(path = %path.display(), "yt-dlp installed");
                self.services.yt_dlp = true;
                let retry = self.services.ytdlp_install.retry.take();
                self.services.ytdlp_install = YtDlpInstall::default();
                if matches!(self.layer.modal, Some(Modal::YtDlp)) {
                    self.layer.modal = None;
                }
                // The waiting track restarts on its own.
                if let Some(track) = retry
                    && self.queue.current().is_some_and(|c| c.same_track(&track))
                {
                    self.playback.playback_error = None;
                    self.load_current(true, cx);
                }
            }
            // Cancelled by the user: the state has already been reset.
            Err(e) if e == CANCELLED => {}
            Err(e) => {
                tracing::warn!("yt-dlp installation: {e}");
                self.services.ytdlp_install.phase = Phase::Failed(e);
            }
        }
        cx.notify();
    }

    pub(in crate::shell) fn ytdlp_event(
        &mut self,
        ev: Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (&self.services.ytdlp_install.phase, ev) {
            (Phase::Asking | Phase::Failed(_), Event::Confirm) => self.start_ytdlp_install(cx),
            (Phase::Asking | Phase::Failed(_), Event::Secondary) => self.close_overlays(window, cx),
            (Phase::Downloading(progress), Event::Secondary) => {
                progress.cancel.store(true, Ordering::SeqCst);
                self.services.ytdlp_install =
                    YtDlpInstall { declined: true, ..YtDlpInstall::default() };
                self.close_overlays(window, cx);
            }
            _ => {}
        }
    }

    pub(in crate::shell) fn ytdlp_dialog(
        &self,
        emit: &Emit,
        cx: &App,
    ) -> AnyElement {
        let c = cx.theme().colors.clone();
        let text = |s: String| {
            div()
                .text_size(px(14.0))
                .line_height(relative(1.5))
                .text_color(c.text_secondary.hsla())
                .child(s)
        };
        let frame = DialogFrame::new("dlg-ytdlp").title(t!("ytdlp-title"));
        match &self.services.ytdlp_install.phase {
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
                let ratio =
                    if total > 0 { (done as f32 / total as f32).clamp(0.0, 1.0) } else { 0.0 };
                let mb = |b: u64| {
                    format!("{:.1}", b as f64 / 1_000_000.0).replace('.', &t!("decimal-separator"))
                };
                frame
                    .child(text(t!("ytdlp-downloading")))
                    .child(div().h(px(6.0)).rounded(px(3.0)).bg(c.text_primary.alpha(0.1)).child(
                        div().h_full().rounded(px(3.0)).bg(c.accent.hsla()).w(relative(ratio)),
                    ))
                    .child(div().text_size(px(12.0)).text_color(c.text_secondary.hsla()).child(t!(
                        "ytdlp-progress",
                        done = mb(done),
                        total = mb(total),
                        percent = (ratio * 100.0) as u32
                    )))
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
                .child(div().text_size(px(12.0)).text_color(c.danger.hsla()).child(error.clone()))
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
