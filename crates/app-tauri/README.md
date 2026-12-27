# Mixtape, Tauri interface

The application released as Mixtape: an interface in React, for desktop, Android and iOS.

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
- `icons/`: the application icons, made from `assets/brand` (see the `mixtape-brand` skill).
- `ui/src/styles/`: themes first (`tokens.css`), phones last (`narrow.css`).
- Texts: `ui/src/i18n/`, inside the interface so the development server rereads them.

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
- yt-dlp cannot run: a YouTube track without a direct address is read by yt-dlp's own scripts
  in a hidden web view (`ScriptPage`), and starts a few seconds later;
- no profile switching, file picking (import, export, photo, backgrounds, local files),
  cloud backup or Discord.

## Pairing a phone

On a computer, Settings, Profile, "Add a device" shows a QR code; the phone scans it (or
takes its text, pasted). The two connect directly and encrypted, the person accepts on the
computer after comparing the number both show, and the phone receives the profile (settings,
likes, history, photo), the shared playlists and the sharing identity. Streaming accounts
and keys stay on each device. The code works once, for five minutes. The protocol is in
`crates/p2p/src/pairing.rs`.

Pairing also gives the phone the address of the computer. From then on, each device keeps the
profile of the other alike: `crates/p2p/src/network/own_devices.rs` for the exchange,
`crates/share/src/personal.rs` for the merge, `crates/engine/src/desk/own.rs` for what is
sent. The application starts an exchange every minute, and three seconds after a change. A
new setting stays on its device until it is added to `is_shared`, in the last of these files.

## Computers and phones

Only computers play Spotify itself (librespot does not build for phones, which keep the
library and play the titles through another service), and only they have media keys, the
tray icon, the mini player, global shortcuts and updates that install themselves. A release
built with `MIXTAPE_UPDATE_FEED` downloads and installs its updates; other builds only say
that one is out.

### Publishing a version

Set the version in `Cargo.toml` and `crates/app-tauri/tauri.conf.json`, run `cargo check` to
update `Cargo.lock`, commit, then push the tag `vX.Y.Z`. One release gets the computer
packages (NSIS, DMG, AppImage, deb), the APK and the IPA, and the SideStore source is
updated. The executable is named `mixtape` there, as in the versions before
1.1.0, so that their update replaces them. Installed applications announce it at their next launch. On iOS, add this source once in SideStore:
`https://github.com/iSweat-exe/mixtape/releases/download/mobile-source/sidestore.json`.

### Signing the updates

From 1.1.2 on, an application only believes an update feed signed with the key whose public
half is `crates/desktop/update.pub`. GitHub never has the secret half, so that somebody who
takes over the repository or its Actions still cannot send an update to those who already have
Mixtape.

Once, before the first release (the workflow refuses a tag while `update.pub` is empty):

```sh
cargo run -p xtask -- update-key ../mixtape-update.key   # outside of the repository
git add crates/desktop/update.pub
```

Keep a copy of that file somewhere safe: without it, the applications already installed cannot
be updated any more, and their users have to download the next version by hand.

After each release, on your computer, once its packages are online:

```sh
gh release download updates --pattern update.json --clobber
# Read it: the version, the addresses and the SHA-256 must be those of the packages.
cargo run -p xtask -- sign-feed --key ../mixtape-update.key --feed update.json --out update.signed.json
gh release upload updates update.signed.json --clobber
```

Until then, installed applications keep to the version they have. Those up to 1.1.1 read
`update.json`, which the workflow publishes by itself.
