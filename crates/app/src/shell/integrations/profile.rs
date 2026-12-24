//! Settings › Profile: who is listening, switching profile, export and import, and the
//! automatic backup to a cloud folder (Google Drive, OneDrive, Dropbox, iCloud Drive…).
//!
//! Mixtape never talks to a cloud service: the backup is a file written into a folder that
//! the service's own desktop client keeps in sync (see `mixtape_userdata::cloud`).

use std::path::PathBuf;

use mixtape_core::layout;
use mixtape_ui::components::{
    Avatar, Banner, Button, ButtonSize, ButtonVariant, Peer, Switch, TextField, Tone,
};
use mixtape_ui::gpui::prelude::FluentBuilder;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;
use mixtape_ui::{ActiveTheme, IconName, InputState, ToHsla};
use mixtape_userdata::backup::{self, Archive};
use mixtape_userdata::cloud::{self, Detected, Found, Service};
use mixtape_userdata::profiles::{Profile, Profiles};

use crate::shell::AppShell;
use crate::shell::widgets::{card, heading, note};

/// Ticks (200 ms) before the first backup of a session: the app has started by then.
const FIRST_BACKUP_TICKS: u32 = 50;
/// Ticks between two checks for something to back up (five minutes).
const BACKUP_EVERY_TICKS: u32 = 1500;

/// The profile in use and the state of its settings page.
pub(in crate::shell) struct ProfileState {
    /// The profile this window works on.
    pub(in crate::shell) active: Profile,
    profiles: Profiles,
    /// Name field of the settings page.
    name: Entity<InputState>,
    /// Result of the last action: (success, message).
    message: Option<(bool, String)>,
    /// Cloud folders found on this computer.
    detected: Vec<Detected>,
    /// Backups found in the folder chosen for the backup.
    backups: Vec<Found>,
    /// A backup is being written.
    busy: bool,
    /// Content of the last backup written, to write again only when something changed.
    last_fingerprint: Option<u64>,
    /// When the last backup was written (milliseconds since the Unix epoch).
    last_backup_ms: Option<u64>,
    ticks: u32,
}

impl ProfileState {
    pub(in crate::shell) fn new(
        window: &mut Window,
        cx: &mut Context<AppShell>,
    ) -> Self {
        let profiles = Profiles::load();
        let active = profiles
            .get(&layout::active_profile())
            .or_else(|| profiles.list().first())
            .cloned()
            .unwrap_or(Profile {
                id: layout::DEFAULT_PROFILE.to_owned(),
                name: None,
                sync_id: String::new(),
            });
        let current = active.name.clone().unwrap_or_default();
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t!("profile-name-placeholder"))
                .default_value(current)
        });
        Self {
            active,
            profiles,
            name,
            message: None,
            detected: Vec::new(),
            backups: Vec::new(),
            busy: false,
            last_fingerprint: None,
            last_backup_ms: None,
            ticks: 0,
        }
    }
}

/// Short local date and time of a backup.
fn when(ms: u64) -> String {
    use chrono::TimeZone;
    i64::try_from(ms)
        .ok()
        .and_then(|ms| chrono::Local.timestamp_millis_opt(ms).single())
        .map(|t| t.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}

fn service_name(service: Service) -> &'static str {
    match service {
        Service::GoogleDrive => "Google Drive",
        Service::OneDrive => "OneDrive",
        Service::Dropbox => "Dropbox",
        Service::ICloud => "iCloud Drive",
    }
}

impl AppShell {
    /// Name of the profile in use, as shown.
    pub(in crate::shell) fn profile_name(&self) -> String {
        self.profile
            .active
            .display_name(&crate::profile_picker::default_name())
            .to_owned()
    }

    fn profile_message(
        &mut self,
        ok: bool,
        text: String,
    ) {
        self.profile.message = Some((ok, text));
    }

    pub(in crate::shell) fn profile_tab_opened(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let task = cx.background_executor().spawn(async { cloud::detect() });
        cx.spawn(async move |this, cx| {
            let detected = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.profile.detected = detected;
                cx.notify();
            });
        })
        .detach();
        self.refresh_backups(cx);
    }

    /// Looks again at what the backup folder holds.
    fn refresh_backups(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let Some(folder) = self.settings.backup.folder.clone() else {
            self.profile.backups.clear();
            return;
        };
        let task = cx.background_executor().spawn(async move { cloud::list(&folder) });
        cx.spawn(async move |this, cx| {
            let found = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.profile.backups = found;
                cx.notify();
            });
        })
        .detach();
    }

    fn rename_profile(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let value = self.profile.name.read(cx).value().to_string();
        let id = self.profile.active.id.clone();
        match self.profile.profiles.rename(&id, &value) {
            Ok(()) => {
                if let Some(p) = self.profile.profiles.get(&id) {
                    self.profile.active = p.clone();
                }
                self.profile_message(true, t!("profile-renamed"));
            }
            Err(e) => {
                self.profile_message(false, t!("profile-action-failed", error = e.to_string()))
            }
        }
        cx.notify();
    }

    /// Starts the app again on the "Who is listening?" screen.
    pub(in crate::shell) fn switch_profile(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        match crate::launch::relaunch_choosing_profile() {
            Ok(()) => cx.quit(),
            Err(e) => {
                self.profile_message(false, t!("profile-action-failed", error = e.to_string()));
                cx.notify();
            }
        }
    }

    // --- Export and import ---------------------------------------------------------------

    fn export_profile(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let name = format!("{}.{}", self.profile_name(), backup::EXTENSION);
        let dir = layout::home_dir().unwrap_or_default();
        let receiver = cx.prompt_for_new_path(&dir, Some(&name));
        let profile = self.profile.active.clone();
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(mut path))) = receiver.await else {
                return;
            };
            if path.extension().is_none() {
                path.set_extension(backup::EXTENSION);
            }
            let target = path.clone();
            let result = cx
                .background_executor()
                .spawn(async move {
                    let archive = Archive::capture_profile(&profile)
                        .ok_or_else(|| backup::Error::Io("folder not found".into()))?;
                    archive.write(&target)
                })
                .await;
            let _ = this.update(cx, |shell, cx| {
                match result {
                    Ok(()) => shell.profile_message(
                        true,
                        t!("profile-exported", path = path.display().to_string()),
                    ),
                    Err(e) => shell
                        .profile_message(false, t!("profile-action-failed", error = e.to_string())),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn import_profile_file(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t!("profile-import-pick").into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(mut paths))) = receiver.await
                && let Some(path) = paths.pop()
            {
                let _ = this.update(cx, |shell, cx| shell.import_profile(path, cx));
            }
        })
        .detach();
    }

    /// Adds the profile of a backup file next to the current one. The profile in use is never
    /// overwritten: the imported one is opened from "Switch profile".
    fn import_profile(
        &mut self,
        path: PathBuf,
        cx: &mut Context<Self>,
    ) {
        let task = cx.background_executor().spawn(async move { Archive::read(&path) });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                let result = result.and_then(|archive| {
                    backup::import(
                        &mut shell.profile.profiles,
                        &archive,
                        &t!("profile-imported-name"),
                    )
                });
                match result {
                    Ok(profile) => {
                        let name =
                            profile.display_name(&crate::profile_picker::default_name()).to_owned();
                        shell.profile_message(true, t!("profile-imported-here", name = name));
                    }
                    Err(e) => shell
                        .profile_message(false, t!("profile-action-failed", error = e.to_string())),
                }
                cx.notify();
            });
        })
        .detach();
    }

    // --- Backup to a cloud folder -------------------------------------------------------

    fn set_backup_folder(
        &mut self,
        folder: PathBuf,
        cx: &mut Context<Self>,
    ) {
        self.settings.backup.folder = Some(folder);
        // Choosing a folder is asking for the backup.
        self.settings.backup.enabled = true;
        self.profile.last_fingerprint = None;
        self.persist_settings();
        self.refresh_backups(cx);
        self.backup_now(true, cx);
        cx.notify();
    }

    fn choose_backup_folder(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(t!("backup-pick-folder").into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(mut paths))) = receiver.await
                && let Some(folder) = paths.pop()
            {
                let _ = this.update(cx, |shell, cx| shell.set_backup_folder(folder, cx));
            }
        })
        .detach();
    }

    fn toggle_backup(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.settings.backup.enabled = !self.settings.backup.enabled;
        self.persist_settings();
        if self.settings.backup.enabled {
            self.backup_now(false, cx);
        }
        cx.notify();
    }

    /// Writes the backup in the background. Without `force`, nothing is written when the
    /// profile has not changed since the last backup.
    pub(in crate::shell) fn backup_now(
        &mut self,
        force: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(folder) = self.settings.backup.folder.clone() else {
            return;
        };
        if self.profile.busy {
            return;
        }
        self.profile.busy = true;
        let profile = self.profile.active.clone();
        let known = self.profile.last_fingerprint;
        let task = cx.background_executor().spawn(async move {
            let archive = Archive::capture_profile(&profile)
                .ok_or_else(|| backup::Error::Io("folder not found".into()))?;
            let fingerprint = archive.fingerprint();
            if !force && known == Some(fingerprint) {
                return Ok((fingerprint, false));
            }
            cloud::write(&folder, &archive).map(|_| (fingerprint, true))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |shell, cx| {
                shell.profile.busy = false;
                match result {
                    Ok((fingerprint, written)) => {
                        shell.profile.last_fingerprint = Some(fingerprint);
                        if written {
                            shell.profile.last_backup_ms = Some(mixtape_core::now_ms());
                            shell.profile.message = Some((true, t!("backup-done")));
                            shell.refresh_backups(cx);
                        }
                    }
                    Err(e) => {
                        tracing::warn!("profile backup failed: {e}");
                        shell.profile.message =
                            Some((false, t!("backup-failed", error = e.to_string())));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Last backup, written before the app closes so that the cloud folder holds what the
    /// next device will read. The files are small: nothing the user would wait for.
    pub(in crate::shell) fn backup_on_quit(&mut self) {
        let backup = &self.settings.backup;
        let (true, Some(folder)) = (backup.enabled, backup.folder.as_deref()) else {
            return;
        };
        let Some(archive) = Archive::capture_profile(&self.profile.active) else {
            return;
        };
        if self.profile.last_fingerprint != Some(archive.fingerprint())
            && let Err(e) = cloud::write(folder, &archive)
        {
            tracing::warn!("profile backup on quit failed: {e}");
        }
    }

    /// Called on every tick: the first backup shortly after launch, then every five minutes
    /// (only written when something changed).
    pub(in crate::shell) fn profile_tick(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.profile.ticks = self.profile.ticks.saturating_add(1);
        let t = self.profile.ticks;
        if self.settings.backup.enabled
            && (t == FIRST_BACKUP_TICKS
                || (t > FIRST_BACKUP_TICKS && t.is_multiple_of(BACKUP_EVERY_TICKS)))
        {
            self.backup_now(false, cx);
        }
    }

    // --- Page ------------------------------------------------------------------------------

    pub(in crate::shell) fn profile_tab(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let c = cx.theme().colors.clone();
        let p = &self.profile;
        let (_, color) = mixtape_userdata::library::placeholder(&self.profile_name(), &p.active.id);
        let me = Peer::new(self.profile_name(), color).image(crate::avatars::mine());

        let message = p
            .message
            .clone()
            .map(|(ok, text)| Banner::new(if ok { Tone::Success } else { Tone::Danger }, text));

        let identity = card(cx)
            .child(heading(t!("profile-title")))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(16.0))
                    .child(Avatar::new(me).diameter(64.0))
                    .child(div().flex_1().max_w(px(320.0)).child(TextField::new(&p.name)))
                    .child(
                        Button::new("profile-rename")
                            .label(t!("profile-save"))
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| this.rename_profile(cx))),
                    ),
            )
            .child(note(t!("profile-intro"), cx))
            .child(
                div().flex().child(
                    Button::new("profile-switch")
                        .label(t!("profile-switch"))
                        .icon(IconName::Users)
                        .size(ButtonSize::Small)
                        .on_click(cx.listener(|this, _, _, cx| this.switch_profile(cx))),
                ),
            );

        let files = card(cx)
            .child(heading(t!("profile-files-title")))
            .child(note(t!("profile-files-body"), cx))
            .child(
                div()
                    .flex()
                    .gap(px(8.0))
                    .child(
                        Button::new("profile-export")
                            .label(t!("profile-export"))
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| this.export_profile(cx))),
                    )
                    .child(
                        Button::new("profile-import-file")
                            .label(t!("profile-import"))
                            .icon(IconName::Import)
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| this.import_profile_file(cx))),
                    ),
            );

        let folder = self.settings.backup.folder.clone();
        let detected = p.detected.iter().enumerate().map(|(i, d)| {
            let path = d.path.clone();
            Button::new(SharedString::from(format!("backup-detected-{i}")))
                .label(t!("backup-use", service = service_name(d.service)))
                .size(ButtonSize::Small)
                .variant(ButtonVariant::Secondary)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.set_backup_folder(path.clone(), cx);
                }))
        });
        let status = match (&folder, p.last_backup_ms) {
            (None, _) => t!("backup-no-folder"),
            (Some(_), Some(ms)) => t!("backup-last", time = when(ms)),
            (Some(_), None) => t!("backup-not-yet"),
        };
        let available =
            p.backups
                .iter()
                .filter(|b| b.sync_id != p.active.sync_id)
                .enumerate()
                .map(|(i, b)| {
                    let path = b.path.clone();
                    let name = if b.name.is_empty() {
                        t!("profile-imported-name")
                    } else {
                        b.name.clone()
                    };
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .text_size(px(13.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(div().font_weight(FontWeight::MEDIUM).child(name))
                                .child(
                                    div()
                                        .text_size(px(12.0))
                                        .text_color(c.text_secondary.hsla())
                                        .child(when(b.exported_at)),
                                ),
                        )
                        .child(
                            Button::new(SharedString::from(format!("backup-import-{i}")))
                                .label(t!("backup-restore"))
                                .size(ButtonSize::Small)
                                .variant(ButtonVariant::Secondary)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.import_profile(path.clone(), cx);
                                })),
                        )
                });
        let available: Vec<_> = available.collect();

        let cloud = card(cx)
            .child(heading(t!("backup-title")))
            .child(note(t!("backup-body"), cx))
            .child(
                Switch::new("backup-enabled", self.settings.backup.enabled && folder.is_some())
                    .label(t!("backup-auto"))
                    .description(t!("backup-auto-body"))
                    .disabled(folder.is_none())
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_backup(cx))),
            )
            .child(div().text_size(px(13.0)).child(match &folder {
                Some(f) => t!("backup-folder", path = f.display().to_string()),
                None => t!("backup-no-folder"),
            }))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.0))
                    .children(detected)
                    .child(
                        Button::new("backup-choose")
                            .label(t!("backup-choose"))
                            .size(ButtonSize::Small)
                            .variant(ButtonVariant::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| this.choose_backup_folder(cx))),
                    )
                    .child(
                        Button::new("backup-now")
                            .label(t!("backup-now"))
                            .size(ButtonSize::Small)
                            .disabled(folder.is_none() || p.busy)
                            .on_click(cx.listener(|this, _, _, cx| this.backup_now(true, cx))),
                    ),
            )
            .child(note(status, cx))
            .when(!available.is_empty(), |d| {
                d.child(heading(t!("backup-available")))
                    .child(div().flex().flex_col().gap(px(10.0)).children(available))
            });

        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .max_w(px(760.0))
            .children(message)
            .child(identity)
            .child(files)
            .child(cloud)
            .into_any_element()
    }
}
