<p align="center">
  <img src="assets/app/icon-512.png" alt="" width="96" height="96" />
</p>

<h1 align="center">Mixtape</h1>

<p align="center">
  Retrouvez toute votre musique au même endroit : <strong>Spotify</strong>, <strong>YouTube Music</strong> et <strong>SoundCloud</strong>.<br />
  Centralisez votre bibliothèque, gérez vos playlists et partagez vos découvertes musicales avec vos amis.
</p>

<p align="center">
  <a href="https://github.com/iSweat-exe/mixtape/actions/workflows/ci.yml">
    <img alt="CI/CD" src="https://github.com/iSweat-exe/mixtape/actions/workflows/ci.yml/badge.svg?branch=main&label=CI%2FCD">
  </a>
  <a href="LICENSE">
    <img alt="License: GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-blue.svg">
  </a>
  <img alt="Rust" src="https://img.shields.io/badge/dynamic/toml?url=https%3A%2F%2Fraw.githubusercontent.com%2FiSweat-exe%2Fmixtape%2Fmain%2FCargo.toml&query=%24.workspace.package.rust-version&label=Rust&color=orange&logo=rust&logoColor=white">
  <img alt="GPUI" src="https://img.shields.io/badge/UI-GPUI-333333">
</p>

<p align="center">
  <img alt="Spotify" src="https://img.shields.io/badge/Spotify-supported-1DB954?logo=spotify&logoColor=white">
  <img alt="YouTube Music" src="https://img.shields.io/badge/YouTube%20Music-supported-FF0000?logo=youtubemusic&logoColor=white">
  <img alt="SoundCloud" src="https://img.shields.io/badge/SoundCloud-supported-FF5500?logo=soundcloud&logoColor=white">
</p>

> [!NOTE]
> mixtape est un projet indépendant et n'est affilié à aucun des services musicaux intégrés. Spotify, YouTube Music et SoundCloud sont des marques appartenant à leurs propriétaires respectifs.
<p align="center">
  <img src="assets/readme/themes.gif" alt="Réglages de mixtape : le thème passe de Bobine sombre à Aurora puis à Bobine clair, l'aperçu en direct suit" width="860" />
</p>

> [!WARNING]
> **Version 1.0.0-rc.1 (préversion).** Les installeurs sont dans les [Releases](../../releases) ; vous pouvez aussi compiler l'application (voir [Installer](#installer)). Le support d'Apple Music, Deezer et Tidal n'existe que sous forme d'ébauche.

## Pourquoi mixtape

Vos morceaux sont répartis entre plusieurs services, et vos amis n'ont pas les mêmes abonnements que vous. mixtape est une application de bureau Windows qui réunit les trois services dans une seule interface, avec une seule recherche, une seule file d'attente et des playlists partagées.

Chacun écoute avec **son propre compte** : mixtape n'a pas de compte à créer et n'échange pas d'audio entre les personnes. Les playlists, elles, se synchronisent directement d'un appareil à l'autre (pair à pair) et se fusionnent après une coupure.

L'interface est écrite en Rust avec [GPUI](https://www.gpui.rs/), le moteur graphique de l'éditeur Zed.

## Ce que ça fait

- **Recherche unique** : pistes, artistes et albums des trois services, avec un filtre par service (`Ctrl` + `K`).
- **Lecteur** : file d'attente, lecture aléatoire, répétition, volume, reprise de la dernière piste au démarrage, ajout de fichiers locaux.
- **Playlists partagées** : on invite un ami avec un lien, il n'a besoin que de son propre service musical.
- **Écoute partagée** : une session pour écouter en même temps, avec la liste des membres.
- **Paroles** et **visualiseur** sonore en arrière-plan.
- **Thèmes** : Bobine sombre, Bobine clair et Aurora, chacun avec son fond (dégradé, image, vidéo, visualiseur, pochette du titre en cours). Vos thèmes sont de simples fichiers `.toml`.
- **Import** de vos playlists Spotify.
- **Interface traduite** : la langue se choisit dans les réglages.

<table>
  <tr>
    <td width="50%"><img src="assets/readme/settings-dark.png" alt="Réglages, onglet Apparence, thème Bobine sombre" /></td>
    <td width="50%"><img src="assets/readme/background-visualizer.png" alt="Réglages avec le fond « Visualiseur » sélectionné" /></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/readme/search.png" alt="Page de recherche commune à Spotify, YouTube Music et SoundCloud" /></td>
    <td width="50%"><img src="assets/readme/welcome.png" alt="Écran d'accueil au premier lancement : nom, services, premier pas" /></td>
  </tr>
</table>

Les captures montrent une installation neuve : prénom factice, aucun compte relié.

## Services pris en charge

| Service | Ce qu'il faut | Remarques |
|---|---|---|
| Spotify | Un compte **Premium** pour la lecture | Connexion non officielle (mode « unofficial ») |
| YouTube Music | Un compte | Intégration non officielle. Si un titre n'a pas de flux direct, mixtape propose d'installer [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) ; rien n'est téléchargé sans votre accord |
| SoundCloud | Aucun compte | Désactivé par défaut, à activer dans les réglages. Les titres au flux chiffré (DRM) basculent vers YouTube Music |

Ces intégrations ne sont ni officielles ni garanties : un service peut les casser à tout moment. Voir [`docs/providers-futurs.md`](docs/providers-futurs.md) pour la suite.

## Installer

Il n'y a pas encore de version publiée. Pour compiler depuis les sources, il faut Windows, [Rust](https://rustup.rs/) 1.100.1 ou plus récent, et Git :

```powershell
git clone https://github.com/iSweat-exe/mixtape.git
cd mixtape
cargo build --release -p mixtape-app-desktop
.\target\release\mixtape.exe
```

Le script [`scripts/build-installer.ps1`](scripts/build-installer.ps1) produit un installeur Windows en local.

> [!TIP]
> Si la compilation échoue sur `sccache`, c'est qu'un `.cargo/config.toml` local le réclame sans que l'outil soit installé : supprimez ce fichier ou installez `sccache`.

Où l'application range ses fichiers sous Windows : réglages et playlists dans `%APPDATA%\mixtape`, caches dans `%LOCALAPPDATA%\mixtape`, secrets dans le coffre d'identifiants de Windows.

## Ce que mixtape ne fait pas

- Ce n'est pas un client officiel : aucun lien avec Spotify, YouTube Music ou SoundCloud.
- Elle ne contourne pas l'abonnement : la lecture Spotify demande un compte Premium.
- L'égaliseur des réglages est décoratif pour l'instant, il n'agit pas sur le son.
- Pas de version macOS ni Linux annoncée, et pas de version web utilisable : le dossier [`crates/app-web`](crates/app-web/README.md) est un prototype qui affiche des données factices.
- Certaines listes des réglages (sorties audio, aperçu d'apparence) montrent encore des exemples.

## Où en est le projet

Le projet est jeune et change vite. La feuille de route est dans [`docs/roadmap/milestones.md`](docs/roadmap/milestones.md), l'architecture (pair à pair, fournisseurs audio, thèmes, traductions) dans [`docs/architecture.md`](docs/architecture.md).

| Dossier | Contenu |
|---|---|
| `crates/app-desktop` | le binaire du bureau : ligne de commande, journal, sous-processus de connexion |
| `crates/app` | l'application : écrans, barre de lecture, dialogues, atelier (partie à partager avec le web) |
| `crates/userdata` | réglages, reprise de lecture, titres aimés, pochettes, avatars |
| `crates/lyrics` | paroles : modèle et lecteurs LRC/TTML/Lyricsfile, sources Unison et LRCLIB |
| `crates/desktop` | services du bureau : Discord, notifications système, mises à jour |
| `crates/ui` | le système de composants (GPUI) |
| `crates/audio` | le moteur de lecture |
| `crates/provider-*` | les services musicaux |
| `crates/share` | le modèle du partage, sans réseau : clés, rôles, invitations, documents, écoute |
| `crates/p2p` | la synchronisation pair à pair (transport iroh) |
| `crates/app-web` | prototype navigateur (WebAssembly) |

Pour explorer les composants sans lancer l'application : `mixtape --atelier`.

## Licence

Le dépôt contient un fichier [`LICENSE`](LICENSE) (GPL-3.0). Les licences des dépendances sont inventoriées dans [`docs/legal/licences-tierces.md`](docs/legal/licences-tierces.md).
