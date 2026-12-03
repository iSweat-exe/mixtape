//! System notifications (Windows notification center, macOS, D-Bus).
//!
//! Short and action-less: actions (Join, Ignore) are in the window, on the invitation card.
//! Sending goes through a single separate thread that handles them in order. It may spawn a
//! process (Windows) or wait on D-Bus (Linux), and must never block the UI or spawn more
//! threads.

use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};

/// Title and body of a notification.
type Note = (String, String);

fn worker() -> Option<&'static Mutex<Sender<Note>>> {
    static TX: OnceLock<Option<Mutex<Sender<Note>>>> = OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Note>();
        std::thread::Builder::new()
            .name("mixtape-notify".into())
            .spawn(move || {
                for (title, body) in rx {
                    let _ = notify_rust::Notification::new()
                        .appname(mixtape_core::layout::APP_DIR)
                        .summary(&title)
                        .body(&body)
                        .show();
                }
            })
            .ok()
            .map(|_| Mutex::new(tx))
    })
    .as_ref()
}

pub fn show(
    title: String,
    body: String,
) {
    if let Some(tx) = worker() {
        let _ = tx.lock().unwrap_or_else(|e| e.into_inner()).send((title, body));
    }
}
