//! Media keys and now-playing panel, notification-area icon and global shortcuts, kept in line
//! with Settings › System and the player.

use std::ffi::c_void;
use std::time::Duration;

use mixtape_audio::PlaybackState as EngineState;
use mixtape_ui::components::Tone;
use mixtape_ui::gpui::*;
use mixtape_ui::i18n::t;

use crate::shell::AppShell;
use crate::system::tray::{Labels, Tray};
use crate::system::{
    Command, Inbox, NowPlaying, PlaybackState, media::Media, shortcuts::Shortcuts,
};

/// Icon of the notification area.
const TRAY_ICON: &[u8] = include_bytes!("../../../../../assets/app/icon-32.png");

/// What is running, and what the window is (to bring it back to the front).
#[derive(Default)]
pub struct OsControls {
    inbox: Inbox,
    media: Option<Media>,
    tray: Option<Tray>,
    shortcuts: Option<Shortcuts>,
    window: Option<AnyWindowHandle>,
    /// A start-up that failed is not retried until the setting is turned off and on again.
    failed: [bool; 3],
    /// Window handle Windows needs for the media controls.
    hwnd: Option<usize>,
}

impl std::fmt::Debug for OsControls {
    fn fmt(
        &self,
        f: &mut std::fmt::Formatter<'_>,
    ) -> std::fmt::Result {
        f.debug_struct("OsControls").finish_non_exhaustive()
    }
}

#[cfg(windows)]
fn hwnd_of(window: &Window) -> Option<usize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get() as usize),
        _ => None,
    }
}

#[cfg(not(windows))]
fn hwnd_of(_: &Window) -> Option<usize> {
    None
}

impl OsControls {
    /// Remembers the window: called once, when it exists.
    pub fn attach(
        &mut self,
        window: &Window,
        handle: AnyWindowHandle,
    ) {
        self.window = Some(handle);
        self.hwnd = hwnd_of(window);
    }
}

impl AppShell {
    /// Starts or stops each service so that it follows the settings; called by every tick.
    fn reconcile_os_controls(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        let want = [
            self.settings.system.media_keys,
            self.settings.system.tray_icon,
            self.settings.system.global_shortcuts,
        ];
        let os = &mut self.sys.os;
        // Turned off: stopped, and allowed to try again next time.
        if !want[0] {
            os.media = None;
        }
        if !want[1] {
            os.tray = None;
        }
        if !want[2] {
            os.shortcuts = None;
        }
        for (i, wanted) in want.into_iter().enumerate() {
            if !wanted {
                os.failed[i] = false;
            }
        }
        let mut problems = Vec::new();
        if want[0] && os.media.is_none() && !os.failed[0] {
            let handle = os.hwnd.map(|h| h as *mut c_void);
            match Media::start(handle, os.inbox.sender()) {
                Ok(media) => os.media = Some(media),
                Err(e) => {
                    os.failed[0] = true;
                    problems.push((t!("system-media-failed"), e));
                }
            }
        }
        if want[1] && os.tray.is_none() && !os.failed[1] {
            let labels = Labels {
                show: t!("tray-show"),
                play_pause: t!("tray-play-pause"),
                next: t!("player-next"),
                previous: t!("player-previous"),
                quit: t!("tray-quit"),
            };
            match Tray::start(&labels, TRAY_ICON, os.inbox.sender()) {
                Ok(tray) => os.tray = Some(tray),
                Err(e) => {
                    os.failed[1] = true;
                    problems.push((t!("system-tray-failed"), e));
                }
            }
        }
        if want[2] && os.shortcuts.is_none() && !os.failed[2] {
            match Shortcuts::start() {
                Ok(s) => os.shortcuts = Some(s),
                Err(e) => {
                    os.failed[2] = true;
                    problems.push((t!("system-shortcuts-failed"), e));
                }
            }
        }
        for (title, detail) in problems {
            tracing::warn!("{title}: {detail}");
            self.notify_user(Tone::Warning, title, Some(detail), cx);
        }
    }

    /// Reads what the user asked for outside the window, and tells the system what plays.
    pub(in crate::shell) fn os_controls_tick(
        &mut self,
        cx: &mut Context<Self>,
    ) {
        self.reconcile_os_controls(cx);
        let mut commands = self.sys.os.inbox.poll();
        if let Some(t) = &self.sys.os.tray {
            commands.extend(t.poll());
        }
        if let Some(s) = &self.sys.os.shortcuts {
            commands.extend(s.poll());
        }
        for command in commands {
            self.run_os_command(command, cx);
        }
        self.publish_now_playing();
    }

    fn run_os_command(
        &mut self,
        command: Command,
        cx: &mut Context<Self>,
    ) {
        match command {
            Command::PlayPause => self.toggle_play(cx),
            Command::Play if !self.is_playing() => self.toggle_play(cx),
            Command::Pause if self.is_playing() => self.toggle_play(cx),
            Command::Play | Command::Pause => {}
            Command::Next => self.next(cx),
            Command::Previous => self.previous(cx),
            Command::Stop => {
                if self.is_playing() {
                    self.toggle_play(cx);
                }
            }
            Command::Show => {
                if let Some(handle) = self.sys.os.window {
                    let _ = handle.update(cx, |_, window, _| window.activate_window());
                }
            }
            Command::Quit => cx.quit(),
        }
    }

    /// Current track and state for the system's panel.
    fn publish_now_playing(&mut self) {
        if self.sys.os.media.is_none() {
            return;
        }
        let Some(status) = self.playback.status.clone() else {
            return;
        };
        let state = |position: Duration| match status.state {
            EngineState::Playing => PlaybackState::Playing(Some(position)),
            EngineState::Paused => PlaybackState::Paused(Some(position)),
            _ => PlaybackState::Stopped,
        };
        let info = self.now_playing();
        let remote_cover = self.queue.current().and_then(crate::artwork::url_of);
        let track = info.as_ref().map(|n| NowPlaying {
            title: n.title.clone(),
            artist: n.artist.clone(),
            album: n.album.clone(),
            // The cover the app shows (already in the cache) goes to the system as a file:
            // the track often carries no address, and the system cannot fetch what it
            // does not know about. The remote address stays as a fallback.
            cover_url: n.image.as_deref().and_then(system_cover_url).or(remote_cover),
            duration: status.duration,
        });
        let state = if self.playback.resolving.is_some() || track.is_none() {
            PlaybackState::Stopped
        } else {
            state(status.position)
        };
        if let (Some(media), Some(track)) = (&mut self.sys.os.media, track) {
            media.update(&track, state);
        }
    }
}

/// Address under which the system's media panel can read a cover stored on this device.
/// Windows reads `file://` + a native path; elsewhere the remote address is kept.
fn system_cover_url(path: &std::path::Path) -> Option<String> {
    if !cfg!(windows) || !path.is_file() {
        return None;
    }
    let shown = path.display().to_string();
    // `\?\C:\...` (verbatim) is not understood by the system's file lookup.
    let native = shown.strip_prefix(r"\?\").unwrap_or(&shown);
    Some(format!("file://{native}"))
}
