# P2P architecture, audio providers, themes and i18n

Nov 27, 2026 · @iSweat

The application is a Rust desktop player that plays YouTube Music, SoundCloud and Spotify in one place, and shares collaborative playlists between friends without any server to host. This document explains the technical choices and their reasons.

**Validated on 27 November 2026 by Claude Opus 5.5 (effort high).** The document was reviewed and corrected; the corrected errors and the points still open are listed in the "Validation" section at the end of the document.

## 1. Vision and constraints

| Constraint | Decision |
| --- | --- |
| Language | Rust, open source |
| Interface | GPUI (no Tauri, no Electron, no webview for the player) |
| Design | In-house design system, modern, with customizable themes |
| Languages | French (fr-FR) and English (en) from v1, extensible |
| Network | Serverless: no backend of ours, no hosting cost. We initially rely on iroh's public relays and DNS directory, run by n0, and replaceable by our own |
| APIs | No paid API; we favor free access, even unofficial |
| Sharing | Playlists shared between friends, editable by several people |

**Guiding principle: we never transport audio between friends.** We share track references (provider + identifier). Each user plays the audio with their own accounts. This reduces legal risk and keeps the P2P light, since only small metadata travels.

## 2. Audio providers: which API, and why

None of the three services offers an official, free and open access for playback in a third-party app. We therefore use the following means, each isolated behind a `Provider` trait so that a breakage only affects one module.

| Provider | Means of access | User prerequisite | Cost for us | Fragility |
| --- | --- | --- | --- | --- |
| Spotify | [librespot](https://github.com/librespot-org/librespot) (playback, Spotify Connect) + Web API in developer mode (metadata, playlists) | Spotify Premium account | None | Medium: undocumented protocol |
| YouTube Music | Internal web API of music.youtube.com (search, library) + stream extraction in the style of yt-dlp | None for search; Google login for the library | None | High: YouTube changes its protections regularly |
| SoundCloud | Official API (Artist Pro key) or the website's `client_id` | None for public listening | None with the web `client_id` | Medium to high |

### Spotify: librespot

librespot is a Rust library (MIT) that turns our app into a Spotify Connect device and plays the audio directly. It only works with a Premium account, and its maintainers have said this will not change. The official Web API has become very restrictive for new projects: since February 2026, developer mode limits each app to 5 users and requires a Premium account ([TechCrunch](https://techcrunch.com/2026/02/06/spotify-changes-developer-mode-api-to-require-premium-accounts-limits-test-users/)), and extended access is reserved for established apps. Playback goes through librespot, which has its own login flow: it does not use the user's Client ID, because streaming requires rights that ordinary developer apps generally do not have (the spotatui client notes this in its source code). Projects that integrate librespot therefore reuse another software's client identifier, which adds to the terms-of-service risk. For metadata and playlists, the user can create their own Client ID (PKCE flow, no embedded secret): they already have Premium, a condition imposed on developers since February 2026. We will also evaluate reading metadata through the librespot session itself, to depend less on the Web API.

### YouTube Music: lessons from ytm-rs

[ytm-rs](https://github.com/grapedjuice/ytm-rs) is an unofficial desktop client in Rust (GPL-3.0 license), built on egui with rodio and Symphonia for audio. It is the closest reference to our need. What we take from it:

- **Navigation and library**: they come from the internal web API of YouTube Music, the same one as the website. Search works without login.
- **Audio streams**: the URLs are decoded with yt-dlp's EJS resolver, run in QuickJS. This is the most fragile part, because it follows YouTube's changes. For tracks restricted by age without YouTube Premium, ytm-rs falls back to yt-dlp (which requires Node.js).
- **Authentication**: Google login in a temporary system webview, with the credentials stored in the OS vault (Credential Manager, Keychain, GNOME Keyring or KWallet).
- **Listening together**: sessions of up to 16 people, with control of guest rights. The relay is a Cloudflare Worker (Durable Objects) that only carries the playback state, never the audio. **So it is not serverless**: this relay must be hosted. This is why we chose iroh (section 3).
- **Useful extras**: Spotify playlist import with confirmation of uncertain matches, synchronized lyrics (LRCLib, Musixmatch...), SponsorBlock, Last.fm, Discord Rich Presence, 27 themes. The project's README says itself that any change on YouTube's side can break playback or login.
- **License**: GPL-3.0. We study the approach, but we do not copy code into a project under a permissive license. If we want to reuse code, our project must then also be GPL-3.0: **decision to make upstream**.

Our choice: the same access principle, but behind the `Provider` trait, in three steps:

1. Application clients that give direct addresses. Which ones is data (`crates/provider-ytmusic/clients.json`), and a newer signed list can replace the built-in one without a new version of the application: see [`crates/provider-ytmusic/README.md`](../crates/provider-ytmusic/README.md).
2. The television client, whose addresses are read by yt-dlp's EJS scripts. They need a JavaScript engine: phones run them in a hidden web view without network. This is the only way to tracks reserved for adults on a phone, with an adult account.
3. On computers, `yt-dlp` as a fallback outside the binary (optional subprocess) rather than embedded.

### SoundCloud

SoundCloud reopened registration to its API in 2026, but it requires an Artist Pro account ([official documentation](https://developers.soundcloud.com/docs/api)), so it is not free for users. The terms of use also forbid access to content reserved for Go subscribers. Another limit: the API's public resources require client\_credentials authentication, hence a client secret, which an open source app cannot embed. With the official API, each user would have to provide their own Artist Pro key. We therefore offer two modes: the official API for those who own their own key, and, by default, a web `client_id` mode for public listening, flagged as unofficial in the settings.

### Spotify import into YouTube Music (without Premium)

**For those who do not want to pay for Spotify Premium, the app imports their Spotify playlists and liked tracks and matches them to YouTube Music tracks, which are then played without a Spotify subscription.** librespot is then not needed.

**Why the Spotify API is not enough for this audience.** Since February 2026, a developer must have a Premium account to create an app in developer mode ([TechCrunch](https://techcrunch.com/2026/02/06/spotify-changes-developer-mode-api-to-require-premium-accounts-limits-test-users/)). A user who refuses Premium therefore cannot create their own Client ID, and a Client ID shared by the whole app would be capped at 5 users. The import must therefore not depend on the Web API.

**How we read Spotify data, in order of preference:**

| Source | What it provides | Free account | Reliability |
| --- | --- | --- | --- |
| Spotify data export (JSON files) | Playlists with tracks, artists and albums; saved library | To check at the prototype | High: stable format, official, offline |
| Public playlist link pasted into the app | Tracks of a public playlist, without login | Yes | Medium: unofficial reading of the public page |
| Spotify login in a system webview | Playlists and liked tracks | Yes | Medium: undocumented mechanism, to study |

The main path is the **official export**: the user requests it in their account's privacy settings ("Download your data"), then drops the files into the app. Spotify states that playlists contain the playlist name, the modification date, tracks, artists and albums, and that the library contains the saved items ([Spotify, "Understanding your data"](https://support.spotify.com/in-en/article/understanding-my-data/)). The export is not instant: the app must explain this clearly. Pasting a public playlist link serves as a shortcut for a single playlist. ytm-rs also offers this public link without login, as well as a Spotify login in a webview ([ytm-rs README](https://github.com/grapedjuice/ytm-rs)), but its file does not say how it reads the data; we therefore do not copy this mechanism before understanding it.

**Import chain:**

1. **Reading**: the app reads the files or the link and produces a list of tracks `{ title, artists, album, duration if known }`.
2. **Search**: for each track, a "songs" search on YouTube Music (access without login, see above).
3. **Match score**: similarity of title and artists, duration difference (±2 seconds) when known, and preference for the album version over a clip or a live version.
4. **Three-level decision**: above the high threshold, automatic match; between the two thresholds, the user confirms in a review list; below the low threshold, the track is marked "not found". This is the behavior of ytm-rs, which asks for confirmation when it is not sure.
5. **Resume**: the import runs in the background and stores its progress locally, to resume after an interruption, as ytm-rs does. Requests are spaced with an increasing delay on errors, to avoid being blocked by YouTube.
6. **Result**: a local playlist, in our own format (section 4), where each track is a `ytmusic` reference. We keep the original Spotify reference in an `imported_from` field, to find the track again or redo the match.

**Local playlist first, YouTube library later.** The default destination is a playlist in our app, which requires no Google account and is then shared between friends like any collaborative playlist. An option lets the user write the result as a private playlist in their YouTube Music library. This option requires a Google login: unofficial libraries such as ytmusicapi create a playlist and add tracks to it with browser-header authentication ([ytmusicapi documentation](https://ytmusicapi.readthedocs.io/en/stable/usage.html)), and their OAuth authentication is reported as broken upstream ([ytmusicapi\_rs](https://docs.rs/crate/ytmusicapi_rs/latest/source/README.md)). For this write, we therefore use the login in a system webview (as ytm-rs does) with the OS vault, not pasting headers.

**Limits to announce to the user:**

- Some tracks do not exist on YouTube Music, or only exist in another version: they appear in the "not found" list.
- Liked tracks do not become YouTube "likes", but a playlist "Spotify liked tracks".
- The import is a copy at a given moment; it does not sync with later changes on the Spotify side, unless the user runs an import again with a new export.
- This feature does not bypass Spotify: it only copies playlist metadata, and listening happens on YouTube Music, under its own terms of service (see the risks in section 7).

### `Provider` trait contract

```rust
#[async_trait]
pub trait Provider: Send + Sync {
    fn id(&self) -> ProviderId;                       // spotify | ytmusic | soundcloud
    async fn search(&self, q: &str, kind: Kind) -> Result<Vec<Item>>;
    async fn resolve(&self, r: &TrackRef) -> Result<TrackMeta>;
    async fn open_stream(&self, r: &TrackRef) -> Result<AudioSource>; // PCM or decodable stream
    async fn user_playlists(&self) -> Result<Vec<PlaylistRef>>;
    fn capabilities(&self) -> Capabilities;           // premium required, seek, gapless...
}
```

A `TrackRef` boils down to `{ provider, id }`, plus `isrc` and `title/artist/duration` when known. It is the only thing that travels between friends.

## 3. Serverless P2P sharing

**We use [iroh](https://github.com/n0-computer/iroh) as the network layer, with playlists stored as CRDT documents synchronized directly between friends' devices.** No account server, database or sharing relay is to be hosted by us.

### Why P2P

- **Cost and sustainability**: no infrastructure to pay for or maintain. If the project stops, the playlists keep syncing, as long as iroh's public relays exist or with a self-hosted relay (its code is open source).
- **Privacy**: playlists and friend lists do not transit through any central server.
- **No point of control**: an open source project that touches unofficial third-party services has every interest in not hosting user data.
- **The data is small**: a few kilobytes of references, which suits P2P very well.

### Why iroh

iroh establishes peer-to-peer QUIC connections: the fastest path is a direct connection, obtained by hole punching when possible, with a fallback to relay servers on failure. We connect to a public key, not an IP address. The decisive points for us:

- **Connection by public key**: we reach a device by its identifier, a 32-byte ed25519 public key, instead of an IP. This key identifies a device, not a person (see "Identities and invitations").
- **End-to-end encryption** included (QUIC, TLS 1.3): a relay cannot read the traffic it forwards ([iroh FAQ](https://www.iroh.computer/docs/faq)).
- **Public relays and directory from n0, to be replaced eventually**: by default, iroh goes through free relays with limited bandwidth, run by the company n0 and not by a community; n0 presents them as intended for development and testing ([iroh documentation](https://docs.iroh.computer/add-a-relay)). To find a device from its key, iroh also publishes and resolves signed records on n0's DNS server, `dns.iroh.link` ([iroh documentation](https://docs.iroh.computer/connecting/dns-discovery)). For a few kilobytes of playlists between friends, these limits should not be a problem. We nevertheless make the relay and DNS addresses configurable from v1, so we can switch to a self-hosted relay (`iroh-relay`) and to our own `iroh-dns-server`. A relay is only useful at the start and for the fallback: once the direct connection is established, it no longer intervenes.
- **Reusable building blocks**: `iroh-gossip` (publish/subscribe) to broadcast changes live, and `iroh-blobs` for any cover art or larger data.
- **100% Rust**, MIT/Apache-2.0 license, version 1.0 released.

### Discarded alternatives

| Option | Why not |
| --- | --- |
| Cloudflare relay like ytm-rs | Simple and reliable, but you must host and pay for a service, which contradicts the serverless goal |
| libp2p | Very complete but heavier to configure (NAT, relays, discovery); iroh covers the need more directly |
| WebRTC | Designed for the browser, requires a signaling server |
| Matrix / ActivityPub | Require a server or federation |
| Central server (Supabase, Firebase) | Cost, accounts, user data to protect |

### Identities and invitations

1. On first launch, the app generates a device ed25519 key pair, stored in the OS vault (as ytm-rs does for its credentials). This is the device's iroh identifier. For one user to have several devices, a distinct **user key** signs its devices' keys; it is this key that appears in the `members` list of the playlists. A username and an avatar are optional and travel with the profile.
2. To invite a friend, we generate an **invitation link** (ticket) containing the playlist identifier, the address of the host device (its key, its relay and its direct addresses) and a capability signed by the owner: role granted, expiry, single use or not. Since the ticket already contains the host's relay, the first connection does not depend on the DNS directory.
3. The friend opens the link (scheme `monapp://join/...`), the app connects to the host, downloads the document and subscribes to changes.
4. Each peer can then sync with any other peer that has the playlist, not only the host, provided it knows its identifier: the document lists the members' devices, and online peers find each other on an `iroh-gossip` topic specific to the playlist. If the host is offline, online friends keep editing and syncing among themselves.

### Offline and availability

Without a server, two devices can only exchange if they are online at the same time. This is the main trade-off of serverless. Mitigation: each device keeps a complete local copy, and edits made offline merge on reconnection (section 4). Catch-up does not go through `iroh-gossip`, which only reaches peers online at the moment of sending: at each connection, two peers exchange their Loro version vectors and send each other the missing updates over a direct stream. If the absence of an online peer becomes a problem, we may offer an optional "always-on peer" (a small binary to run on a Raspberry Pi or a NAS) without changing the protocol.

### Synchronized listening sessions

This is a second feature, later in the roadmap: a "listen together" session where a host drives playback and guests follow. The ytm-rs principle applies: we only carry the playback state (current track, position, pause) and each person plays the audio with their own account. Here, the channel is an `iroh-gossip` topic rather than a Cloudflare Worker, and the rights system (who can pause, skip, add) relies on the same capabilities as the invitations.

## 4. Collaborative playlists

**Each playlist is a [Loro](https://github.com/loro-dev/loro) document (CRDT): everyone can edit it, even offline, and the copies merge without conflict.** This avoids any arbitrating server and any "last writer wins" that would overwrite a friend's work.

### Why Loro

Loro is a CRDT library in Rust, also available in JavaScript and Swift, designed for local-first applications: it works offline, merges conflicts automatically, and offers undo/redo and time travel. Its containers cover our need: `LoroMovableList` for a reorderable list (drag and drop without duplicating or losing a track), `LoroMap` for metadata, and `LoroText` for the title and description. The valid alternatives are Automerge and yrs; Loro suits us in particular for its movable list and its navigable history. The choice remains reversible as long as Loro stays confined to the `share` crate and we only manipulate our own types in the `core` crate.

### Data model

```
Playlist (LoroDoc)
 ├─ meta: Map      { title, description, cover, created_at }
 ├─ members: Map   { <public key> -> { role, pseudo, added_by, signature } }
 └─ tracks: MovableList
      └─ Map { provider, id, isrc?, title, artist, duration_ms, added_by, added_at }
```

The list only contains references, never audio files. The track metadata (title, artist, duration) is copied into the document to display the playlist without querying the three services, and to allow the fallback below.

### Roles and permissions

| Role | Can |
| --- | --- |
| Owner | Everything: invite, change roles, delete the playlist |
| Editor | Add, remove, reorder tracks |
| Reader | View and listen, without modifying |

Without a server, nobody can enforce these roles: it is the peers' applications that check them. Loro does not sign operations and only identifies their author by a numeric PeerID chosen by the client, hence forgeable. We therefore wrap each exported Loro update in a message signed by its author's key, verified **before** the import. An honest peer refuses to import an unsigned update, or one signed by a key that is not an editor in the `members` list, which is itself only modifiable by messages signed by the owner. This filter must give the same result on all peers, otherwise their copies diverge. A concurrent role change with edits remains an ambiguous case, a known problem of access control in CRDTs: we therefore fix a simple and deterministic rule, tested before v1. **Accepted limit**: a malicious participant with edit rights can damage the playlist. The remedy is history: any editor can revert to an earlier version, and the owner can revoke a key. This is a trust model between friends, not a system against attackers.

### Fallback between services

A friend may not have Spotify Premium, or may not have a SoundCloud account. A track `spotify:xyz` is then unplayable for them. The app tries a fallback in this order:

1. The same service with the user's account, if available.
2. An equivalent track on another service, found by ISRC only if the target service accepts this search (Spotify search allows it; YouTube Music and SoundCloud do not offer a documented ISRC search), otherwise by title + artist + duration search (within ±2 seconds).
3. If the match is uncertain, we ask the user for confirmation rather than guessing, as ytm-rs does for the Spotify import. The choice is stored locally, never sent back in the shared document.

### Edge cases to handle

- **Two friends move the same track at the same time**: the movable list container chooses a deterministic final position, identical for everyone.
- **A track is deleted on one side and reordered on the other**: the move wins. The track reappears at its new place, for everyone, without duplicate (`LoroMovableList` rule, verified by the test `concurrent_delete_and_move_converge_to_moved` in the `share` crate, which breaks if Loro changes it).
- **Track no longer available on the service**: it stays in the list, marked as unavailable, with a fallback proposal.
- **History growth**: we periodically compact the documents into snapshots.

## 5. GPUI interface and custom themes

**The interface is in GPUI, with an in-house design system built on semantic tokens; a theme is a simple TOML file that the user can write, share and hot-reload.**

### GPUI and its building blocks

GPUI is the UI framework of the Zed editor, in Rust, rendered on the GPU. We use the gpui-pre crates published on crates.io, snapshots of Zed's GPUI, rather than a git dependency. GPUI is still before 1.0 and successive versions often bring breaking changes. **We therefore lock a precise version in `Cargo.lock` and isolate the use of GPUI in a `ui` crate**, so that updates are localized work.

The crates of the `gpui-pre-*` family move together: we pin them all to the same exact version (`=`), never with a floating version. Three local copies in `third_party/`, wired through `[patch.crates-io]`, replace `gpui-pre-web`, `gpui-pre-platform` and `gpui-pre-windows` (see `third_party/README.md`).

```toml
[dependencies]
gpui = { package = "gpui-pre", version = "=0.3.14" }
gpui_platform = { package = "gpui-pre-platform", version = "=0.3.14", features = ["font-kit", "wayland", "x11"] }
```

- **Version**: as of 27 November 2026, `gpui-kit` 0.11.0 pins the core to `=0.3.14`. We check the latest available version at the start of the project, then freeze it.
- **Compatibility (important)**: `gpui-base` and `gpui-component` themselves depend on an exact version of `gpui-pre`. If our pin differs from theirs, Cargo compiles two GPUIs whose types do not match, and the project no longer builds. We therefore start from `gpui-kit`, which provides GPUI, `gpui-base` and, optionally, `gpui-component` on a consistent set of versions; failing that, we pin exactly the version of `gpui-pre` required by the chosen version of `gpui-base`.
- **Aliases**: the `gpui-pre-*` crates keep their original library names (for example `gpui_platform` for `gpui-pre-platform`), so the code written as `use gpui::*;`. The `package =` alias above is optional; we keep it so that the dependency name matches the name used in the code.
- **Platforms**: on macOS, `font-kit` is needed to draw glyphs; on Linux and FreeBSD, at least `wayland` or `x11` is required; on Windows, no option is required.
- **Rust**: GPUI requires the latest stable compiler.

To avoid rebuilding everything, we rely on the [gpui-component](https://github.com/longbridge/gpui-component) ecosystem (more than 60 components). Its `gpui-base` crate fits our case exactly: it provides the behavior, state and difficult interactions (focus, keyboard, lists, popovers) without imposing a style, so that the application owns its own design. We use `gpui-base` for behavior, and our own layer for rendering.

### Design system layers

1. **Tokens** (`tokens`): colors, spacing, radii, shadows, typography, animation durations. No component uses a hardcoded value.
2. **Theme** (`theme`): a set of values for these tokens, loaded from a file, exposed as a GPUI global state.
3. **Components** (`ui`): buttons, playback slider, track list, playlist card, friend avatar... written by reading only the current theme.
4. **Screens** (`app`): library, search, queue, shared playlists, settings.

### Semantic tokens

Tokens describe a role, not a color: `surface`, `surface_raised`, `text_primary`, `text_secondary`, `accent`, `on_accent`, `border`, `focus_ring`, `success`, `warning`, `danger`, `now_playing`. A component asks for `accent`, never "blue", which lets a theme restyle everything without touching the code.

### Theme format

```toml
[meta]
id = "aurora"
name = "Aurora"
kind = "dark"            # dark | light
extends = "default-dark" # optional: inherits undefined tokens
schema = 1

[colors]
surface        = "#0E1016"
surface_raised = "#161923"
text_primary   = "#ECEEF4"
text_secondary = "#9AA0B4"
accent         = "#7C5CFF"
on_accent      = "#FFFFFF"

[shape]
radius_sm = 6
radius_md = 12
radius_lg = 20

[type]
font_ui = "Inter"
font_mono = "JetBrains Mono"

[motion]
fast_ms = 120
base_ms = 200
```

### Behavior

- **User folder**: themes are read from the app's configuration folder (`themes/*.toml`), in addition to the themes shipped with the app.
- **Inheritance**: `extends` lets you write a ten-line theme that only changes the accent.
- **Validation**: an invalid file does not break the app; the error is shown in the settings and the previous theme is kept. A warning flags insufficient text/background contrast (WCAG AA target, 4.5:1).
- **Hot reload**: a file watcher reloads the theme and redraws the interface immediately, which makes creating themes pleasant.
- **Light / dark**: the "follow the system" option automatically chooses the light or dark theme designated by the user.
- **Dynamic accent (optional)**: the accent can be derived from the current cover art, with a contrast safeguard.
- **Sharing themes**: since a theme is a small file, it can travel over the same iroh channel as the playlists (later phase), with confirmation before installation. A theme only contains values, never executable code.

## 6. Internationalization: fr-FR and en

**We use [Project Fluent](https://github.com/projectfluent/fluent-rs): one `.ftl` file per language, managed by a small `i18n` crate that isolates the chosen library.** Fluent is designed for languages that have plurals, genders and agreements, which plain key/value tables handle poorly.

### Why Fluent rather than key/value

In French, "0 piste" and "1 piste" are singular, "2 pistes" plural; in English, 0 is plural. Fluent defines these rules within the translation itself, so translators can adapt them without touching the code, and we never assemble sentences by concatenation. The Rust ecosystem offers fluent-rs (low-level building blocks, including `fluent-bundle`, `fluent-fallback` and a pseudo-localization tool) and more convenient wrappers such as [`fluent-i18n`](https://docs.rs/fluent-i18n/) or `i18n-embed`. We plug one of these wrappers behind our own `t!` macro. Recent wrappers are still young: **to be validated at startup by a small prototype** (loading, fallback, live language change).

### File organization

```
locales/
 ├─ en/main.ftl      # reference language (source of the keys)
 └─ fr-FR/main.ftl
```

```fluent
# locales/en/main.ftl
playlist-tracks = { $count ->
    [one] { $count } track
   *[other] { $count } tracks
}
share-invite = { $friend } invited you to "{ $playlist }"

# locales/fr-FR/main.ftl
playlist-tracks = { $count ->
    [one] { $count } piste
   *[other] { $count } pistes
}
share-invite = { $friend } vous a invité à « { $playlist } »
```

### Operating rules

- **Detection**: the system language is read at startup (`sys-locale` crate), then negotiated against the available languages. A setting lets the user force it.
- **Fallback chain**: `fr-FR` then `fr` then `en`. A key missing in French is displayed in English, never as a raw key.
- **Live switching**: the current language is a GPUI global state; changing it redraws the whole interface without a restart.
- **No hardcoded text** in components. Every visible string goes through `t!("key")`. A CI check rejects literals in the `ui` crate.
- **French typography**: non-breaking spaces before `: ; ! ?` and « » quotes, written in the `.ftl` files (see the example above).
- **Dates, numbers, durations**: formatted according to the language (e.g. "3 min 24 s" or "3:24"; "1 234,5" versus "1,234.5"), via ICU4X (`icu`) if the needs exceed what Fluent does on its own.
- **Quality**: a test checks that all keys of `en` exist in `fr-FR` and that the variables match. A pseudo-localization mode (lengthened, accented texts) reveals layout overflows.
- **Adding a language**: copy the `en` folder, translate, declare the language. Contributors do not need to know how to program.
- **Text coming from services**: titles and artists come from Spotify, YouTube or SoundCloud and stay in their original language; we do not translate them.

## 7. Profiles and backups

Several people can share one device. A **profile** is a folder of user data plus its own entries in the system vault:

- **Folders**: `mixtape_core::layout` resolves every path against the *active profile* (`set_active_profile`, called once at launch). The default profile keeps the folders the app has always used, so nothing is moved on update; the others live in `profiles/<id>/` under the settings and data roots. Caches, logs, tools and user themes are shared.
- **Vault**: the keyring service is `mixtape` for the default profile and `mixtape.<id>` for the others (`layout::keyring_service`), so each profile has its own music accounts and its own sharing identity (iroh keys), hence its own shared playlists.
- **Registry**: `profiles.json` (`mixtape_userdata::profiles`) lists the profiles. Identifiers are checked on every read, because they become folder names.
- **Switching** restarts the app (`mixtape --choose-profile`): settings, history, accounts and the sharing node are all read once at launch, and swapping them under a running window would be fragile. The picker (`mixtape-app::profile_picker`) runs before the application and only touches the registry.

A **backup** (`mixtape_userdata::backup`) is one JSON file (`.mixtape-profile`) with the settings, likes, history, resume point and picture of a profile. It never holds credentials (SoundCloud and Last.fm keys are removed from the settings, vault entries are not read) nor shared playlists, which are bound to the sharing identity. Reading is all or nothing: every file is checked, unknown file names are refused, and sizes are capped. Importing never overwrites the profile in use: it fills the default profile if it is still empty, otherwise it adds a new one.

**Cloud backup** (`mixtape_userdata::cloud`) writes that file to `<folder>/Mixtape/<name>-<sync id>.mixtape-profile` in a folder the user picks, usually one kept in sync by the Google Drive, OneDrive, Dropbox or iCloud client (`detect` suggests them). Mixtape never talks to a cloud API: no account, no key, and it works with any service. The profile's `sync id` follows the profile across devices (an imported profile keeps it), so each profile owns one file; the backup is rewritten at launch, every five minutes when the content changed (the resume point is ignored) and on quit.

## 7. Project structure, risks and roadmap

### Cargo workspace

The list of crates, their layers (L0 to L6), what compiles to wasm and the dependency rules are in [docs/crates.md](crates.md). This document does not give a copy of them.

The planned services (Apple Music, Deezer, Tidal) are **Cargo features** of `mixtape-app` (`applemusic`, `deezer`, `tidal`), passed through by `mixtape-app-desktop`.

### Risks and mitigations

| Risk | Severity | Mitigation |
| --- | --- | --- |
| Against the terms of service of the services (librespot, YouTube, SoundCloud `client_id`) | High | Providers as isolated features, clear mention in the README and the app, no downloading or lasting copy of the audio, no audio content hosted or relayed by us |
| Breakage on the YouTube side (extraction changes) | High | Dedicated module, quick updates, `yt-dlp` as an external fallback, planned end-to-end tests |
| Spotify protocol changes | Medium | Follow librespot, pin the version, state that Premium is required |
| DMCA takedown of the repository for circumventing a technical measure: librespot decrypts Spotify streams, and YouTube extraction decrypts the signatures of stream URLs (the argument invoked against youtube-dl in 2020) | High | Do not embed copied extraction code; document the architecture; plan a mirror; keep these modules optional; have a lawyer decide the question before any distribution |
| GPL-3.0 license of ytm-rs | Medium | Do not copy its code, unless the decision is to adopt GPL-3.0 for the whole project |
| GPUI unstable before 1.0 | Medium | Locked version, use isolated in `ui`, planned updates |
| Offline peers; n0's public relays and directory limited in bandwidth and without guarantee | Low to medium | Complete local copy, merge on reconnection, optional "always-on peer"; configurable relay and DNS addresses, self-hosting possible |
| Malicious editor on a playlist | Low | Trust model between friends, history, key revocation |

This document is not legal advice. Before public distribution, have a lawyer review the questions of terms of service and licenses.

### Roadmap

&#91;embedded content: roadmap · 5 phases\]

We first deliver a usable player on its own, then add the providers from simplest to most fragile. P2P sharing comes after, when there is already music to share.

## Validation

Review and validation on 27 November 2026 by Claude Opus 5.5 (effort high). Thirteen misconceptions were corrected in the text.

| Section | Misconception | Correction |
| --- | --- | --- |
| 1 and 3 | "No server", in the strict sense | iroh goes by default through n0's relays and DNS, free but limited and presented as intended for development; addresses configurable, self-hosting possible |
| 3 | Relays run by "the community" | They are run by the company n0 |
| 3 | The iroh key is the user's identity | It identifies a device; a user key signs its devices' keys |
| 3 | `iroh-gossip` is enough to synchronize | Gossip only reaches online peers; catch-up by exchanging Loro version vectors |
| 3 | No need for the directory to join | The ticket embeds the host's relay, so as not to depend on DNS at the first connection |
| 4 | Every Loro operation is signed | Loro signs nothing and its PeerIDs are forgeable; signature at the envelope, verified before import, identical filter on all peers |
| 4 | The ISRC finds a track everywhere | Only if the target service accepts ISRC search; not YouTube Music nor SoundCloud |
| 4 | Loro isolated in `core` | Loro confined to `share`, consistent with the workspace |
| 2 | librespot logs in with the user's Client ID | librespot has its own login flow; the Client ID is only used for the Web API |
| 2 | The SoundCloud API is usable as is | It requires a client secret, impossible to embed in an open source app |
| 2 | The import "bypasses" Spotify Premium | It only copies metadata; listening happens on YouTube Music |
| 5 | Pinning `gpui-pre` independently of `gpui-base` | Two GPUI versions do not compile together; start from `gpui-kit` or align the versions |
| 7 | "No DRM circumvention" | False: librespot and YouTube extraction decrypt streams or signatures; risk rated High |

Points still open, to be settled by prototype or by a lawyer: availability and delay of the Spotify export for a free account; exact Loro rule for a concurrent deletion of a move; choice of the Fluent wrapper; legal status of the librespot and YouTube modules.

## Sources

- [ytm-rs (GitHub)](https://github.com/grapedjuice/ytm-rs): YouTube Music client in Rust, GPL-3.0
- [librespot](https://github.com/librespot-org/librespot): open source Spotify client, Premium required
- [Spotify: developer access update (February 2026)](https://developer.spotify.com/blog/2026-02-06-update-on-developer-access-and-platform-security) and [TechCrunch](https://techcrunch.com/2026/02/06/spotify-changes-developer-mode-api-to-require-premium-accounts-limits-test-users/)
- [SoundCloud for Developers: getting an API key](https://developers.soundcloud.com/docs/api)
- [iroh](https://github.com/n0-computer/iroh) and [iroh documentation on docs.rs](https://docs.rs/crate/iroh/latest)
- [Loro (CRDT)](https://github.com/loro-dev/loro) and [documentation on docs.rs](https://docs.rs/loro)
- [gpui-component](https://github.com/longbridge/gpui-component) and [gpui-base on docs.rs](https://docs.rs/crate/gpui-base/0.6.0)
- [fluent-rs (Project Fluent)](https://github.com/projectfluent/fluent-rs) and [fluent-i18n](https://docs.rs/fluent-i18n/)

* [gpui-pre on docs.rs](https://docs.rs/gpui-pre/) and [gpui-kit on docs.rs](https://docs.rs/gpui-kit/): the `gpui-pre-*` crate family, versions and platform options

- [Spotify: understanding your data](https://support.spotify.com/in-en/article/understanding-my-data/): contents of the playlist and library export
- [ytmusicapi](https://ytmusicapi.readthedocs.io/en/stable/usage.html) and [ytmusicapi\_rs](https://docs.rs/crate/ytmusicapi_rs/latest/source/README.md): creating YouTube Music playlists and authentication

* [iroh: relays](https://docs.iroh.computer/add-a-relay), [DNS discovery](https://docs.iroh.computer/connecting/dns-discovery) and [FAQ](https://www.iroh.computer/docs/faq): n0's public relays, the `dns.iroh.link` directory, encryption
* [spotatui, librespot player code](https://docs.rs/crate/spotatui/0.34.5/source/src/player/streaming.rs): client identifier used by librespot
* [SoundCloud: API security updates](https://developers.soundcloud.com/blog/security-updates-api): public resources reserved for the client\_credentials flow
