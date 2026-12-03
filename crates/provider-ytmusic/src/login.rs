//! Google sign-in in a system webview (WebView2, WKWebView, WebKitGTK).
//!
//! The window has its own event loop, which must run on a process's main thread: the
//! application therefore launches it in a subprocess (`mixtape --ytmusic-login`), which
//! writes the cookies to its standard output, then exits. The browser profile is a
//! temporary folder, deleted on close: nothing stays outside the system keychain.

use std::time::{Duration, Instant};

use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::{WebContext, WebViewBuilder};

use crate::api::Cookies;

const START: &str = "https://accounts.google.com/ServiceLogin?ltmpl=music&service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F";
const MUSIC: &str = "https://music.youtube.com";
/// Cookies kept.
const KEEP: &[&str] = &[
    "SID",
    "HSID",
    "SSID",
    "APISID",
    "SAPISID",
    "__Secure-1PSID",
    "__Secure-3PSID",
    "__Secure-1PAPISID",
    "__Secure-3PAPISID",
    "__Secure-1PSIDTS",
    "__Secure-3PSIDTS",
    "__Secure-1PSIDCC",
    "__Secure-3PSIDCC",
    "SIDCC",
    "LOGIN_INFO",
];
/// Prefix of the line written to standard output by the subprocess.
pub const OUTPUT_PREFIX: &str = "MIXTAPE-COOKIES ";

/// Opens the sign-in window and waits for the end (sign-in or closing).
/// To be called on the main thread, in a dedicated process.
pub fn run_login_window(title: &str) -> Option<Cookies> {
    let profile = std::env::temp_dir().join(format!("mixtape-login-{}", std::process::id()));
    let result = run(title, &profile);
    let _ = std::fs::remove_dir_all(&profile);
    result
}

fn run(
    title: &str,
    profile: &std::path::Path,
) -> Option<Cookies> {
    let event_loop = EventLoopBuilder::<()>::new().build();
    let window = WindowBuilder::new()
        .with_title(title)
        .with_inner_size(tao::dpi::LogicalSize::new(480.0, 720.0))
        .build(&event_loop)
        .ok()?;
    let mut context = WebContext::new(Some(profile.to_path_buf()));
    let webview = WebViewBuilder::new_with_web_context(&mut context)
        .with_url(START)
        .build(&window)
        .ok()?;

    let found = std::rc::Rc::new(std::cell::RefCell::new(None::<Cookies>));
    let out = found.clone();
    let mut check = Instant::now();
    #[allow(deprecated)]
    event_loop.run_return_compat(move |event, _, flow| {
        *flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(500));
        if let Event::WindowEvent { event: WindowEvent::CloseRequested, .. } = event {
            *flow = ControlFlow::Exit;
            return;
        }
        if check.elapsed() < Duration::from_millis(500) {
            return;
        }
        check = Instant::now();
        // Signed in once back on music.youtube.com with the session cookies.
        let on_music = webview.url().is_ok_and(|u| u.starts_with(MUSIC));
        if !on_music {
            return;
        }
        let Ok(cookies) = webview.cookies_for_url(MUSIC) else {
            return;
        };
        // Only the session cookies useful to the API: the rest (preferences,
        // measurements) would needlessly enlarge what we keep in the keychain.
        let header = cookies
            .iter()
            .filter(|c| KEEP.contains(&c.name()))
            .map(|c| format!("{}={}", c.name(), c.value()))
            .collect::<Vec<_>>()
            .join("; ");
        let cookies = Cookies(header);
        if cookies.is_valid() && cookies.0.contains("SID=") {
            *out.borrow_mut() = Some(cookies);
            *flow = ControlFlow::Exit;
        }
    });
    found.take()
}

/// `run_return` exists everywhere except on some mobile platforms; we keep a unique
/// name for the call above.
trait RunReturnCompat {
    fn run_return_compat<F>(
        self,
        f: F,
    ) where
        F: FnMut(Event<'_, ()>, &tao::event_loop::EventLoopWindowTarget<()>, &mut ControlFlow);
}

impl RunReturnCompat for tao::event_loop::EventLoop<()> {
    fn run_return_compat<F>(
        mut self,
        f: F,
    ) where
        F: FnMut(Event<'_, ()>, &tao::event_loop::EventLoopWindowTarget<()>, &mut ControlFlow),
    {
        use tao::platform::run_return::EventLoopExtRunReturn;
        self.run_return(f);
    }
}
