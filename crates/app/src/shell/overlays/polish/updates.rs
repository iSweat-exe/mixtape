//! Update check, download, install and the update banner.

use super::*;

impl AppShell {
    /// Checks for updates (at launch, then every 6 hours).
    pub(in crate::shell) fn check_update(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let Some(url) = update::feed_url() else {
            return;
        };
        if !matches!(self.polish.update, UpdateState::Idle | UpdateState::Failed(_)) {
            return;
        }
        let task = cx.background_executor().spawn(async move { update::check(url) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                if let Ok(Some(release)) = result {
                    shell.polish.update = UpdateState::Available(release);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(in crate::shell) fn download_update(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let UpdateState::Available(release) = self.polish.update.clone() else {
            return;
        };
        let progress = Arc::new(Progress::default());
        self.polish.update =
            UpdateState::Downloading(release.clone(), progress.clone(), std::time::Instant::now());
        let r = release.clone();
        let task = cx.background_executor().spawn(async move { update::download(&r, progress) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.polish.update = match result {
                    Ok(path) => UpdateState::Ready(release, path),
                    Err(e) => UpdateState::Failed(e),
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn install_update(
        &mut self,
        now: bool,
        cx: &mut Context<Self>,
    ) {
        let UpdateState::Ready(_, path) = self.polish.update.clone() else {
            return;
        };
        if now {
            match update::install(&path) {
                Ok(()) => cx.quit(),
                Err(e) => self.polish.update = UpdateState::Failed(e),
            }
        } else {
            // Installed at next launch (see `install_pending_update`).
            self.settings.app.pending_installer = Some(path.display().to_string());
            self.persist_settings();
            self.polish.update = UpdateState::Idle;
        }
        cx.notify();
    }

    /// Update banner (mockup "Update · states").
    pub(in crate::shell) fn update_banner(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let c = cx.theme().colors.clone();
        let mono = cx.theme().typography.font_mono.clone();
        let mb = |b: u64| format!("{:.1}", b as f64 / 1_000_000.0).replace('.', ",");
        let card = |title: String, body: AnyElement, actions: Vec<AnyElement>| {
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(16.0))
                .p(px(16.0))
                .rounded(px(12.0))
                .bg(c.surface_raised.alpha(0.9))
                .border_1()
                .border_color(c.accent.alpha(0.3))
                .child(Icon::new(IconName::Import).size(px(20.0)).color(c.accent.hsla()))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.0))
                        .flex_1()
                        .min_w(px(240.0))
                        .child(
                            div()
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(body),
                )
                .children(actions)
                .into_any_element()
        };
        let text = |s: String| {
            div()
                .text_size(px(12.0))
                .text_color(c.text_secondary.hsla())
                .child(s)
                .into_any_element()
        };
        match &self.polish.update {
            UpdateState::Idle => None,
            UpdateState::Failed(e) => Some(
                Banner::new(Tone::Warning, t!("update-failed"))
                    .description(e.clone())
                    .into_any_element(),
            ),
            UpdateState::Available(r) => Some(card(
                t!("update-available", version = r.version.clone()),
                text(format!(
                    "{}{}",
                    r.notes,
                    if r.asset.size > 0 {
                        format!(" {} MB", mb(r.asset.size))
                    } else {
                        String::new()
                    }
                )),
                vec![
                    Button::new("update-download")
                        .label(t!("update-download"))
                        .on_click(cx.listener(|this, _, _, cx| this.download_update(cx)))
                        .into_any_element(),
                ],
            )),
            UpdateState::Downloading(r, p, started) => {
                let done = p.done.load(Ordering::SeqCst);
                let total = p.total.load(Ordering::SeqCst).max(1);
                let ratio = (done as f32 / total as f32).clamp(0.0, 1.0);
                let elapsed = started.elapsed().as_secs_f32().max(0.5);
                let remaining =
                    ((total - done.min(total)) as f32 / (done as f32 / elapsed).max(1.0)) as u64;
                Some(card(
                    t!("update-downloading", version = r.version.clone()),
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(text(t!("update-background")))
                        .child(
                            div().h(px(6.0)).rounded(px(3.0)).bg(c.text_primary.alpha(0.1)).child(
                                div()
                                    .h_full()
                                    .rounded(px(3.0))
                                    .bg(c.accent.hsla())
                                    .w(relative(ratio)),
                            ),
                        )
                        .child(
                            div()
                                .font_family(mono)
                                .text_size(px(11.0))
                                .text_color(c.text_secondary.hsla())
                                .child(t!(
                                    "update-progress",
                                    done = mb(done),
                                    total = mb(total),
                                    percent = (ratio * 100.0) as u32,
                                    seconds = remaining
                                )),
                        )
                        .into_any_element(),
                    vec![
                        Button::new("update-cancel")
                            .label(t!("dialog-cancel"))
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if let UpdateState::Downloading(r, p, _) = &this.polish.update {
                                    p.cancel.store(true, Ordering::SeqCst);
                                    this.polish.update = UpdateState::Available(r.clone());
                                }
                                cx.notify();
                            }))
                            .into_any_element(),
                    ],
                ))
            }
            UpdateState::Ready(r, _) => Some(card(
                t!("update-ready-title", version = r.version.clone()),
                text(t!("update-ready-body")),
                vec![
                    Button::new("update-later")
                        .label(t!("update-later"))
                        .variant(ButtonVariant::Secondary)
                        .on_click(cx.listener(|this, _, _, cx| this.install_update(false, cx)))
                        .into_any_element(),
                    Button::new("update-restart")
                        .label(t!("update-restart"))
                        .on_click(cx.listener(|this, _, _, cx| this.install_update(true, cx)))
                        .into_any_element(),
                ],
            )),
        }
    }
}
