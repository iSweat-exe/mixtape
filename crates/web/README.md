# Mixtape sur le web

Version navigateur de Mixtape, avec la même interface (GPUI compilé en WebAssembly).

> [!WARNING]
> **Spike, pas un produit.** Ce crate prouve que l'interface et l'audio tournent
> dans un navigateur. Il n'affiche que des données factices : l'application elle-même
> (`crates/shell`) ne se compile pas encore en wasm. Rien ici n'est officiel tant que
> la liste « Reste à faire » n'est pas vide.

## Objectif final

**Rendre la progression persistante.** Quelqu'un qui ouvre Mixtape dans son
navigateur doit retrouver, au rechargement et d'une visite à l'autre, là où il
s'était arrêté :

- la reprise de lecture (dernière piste, position, volume) ;
- ses réglages (thème, langue, comptes connectés) ;
- ses favoris et ses playlists.

À terme, la même chose d'un appareil à l'autre, grâce à la synchronisation de
`mixtape-sync`.

Critère de réussite : depuis le navigateur seul, ouvrir l'app, se connecter à au
moins un service, chercher et jouer un titre, fermer l'onglet, puis tout retrouver
au retour. La liste des fonctions absentes du web (Spotify, `yt-dlp`, P2P…) est
alors écrite noir sur blanc, et une CI le vérifie sur les navigateurs visés.

## Où on en est

| Brique | État |
|---|---|
| Design system (`mixtape-ui`) dans le navigateur, WebGPU | Fait, vérifié dans le navigateur intégré |
| Couche plateforme (`mixtape-platform` : `Storage`, `SecretStore`, `Http`) | Fait, version native et web |
| Audio Web Audio (`mixtape-audio`) : lecture, pause, reprise, fin de piste | Fait, vérifié (compteurs du contexte audio) |
| `resume.rs`, secrets de `settings.rs`, `OsKeyStore` via la couche plateforme | Fait |
| Providers (`soundcloud`, `ytmusic`, `spotify`) en wasm | **Ne compile pas** |
| `sync` (P2P) en wasm | **Ne compile pas** |
| `mixtape-lyrics` (modèle, lecteurs LRC/TTML/Lyricsfile) | Compile en wasm ; le réseau et le cache disque restent au bureau |
| `crates/app` découpé en `shell`, `data`, `lyrics`, `desktop` et un binaire | Fait |
| `mixtape-data`, `mixtape-shell` en wasm | **Ne compile pas** (dépendent de `sync` et des providers) |

Crates qui compilent pour `wasm32-unknown-unknown` : `core`, `theme`, `i18n`, `ui`,
`platform`, `audio`, `lyrics`, `motion` (et `desktop`, vide en wasm). La CI le vérifie
(job « Cible wasm »).

## Lancer le spike

Prérequis, une fois :

```powershell
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
```

La version de `wasm-bindgen-cli` doit être celle de la crate `wasm-bindgen` du
`Cargo.lock`.

Puis :

```powershell
.\crates\web\build.ps1
python -m http.server 8080 --directory crates/web/www
```

Ouvrir <http://localhost:8080/> dans un navigateur avec WebGPU ou WebGL2. Le bouton
« Lecture » joue un son généré en mémoire (le navigateur exige un geste pour démarrer
l'audio). `build.ps1 -Release` fait un build optimisé. Le build de debug pèse environ
22 Mo.

## Reste à faire

### 1. Persistance (l'objectif)

- [ ] Migrer le reste des fichiers vers `Storage` : `settings.toml`, `liked.json`,
      `avatar.jpg`, playlists de `sync/storage` (un JSON par playlist + `social.json`),
      caches (artwork, paroles, avatars, couvertures). Aujourd'hui seule la reprise
      de lecture est migrée.
- [ ] Remplacer `localStorage` (synchrone, environ 5 Mo pour toute l'origine) par
      IndexedDB pour les playlists et les caches. Le trait `Storage` est synchrone :
      prévoir un chargement au démarrage avec écriture différée, ou un trait async.
- [ ] Demander un stockage durable (`navigator.storage.persist()`) et gérer le dépassement
      de quota. Vérifier le comportement de Safari, qui peut effacer les données d'un
      site après une période sans visite.
- [ ] Versionner le format des données stockées et écrire les migrations.
- [ ] Gérer plusieurs onglets ouverts en même temps sur les mêmes données.
- [ ] Export et import des données (filet de sécurité tant que le stockage reste local).
- [ ] Synchronisation entre appareils (dépend du P2P ou d'un backend, voir plus bas).
- [ ] Tests de persistance dans un vrai navigateur : écrire, recharger, relire.

### 2. Secrets et comptes

- [ ] Chiffrement WebCrypto (clé non exportable) pour `SecretStore`. Aujourd'hui les
      secrets web sont dans `localStorage`, en clair, lisibles par toute extension.
      **Ne pas y mettre de vrais jetons avant.**
- [ ] Connexion OAuth dans le navigateur (pas de redirection vers une adresse locale,
      pas de webview `wry`).

### 3. Réseau et providers (le plus gros chantier)

- [ ] Passer les appels HTTP de `ureq` (synchrone) au trait `Http` (async), dans les
      providers, `lyrics`, `artwork`, `update`. Le trait `Provider` devient `?Send` en wasm.
- [ ] Activer `getrandom/js` (bloque `provider` et `ytmusic`).
- [ ] Remplacer ou isoler `ring` (TLS d'`ureq`, bloque `soundcloud` et `sync`).
- [ ] **Un backend** pour YouTube Music, SoundCloud et Spotify : leurs API n'autorisent
      pas le CORS, un navigateur ne peut pas les appeler directement.
- [ ] Décider ce qui sort du web : `librespot` (TCP brut), `yt-dlp`, `ffmpeg`, la webview
      de connexion, les sous-processus.
- [ ] Flux HTTP et HLS pour le moteur audio (aujourd'hui seule la source `Media` s'ouvre
      dans le navigateur).

### 4. Découper `crates/app`

Le découpage est fait : `crates/app` n'est plus qu'un binaire, l'application vit
dans des crates séparés (voir « Où on en est »). Reste à les rendre portables.

- [x] Séparer une lib (état, shell, vues) d'un binaire natif : `mixtape-shell`
      (écrans, état, dialogues, atelier) et `mixtape` (ligne de commande, journal,
      sous-processus de connexion). Le point d'entrée commun est `mixtape_shell::launch`.
- [x] Isoler les services du bureau (Discord, notifications, mises à jour) dans
      `mixtape-desktop`, vide en wasm. Une seule couture côté interface :
      `crates/shell/src/native.rs`, où brancher des réalisations vides pour le web.
- [x] Sortir les paroles (`mixtape-lyrics`) : modèle et lecteurs de formats compilent
      en wasm, seuls `net` (ureq, cache disque) et `fetch` restent au bureau.
- [x] Sortir les données (`mixtape-data`) et séparer les réglages des identifiants de
      providers (`shell/integrations/credentials.rs`) : les réglages ne dépendent plus
      de `soundcloud`, `spotify` ni `ytmusic`.
- [ ] `mixtape-data` et `mixtape-shell` ne compilent pas en wasm : `mixtape-sync`
      (`iroh`, types `Track` et `PublicKey`) et les providers les bloquent. Séparer le
      modèle de `mixtape-sync` du transport `iroh` débloque `mixtape-data`.
- [ ] Dans `mixtape-shell`, remplacer `std::fs`, `std::thread`, `std::process` et
      `Command::new` par la couche plateforme, ou les placer sous `cfg`.
- [ ] Le `Player` web n'est ni `Send` ni `Sync` : adapter `shell/mod.rs`
      (`background_executor().spawn(async { Player::new() })`) et les autres usages.
- [ ] Remplacer `std::thread`, `tokio` multi-fil et `notify` (rechargement à chaud des
      thèmes) dans le code destiné au web.
- [ ] Chargement des polices : pas de dossier de polices dans le navigateur.

### 5. Audio

- [ ] Vérifier dans le navigateur : seek, volume, rééchantillonnage (le contexte était à
      44,1 kHz, le chemin 44,1 → 48 kHz n'a été testé qu'en natif), coupures sous charge.
- [ ] Vérifier que le son sort réellement (on n'a lu que les compteurs du contexte audio).
- [ ] Mesurer le décodage sur de vrais morceaux en release ; le déplacer dans un Web Worker
      si le fil principal bute.

### 6. Écoute partagée (P2P)

- [ ] Vérifier le support navigateur d'`iroh` 1.5 (limité, via relais). Sinon, sortir
      l'écoute partagée du premier périmètre web.

### 7. Industrialisation

- [ ] Build release optimisé (`wasm-opt`), mesure du poids final et chargement progressif.
- [ ] Un vrai outil de build (`trunk` ou équivalent) à la place de `build.ps1` et du
      serveur `python`.
- [x] CI : compiler la cible wasm (`cargo check` sur les crates portables).
- [ ] CI : lancer des tests navigateur, et ajouter `mixtape-data` puis `mixtape-shell` au
      job wasm à mesure qu'ils compilent.
- [ ] Tester Chrome, Firefox et Safari, le clavier, l'IME et le mobile (GPUI web est
      encore alpha : pas de menus d'application, saisie incomplète, une seule fenêtre).
- [ ] Hébergement, en-têtes de cache, et COOP/COEP si le multithread revient un jour.

### 8. Dette du spike

- [ ] `third_party/gpui-pre-web` et `third_party/gpui-pre-platform` sont des copies de
      `gpui-pre-*` 0.3.14 avec la feature par défaut `multithreaded` retirée (elle tire
      `wasm_thread`, qui exige Rust nightly). À réaligner à chaque montée de `gpui-kit`,
      ou à supprimer si l'amont corrige.
- [ ] Remplacer la vue de démonstration (`src/demo.rs`) par l'application.

## Décisions à prendre

- Quelles fonctions le web assume de ne pas avoir ?
- Backend pour les providers : qui l'héberge, qui le paie, quelles limites d'usage ?
- Où vit la synchronisation entre appareils : P2P dans le navigateur, ou serveur ?
- Le web est-il une application à part entière ou un client allégé ?

## Pourquoi `third_party/`

`gpui-kit` dépend de `gpui-pre-platform` avec ses features par défaut, qui activent
`multithreaded` puis `wasm_thread`, une crate qui n'est pas compilable en Rust stable.
Sans la copie locale (voir `[patch.crates-io]` dans le `Cargo.toml` racine), la cible wasm
ne se compile pas. Ce n'est utilisé que pour le web : le bureau n'est pas concerné.
