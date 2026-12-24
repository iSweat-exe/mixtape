//! YouTube Music account: Google sign-in and library loading.

use super::*;

impl AppShell {
    /// Loads the account library (once, or again with `force`).
    pub(in crate::shell) fn load_library(
        &mut self,
        force: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.services.ytmusic.is_signed_in()
            || (!force && matches!(self.browse.library, Some(View::Ready(_) | View::Loading)))
        {
            return;
        }
        self.browse.library = Some(View::Loading);
        cx.notify();
        let yt = self.services.ytmusic.clone();
        let task = cx.background_executor().spawn(async move { yt.library() });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.browse.library = Some(match result {
                    Ok(lib) => {
                        shell.catalog_songs(&lib.liked, cx);
                        for p in &lib.playlists {
                            if let Some(u) = &p.thumbnail {
                                shell.ensure_artwork(u, cx);
                            }
                        }
                        View::Ready(lib)
                    }
                    Err(mixtape_provider::Error::NotAuthenticated) => {
                        View::Failed(t!("ytm-session-expired"))
                    }
                    Err(e) => View::Failed(e.to_string()),
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::shell) fn sign_in_google(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        if self.browse.signing_in {
            return;
        }
        self.browse.signing_in = true;
        self.browse.account_message = None;
        cx.notify();
        let title = t!("ytm-login-window");
        let task = cx.background_executor().spawn(async move { run_login(&title) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.browse.signing_in = false;
                shell.browse.account_message = Some(match result {
                    Ok(Some(cookies)) => {
                        match crate::shell::credentials::store_ytmusic_cookies(Some(&cookies)) {
                            Ok(()) => {
                                shell.services.ytmusic = Arc::new(YtMusic::new(Some(cookies)));
                                shell.browse.library = None;
                                shell.load_library(true, cx);
                                shell.load_home(true, cx);
                                (true, t!("ytm-signed-in"))
                            }
                            Err(e) => (false, e),
                        }
                    }
                    Ok(None) => (false, t!("ytm-sign-in-cancelled")),
                    Err(e) => (false, e),
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(in crate::shell) fn sign_out_google(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let result = crate::shell::credentials::store_ytmusic_cookies(None);
        self.services.ytmusic = Arc::new(YtMusic::new(None));
        self.browse.library = None;
        self.load_home(true, cx);
        self.browse.account_message = Some(match result {
            Ok(()) => (true, t!("ytm-signed-out")),
            Err(e) => (false, e),
        });
        cx.notify();
    }

    /// YouTube Music card in the settings (Accounts tab).
    pub(in crate::shell) fn ytmusic_account_card(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let c = &theme.colors;
        let signed_in = self.services.ytmusic.is_signed_in();
        let status = if signed_in {
            mixtape_ui::components::Badge::new(t!("ytm-status-signed-in"))
                .tone(Tone::Success)
                .dot()
        } else {
            mixtape_ui::components::Badge::new(t!("ytm-status-anonymous"))
        };
        let note = |text: String| {
            div().text_size(px(12.0)).text_color(c.text_secondary.hsla()).child(text)
        };
        let action = if signed_in {
            Button::new("ytm-sign-out")
                .label(t!("ytm-sign-out"))
                .variant(ButtonVariant::Secondary)
                .on_click(cx.listener(|this, _, _, cx| this.sign_out_google(cx)))
        } else {
            Button::new("ytm-sign-in")
                .label(t!("ytm-sign-in"))
                .loading(self.browse.signing_in)
                .on_click(cx.listener(|this, _, _, cx| this.sign_in_google(cx)))
        };
        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .p(px(20.0))
            .rounded(px(theme.shape.radius_md))
            .bg(c.surface_raised.alpha(theme.background.glass))
            .border_1()
            .border_color(c.text_primary.alpha(0.06))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(icons::service_icon(ProviderId::YtMusic))
                    .child(
                        div()
                            .text_size(px(16.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("YouTube Music"),
                    )
                    .child(div().flex_1())
                    .child(status),
            )
            .child(note(t!("ytm-account-note")))
            .child(note(if self.services.yt_dlp {
                t!("ytm-ytdlp-found")
            } else {
                t!("ytm-ytdlp-missing")
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(action)
                    .when(
                        !self.services.yt_dlp && mixtape_provider_ytmusic::ytdlp::can_install(),
                        |d| {
                            d.child(
                                Button::new("ytm-ytdlp-install")
                                    .label(t!("ytm-ytdlp-install"))
                                    .variant(ButtonVariant::Secondary)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.offer_ytdlp_install(window, cx)
                                    })),
                            )
                        },
                    )
                    .children(self.browse.account_message.clone().map(|(ok, text)| {
                        div()
                            .text_size(px(13.0))
                            .text_color(if ok { c.success.hsla() } else { c.danger.hsla() })
                            .child(text)
                    })),
            )
    }
}
