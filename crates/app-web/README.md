# Mixtape on the web

Browser version of Mixtape, with the same interface (GPUI compiled to WebAssembly).

> [!WARNING]
> **Spike, not a product.** This crate proves that the interface and the audio run
> in a browser. It only displays fake data: the application itself
> (`crates/app`) does not yet compile to wasm. Nothing here is official until
> the "Remaining work" list is empty.

## Final goal

**Make progress persistent.** Someone who opens Mixtape in
their browser must find again, on reload and from one visit to the next, where
they had stopped:

- playback resume (last track, position, volume);
- their settings (theme, language, connected accounts);
- their favorites and playlists.

Eventually, the same thing from one device to another, thanks to the synchronization of
`mixtape-p2p`.

Success criterion: from the browser alone, open the app, log in to at least
one service, search and play a track, close the tab, then find everything
again on return. The list of features missing on the web (Spotify, `yt-dlp`, P2P...) is
then written black on white, and a CI job checks it on the targeted browsers.

## Where we are

| Component | Status |
|---|---|
| Design system (`mixtape-ui`) in the browser, WebGPU | Done, verified in the built-in browser |
| Platform layer (`mixtape-platform`: `Storage`, `SecretStore`, `Http`) | Done, native and web versions |
| Web Audio (`mixtape-audio`): play, pause, resume, end of track | Done, verified (audio context counters) |
| `resume.rs`, secrets of `settings.rs`, `OsKeyStore` via the platform layer | Done |
| Providers (`soundcloud`, `ytmusic`, `spotify`) in wasm | **Does not compile** |
| `mixtape-share` (sharing model: keys, ACL, invitations, Loro documents, listening, friends) | Compiles in wasm |
| `mixtape-p2p` (iroh transport, gossip, tokio) | **Does not compile** |
| `mixtape-lyrics` (model, LRC/TTML/Lyricsfile readers) | Compiles in wasm; network and disk cache stay on desktop |
| `crates/app-desktop` split into `app`, `userdata`, `lyrics`, `desktop` and a binary | Done |
| `mixtape-userdata` (settings, resume, liked tracks, cover art) | Compiles in wasm; cover art download is an "unavailable" fallback |
| `mixtape-app` in wasm | **Does not compile** (depends on `p2p` and the providers) |

Crates that compile for `wasm32-unknown-unknown`: `core`, `theme`, `i18n`, `ui`,
`platform`, `audio`, `lyrics`, `motion`, `share`, `userdata` (and `desktop`, empty in wasm).
CI checks this (job "wasm target").

`mixtape-share` requires `RUSTFLAGS='--cfg getrandom_backend="wasm_js"'`: `getrandom` 0.3 and
0.4 have no default randomness source in wasm. `cargo run -p xtask -- web` and CI set it. There is no
versioned `.cargo/config.toml`: it would conflict with local configs.

## Running the spike

Prerequisites, once:

```powershell
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
```

The version of `wasm-bindgen-cli` must match that of the `wasm-bindgen` crate in
`Cargo.lock`.

Then:

```powershell
cargo run -p xtask -- web
python -m http.server 8080 --directory crates/app-web/www
```

Open <http://localhost:8080/> in a browser with WebGPU or WebGL2. The "Play" button
plays a sound generated in memory (the browser requires a gesture to start
the audio). `cargo run -p xtask -- web --release` makes an optimized build. The debug build weighs about
22 MB.

## Remaining work

### 1. Persistence (the goal)

- [ ] Migrate the remaining files to `Storage`: `settings.toml`, `liked.json`,
      `avatar.jpg`, playlists of `sync/storage` (one JSON per playlist + `social.json`),
      caches (artwork, lyrics, avatars, covers). Today only playback resume
      is migrated.
- [ ] Replace `localStorage` (synchronous, about 5 MB for the whole origin) with
      IndexedDB for playlists and caches. The `Storage` trait is synchronous:
      plan a load at startup with deferred writes, or an async trait.
- [ ] Request durable storage (`navigator.storage.persist()`) and handle quota
      overflow. Check Safari's behavior, which can erase a site's data after a period without a visit.
- [ ] Version the stored data format and write migrations.
- [ ] Handle several tabs open at the same time on the same data.
- [ ] Export and import of data (safety net as long as storage stays local).
- [ ] Synchronization between devices (depends on P2P or a backend, see below).
- [ ] Persistence tests in a real browser: write, reload, read back.

### 2. Secrets and accounts

- [ ] WebCrypto encryption (non-exportable key) for `SecretStore`. Today web
      secrets are in `localStorage`, in clear text, readable by any extension.
      **Do not store real tokens there before then.**
- [ ] OAuth login in the browser (no redirect to a local address,
      no `wry` webview).

### 3. Network and providers (the biggest task)

- [ ] Move HTTP calls from `ureq` (synchronous) to the `Http` trait (async), in the
      providers, `lyrics`, `artwork`, `update`. The `Provider` trait becomes `?Send` in wasm.
- [ ] Enable `getrandom` for wasm in `provider` and `ytmusic` (done for `mixtape-share`,
      see above).
- [ ] Replace or isolate `ring` (TLS of `ureq`, blocks `soundcloud` and `mixtape-p2p`).
      `mixtape-userdata` avoids it: `ureq` is reserved for desktop there.
- [ ] **A backend** for YouTube Music, SoundCloud and Spotify: their APIs do not allow
      CORS, so a browser cannot call them directly.
- [ ] Decide what leaves the web: `librespot` (raw TCP), `yt-dlp`, `ffmpeg`, the login
      webview, subprocesses.
- [ ] HTTP streams and HLS for the audio engine (today only the `Media` source opens
      in the browser).

### 4. Split `crates/app-desktop`

The split is done: `crates/app-desktop` is now only a binary, and the application lives
in separate crates (see "Where we are"). What remains is to make them portable.

- [x] Separate a lib (state, shell, views) from a native binary: `mixtape-app`
      (screens, state, dialogs, workshop) and `mixtape` (command line, log,
      login subprocess). The common entry point is `mixtape_app::launch`.
- [x] Isolate the desktop services (Discord, notifications, updates) in
      `mixtape-desktop`, empty in wasm. A single seam on the interface side:
      `crates/app/src/native.rs`, where to plug empty implementations for the web.
- [x] Move the lyrics (`mixtape-lyrics`): model and format readers compile
      in wasm; only `net` (ureq, disk cache) and `fetch` stay on desktop.
- [x] Move the data (`mixtape-userdata`) and separate settings from provider
      credentials (`shell/integrations/credentials.rs`): settings no longer depend
      on `soundcloud`, `spotify` or `ytmusic`.
- [x] Separate the sharing model (`mixtape-share`) from the transport (`mixtape-p2p`):
      the `Track`, `PublicKey` types (those of `iroh-base`), keys, ACL, invitations,
      Loro documents, friends and listening rights no longer pull in `iroh` or `tokio`.
      `mixtape-p2p` re-exports `mixtape-share` in full. `mixtape-userdata` depends on it: it
      compiles in wasm.
- [ ] `mixtape-app` does not compile in wasm: `mixtape-p2p` (iroh, tokio) and the
      providers block it. It will need a sharing access point that only goes through
      `mixtape-share` (local state, no node) until the transport is decided
      for the web.
- [ ] In `mixtape-app`, replace `std::fs`, `std::thread`, `std::process` and
      `Command::new` with the platform layer, or place them under `cfg`.
- [ ] The web `Player` is neither `Send` nor `Sync`: adapt `shell/mod.rs`
      (`background_executor().spawn(async { Player::new() })`) and the other usages.
- [ ] Replace `std::thread`, multi-threaded `tokio`, and `notify` (hot reload of
      themes) in the code meant for the web.
- [ ] Font loading: there is no fonts folder in the browser.

### 5. Audio

- [ ] Check in the browser: seek, volume, resampling (the context was at
      44.1 kHz, the 44.1 → 48 kHz path was only tested natively), dropouts under load.
- [ ] Check that the sound actually comes out (we only read the audio context counters).
- [ ] Measure decoding on real tracks in release; move it into a Web Worker
      if the main thread struggles.

### 6. Shared listening (P2P)

- [x] Separate the model from the transport: `mixtape-share` compiles in wasm, `mixtape-p2p`
      (the transport) is the only part to decide.
- [ ] Check browser support of `iroh` 1.5 (limited, via relay) for `mixtape-p2p`.
      Otherwise, move shared listening out of the first web scope: the interface would read and
      edit playlists locally with `mixtape-share`, without a node.

### 7. Industrialization

- [ ] Optimized release build (`wasm-opt`), measurement of the final size and progressive loading.
- [ ] A real build tool (`trunk` or equivalent) instead of `cargo run -p xtask -- web` and the
      `python` server.
- [x] CI: compile the wasm target (`cargo check` on the portable crates).
- [ ] CI: run browser tests, and add `mixtape-userdata` then `mixtape-app` to the
      wasm job as they compile.
- [ ] Test Chrome, Firefox and Safari, the keyboard, IME and mobile (GPUI web is
      still alpha: no application menus, incomplete input, a single window).
- [ ] Hosting, cache headers, and COOP/COEP if multithreading ever returns.

### 8. Spike debt

- [ ] `third_party/gpui-pre-web` and `third_party/gpui-pre-platform` are copies of
      `gpui-pre-*` 0.3.14 with the default feature `multithreaded` removed (it pulls in
      `wasm_thread`, which requires Rust nightly). To realign at each `gpui-kit` upgrade,
      or to remove if upstream fixes it.
- [ ] Replace the demo view (`src/demo.rs`) with the application.

## Decisions to make

- Which features does the web accept not having?
- Backend for the providers: who hosts it, who pays for it, what usage limits?
- Where does synchronization between devices live: P2P in the browser, or a server?
- Is the web a full application in its own right or a lightweight client?

## Why `third_party/`

`gpui-kit` depends on `gpui-pre-platform` with its default features, which enable
`multithreaded` then `wasm_thread`, a crate that cannot be compiled on stable Rust.
Without the local copy (see `[patch.crates-io]` in the root `Cargo.toml`), the wasm target
does not compile. This is only used for the web: desktop is not affected.
