# Mixtape · roadmap by milestones

Nov 27, 2026, updated Dec 27, 2026 · @iSweat

## Where the project stands

The application is the Tauri one (`crates/app-tauri`), for Windows, macOS, Linux, Android and iOS. Milestones 0 to 11 below built the player, the services and the sharing with a first interface written in GPUI. That interface was replaced in version 1.1.0 and removed in 1.1.1. The crates below it (audio, services, sharing) are the ones in use today.

### Milestone 12 · One interface for computers and phones (version 1.1.0)

- [x] Tauri 2 and React interface over a shared engine (`crates/engine`)
- [x] Android APK and unsigned iOS IPA, playback in the background
- [x] Pairing a phone with a computer by QR code
- [x] Packages for Windows, macOS and Linux, with updates that install themselves
- [x] YouTube streams without `yt-dlp`, podcasts

### Milestone 13 · Own devices (version 1.1.1)

- [x] Every podcast episode starts again where it was left
- [x] Short invitation links
- [x] Paired devices keep likes, podcasts, history and settings alike
- [x] GPUI interface, its installer and the browser prototype removed
- [x] End to end tests of the interface in CI; Android and iOS checks are required
- [x] Weekly check of YouTube repaired: it was running no test
- [ ] Weekly check of SoundCloud: needs the secret `MIXTAPE_SC_CLIENT_ID`
- [ ] Synchronization between a real computer and a real phone checked by hand

### Milestone 14 · Safer updates (version 1.1.2)

- [x] Update feed signed with a key kept outside of GitHub
- [x] YouTube scripts and `yt-dlp` that update themselves
- [x] Settings of a restored backup cannot name files to open or to run
- [x] Secrets survive a write that fails; pictures only come from public servers
- [x] GitHub Actions pinned to a commit, dependencies checked for vulnerabilities
- [x] Commands of the application tested, with a minimum coverage in CI
- [ ] Key of the update feed created by the owner, before the tag

### Ideas for later, not decided

- Playlists created after pairing appear on the person's other devices
- Notifications on phones while Mixtape is closed
- Signed packages for Windows and macOS

# History

What follows is kept as it was written, and describes the GPUI interface.

## Completed milestones (0 to 3)

Four milestones are delivered and committed on `master`. Each was built, tested and, from milestone 2 on, checked on screen under Windows.

| Milestone | Delivered | Commit |
| --- | --- | --- |
| 3 · Components and structure | 16 components, workshop, app structure over 3 widths | `1d49202` |
| 2 · Bobine themes and GPUI prototype | Mockup tokens, GPUI window, fonts | `38611d2` |
| 1 · Themes and i18n | TOML themes, Fluent translations fr-FR and en | `ac984ce` |
| 0 · Workspace | Split into 11 crates | `ac984ce` |

### Milestone 0 · Cargo workspace

- [x] Split the project into crates: app, ui, theme, i18n, core, audio, sync, provider, and one crate per service (spotify, ytmusic, soundcloud)
- [x] Make the providers optional through Cargo features
- [x] Domain model in core: TrackRef, ProviderId, Queue, PlayerState
- [x] Common Provider trait in its own crate

### Milestone 1 · Themes and internationalization (without interface)

- [x] TOML themes: semantic tokens, inheritance through `extends`, validation
- [x] WCAG AA contrast warning, fallback to the previous theme if a file breaks
- [x] "Follow the system" for light and dark, hot reload of user themes
- [x] Fluent: fr-FR and en, language negotiation, fallback to English, `t!` macro, pseudo-localization
- [x] Tests for key parity between languages and French typography

### Milestone 2 · Bobine themes and GPUI prototype

- [x] Bobine dark and light themes with the mockup values, `[providers]`, `[syntax]`, `[background]` sections
- [x] GPUI pinned via gpui-kit 0.11.0, confined to the ui crate
- [x] Custom title bar per platform (Windows verified)
- [x] Theme and language as global state, hot reload visible on screen
- [x] Colored service logos, ambient background computed as an image
- [x] Inter 4.1 and JetBrains Mono 2.304 fonts (OFL license)

### Milestone 3 · Components and app structure

- [x] Components: button, icon button, slider, switch, badge, avatar, presence stack, title line, cover, logo, banner, toast, empty state, equalizer
- [x] 25 interface icons embedded in the binary
- [x] Keyboard focus: visible ring, Tab and Shift+Tab, Enter and Space
- [x] Structure: full or collapsed sidebar, simulated player bar, navigation between screens
- [x] Three layouts: 1,100 px and up, 720 to 1,100 px, under 720 px
- [x] Component workshop: `mixtape --workshop`

## Upcoming milestones (4 to 11)

Eight milestones remain, in the order of the architecture document: first a usable player on its own, then the services from simplest to most fragile, then sharing. Each mockup screen is built in the milestone of the feature it shows.

### Milestone 4 · Audio engine and playback queue

Goal: play a real audio file from the player bar, without any service.

- [x] Audio crate: decoding with symphonia, output with cpal, dedicated audio thread
- [x] Commands: play, pause, position, volume, next and previous track
- [x] Playback of an HTTP stream in addition to local files (prepares the providers)
- [x] Playback queue: shuffle, repeat, gapless transitions where possible
- [x] Connect the player bar and the mini player to the real engine
- [x] Mockup Queue screen, with drag and drop to reorder
- [x] Engine tests with a generated audio file

Done when: a local file plays, pauses, seeks and moves on to the next track.

### Milestone 5 · SoundCloud provider and search

Goal: search and play public SoundCloud tracks.

- [x] `client_id` web mode by default, flagged as unofficial in the settings
- [x] Official API mode with the user's key
- [x] Implement the Provider trait: search, metadata, opening the stream
- [x] Mockup Search screen, connected to SoundCloud
- [x] Real cover art with cache, replacing the monograms
- [x] Input field, component still "to do" in the workshop

Done when: a SoundCloud search returns results that play in the audio engine.

### Milestone 6 · Spotify provider

Goal: play Spotify with a Premium account.

- [x] Playback via librespot, with its own login flow
- [x] Metadata and playlists via the Web API, with the user's Client ID (PKCE)
- [x] Credentials stored in the OS vault
- [x] Settings: account login, status of each service
- [x] Clear message when the account is not Premium

Done when: a Premium account plays its playlists from the app.

### Milestone 7 · YouTube Music provider and fallback between services

Goal: search and play YouTube Music, and replay a track from another service when it is unplayable.

- [x] Internal web API of music.youtube.com: search, library
- [x] Stream extraction, optional external yt-dlp fallback
- [x] Google login in a temporary system webview
- [x] Library screen, Artist and Album pages of the mockup
- [x] Fallback: by ISRC when the service allows it, otherwise title, artist and duration (±2 s)
- [x] User confirmation when the match is uncertain

Done when: a Spotify track plays via YouTube Music for an account without Spotify.

### Milestone 8 · Spotify import into YouTube Music

Goal: retrieve your Spotify playlists without a Premium subscription.

- [x] Reading the official Spotify export (JSON files dropped into the app)
- [x] Reading a public playlist link
- [x] Match score and three-level decision: auto, to confirm, not found
- [x] Background import, resume after interruption, increasing delay on errors
- [x] Mockup Import screen and review list
- [x] Result: local playlist, with the original Spotify reference kept

Done when: a Spotify export becomes a playable local playlist, with the list of tracks not found.

### Milestone 9 · P2P playlist sharing

Goal: edit a playlist together, without a server of ours.

- [x] Sync crate: iroh, configurable relay and DNS addresses
- [x] Playlists as Loro documents, saved locally
- [x] Device key and user key in the OS vault
- [x] Invitations by link, with a signed capability (role, expiry)
- [x] Signed updates, verified before import; owner, editor and reader roles
- [x] Offline catch-up by exchanging version vectors
- [x] Test the Loro rule for a concurrent deletion of a move
- [x] Screens Shared playlist, Creation, Editing, Invitation, Conflicts, Network diagnostics

Done when: two devices edit the same playlist, offline then online, and converge.

### Milestone 10 · Synchronized listening and social

Goal: listen together and follow friends' activity.

- [x] Listening session on an iroh-gossip topic: the host drives, guests follow
- [x] Guest rights (pause, skip, add) based on the invitation model
- [x] Screens Synchronized listening, Playlist activity, Friend profile
- [x] System notifications

Done when: three devices follow the same playback, each with its own account.

### Milestone 11 · Finishing and distribution

Goal: an installable version.

- [x] Fonts and resources embedded in the binary
- [x] Command palette (Ctrl K), keyboard shortcuts, context menus
- [x] First-launch home screen (3 steps), What's new, update states
- [x] Mini player and menu bar: mini player (Ctrl M, always-on-top window) and notification-area icon with a quick menu (3 December, see below)
- [ ] Title bar verified on macOS and Linux (dropped with GPUI)
- [x] CI: tests, clippy, rejection of hardcoded text in the ui crate
- [x] (done in milestone 12, with Tauri) Windows, macOS and Linux packages: `cargo-packager` configuration (NSIS, DMG, AppImage, deb), icon, `mixtape://` scheme and release workflow written; no package built or installed yet
- [ ] Legal review of the terms of service and licenses before public distribution (license inventory ready: `docs/legal/licences-tierces.md`)

Done when: the app installs and updates on all three systems.

## Audit of 28 November 2026

Review of the checked milestones against the code. Fixed:

- **Demo playlists everywhere** (milestones 3, 7 and 9): sidebar, Library, Home, Playlist page, palette, history and members were reading fictitious in-memory data. All playlists now come from the sharing node: "local" as long as you are the only member, saved to disk, shareable at any time. Creation, adding, removing, moving, deleting and leaving act on the real document.
- **Home**: "Added by your friends" and the Peers panel show the real friends; the greeting follows the time and the username.
- **Queue session panel** and **empty fullscreen player**: no more demo data.
- **Library**: hardcoded "412 liked tracks" counter removed; real Albums and Artists tabs (derived from liked tracks) instead of "Coming soon".
- **Links**: real invitation and track links (they were invented).
- **Milestone 8** fully done (it had not started).
- **English flag** of the language selector: file missing, now embedded in colors.

Still sample data: the live preview of the appearance settings when nothing plays. (The audio output list was sample data too; it now lists the real devices.)

### Screens completed on 28 November 2026

Following the review of the mockup, the screens "partly coded" are finished:

- **Playlist creation**: color or imported image, counters (60 and 200), visibility Private, Friends or Link, friends invited at creation.
- **Editing**: four-block page (details, participants with roles, rights, sensitive zone), ownership transfer, deletion by typing the name.
- **Invitation**: roles described, expiry 24 h, 7 days or never, single use, "Revoke active links".
- **Invitation received**: mockup dialog, system notification.
- **What changed**: absence period, choice on conflicts removal vs. move, merged changes with undo, version history with "Restore", "Merged changes" dialog.
- **Network diagnostics**: status, friends' devices with latency, services, log with "Copy".
- **Empty and error states**: empty playlist with invitation, home without friends, empty library, nothing after this track, search with no result per service, offline with pending changes, expired Spotify session, partial import with "Retry".
- **Drag and drop**: tracks dragged onto a sidebar playlist (valid or read-only target), file drop overlay, `.m3u` lists.

On the sharing side, the members log gains ownership transfer and link revocation (rules 6 and 7 of the `acl` module), and each playlist has its synchronized settings (visibility, color, image, editor rights, duplicates).

### Audio and system update of 3 December 2026

A pull request adds the sound features and the integrations that were missing:

- **Engine**: 10-band equalizer (RBJ biquads, 11 presets, automatic pre-amp), look-ahead limiter, crossfade (the first track fades down while the next one rises, 1 to 12 s, can be turned off) and gapless playback, BS.1770 loudness normalization to -14 LUFS, speed from 0.5× to 2× with or without keeping the pitch (WSOLA time stretching plus resampling), pitch shift of ±12 semitones. 21 unit tests on the DSP blocks and 9 on the pipeline (gapless, crossfade, seek, speed, preload failure).
- **Settings › Playback**: switches, vertical sliders for the bands, preset menu, speed and pitch.
- **Settings › System**: media keys and now-playing panel (souvlaki), notification-area icon (`tray-icon`, StatusNotifierItem on Linux), global shortcuts (`global-hotkey`), history on/off, Last.fm (own API key; the session key and shared secret live in the system vault).
- **Library › History**: listening history and statistics; **autoplay** when the queue ends.
- **Notices**: stack of toasts with a 4 s timer.
- **CI**: `extractors.yml` runs weekly and checks that YouTube Music and SoundCloud search and streaming still work; a failure opens an issue.

Known limits: the audio output is only exercised by unit tests here (no sound card in CI), so the sound itself must be checked by ear; crossfade does not apply to tracks played through librespot; the notification-area icon, media keys and global shortcuts are compile-checked on Linux only; there is no Wayland support for global shortcuts.

## Open points

Two decisions block public distribution; the other points are known debts, planned in a milestone.

**Decisions to make**

- [x] Project license: GPL-3.0 (`LICENSE`).
- [ ] Review by a lawyer before any distribution: service terms of use, and DMCA takedown risk for librespot and YouTube extraction.

**Known debts**

| Point | Planned in milestone |
| --- | --- |
| Fonts read from the repository, not embedded in the binary | done (11) |
| Toasts without stack or timer, appearance only | done (3 December: stack of notices, 4 s timer) |
| Dropdown menus and input fields missing ("to do" in the workshop) | done (`Dropdown`, `TextField`; vertical slider added) |
| Title bar never tested on macOS and Linux | 11 |
| Simulated playback in the player bar | done (4) |
| CRLF line endings on Windows: add a `.gitattributes` | done |
| Fake audio outputs (the engine does not enumerate devices) | done (real outputs, switchable while playing) |
| Menu bar (notification area icon) | done (3 December; only compiled and unit-tested on Linux, to check on Windows and macOS) |

**GPUI limits encountered**: no radial gradient or background blur (worked around with computed images); SVGs do not inherit the text color; views do not redraw on their own after `refresh_windows()`; elements are not in the default tab order.
