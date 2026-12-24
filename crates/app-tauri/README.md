# Mixtape, Tauri interface

The new interface, in React, for desktop, Android and iOS. It replaces the GPUI one.

Do not run both applications at the same time: they share the profile's files and the
identity used for shared playlists.

## Run on desktop

Needs [Bun](https://bun.sh) 1.5 or later and Rust. From this folder:

```
bun install --cwd ui
./ui/node_modules/.bin/tauri dev
```

`tauri build` makes the installable application.

## Check

```
bun run --cwd ui verify   # types, lint, format, tests
bun run --cwd ui e2e      # end to end, in a real browser
cargo test -p mixtape-engine
```

The end to end tests (`ui/e2e/`) run the built interface against a pretend application: the
main paths, then every screen at six window sizes, failing if anything sticks out. Once,
from `ui`, fetch the browser they use: `bunx playwright install chromium`.

Bun does all of it: it serves, bundles (with the React Compiler), type checks, lints,
formats and tests. Only the end to end tests add one tool, Playwright.

## Layout

- `src/`: the Tauri commands, which pass to `crates/engine`.
- `ui/src/api/`: what the screens may ask for. Only `tauri.ts` knows about Tauri.
- `ui/src/state/`: shared state (playback, likes, playlists, settings, navigation).
- `ui/src/ui/`: generic controls. `ui/src/components/`: track lists and cards.
- `ui/src/layout/`, `ui/src/pages/`, `ui/src/dialogs/`: the screens.
- `ui/src/styles/`: themes first (`tokens.css`), phones last (`narrow.css`).
- Texts: `locales/web/`.

## Services

SoundCloud needs the user's own access (Settings, Accounts): their application's ID and
secret, or a website client ID. Discord Rich Presence needs an application ID in
`MIXTAPE_DISCORD_APP_ID`, at build time or in the environment.

## Phones

`scripts/ci/mobile-app.yml` builds an APK and an unsigned IPA on GitHub: copy it to
`.github/workflows/mobile.yml`, then run "Mobile app" from the Actions tab to try a
build. Releases build them too (see "Publishing a version"). The APK installs
directly (allow installation from your browser or file manager); the IPA goes through
AltStore, SideStore or Sideloadly, which sign it with your Apple ID. For Android updates
that keep your data, set the secrets `ANDROID_KEYSTORE_BASE64`, `ANDROID_KEYSTORE_PASSWORD`
and `ANDROID_KEY_ALIAS`.

Playback goes on in the background through `crates/media-controls`: a foreground service
and a media session on Android, an audio session and "now playing" on iOS.

Limits on a phone:

- notifications only arrive while Mixtape is running: there is no server to push them;
- without yt-dlp, a YouTube Music track its web API refuses does not play;
- no profile switching, file picking (import, export, photo, backgrounds, local files),
  cloud backup or Discord.

## Not available yet

Spotify, signing in to YouTube Music (a session opened by the GPUI application is reused),
importing Spotify playlists, listening sessions, media keys, tray icon, global shortcuts,
Last.fm, updates. 

### Publishing a version

Set the version in `Cargo.toml` and `crates/app-tauri/tauri.conf.json`, run `cargo check` to
update `Cargo.lock`, commit, then push the tag `vX.Y.Z`. One release gets the computer
packages, the APK and the IPA, and the SideStore source is updated. Installed applications
announce it at their next launch. On iOS, add this source once in SideStore:
`https://github.com/iSweat-exe/mixtape/releases/download/mobile-source/sidestore.json`.
