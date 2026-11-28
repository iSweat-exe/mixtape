//! Notifications du système (centre de notifications Windows, macOS, D-Bus).
//!
//! Courtes et sans action : les actions (Rejoindre, Ignorer) sont dans la
//! fenêtre, sur la carte d'invitation. L'envoi passe par un seul fil à part,
//! qui les traite dans l'ordre : il peut lancer un processus (Windows) ou
//! attendre D-Bus (Linux), sans jamais bloquer l'interface ni multiplier les fils.

use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};

/// Titre et texte d'une notification.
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
                        .appname("mixtape")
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

pub fn show(title: String, body: String) {
    if let Some(tx) = worker() {
        let _ = tx
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .send((title, body));
    }
}
