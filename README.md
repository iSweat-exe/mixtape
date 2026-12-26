<p align="center">
  <picture>
    <source media="(prefers-color-scheme: light)" srcset="assets/brand/github/animated/hero-light.svg">
    <img src="assets/brand/github/animated/hero-dark.svg" alt="Mixtape. Your music, on every device." width="100%">
  </picture>
</p>

<p align="center">
  One search, one library and one queue for <strong>Spotify</strong>, <strong>YouTube Music</strong> and <strong>SoundCloud</strong>.<br>
  Playlists you build with friends, whatever service each of you uses. No Mixtape account to create.
</p>

<p align="center">
  <a href="https://github.com/iSweat-exe/mixtape/releases/latest"><img src="assets/brand/github/buttons/download-windows.svg" alt="Download for Windows" height="44"></a>
  <a href="https://github.com/iSweat-exe/mixtape/releases/latest"><img src="assets/brand/github/buttons/download-macos.svg" alt="Download for macOS" height="44"></a>
  <a href="https://github.com/iSweat-exe/mixtape/releases/latest"><img src="assets/brand/github/buttons/download-linux.svg" alt="Download for Linux" height="44"></a>
  <a href="https://github.com/iSweat-exe/mixtape/releases/latest"><img src="assets/brand/github/buttons/download-android.svg" alt="Download for Android" height="44"></a>
  <a href="https://github.com/iSweat-exe/mixtape/releases/latest"><img src="assets/brand/github/buttons/download-ios.svg" alt="Download for iOS" height="44"></a>
</p>

<p align="center">
  <a href="https://github.com/iSweat-exe/mixtape/releases/latest"><img alt="Latest version" src="https://img.shields.io/github/v/release/iSweat-exe/mixtape?label=version&labelColor=121110&color=C9EC4B"></a>
  <a href="https://github.com/iSweat-exe/mixtape/actions/workflows/ci.yml"><img alt="CI" src="https://img.shields.io/github/actions/workflow/status/iSweat-exe/mixtape/ci.yml?branch=main&label=CI&labelColor=121110"></a>
  <a href="LICENSE"><img alt="License: GPL-3.0" src="https://img.shields.io/badge/license-GPL--3.0-C9EC4B?labelColor=121110"></a>
</p>

<p align="center">
  <a href="#-install">Install</a> ·
  <a href="#-first-steps">First steps</a> ·
  <a href="#-features">Features</a> ·
  <a href="#-services">Services</a> ·
  <a href="#-phones-and-your-other-devices">Phones</a> ·
  <a href="#-shortcuts">Shortcuts</a> ·
  <a href="#-your-data">Your data</a> ·
  <a href="#-troubleshooting">Troubleshooting</a> ·
  <a href="#-build-it-yourself">Build it yourself</a>
</p>

<p align="center">
  <img src="assets/readme/home.webp" alt="The home page of Mixtape: rows of recommended tracks, albums and playlists, and the player" width="100%">
</p>

Your music is spread across several services, and your friends do not pay for the same ones as you. Mixtape puts the services in one application, on your computer and your phone. You each listen with **your own account**: playlists travel directly from one device to another, audio never does.

> [!NOTE]
> Mixtape is young and changes quickly. It is an independent project, not affiliated with Spotify, YouTube Music, SoundCloud or Deezer, whose names belong to their owners.

<p align="center">
  <img src="assets/brand/github/cards/library.svg" alt="Your library. Albums, artists and mixtapes, all in one place." width="32%">
  <img src="assets/brand/github/cards/lyrics.svg" alt="Lyrics. Read along while the song plays." width="32%">
  <img src="assets/brand/github/cards/queue.svg" alt="Queue. Line up what plays next and reorder it any time." width="32%">
</p>

## <img src="assets/brand/github/section-icons/import.svg" alt="" width="32" align="top"> Install

Get the file for your system from the [latest release](https://github.com/iSweat-exe/mixtape/releases/latest).

| System | File | How to install |
|---|---|---|
| Windows 10 and 11 | `..._x64-setup.exe` | Run it. It needs no administrator rights. If SmartScreen stops it, choose **More info**, then **Run anyway**: the package is not code signed. |
| macOS, Apple silicon | `..._aarch64.dmg` | Open it and drag Mixtape to Applications. If macOS refuses to open the app, allow it in **System Settings > Privacy & Security**: it is not notarized. |
| Linux, AppImage | `..._x86_64.AppImage` | Make the file executable with `chmod +x`, then run it. |
| Debian and Ubuntu | `..._amd64.deb` | `sudo apt install ./Mixtape_..._amd64.deb` |
| Android 8 or newer | `..._android.apk` | Open the file on the phone and allow your browser or file manager to install it. |
| iOS and iPadOS 14 or newer | `..._ios-unsigned.ipa` | Install it with AltStore, SideStore or Sideloadly, which sign it with your Apple ID. |

SideStore also gets updates if you add this source to it once:

```
https://github.com/iSweat-exe/mixtape/releases/download/mobile-source/sidestore.json
```

On Windows, macOS and the Linux AppImage, Mixtape downloads new versions and offers to install them. With the `.deb` package and on phones, it tells you that a version is out, and you install it the same way as the first one.

Windows is the reference platform. macOS and Linux are less tested.

## <img src="assets/brand/github/section-icons/play.svg" alt="" width="32" align="top"> First steps

1. Pick a name. It is what your friends see.
2. Connect your services in **Settings > Accounts**. You only need the ones you use. SoundCloud and Deezer are off until you enable them.
3. Search for something and press play.
4. Bring your Spotify playlists with **Library > Playlists > Import from Spotify**. It takes a link, or the files of your Spotify data export.
5. Create a playlist, press **Invite** and send the link. Your friend pastes it in **Join with a link**.

## <img src="assets/brand/github/section-icons/music.svg" alt="" width="32" align="top"> Features

### Listen

- Search all your services at once, or filter by service. Artists and albums have their own pages.
- Build a queue, shuffle it, repeat it. Mixtape opens where you left off.
- When the queue ends, recommendations based on what you play and like follow. You can turn this off.
- Podcast episodes start again where you stopped, and lists show how much is left.
- Read the lyrics while the song plays.
- Play your own audio files.
- Adjust the sound: 10-band equalizer, crossfade or gapless playback, volume normalization, limiter, and playback speed with or without a change of pitch.
- See your listening history and statistics. They stay on your own devices.

### With friends

- Share a playlist with a link. Each member is an owner, an editor or a reader.
- Keep a playlist private, offer it to your friends, or open it to anyone who has its link.
- See who added, removed or renamed what. Editors can undo it.
- Listen together: everyone hears the same track at the same time, each with their own account. The host decides whether guests control playback, and guests vote for what comes next.
- Turn on the group radio in a session, and it refills the queue from the tastes of everyone listening.

### Make it yours

- Three themes: Bobine dark, Bobine light and Aurora. The accent colour can follow the artwork.
- Six backgrounds: the current cover, an image, a video, a visualizer, a gradient or a plain colour.
- A mini player that stays on top of your other windows.
- Media keys, a tray icon and global shortcuts, in **Settings > System**.
- Drop files on the window. Audio files go to the queue, and `.m3u` lists and Spotify export files become playlists.
- Several profiles on one computer, each with its own likes, history, accounts and identity.
- Backups to a file, or to a folder that Google Drive, OneDrive, Dropbox or iCloud Drive keeps in sync. They never contain your account sessions.
- Last.fm scrobbling with your own API key, and Discord Rich Presence. Both are off until you turn them on.
- English and French.

<table>
  <tr>
    <td width="50%"><img src="assets/readme/playlist.webp" alt="A shared playlist: its track, its members and what happened in it"></td>
    <td width="50%"><img src="assets/readme/search.webp" alt="One search with results from YouTube Music and Deezer"></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/readme/lyrics.webp" alt="The large player, with the lyrics following the song"></td>
    <td width="50%"><img src="assets/readme/phones.png" alt="Mixtape at the size of a phone: home, a playlist, a search and the player"></td>
  </tr>
  <tr>
    <td width="50%"><img src="assets/readme/podcast.png" alt="A podcast: one episode shows how many minutes are left"></td>
    <td width="50%"><img src="assets/readme/settings-light.png" alt="Settings, Appearance tab, Bobine light theme"></td>
  </tr>
</table>

## <img src="assets/brand/github/section-icons/link.svg" alt="" width="32" align="top"> Services

| Service | What you need | What it does |
|---|---|---|
| Spotify | An account, and **Premium** to play from Spotify | Search, library and playback |
| YouTube Music | An account, for your library only | Search, library, podcasts and playback |
| SoundCloud | Your application's ID and secret, or a website client ID | Search and playback, off by default |
| Deezer | Nothing | Search only, off by default |

When a service cannot play a track itself, Mixtape plays it from YouTube Music. This is the case for Deezer, for Spotify without Premium or on a phone, and for SoundCloud tracks with an encrypted stream.

- **Spotify.** Search and your library need a Client ID: create an application on the Spotify developer dashboard and paste its ID. "Playback only" needs none.
- **YouTube Music.** Tracks reserved for adults need an adult account. On a computer, some tracks only play with [`yt-dlp`](https://github.com/yt-dlp/yt-dlp). Mixtape downloads it if you ask for it in **Settings > Playback**.

These integrations are not official, and a service may break them at any time. Mixtape does not bypass subscriptions. Apple Music and Tidal only exist as drafts.

## <img src="assets/brand/github/section-icons/globe.svg" alt="" width="32" align="top"> Phones and your other devices

### Pair a phone

1. On the computer, open **Settings > Profile > Add a device**. A QR code appears. It works once, for five minutes.
2. Scan it from the phone, on the welcome screen or in **Settings > Profile**.
3. Check that both screens show the same number, then accept on the computer.

The phone receives your settings, likes, history, picture, shared playlists and identity, so your friends see the same person. Sign in to your streaming accounts on the phone: they stay on each device.

### What stays in sync

Likes, followed podcasts, positions in episodes, listening history and most settings reach your other devices within seconds when Mixtape runs on both, or the next time it does. The devices talk to each other directly. **Settings > Profile > My devices** shows when each was last reached. If the same thing changed on two devices, the latest change wins, by the clock of each device.

These stay on each device: accounts and their keys, theme and language, sound output, network and backup settings, profile name and picture, local files. A playlist created after pairing does not appear on the other device by itself. Invite it with a link.

A phone paired before version 1.1.1 is found through a playlist both devices hold. Without one, pair it again.

### What a phone does not do

- It plays Spotify tracks from YouTube Music.
- It cannot run yt-dlp. It reads the more protected tracks itself, and they may take a few seconds to start.
- It only shows notifications while Mixtape is running.
- It has no profile switching, local files, file import and export, cloud backup, Discord or mini player.

## <img src="assets/brand/github/section-icons/settings-fill.svg" alt="" width="32" align="top"> Shortcuts

| Keys | Action |
|---|---|
| `Ctrl` + `K`, or `Cmd` + `K` on macOS | Search |
| `Space` | Play or pause |
| `Ctrl` + `M` | Mini player |

With global shortcuts on, these work from any application:

| Keys | Action |
|---|---|
| `Ctrl` + `Alt` + `Space` | Play or pause |
| `Ctrl` + `Alt` + `Right` or `Left` | Next or previous track |

## <img src="assets/brand/github/section-icons/info.svg" alt="" width="32" align="top"> Your data

Mixtape has no server of its own and no account. Your library, history and playlists stay on your devices.

| System | Settings and playlists | Caches and logs |
|---|---|---|
| Windows | `%APPDATA%\mixtape` | `%LOCALAPPDATA%\mixtape` |
| macOS | `~/Library/Application Support/mixtape` | `~/Library/Caches/mixtape` |
| Linux | `~/.config/mixtape`, `~/.local/share/mixtape` | `~/.cache/mixtape` |

The system's credential vault keeps your passwords, tokens and sharing identity.

These leave your device:

- requests to the music services you use and to lyrics providers
- a check on GitHub for updates, and for the list of clients YouTube accepts
- shared playlists and listening sessions, encrypted, to the other members
- what your own devices tell each other
- what you play, to Last.fm and Discord, only if you turn them on

Devices connect directly, or through a relay when they cannot. You can set your own relays in **Settings > Network**.

## <img src="assets/brand/github/section-icons/warning.svg" alt="" width="32" align="top"> Troubleshooting

| Problem | What to try |
|---|---|
| A track does not play | Install the playback tools in Settings > Playback (on a computer), or pick the track from another service |
| Spotify plays through YouTube Music | Playing from Spotify needs Premium and a computer; sign in again in Settings > Accounts |
| A friend's changes do not arrive | Both applications must be running at the same time; check Settings > Network |
| My devices do not sync | Mixtape must be running on both; press **Sync now** in Settings > Profile |
| A `mixtape://` link does nothing when clicked | Copy it and paste it in **Join with a link** |
| Global shortcuts do not work on Linux | They are not available on Wayland |
| The tray icon is missing on Linux | It depends on your desktop environment |

Crossfade and gapless playback apply to local files, YouTube Music and SoundCloud. Spotify tracks, and tracks found again on YouTube Music, follow each other without them.

Still stuck? Open an issue with your system, the version shown in **Settings > About**, and what you were doing.

<p>
  <a href="https://github.com/iSweat-exe/mixtape/issues/new"><img src="assets/brand/github/buttons/bug.svg" alt="Report a bug" height="44"></a>
  <a href="https://github.com/iSweat-exe/mixtape/issues/new"><img src="assets/brand/github/buttons/idea.svg" alt="Suggest an idea" height="44"></a>
</p>

## <img src="assets/brand/github/section-icons/layers.svg" alt="" width="32" align="top"> Build it yourself

Mixtape is written in Rust, with an interface in React and [Tauri 2](https://tauri.app/). There is no web version. You need [Rust](https://rustup.rs/) 1.100.1 or newer, [Bun](https://bun.sh) 1.5 or newer and Git.

```sh
git clone https://github.com/iSweat-exe/mixtape.git
cd mixtape/crates/app-tauri
bun install --cwd ui
./ui/node_modules/.bin/tauri dev
```

`tauri build` makes the installable application. See [`crates/app-tauri`](crates/app-tauri/README.md) for tests, phones, pairing and publishing, [CONTRIBUTING.md](CONTRIBUTING.md), [`docs/architecture.md`](docs/architecture.md) and the [roadmap](docs/roadmap/milestones.md).

> [!TIP]
> If the build fails on `sccache`, a local `.cargo/config.toml` requires it without the tool being installed: delete that file or install `sccache`.

<details>
<summary><strong>What is in the repository</strong></summary>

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
| `assets/brand` | the brand kit: logos, icons, banners, colours |

</details>

## <img src="assets/brand/github/section-icons/heart-fill.svg" alt="" width="32" align="top"> License

Mixtape is under the [GPL-3.0](LICENSE). Its dependencies and their licenses are listed in [`docs/legal/licences-tierces.md`](docs/legal/licences-tierces.md). To use the logo or the icons, read the [brand guide](.claude/skills/mixtape-brand/SKILL.md).

<p align="center">
  <img src="assets/brand/github/banners/footer.svg" alt="" width="100%">
</p>
