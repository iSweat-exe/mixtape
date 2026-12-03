# Carte des crates

## Principe

- **Arborescence plate** : chaque crate vit dans `crates/<dossier>/` et s'appelle `mixtape-<dossier>` (ex. `crates/app-desktop` → `mixtape-app-desktop`).
- **Dépendances vers le bas** : un crate ne dépend que de crates de couche inférieure. Les couches sont numérotées de L0 (le modèle) à L6 (les points d'entrée).
- **Versions internes centralisées** : chaque crate interne est déclaré une fois dans `[workspace.dependencies]` du `Cargo.toml` racine ; les crates écrivent `mixtape-core.workspace = true`.
- **Vérifié** par `cargo run -p xtask -- check-layers`, lancé par le job « Couches de dépendances » de la CI.

## Tableau des couches

« Compile en wasm » reprend la liste `-p` du job « Cible wasm » de `.github/workflows/ci.yml` : oui = listé là, non = absent.

| Couche | Crate | Rôle | Compile en wasm |
|---|---|---|---|
| L0 | `mixtape-core` | Modèle de domaine : pistes, playlists, file d'attente, état du lecteur, versions, chemins | oui |
| L0 | `mixtape-i18n` | Chargement Fluent, macro `t!`, détection de la langue | oui |
| L0 | `mixtape-theme` | Jetons du design system, thèmes TOML, rechargement à chaud | oui |
| L0 | `mixtape-motion` | Courbes, interpolation, entrées échelonnées (partagées par l'app et l'installeur) | oui |
| L1 | `mixtape-platform` | Ports `Storage`, `SecretStore` et `Http`, avec les implémentations natives et web | oui |
| L2 | `mixtape-audio` | Moteur audio : décodage, sortie (cpal sur le bureau, Web Audio dans le navigateur), file de lecture | oui |
| L2 | `mixtape-lyrics` | Paroles : modèle, lecteurs LRC, TTML et Lyricsfile, sources Unison et LRCLIB | oui |
| L2 | `mixtape-userdata` | Réglages, reprise de lecture, titres aimés, bibliothèque locale, avatars, pochettes | oui |
| L2 | `mixtape-share` | Modèle portable du partage : clés, rôles, invitations, documents Loro, écoute, amis | oui |
| L3 | `mixtape-p2p` | Transport P2P : nœud iroh, gossip, session d'écoute (réexporte `mixtape-share`) | non |
| L3 | `mixtape-provider` | Trait `Provider` commun aux services, import et correspondance des pistes | non |
| L3 | `mixtape-provider-spotify` | Spotify : API Web (OAuth PKCE), lecture librespot | non |
| L3 | `mixtape-provider-ytmusic` | YouTube Music : API web interne, flux audio, `yt-dlp` en secours | non |
| L3 | `mixtape-provider-soundcloud` | SoundCloud : API officielle ou `client_id` saisi | non |
| L3 | `mixtape-provider-applemusic` | Squelette (pas encore de communication avec le service) | non |
| L3 | `mixtape-provider-deezer` | Squelette (pas encore de communication avec le service) | non |
| L3 | `mixtape-provider-tidal` | Squelette (pas encore de communication avec le service) | non |
| L4 | `mixtape-ui` | Design system GPUI : seul crate qui dépend de GPUI | oui |
| L5 | `mixtape-app` | Écrans, état et barre de lecture, partagés bureau et web ; sans point d'entrée | non (pas encore) |
| L5 | `mixtape-desktop` | Discord Rich Presence, notifications système, mises à jour ; vide en wasm | oui (vide) |
| L6 | `mixtape-app-desktop` (binaire `mixtape`) | Binaire du bureau : ligne de commande, journal, sous-processus de connexion | non |
| L6 | `mixtape-app-web` | Prototype navigateur : démonstration du design system en WebAssembly | non (hors liste CI) |
| L6 | `mixtape-installer` (binaires `mixtape-setup`, `mixtape-pack`) | Installeur, désinstalleur et outil de publication | non |

`mixtape-app-web` ne compile que pour wasm, mais la CI ne le compile pas : son statut n'est donc pas vérifié.

## Règles de couches

- **Sens des dépendances** : une crate ne dépend que de couches inférieures. Les écarts actuels sont listés plus bas.
- **Pas de dépendance native non conditionnée** en L0 à L2, dans `platform` et dans `ui` : pas de `tokio`, `iroh`, `ureq`, `cpal`, `keyring` ni `mio` sauf sous `[target.'cfg(not(target_family = "wasm"))'.dependencies]`.
- **`mixtape-app` ne dépend pas directement** d'`iroh`, `ureq`, `keyring` ni `cpal` : il passe par les crates des couches inférieures.
- **Les points d'entrée L6 sont des feuilles** : aucun crate ne dépend de `mixtape-app-desktop`, `mixtape-app-web` ni `mixtape-installer`.

### Écarts actuels

- `mixtape-app` → `mixtape-desktop` (L5 → L5) : le binaire natif tire le bureau. Exception connue, à faire disparaître par injection de trait (« phase B »).
- `mixtape-userdata` → `mixtape-audio` et `mixtape-share` : dépendances entre crates de la même couche L2.
- `mixtape-share` → `iroh-base` (clés ed25519) sans condition cible : seul crate L2 à tirer iroh. Le transport reste dans `mixtape-p2p`. À corriger ou à acter.

## Ajouter un crate

1. Choisir sa couche : la plus basse qui suffit à ses dépendances.
2. Créer `crates/<dossier>/` avec `name = "mixtape-<dossier>"`, `version.workspace = true` et `edition.workspace = true`.
3. Déclarer le crate dans `members` et dans `[workspace.dependencies]` du `Cargo.toml` racine.
4. L'ajouter à la table de couches dans `xtask/src/main.rs`, puis au tableau de ce document.
5. Lancer `cargo run -p xtask -- check-layers`.
6. S'il doit compiler en wasm, l'ajouter à la liste `-p` du job « Cible wasm » de `.github/workflows/ci.yml`.

## Web

- La cible est `wasm32-unknown-unknown` (`rustup target add wasm32-unknown-unknown`).
- `mixtape-share` utilise `getrandom` : en wasm, `RUSTFLAGS` doit contenir `--cfg getrandom_backend="wasm_js"`. `cargo run -p xtask -- web` le pose ; le job « Cible wasm » de la CI aussi.
- Les copies locales de `gpui-pre-web` et `gpui-pre-platform` (`third_party/`, voir `third_party/README.md`) sont nécessaires à la cible wasm.
- Détails du prototype et de ce qui reste à faire : `crates/app-web/README.md`.
