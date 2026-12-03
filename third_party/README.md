# third_party

Copies locales de trois crates `gpui-pre-*` 0.3.14, publiées sur crates.io : `gpui-pre-web`, `gpui-pre-platform` et `gpui-pre-windows`. Le `[patch.crates-io]` du `Cargo.toml` racine les substitue aux versions publiées, pour tout le workspace.

- **Pourquoi `gpui-pre-web` et `gpui-pre-platform`** : par défaut, elles activent la feature `multithreaded`, qui tire `wasm_thread` (exige Rust nightly). Pour ces deux copies, seule la feature par défaut change (`default = []`). Sans elles, la cible wasm ne compile pas. Le bureau utilise `gpui-pre-platform` sans changement d'usage.
- **Pourquoi `gpui-pre-windows`** : un correctif local, signalé par un commentaire « Mixtape » dans `src/platform.rs`, touche au suivi des fenêtres détruites (thread de vsync).
- **Règles** : ne pas modifier ces copies sans raison. À chaque montée de `gpui-kit`, les réaligner sur la nouvelle version, ou les supprimer si l'amont corrige le problème. Les fichiers `Cargo.toml.orig` et `LICENSE-APACHE` viennent du paquet publié : ne pas les éditer.
