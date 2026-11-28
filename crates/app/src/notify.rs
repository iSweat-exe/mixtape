//! Notifications du système (centre de notifications Windows, macOS, D-Bus).
//!
//! Courtes et sans action : les actions (Rejoindre, Ignorer) sont dans la
//! fenêtre, sur la carte d'invitation. L'envoi passe par un fil à part : il
//! peut lancer un processus (Windows) ou attendre D-Bus (Linux).

pub fn show(title: String, body: String) {
    std::thread::Builder::new()
        .name("mixtape-notify".into())
        .spawn(move || {
            let _ = notify_rust::Notification::new()
                .appname("mixtape")
                .summary(&title)
                .body(&body)
                .show();
        })
        .ok();
}
