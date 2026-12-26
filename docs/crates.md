# Crate map

## Principles

- **Flat layout**: each crate lives in `crates/<folder>/` and is named `mixtape-<folder>` (e.g. `crates/app-tauri` → `mixtape-app-tauri`).
- **Dependencies point down**: a crate only depends on crates from lower layers. Layers are numbered from L0 (the model) to L6 (the entry points).
- **Internal versions centralized**: each internal crate is declared once in `[workspace.dependencies]` of the root `Cargo.toml`; crates write `mixtape-core.workspace = true`.
- **Verified** by `cargo run -p xtask -- check-layers` (and `check-english` for the English-only rule), run by the "Dependency layers" job in CI.

## Layer table

"Builds for wasm" mirrors the `-p` list of the "wasm target" job in `.github/workflows/ci.yml`: yes = listed there, no = absent.

| Layer | Crate | Role | Builds for wasm |
|---|---|---|---|
| L0 | `mixtape-core` | Domain model: tracks, playlists, queue, player state, versions, paths | yes |
| L1 | `mixtape-platform` | `Storage`, `SecretStore` and `Http` ports, with native and web implementations | yes |
| L2 | `mixtape-audio` | Audio engine: decoding, equalizer, limiter, crossfade, loudness normalization, speed and pitch, output (cpal on desktop, Web Audio in the browser) | yes |
| L2 | `mixtape-lyrics` | Lyrics: model, LRC, TTML and Lyricsfile readers, Unison and LRCLIB sources | yes |
| L2 | `mixtape-userdata` | Settings, resume playback, episode positions, liked tracks, podcasts, listening history, avatars, cover art | yes |
| L2 | `mixtape-share` | Portable sharing model: keys, roles, invitations, Loro documents, listening, friends, what one's own devices tell each other | yes |
| L3 | `mixtape-p2p` | P2P transport: iroh node, gossip, listening session, pairing, own devices (re-exports `mixtape-share`) | no |
| L3 | `mixtape-provider` | `Provider` trait common to services, track import and matching | no |
| L3 | `mixtape-provider-spotify` | Spotify: Web API (OAuth PKCE), librespot playback | no |
| L3 | `mixtape-provider-ytmusic` | YouTube Music: internal web API, audio streams (application clients, then the television one, then `yt-dlp`) | no |
| L3 | `mixtape-provider-soundcloud` | SoundCloud: official API or entered `client_id` | no |
| L3 | `mixtape-provider-applemusic` | Stub (no communication with the service yet) | no |
| L3 | `mixtape-provider-deezer` | Deezer: search only, through the public API | no |
| L3 | `mixtape-provider-tidal` | Stub (no communication with the service yet) | no |
| L4 | `mixtape-engine` | Playback, queue, services, profile and playlists, independent of the interface | no |
| L5 | `mixtape-desktop` | Discord Rich Presence, Last.fm, media keys, notification-area icon, global shortcuts, system notifications, updates; empty on wasm | yes (empty) |
| L6 | `mixtape-app-tauri` (binary `mixtape-app-tauri`, released as `mixtape`) | The application: Tauri commands, and the React interface in `ui/` | no |

`tauri-plugin-media-controls` (`crates/media-controls`) is the Tauri plugin for playback in the background on phones. It only depends on Tauri and has no layer.

## Layer rules

- **Direction of dependencies**: a crate only depends on lower layers. Current exceptions are listed below.
- **No unconditional native dependency** in L0 to L2, in `platform`: no `tokio`, `iroh`, `ureq`, `cpal`, `keyring` or `mio` unless under `[target.'cfg(not(target_family = "wasm"))'.dependencies]`.
- **`mixtape-app-tauri` does not depend directly** on `iroh`, `ureq`, `keyring` or `cpal`: it goes through the crates of lower layers.
- **The entry point is a leaf**: no crate depends on `mixtape-app-tauri`.

### Current exceptions

- `mixtape-userdata` → `mixtape-audio` and `mixtape-share`: dependencies between crates of the same layer L2.
- `mixtape-share` → `iroh-base` (ed25519 keys) without a target condition: the only L2 crate that pulls in iroh. The transport stays in `mixtape-p2p`. To fix or to accept.

## Adding a crate

1. Choose its layer: the lowest one that is enough for its dependencies.
2. Create `crates/<folder>/` with `name = "mixtape-<folder>"`, `version.workspace = true` and `edition.workspace = true`.
3. Declare the crate in `members` and in `[workspace.dependencies]` of the root `Cargo.toml`.
4. Add it to the layer table in `xtask/src/layers.rs`, then to the table in this document.
5. Run `cargo run -p xtask -- check-layers`.
6. If it must build for wasm, add it to the `-p` list of the "wasm target" job in `.github/workflows/ci.yml`.

## wasm

There is no web version. The lower layers (L0 to L2) and `mixtape-desktop` still build for wasm, and CI checks it.

- The target is `wasm32-unknown-unknown` (`rustup target add wasm32-unknown-unknown`).
- `mixtape-share` uses `getrandom`: on wasm, `RUSTFLAGS` must contain `--cfg getrandom_backend="wasm_js"`. The "wasm target" CI job sets it.
