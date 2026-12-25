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
  <img alt="Tauri 2" src="https://img.shields.io/badge/UI-Tauri%202-24C8D8?logo=tauri&logoColor=white">
</p>

<p align="center">
  <img alt="Spotify" src="https://img.shields.io/badge/Spotify-supported-1DB954?logo=spotify&logoColor=white">
  <img alt="YouTube Music" src="https://img.shields.io/badge/YouTube%20Music-supported-FF0000?logo=youtubemusic&logoColor=white">
  <img alt="SoundCloud" src="https://img.shields.io/badge/SoundCloud-supported-FF5500?logo=soundcloud&logoColor=white">
</p>

> [!NOTE]
> mixtape is an independent project and is not affiliated with any of the integrated music services. Spotify, YouTube Music and SoundCloud are trademarks of their respective owners.
<p align="center">
  <img src="assets/readme/playlist.png" alt="A shared playlist in Mixtape: its tracks, who added each of them, and the player" width="860" />
</p>

> [!NOTE]
> Mixtape is young: things change quickly. Support for Apple Music and Tidal only exists as a draft.

**[Download](#download-and-install)** | [First steps](#first-steps) | [Features](#features) | [Services](#supported-services) | [Phones](#on-a-phone) | [Shortcuts](#keyboard-shortcuts) | [Your data](#your-data-and-privacy) | [Troubleshooting](#troubleshooting) | [Build it yourself](#for-developers)

## Why mixtape

Your tracks are spread across several services, and your friends do not have the same subscriptions as you. Mixtape brings the services together in one interface, with one search, one queue and shared playlists, on your computer and your phone.

Everyone listens with **their own account**: there is no Mixtape account to create, and no audio is exchanged between people. Playlists sync directly from one device to another (peer to peer) and merge after a disconnection.

## Download and install

Get the file for your system from the [Releases](../../releases) page.

| System | File | How to install |
|---|---|---|
| Windows 10 and 11 | `..._x64-setup.exe` | Run it. It installs for your user only, without administrator rights. The package is not code signed: if SmartScreen stops it, choose **More info**, then **Run anyway** |
| macOS (Apple silicon) | `..._aarch64.dmg` | Open it and drag Mixtape to Applications. The app is not notarized: if macOS refuses to open it, allow it in **System Settings > Privacy & Security** |
| Linux (AppImage) | `..._x86_64.AppImage` | `chmod +x` the file, then run it |
| Linux (Debian, Ubuntu) | `..._amd64.deb` | `sudo apt install ./Mixtape_..._amd64.deb` |
| Android 8 or newer | `..._android.apk` | Open the file on the phone and allow installation from your browser or file manager |
| iPhone and iPad (iOS 14 or newer) | `..._ios-unsigned.ipa` | Install it with AltStore, SideStore or Sideloadly, which sign it with your Apple ID |

With SideStore you can add this source once and get updates from it:

```
https://github.com/iSweat-exe/mixtape/releases/download/mobile-source/sidestore.json
```

Windows is the reference platform. macOS and Linux are less tested.

**Updates.** On Windows, macOS and the Linux AppImage, Mixtape downloads a new version by itself and offers to install it. With the `.deb` package and on phones, it tells you that one is out: download and install it the same way.

## First steps

1. **Pick a name.** It is what your friends see.
2. **Connect your services** in Settings > Accounts. You only need the ones you use; SoundCloud and Deezer are off until you enable them.
3. **Search** for something and press play.
4. **Bring your playlists**: Library > Playlists > Import from Spotify, from a link or from the files of your Spotify data export.
5. **Share one**: create a playlist, press **Invite** and send the link. Your friend pastes it in **Join with a link**.

## Features

**Music**

- One search across your services, with a filter per service; artist and album pages.
- Queue, shuffle, repeat, volume, resume where you left off, local audio files.
- 10-band equalizer with presets, crossfade or gapless playback, volume normalization, limiter, playback speed with or without changing the pitch.
- Autoplay: there is always a next track; when the queue ends, recommendations based on what you play and like follow (can be turned off).
- Podcasts: each episode starts again where you left it, and lists show how much is left.
- Lyrics, and a visualizer as a background.
- Listening history and statistics, kept on your own devices. Last.fm scrobbling with your own API key.

**With friends**

- Shared playlists: owner, editor and read-only members; invitation links.
- A playlist can have its own picture, and be private, offered to your friends, or open to anyone with its link.
- An activity list per playlist shows who added, removed or renamed what, and lets editors undo it.
- Listening sessions (Friends > Listen together): everyone hears the same track at the same time with their own account. The host decides whether guests may control playback, guests vote for what comes next, and the **group radio** refills the queue from the tastes of everyone listening.
- Optional Discord Rich Presence.

**Comfort**

- Mini player: a small window that stays on top (computers).
- Drag a track onto a playlist in the sidebar. Drop files on the window: audio files go to the queue, `.m3u` lists become playlists, Spotify export files are imported.
- Media keys, the system's now-playing panel, a tray icon and global shortcuts (Settings > System).
- Three themes (Bobine dark, Bobine light, Aurora), backgrounds (gradient, image, video, visualizer, cover of the current track) and an accent taken from the artwork.
- Your paired devices keep the same likes, podcasts, history and settings (see [On a phone](#on-a-phone)).
- Several profiles on one computer, each with its own settings, likes, history, accounts and identity.
- Export a profile to a file, or back it up automatically to a folder synced by Google Drive, OneDrive, Dropbox, iCloud Drive or another service. Account sessions are never included.
- English and French.

<table>
  <tr>
    <td width="50%"><img src="assets/readme/search.png" alt="Search results from several services in one list" /></td>
    <td width="50%"><img src="assets/readme/settings-light.png" alt="Settings, Appearance tab, Bobine light theme" /></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/readme/podcast.png" alt="A podcast: one episode shows how many minutes are left" /></td>
    <td width="50%"><img src="assets/readme/phones.png" alt="Mixtape on a phone: the home page, a playlist and the player" /></td>
  </tr>
</table>

## Supported services

| Service | What you need | Notes |
|---|---|---|
| Spotify | A Spotify account; **Premium** to play from Spotify | Without Premium, and on phones, the tracks are played from YouTube Music. For search and your library, create your own application on the Spotify developer dashboard and paste its Client ID; "Playback only" needs none |
| YouTube Music | An account for your library | Unofficial. Podcasts included: search, episodes, and the ones you follow in Library > Podcasts. Tracks reserved for adults need an adult account. On a computer, [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) can be installed in Settings > Playback for the tracks that do not play otherwise; it is not downloaded without your consent |
| SoundCloud | Your application's ID and secret, or a website client ID | Off by default. Tracks with an encrypted stream (DRM) are played from YouTube Music |
| Deezer | Nothing | Search only, off by default. Tracks are played from YouTube Music |

These integrations are neither official nor guaranteed: a service may break them at any time.

## On a phone

**Already set up on a computer?** On the computer, open Settings > Profile > **Add a device**: a QR code appears. Scan it from the phone (on the welcome screen, or Settings > Profile). Compare the number shown on both screens and accept on the computer. The phone receives your settings, likes, history, picture, shared playlists and identity, so your friends see the same person. Streaming accounts stay on each device: sign in to them on the phone. The code works once, for five minutes.

**Then both stay alike.** A like, a followed podcast, the position in an episode, a listen or a setting changed on one device reaches the other within seconds when both are running, or the next time they are. The devices talk to each other directly and only accept each other. Settings > Profile > **My devices** shows when each was last reached. If the same thing changed on both, the latest change wins, by the clock of each device.

These stay on each device: accounts and their keys, theme and language, sound output, network and backup settings, profile name and picture, local files. A playlist created after pairing does not appear on the other device by itself: invite it with a link.

A phone paired before version 1.1.1 is found through a playlist both devices hold. Without one, pair it again.

What a phone does not do:

- Spotify tracks are played from YouTube Music.
- yt-dlp cannot run there. A phone reads the more protected tracks itself; they may take a few seconds to start.
- Notifications only arrive while Mixtape is running.
- No profile switching, local files, file import and export, cloud backup, Discord or mini player.

## Keyboard shortcuts

On macOS, `Cmd` + `K` also searches.

| Keys | Action |
|---|---|
| `Ctrl` + `K` | Search |
| `Space` | Play or pause |
| `Ctrl` + `M` | Mini player |
| `Ctrl` + `Alt` + `Space` | Play or pause, from any application (if global shortcuts are on) |
| `Ctrl` + `Alt` + `Right` / `Left` | Next or previous track, from any application |

## Your data and privacy

Mixtape has no server of its own and no account. Your library, history and playlists stay on your devices.

| System | Settings and playlists | Caches and logs |
|---|---|---|
| Windows | `%APPDATA%\mixtape` | `%LOCALAPPDATA%\mixtape` |
| macOS | `~/Library/Application Support/mixtape` | `~/Library/Caches/mixtape` |
| Linux | `~/.config/mixtape`, `~/.local/share/mixtape` | `~/.cache/mixtape` |

Passwords, tokens and your sharing identity are kept in the system's credential vault.

What leaves your device: requests to the music services you use and to lyrics providers; a check for updates on GitHub, and for the list of clients YouTube accepts; shared playlists and listening sessions, sent encrypted to the other members, and what your own devices tell each other (directly, or through a relay when no direct connection is possible; you can set your own relays in Settings > Network); and, only if you turn them on, Last.fm and Discord.

## Troubleshooting

| Problem | What to try |
|---|---|
| A track does not play | Install the playback tools in Settings > Playback (on a computer), or pick the track from another service |
| Spotify plays through YouTube Music | Playing from Spotify needs Premium and a computer; sign in again in Settings > Accounts |
| A friend's changes do not arrive | Both applications must be running at the same time; check Settings > Network |
| My devices do not sync | Mixtape must be running on both; press **Sync now** in Settings > Profile |
| A `mixtape://` link does nothing when clicked | Copy it and paste it in **Join with a link** |
| Global shortcuts do not work on Linux | They are not available on Wayland |
| The tray icon is missing on Linux | It depends on your desktop environment |

Still stuck? [Open an issue](https://github.com/iSweat-exe/mixtape/issues) with your system, the version (Settings > About) and what you were doing.

## Good to know

- Mixtape is not an official client of any music service and does not bypass subscriptions.
- Crossfade and gapless playback apply to tracks played as a plain stream (local files, YouTube Music, SoundCloud). Spotify tracks and tracks that need a fallback search simply follow each other.
- There is no web version.

## For developers

The application is written in Rust, with a [Tauri 2](https://tauri.app/) and React interface. You need [Rust](https://rustup.rs/) 1.100.1 or newer, [Bun](https://bun.sh) 1.5 or newer and Git.

```sh
git clone https://github.com/iSweat-exe/mixtape.git
cd mixtape/crates/app-tauri
bun install --cwd ui
./ui/node_modules/.bin/tauri dev
```

`tauri build` makes the installable application. See [`crates/app-tauri`](crates/app-tauri/README.md) for tests, phones, pairing and publishing, [CONTRIBUTING.md](CONTRIBUTING.md), [`docs/architecture.md`](docs/architecture.md) and the [roadmap](docs/roadmap/milestones.md).

> [!TIP]
> If the build fails on `sccache`, a local `.cargo/config.toml` requires it without the tool being installed: delete that file or install `sccache`.

| Folder | Contents |
|---|---|
| `crates/app-tauri` | the application: Tauri commands and the React interface |
| `crates/engine` | playback, queue and services, independent of the interface |
| `crates/audio` | decoding, equalizer, limiter, crossfade, loudness normalization, time stretching |
| `crates/provider-*` | the music services |
| `crates/share` | the sharing model, without network: keys, roles, invitations, documents, listening |
| `crates/p2p` | peer-to-peer synchronization with friends and between your own devices, pairing (iroh) |
| `crates/userdata` | settings, liked tracks, podcasts, listening history, cover art, avatars |
| `crates/lyrics` | lyrics readers and sources |
| `crates/desktop` | Discord, Last.fm, media keys, shortcuts, notifications, updates |
| `crates/media-controls` | playback in the background and now-playing controls on phones |

## License

The repository contains a [`LICENSE`](LICENSE) file (GPL-3.0). The licenses of the dependencies are listed in [`docs/legal/licences-tierces.md`](docs/legal/licences-tierces.md).
