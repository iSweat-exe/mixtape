//! Settings › System: how the app fits in with the computer (media keys, notification-area
//! icon, global shortcuts), the listening history, and Last.fm scrobbling.

use mixtape_ui::components::{Button, ButtonSize, ButtonVariant, Switch, TextField, Tone};
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, InputState, ToHsla};
use mixtape_userdata::history::Listen;
use mixtape_userdata::settings::{LASTFM_SESSION, LASTFM_SHARED, Settings};

use crate::lastfm::{self, Credentials, Outcome, Scrobble, Scrobbler};
use crate::shell::AppShell;
use crate::shell::widgets::{card, field_label, heading, note};

/// Last.fm sign-in form (values not yet saved).
pub struct LastfmForm {
    api_key: Entity<InputState>,
    shared: Entity<InputState>,
    username: Entity<InputState>,
    password: Entity<InputState>,
    /// A sign-in is in progress.
    busy: bool,
    /// Result of the last sign-in: (success, message).
    message: Option<(bool, String)>,
}

impl LastfmForm {
    pub fn new(
        settings: &Settings,
        window: &mut Window,
        cx: &mut Context<AppShell>,
    ) -> Self {
        let api_key = settings.lastfm.api_key.clone();
        let username = settings.lastfm.username.clone();
        let has_secret = mixtape_userdata::settings::load_chunked(LASTFM_SHARED).is_some();
        Self {
            api_key: cx.new(|cx| InputState::new(window, cx).masked(true).default_value(api_key)),
            // Never shown again once saved: only whether one exists is indicated.
            shared: cx.new(|cx| {
                let state = InputState::new(window, cx).masked(true);
                if has_secret {
                    state.placeholder("••••••••••••")
                } else {
                    state
                }
            }),
            username: cx.new(|cx| InputState::new(window, cx).default_value(username)),
            password: cx.new(|cx| InputState::new(window, cx).masked(true)),
            busy: false,
            message: None,
        }
    }
}

/// Last.fm credentials from the settings and the vault; `None` unless fully set up.
pub(in crate::shell) fn lastfm_credentials(settings: &Settings) -> Option<Credentials> {
    if !settings.lastfm.enabled || settings.lastfm.api_key.trim().is_empty() {
        return None;
    }
    Some(Credentials {
        api_key: settings.lastfm.api_key.trim().to_owned(),
        shared_secret: mixtape_userdata::settings::load_chunked(LASTFM_SHARED)?,
        session_key: mixtape_userdata::settings::load_chunked(LASTFM_SESSION)?,
    })
}

impl AppShell {
    /// Starts the scrobbling thread if the account is connected.
    pub(in crate::shell) fn start_lastfm(&mut self) {
        let credentials = lastfm_credentials(&self.settings);
        self.sys.lastfm_connected = credentials.is_some();
        if self.sys.scrobbler.is_none() && credentials.is_some() {
            self.sys.scrobbler = Scrobbler::start(credentials);
        } else if let Some(s) = &self.sys.scrobbler {
            s.reconfigure(credentials);
        }
    }

    fn scrobble_of(
        &self,
        track: &mixtape_core::TrackRef,
        at: u64,
    ) -> Option<Scrobble> {
        let d = self.display(track)?;
        Some(Scrobble {
            artist: d.artist,
            title: d.title,
            album: d.album,
            duration_secs: u32::try_from(d.duration_ms / 1000).ok().filter(|s| *s > 0),
            timestamp: at,
        })
    }

    /// A track starts: "now playing" on Last.fm.
    pub(in crate::shell) fn now_playing_started(
        &mut self,
        track: &mixtape_core::TrackRef,
        _cx: &mut Context<Self>,
    ) {
        if !self.sys.lastfm_connected {
            return;
        }
        let at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        if let (Some(s), Some(scrobble)) = (&self.sys.scrobbler, self.scrobble_of(track, at)) {
            s.now_playing(scrobble);
        }
    }

    /// A track has been listened to long enough: scrobbled.
    pub(in crate::shell) fn track_listened(
        &mut self,
        listen: &Listen,
        _cx: &mut Context<Self>,
    ) {
        if !self.sys.lastfm_connected {
            return;
        }
        if let (Some(s), Some(scrobble)) =
            (&self.sys.scrobbler, self.scrobble_of(listen.track_ref(), listen.at))
        {
            s.scrobble(scrobble);
        }
    }

    /// Shows what the scrobbling thread could not do.
    pub(in crate::shell) fn lastfm_tick(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let Some(outcome) = self.sys.scrobbler.as_ref().and_then(Scrobbler::outcome) else {
            return;
        };
        match outcome {
            Outcome::SessionLost => {
                self.sys.lastfm_connected = false;
                self.notify_user(Tone::Danger, t!("lastfm-session-lost"), None, cx);
            }
            Outcome::Failed(error) => {
                self.notify_user(Tone::Warning, t!("lastfm-offline"), Some(error), cx);
            }
        }
    }

    fn lastfm_connect(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let form = &self.sys.lastfm_form;
        let api_key = form.api_key.read(cx).value().trim().to_owned();
        let typed_secret = form.shared.read(cx).value().trim().to_owned();
        let username = form.username.read(cx).value().trim().to_owned();
        let password = form.password.read(cx).value().to_string();
        let shared = if typed_secret.is_empty() {
            mixtape_userdata::settings::load_chunked(LASTFM_SHARED).unwrap_or_default()
        } else {
            typed_secret
        };
        if api_key.is_empty() || shared.is_empty() || username.is_empty() || password.is_empty() {
            self.sys.lastfm_form.message = Some((false, t!("lastfm-need-fields")));
            cx.notify();
            return;
        }
        self.sys.lastfm_form.busy = true;
        self.sys.lastfm_form.message = None;
        cx.notify();
        let (key, secret) = (api_key.clone(), shared.clone());
        let task = cx
            .background_executor()
            .spawn(async move { lastfm::authenticate(&key, &secret, &username, &password) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.sys.lastfm_form.busy = false;
                match result {
                    Ok(session) => shell.lastfm_signed_in(&api_key, &shared, session, cx),
                    Err(e) => {
                        shell.sys.lastfm_form.message =
                            Some((false, t!("lastfm-failed", error = e)));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Last.fm accepted the sign-in: everything is kept, except the password.
    fn lastfm_signed_in(
        &mut self,
        api_key: &str,
        shared: &str,
        session: lastfm::Session,
        cx: &mut Context<Self>,
    ) {
        let stored = mixtape_userdata::settings::store_chunked(LASTFM_SHARED, Some(shared))
            .and_then(|()| {
                mixtape_userdata::settings::store_chunked(LASTFM_SESSION, Some(&session.key))
            });
        if let Err(e) = stored {
            self.sys.lastfm_form.message = Some((false, t!("lastfm-failed", error = e)));
            return;
        }
        self.settings.lastfm.enabled = true;
        self.settings.lastfm.api_key = api_key.to_owned();
        self.settings.lastfm.username = session.username.clone();
        self.persist_settings();
        self.sys.lastfm_form.message =
            Some((true, t!("lastfm-connected", user = session.username)));
        self.start_lastfm();
        let _ = cx;
    }

    fn lastfm_disconnect(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let _ = mixtape_userdata::settings::store_chunked(LASTFM_SESSION, None);
        let _ = mixtape_userdata::settings::store_chunked(LASTFM_SHARED, None);
        self.settings.lastfm.enabled = false;
        self.settings.lastfm.username.clear();
        self.persist_settings();
        self.sys.lastfm_form.message = None;
        self.start_lastfm();
        cx.notify();
    }

    pub(in crate::shell) fn system_tab(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let c = cx.theme().colors.clone();
        let s = self.settings.system.clone();
        let toggle = |id: &'static str,
                      on: bool,
                      label: String,
                      desc: String,
                      change: fn(&mut crate::settings::SystemSettings),
                      cx: &mut Context<Self>| {
            Switch::new(id, on).label(label).description(desc).on_click(cx.listener(
                move |this, _, _, cx| {
                    change(&mut this.settings.system);
                    this.persist_settings();
                    cx.notify();
                },
            ))
        };
        let integration = card(cx)
            .child(heading(t!("system-integration")))
            .child(toggle(
                "sw-media-keys",
                s.media_keys,
                t!("system-media-keys"),
                t!("system-media-keys-desc"),
                |s| s.media_keys = !s.media_keys,
                cx,
            ))
            .child(toggle(
                "sw-tray",
                s.tray_icon,
                t!("system-tray"),
                t!("system-tray-desc"),
                |s| s.tray_icon = !s.tray_icon,
                cx,
            ))
            .child(toggle(
                "sw-shortcuts",
                s.global_shortcuts,
                t!("system-shortcuts"),
                t!("system-shortcuts-desc"),
                |s| s.global_shortcuts = !s.global_shortcuts,
                cx,
            ))
            .child(note(t!("system-shortcuts-list"), cx));
        let history = card(cx).child(heading(t!("history-title"))).child(toggle(
            "sw-history",
            s.history,
            t!("history-record"),
            t!("history-record-desc"),
            |s| s.history = !s.history,
            cx,
        ));
        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .max_w(px(860.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(22.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(c.text_primary.hsla())
                            .child(t!("system-title")),
                    )
                    .child(div().max_w(px(620.0)).child(note(t!("system-intro"), cx))),
            )
            .child(integration)
            .child(history)
            .child(self.lastfm_card(cx))
            .into_any_element()
    }

    fn lastfm_card(
        &self,
        cx: &mut Context<Self>,
    ) -> Div {
        let form = &self.sys.lastfm_form;
        let connected = self.sys.lastfm_connected;
        let c = cx.theme().colors.clone();
        let reveal = |field: &Entity<InputState>| {
            TextField::new(field).revealable(t!("field-show"), t!("field-hide"))
        };
        let message = form.message.clone().map(|(ok, text)| {
            div()
                .text_size(px(12.0))
                .text_color(if ok { c.success.hsla() } else { c.danger.hsla() })
                .child(text)
        });
        let body = if connected {
            div()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(note(
                    t!("lastfm-connected", user = self.settings.lastfm.username.clone()),
                    cx,
                ))
                .child(
                    div().child(
                        Button::new("lastfm-disconnect")
                            .label(t!("lastfm-disconnect"))
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| this.lastfm_disconnect(cx))),
                    ),
                )
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(10.0))
                .child(field_label(t!("lastfm-api-key"), cx))
                .child(reveal(&form.api_key))
                .child(field_label(t!("lastfm-shared"), cx))
                .child(reveal(&form.shared))
                .child(field_label(t!("lastfm-username"), cx))
                .child(TextField::new(&form.username))
                .child(field_label(t!("lastfm-password"), cx))
                .child(reveal(&form.password))
                .child(note(t!("lastfm-note"), cx))
                .child(
                    div().child(
                        Button::new("lastfm-connect")
                            .label(if form.busy {
                                t!("lastfm-connecting")
                            } else {
                                t!("lastfm-connect")
                            })
                            .size(ButtonSize::Small)
                            .disabled(form.busy)
                            .on_click(cx.listener(|this, _, _, cx| this.lastfm_connect(cx))),
                    ),
                )
        };
        card(cx)
            .child(heading(t!("lastfm-title")))
            .child(note(t!("lastfm-intro"), cx))
            .child(body)
            .children(message)
    }
}
