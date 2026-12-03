//! Connexion Google dans une webview du système (WebView2, WKWebView, WebKitGTK).
//!
//! La fenêtre a sa propre boucle d'événements, qui doit tourner sur le fil
//! principal d'un processus : l'application la lance donc dans un sous-processus
//! (`mixtape --ytmusic-login`), qui écrit les cookies sur sa sortie standard puis
//! se termine. Le profil du navigateur est un dossier temporaire, effacé à la
//! fermeture : rien ne reste en dehors du coffre du système.

use std::time::{Duration, Instant};

use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::{WebContext, WebViewBuilder};

use crate::api::Cookies;

const START: &str = "https://accounts.google.com/ServiceLogin?ltmpl=music&service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F";
const MUSIC: &str = "https://music.youtube.com";
/// Cookies gardés.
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
/// Préfixe de la ligne écrite sur la sortie standard par le sous-processus.
pub const OUTPUT_PREFIX: &str = "MIXTAPE-COOKIES ";

/// Ouvre la fenêtre de connexion et attend la fin (connexion ou fermeture).
/// À appeler sur le fil principal, dans un processus dédié.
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
        // Connecté quand on est revenu sur music.youtube.com avec les cookies de session.
        let on_music = webview.url().is_ok_and(|u| u.starts_with(MUSIC));
        if !on_music {
            return;
        }
        let Ok(cookies) = webview.cookies_for_url(MUSIC) else {
            return;
        };
        // Seuls les cookies de session utiles à l'API : le reste (préférences,
        // mesures) grossirait inutilement ce que l'on garde dans le coffre.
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

/// `run_return` existe partout sauf sur certaines plateformes mobiles ; on garde
/// un nom unique pour l'appel ci-dessus.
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
