<p align="center">
  <img src="assets/app/icon-512.png" alt="" width="96" height="96" />
</p>

<h1 align="center">Mixtape</h1>

<p align="center">
  Find all your music in one place: <strong>Spotify</strong>, <strong>YouTube Music</strong> and <strong>SoundCloud</strong>.<br />
  Centralize your library, manage your playlists and share your music discoveries with your friends.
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
> mixtape is an independent project and is not affiliated with any of the integrated music services. Spotify, YouTube Music and SoundCloud are trademarks of their respective owners.
<p align="center">
  <img src="assets/readme/themes.gif" alt="mixtape settings: the theme switches from Bobine dark to Aurora, then to Bobine light, the live preview follows" width="860" />
</p>

> [!WARNING]
> **Version 1.1.0-rc.1 (pre-release).** The installers are in the [Releases](../../releases); you can also build the application yourself (see [Install](#install)). Support for Apple Music and Tidal only exists as a draft.

## Why mixtape

Your tracks are spread across several services, and your friends do not have the same subscriptions as you. mixtape is a desktop application (Windows first) that brings the three services together in a single interface, with one search, one queue and shared playlists.

Everyone listens with **their own account**: mixtape has no account to create and does not exchange audio between people. Playlists, however, sync directly from one device to another (peer to peer) and merge after a disconnection.

The interface is written in Rust with [GPUI](https://www.gpui.rs/), the graphics engine of the Zed editor.

## What it does

- **Single search**: tracks, artists and albums from the three services, with a per-service filter, a filter by type (songs, albums, EPs and singles, artists) and a sort order (relevance, title, artist, newest, duration) (`Ctrl` + `K`).
- **Player**: queue, shuffle, repeat, volume, resume the last track at startup, add local files.
- **Sound**: a 10-band **equalizer** with 11 presets, **crossfade** between tracks (or gapless playback), volume **normalization**, an anti-clipping **limiter**, and **playback speed** with the choice to keep the pitch or shift it. All in Settings › Playback.
- **Autoplay**: when the queue ends, similar tracks are added so the music keeps going (off by default).
- **Listening history and statistics**: recent plays, top artists and tracks, listening time (7 days, 30 days, all time), kept on your device only. **Last.fm** scrobbling is available with your own API key.
- **Fits in with your computer**: media keys and the system's now-playing panel, a notification-area icon with a quick menu, and global shortcuts (Settings › System).
- **Shared playlists**: invite a friend with a link; they only need their own music service.
- **Shared listening**: a session to listen together, with the list of members.
- **Lyrics** and a **sound visualizer** in the background.
- **Themes**: Bobine dark, Bobine light and Aurora, each with its own background (gradient, image, video, visualizer, cover of the current track). Your themes are simple `.toml` files.
- **Import** of your Spotify playlists.
- **Profiles**: several people can share one computer. At launch, a "Who's listening today?" screen lets each person pick their profile, with its own settings, likes, history, music accounts and sharing identity. A profile can be exported to a file and imported on another device (settings, likes, history and picture, never your account sessions), and saved automatically to a folder kept in sync by Google Drive, OneDrive, Dropbox, iCloud Drive or any other cloud service (Settings › Profile).
- **Translated interface**: the language is chosen in the settings.

<table>
  <tr>
    <td width="50%"><img src="assets/readme/settings-dark.png" alt="Settings, Appearance tab, Bobine dark theme" /></td>
    <td width="50%"><img src="assets/readme/background-visualizer.png" alt="Settings with the \"Visualizer\" background selected" /></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/readme/search.png" alt="Search page shared by Spotify, YouTube Music and SoundCloud" /></td>
    <td width="50%"><img src="assets/readme/welcome.png" alt="Welcome screen on first launch: name, services, first steps" /></td>
  </tr>
</table>

The screenshots show a fresh install: fake first name, no account linked.

## Supported services

| Service | What you need | Notes |
|---|---|---|
| Spotify | A **Premium** account for playback | Unofficial connection ("unofficial" mode) |
| YouTube Music | An account | Unofficial integration. If a track has no direct stream, mixtape offers to install [`yt-dlp`](https://github.com/yt-dlp/yt-dlp); nothing is downloaded without your consent |
| SoundCloud | No account | Disabled by default, enable it in the settings. Tracks with an encrypted stream (DRM) switch to YouTube Music |
| Deezer | No account | Search only, disabled by default, enable it in the settings. Tracks play through YouTube Music |

These integrations are neither official nor guaranteed: a service may break them at any time. See [`docs/providers-futurs.md`](docs/providers-futurs.md) for what comes next.

## Install

Installers for the pre-release are in the [Releases](../../releases). To build from source, you need [Rust](https://rustup.rs/) 1.100.1 or newer and Git (Windows is the reference platform):

```powershell
git clone https://github.com/iSweat-exe/mixtape.git
cd mixtape
cargo build --release -p mixtape-app-desktop
.\target\release\mixtape.exe
```

The command `cargo run -p xtask -- installer` produces a Windows installer locally.

> [!TIP]
> If the build fails on `sccache`, a local `.cargo/config.toml` requires it without the tool being installed: delete that file or install `sccache`.

Where the application stores its files on Windows: settings and playlists in `%APPDATA%\mixtape`, caches in `%LOCALAPPDATA%\mixtape`, secrets in the Windows credential vault.

## New interface in progress (Tauri)

The interface is being moved from GPUI to Tauri 2 and React, for desktop and phones. [`crates/app-tauri`](crates/app-tauri/README.md) has the main screens (home, search, library, queue, shared playlists, settings); its README lists what is still only in the current application.

## What mixtape does not do

- It is not an official client: no link with Spotify, YouTube Music or SoundCloud.
- It does not bypass the subscription: Spotify playback requires a Premium account.
- It is tested on Windows. The release workflow also builds macOS and Linux packages, but those platforms are less tested (the notification-area icon, media keys and global shortcuts in particular depend on the desktop environment; global shortcuts do not work on Wayland).
- There is no usable web version: the [`crates/app-web`](crates/app-web/README.md) folder is a prototype that shows fake data.
- Crossfade and gapless playback apply to tracks that play as a plain stream (local files, YouTube Music, SoundCloud). Spotify tracks played through librespot, and tracks that need a fallback search, simply follow each other.
- The appearance preview in the settings shows an example when nothing is playing.

## Project status

The project is young and changes quickly. The roadmap is in [`docs/roadmap/milestones.md`](docs/roadmap/milestones.md), the architecture (peer to peer, audio providers, themes, translations) in [`docs/architecture.md`](docs/architecture.md).

| Folder | Contents |
|---|---|
| `crates/app-desktop` | the desktop binary: command line, log, login subprocess |
| `crates/app` | the application: screens, player bar, dialogs, workshop (part to share with the web) |
| `crates/userdata` | settings, resume playback, liked tracks, listening history, cover art, avatars |
| `crates/lyrics` | lyrics: LRC/TTML/Lyricsfile model and readers, Unison and LRCLIB sources |
| `crates/desktop` | desktop services: Discord, Last.fm, media keys, notification-area icon, global shortcuts, system notifications, updates |
| `crates/ui` | the component system (GPUI) |
| `crates/audio` | the playback engine: decoding, equalizer, limiter, crossfade, loudness normalization, time stretching |
| `crates/provider-*` | the music services |
| `crates/share` | the sharing model, without network: keys, roles, invitations, documents, listening |
| `crates/p2p` | peer-to-peer synchronization (iroh transport) |
| `crates/app-web` | browser prototype (WebAssembly) |
| `crates/engine` | playback and queue, independent of the interface |
| `crates/app-tauri` | new interface (Tauri 2, React) |

To explore the components without launching the application: `mixtape --workshop`.

## License

The repository contains a [`LICENSE`](LICENSE) file (GPL-3.0). The licenses of the dependencies are listed in [`docs/legal/licences-tierces.md`](docs/legal/licences-tierces.md).
