//! What only the native side of a phone can do. Keeping the music playing once the
//! application is left: on Android a foreground service with a media session, on iOS an audio
//! session and the "now playing" centre (the sound itself is still made by `mixtape-audio`).
//! And a web sign-in whose cookies can be read, and a web view that runs a foreign script.
//! On a computer the plugin does nothing.

use serde::{Deserialize, Serialize};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{AppHandle, Manager, Runtime};

/// The track the system shows on the lock screen and in the notification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NowPlaying {
    pub title: String,
    pub artist: String,
    /// An `https` address; the native side downloads it.
    pub artwork: Option<String>,
    pub playing: bool,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
}

/// What the user asked from the lock screen, a headset or the car.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Command {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    #[serde(rename_all = "camelCase")]
    Seek {
        position_ms: u64,
    },
}

#[cfg(mobile)]
mod native {
    use serde::Serialize;
    use tauri::ipc::{Channel, InvokeResponseBody};
    use tauri::plugin::{PluginApi, PluginHandle};
    use tauri::{Manager, Runtime};

    use super::{Command, NowPlaying};

    #[cfg(target_os = "ios")]
    tauri::ios_plugin_binding!(init_plugin_media_controls);

    pub struct Handle<R: Runtime>(pub PluginHandle<R>);

    #[derive(Serialize)]
    struct Register {
        channel: Channel<()>,
    }

    pub fn register<R: Runtime>(
        app: &impl Manager<R>,
        api: PluginApi<R, ()>,
        on_command: impl Fn(Command) + Send + Sync + 'static,
    ) -> Result<(), Box<dyn std::error::Error>> {
        #[cfg(target_os = "android")]
        let handle =
            api.register_android_plugin("io.github.isweat.mixtape.media", "MediaPlugin")?;
        #[cfg(target_os = "ios")]
        let handle = api.register_ios_plugin(init_plugin_media_controls)?;
        let channel = Channel::new(move |body| {
            // A message that is not understood is ignored: nothing could be done about it.
            if let InvokeResponseBody::Json(json) = body
                && let Ok(command) = serde_json::from_str(&json)
            {
                on_command(command);
            }
            Ok(())
        });
        handle.run_mobile_plugin::<()>("register", Register { channel })?;
        app.manage(Handle(handle));
        Ok(())
    }

    #[derive(Serialize)]
    struct SignIn<'a> {
        url: &'a str,
        site: &'a str,
    }

    #[derive(serde::Deserialize)]
    struct SignedIn {
        cookies: Option<String>,
    }

    pub fn sign_in<R: Runtime>(
        handle: &Handle<R>,
        url: &str,
        site: &str,
    ) -> Result<Option<String>, String> {
        handle
            .0
            .run_mobile_plugin::<SignedIn>("signIn", SignIn { url, site })
            .map(|answer| answer.cookies)
            .map_err(|e| e.to_string())
    }

    #[derive(Serialize)]
    struct RunScript<'a> {
        /// Used on Android only: iOS runs the script directly in an empty page.
        page: &'a str,
        script: &'a str,
        input: &'a str,
    }

    #[derive(serde::Deserialize)]
    struct ScriptAnswer {
        text: String,
    }

    pub fn run_script<R: Runtime>(
        handle: &Handle<R>,
        script: &str,
        input: &str,
    ) -> Result<String, String> {
        let page = include_str!("script.html");
        handle
            .0
            .run_mobile_plugin::<ScriptAnswer>("runScript", RunScript { page, script, input })
            .map(|answer| answer.text)
            .map_err(|e| e.to_string())
    }

    pub fn show<R: Runtime>(
        handle: &Handle<R>,
        now: Option<&NowPlaying>,
    ) -> Result<(), String> {
        match now {
            Some(now) => handle.0.run_mobile_plugin::<()>("update", now),
            None => handle.0.run_mobile_plugin::<()>("clear", ()),
        }
        .map_err(|e| e.to_string())
    }
}

/// `on_command` receives what the system's controls ask for.
pub fn init<R: Runtime>(
    on_command: impl Fn(&AppHandle<R>, Command) + Send + Sync + 'static
) -> TauriPlugin<R> {
    Builder::<R, ()>::new("media-controls")
        .setup(move |app, api| {
            #[cfg(mobile)]
            {
                let handle = app.clone();
                native::register(app, api, move |command| on_command(&handle, command))?;
            }
            #[cfg(desktop)]
            let _ = (app, api, on_command);
            Ok(())
        })
        .build()
}

/// Shows `now` in the system's media controls, or takes them away. Blocks until the phone
/// has answered: not to be called from the main thread.
pub fn show<R: Runtime>(
    app: &AppHandle<R>,
    now: Option<&NowPlaying>,
) -> Result<(), String> {
    #[cfg(mobile)]
    if let Some(handle) = app.try_state::<native::Handle<R>>() {
        return native::show(&handle, now);
    }
    let _ = (app.try_state::<()>(), now);
    Ok(())
}

/// Shows the page at `url` over the application, until the user is back on `site` with a
/// session, or closes it. The cookies of `site`, as a `Cookie` header. Blocks until then:
/// not to be called from the main thread.
#[cfg(mobile)]
pub fn sign_in<R: Runtime>(
    app: &AppHandle<R>,
    url: &str,
    site: &str,
) -> Result<Option<String>, String> {
    let handle = app.try_state::<native::Handle<R>>().ok_or("the phone's side is missing")?;
    native::sign_in(&handle, url, site)
}

/// Runs `script`, the body of a function of one argument `input`, and returns the text it
/// returns. It runs in a web view of its own, out of sight, which reaches neither the network
/// nor the application, and which is stopped after 45 seconds. Blocks until then: not to be
/// called from the main thread.
#[cfg(mobile)]
pub fn run_script<R: Runtime>(
    app: &AppHandle<R>,
    script: &str,
    input: &str,
) -> Result<String, String> {
    let handle = app.try_state::<native::Handle<R>>().ok_or("the phone's side is missing")?;
    native::run_script(&handle, script, input)
}
