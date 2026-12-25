# Crate map

## Principles

- **Flat layout**: each crate lives in `crates/<folder>/` and is named `mixtape-<folder>` (e.g. `crates/app-desktop` → `mixtape-app-desktop`).
- **Dependencies point down**: a crate only depends on crates from lower layers. Layers are numbered from L0 (the model) to L6 (the entry points).
- **Internal versions centralized**: each internal crate is declared once in `[workspace.dependencies]` of the root `Cargo.toml`; crates write `mixtape-core.workspace = true`.
- **Verified** by `cargo run -p xtask -- check-layers` (and `check-english` for the English-only rule), run by the "Dependency layers" job in CI.

## Layer table

"Builds for wasm" mirrors the `-p` list of the "wasm target" job in `.github/workflows/ci.yml`: yes = listed there, no = absent.

| Layer | Crate | Role | Builds for wasm |
|---|---|---|---|
| L0 | `mixtape-core` | Domain model: tracks, playlists, queue, player state, versions, paths | yes |
| L0 | `mixtape-i18n` | Fluent loading, `t!` macro, language detection | yes |
| L0 | `mixtape-theme` | Design system tokens, TOML themes, hot reload | yes |
| L0 | `mixtape-motion` | Curves, interpolation, staggered entries (shared by the app and the installer) | yes |
| L1 | `mixtape-platform` | `Storage`, `SecretStore` and `Http` ports, with native and web implementations | yes |
| L2 | `mixtape-audio` | Audio engine: decoding, equalizer, limiter, crossfade, loudness normalization, speed and pitch, output (cpal on desktop, Web Audio in the browser) | yes |
| L2 | `mixtape-lyrics` | Lyrics: model, LRC, TTML and Lyricsfile readers, Unison and LRCLIB sources | yes |
| L2 | `mixtape-userdata` | Settings, resume playback, liked tracks, listening history, local library, avatars, cover art | yes |
| L2 | `mixtape-share` | Portable sharing model: keys, roles, invitations, Loro documents, listening, friends | yes |
| L3 | `mixtape-p2p` | P2P transport: iroh node, gossip, listening session (re-exports `mixtape-share`) | no |
| L3 | `mixtape-provider` | `Provider` trait common to services, track import and matching | no |
| L3 | `mixtape-provider-spotify` | Spotify: Web API (OAuth PKCE), librespot playback | no |
| L3 | `mixtape-provider-ytmusic` | YouTube Music: internal web API, audio streams (application clients, then the television one, then `yt-dlp`) | no |
| L3 | `mixtape-provider-soundcloud` | SoundCloud: official API or entered `client_id` | no |
| L3 | `mixtape-provider-applemusic` | Stub (no communication with the service yet) | no |
| L3 | `mixtape-provider-deezer` | Stub (no communication with the service yet) | no |
| L3 | `mixtape-provider-tidal` | Stub (no communication with the service yet) | no |
| L4 | `mixtape-ui` | GPUI design system: the only crate that depends on GPUI | yes |
| L5 | `mixtape-app` | Screens, state and player bar, shared by desktop and web; no entry point | no (not yet) |
| L5 | `mixtape-desktop` | Discord Rich Presence, Last.fm, media keys, notification-area icon, global shortcuts, system notifications, updates; empty on wasm | yes (empty) |
| L6 | `mixtape-app-desktop` (binary `mixtape`) | Desktop binary: command line, log, login subprocess | no |
| L6 | `mixtape-app-web` | Browser prototype: design system demo in WebAssembly | no (not in the CI list) |
| L6 | `mixtape-installer` (binaries `mixtape-setup`, `mixtape-pack`) | Installer, uninstaller and release tool | no |

`mixtape-app-web` only compiles for wasm, but CI does not build it, so its status is not verified.

## Layer rules

- **Direction of dependencies**: a crate only depends on lower layers. Current exceptions are listed below.
- **No unconditional native dependency** in L0 to L2, in `platform` and in `ui`: no `tokio`, `iroh`, `ureq`, `cpal`, `keyring` or `mio` unless under `[target.'cfg(not(target_family = "wasm"))'.dependencies]`.
- **`mixtape-app` does not depend directly** on `iroh`, `ureq`, `keyring` or `cpal`: it goes through the crates of lower layers.
- **L6 entry points are leaves**: no crate depends on `mixtape-app-desktop`, `mixtape-app-web` or `mixtape-installer`.

### Current exceptions

- `mixtape-app` → `mixtape-desktop` (L5 → L5): the native binary pulls in the desktop crate. Known exception, to be removed through trait injection ("phase B").
- `mixtape-userdata` → `mixtape-audio` and `mixtape-share`: dependencies between crates of the same layer L2.
- `mixtape-share` → `iroh-base` (ed25519 keys) without a target condition: the only L2 crate that pulls in iroh. The transport stays in `mixtape-p2p`. To fix or to accept.

## Adding a crate

1. Choose its layer: the lowest one that is enough for its dependencies.
2. Create `crates/<folder>/` with `name = "mixtape-<folder>"`, `version.workspace = true` and `edition.workspace = true`.
3. Declare the crate in `members` and in `[workspace.dependencies]` of the root `Cargo.toml`.
4. Add it to the layer table in `xtask/src/main.rs`, then to the table in this document.
5. Run `cargo run -p xtask -- check-layers`.
6. If it must build for wasm, add it to the `-p` list of the "wasm target" job in `.github/workflows/ci.yml`.

## Web

- The target is `wasm32-unknown-unknown` (`rustup target add wasm32-unknown-unknown`).
- `mixtape-share` uses `getrandom`: on wasm, `RUSTFLAGS` must contain `--cfg getrandom_backend="wasm_js"`. `cargo run -p xtask -- web` sets it; the "wasm target" CI job does too.
- The local copies of `gpui-pre-web` and `gpui-pre-platform` (`third_party/`, see `third_party/README.md`) are required for the wasm target.
- Details of the prototype and what remains to be done: `crates/app-web/README.md`.
