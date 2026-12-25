# Code reduction audit (Rust)

> [!NOTE]
> Historical. This was written about the GPUI interface, removed in version 1.1.1: most of the files it names are gone. What it says about the crates below the interface may still apply.

Audit of 2026-12-03, at commit `58d437d`. Goal: **fewer lines, identical application**. Nothing was
changed in the source: this document only lists what can be shortened, removed or merged, how much it
saves, how risky it is and how to check it.

## 1. Verdict

The code base is **not rotten**. It is large because it does a lot (P2P sync, 3 streaming providers,
equalizer/crossfade/DSP, lyrics, installer, Discord/Last.fm/OS integration, 5 languages), not because of
dead code:

| Check | Result |
|---|---|
| `cargo check --workspace --all-targets` (Linux) | **0 warnings**: no private dead code the compiler can see |
| Commented-out code | 1 false positive (a comment about `.m3u`) |
| `TODO` / `FIXME` / `HACK` | 1 |
| `pub` items referenced nowhere else in the workspace | 5 |
| `pub` items referenced only by their own tests | 12 |
| Unused dependencies in `Cargo.toml` | 6 (see C8) |
| Tests | 8,789 lines (11 %): **not a reduction target** |
| Comments | 4,957 lines (6 %): normal, not a reduction target |

Size of the workspace: **79,146 lines** in `crates/` + `xtask/` (69,183 code, 5,006 blank, 4,957 comments),
plus **23,309 lines vendored** in `third_party/`. `crates/app` alone is 31,865 lines (40 %).

The real savings come from **four sources**, in this order:

1. a formatter setting that spreads every function signature over several lines (A);
2. vendored copies of upstream crates for a 6-line patch (B);
3. repeated GPUI builder idioms with no helper (C1);
4. a handful of boilerplate/duplicate spots (C2 to C8).

Estimated total for the "no behavior change" items (A + C): **about 6,000 lines (-7.5 %)**. With the vendored
code (B): **about 19,000 lines** removed from the repository. Items in section 4 need a product decision.

## 2. Method and limits

- Full `cargo check` after installing the CI system packages, then `cargo check -p mixtape-app` with the
  `#[allow(dead_code)]` of `demo.rs` removed (reverted afterwards) to let the compiler list what they hide.
- Scripts (not committed) for: `pub` items by word count across the whole workspace (separating production code
  from `#[cfg(test)]`/`tests/`), duplicate blocks (>= 6 normalized lines), function lengths, dependency usage.
- A copy of the tree was reformatted with `fn_params_layout = "Tall"` to measure A.
- The upstream `gpui-pre-*` 0.3.14 tarballs were downloaded from crates.io and diffed against `third_party/`.

**Not covered**, so anything touching it needs its own check: `cfg(windows)` code (installer `windows_impl`,
`desktop` Windows parts, `gpui-pre-windows`), the wasm target (`app-web`), and anything only visible at runtime.
A name-based search can miss an item used through a macro or a trait; every deletion below is to be confirmed
by the compiler and the test suite, not trusted blindly.

## 3. Findings that keep the application identical

Sorted by lines saved. "Risk" is the risk of changing behavior, not of a compile error.

| # | What | Lines | Risk |
|---|---|---|---|
| A | `rustfmt`: `fn_params_layout = "Vertical"` to default | about -4,500 | none |
| C1 | `h_flex()` / `v_flex()` helpers in `mixtape-ui` | about -800 to -1,000 | low |
| C2 | Manual `Debug` impls (53, 522 lines) behind a macro | about -300 | none |
| C3 | Three provider stub crates merged into one data-driven type | about -250 | low |
| C4 | `other_impl` duplicates `NoIntegration` (installer) | -48 | none |
| C5 | Dead fields and functions in `demo.rs` | about -80 | none |
| C6 | Items used only by tests / by nothing | about -60 | none |
| C7 | Hand-rolled helpers that exist already (atomic write, `now`, `hex`) | about -45 | very low |
| C8 | Unused dependencies | -6 `Cargo.toml` lines, faster builds | none |

### A. Formatter setting (about -4,500 lines, zero code change)

`rustfmt.toml` sets `fn_params_layout = "Vertical"`: **every** function with at least one parameter puts each
parameter on its own line, even `fn new(id: impl Into<ElementId>, value: f32) -> Self`. Reformatting a copy of
the tree with `"Tall"` (the rustfmt default) goes from 79,911 to 75,421 lines: **-4,490 lines (-5.6 %)**, with
no change to a single token of code.

- This is a style decision, not a bug. If the team likes Vertical, skip this and keep the rest.
- Do it as **one isolated commit** (`cargo fmt` only), so it does not hide the real changes in blame/diff.
- Check: `cargo clippy --workspace --all-targets`, `cargo test --workspace`. `clippy.toml` threshold
  `too-many-arguments = 6` is unaffected.

### C1. Layout helpers (about -800 to -1,000 lines)

`mixtape-ui` has no shortcut for the two most common GPUI chains, so every use costs three lines once
formatted (`div()`, `.flex()`, `.flex_col()`). Measured in `crates/app`, `crates/ui`, `crates/installer`:

| Pattern | Occurrences |
|---|---|
| `div().flex().flex_col()` | 262 |
| `div().flex().items_center()` | 145 |
| `.flex().flex_col()` (any receiver) | 301 |
| `.flex().items_center()` (any receiver) | 227 |
| `.flex_col().gap(...)` | 189 |
| `.border_1().border_color(...)` | 72 |

Add `v_flex()`, `h_flex()` (and optionally `h_center()`) to `mixtape-ui` (`foundation/` or `components/common/`),
then replace the chains mechanically. The same pass can introduce a `card()` helper for the repeated
`border_1` + `rounded` + `bg` block seen in `ytmusic.rs:650`, `spotify.rs:480`, `search.rs:787`,
`queue_page.rs:383`, `settings_page.rs:1209`.

- The helpers must produce the **same style set** (`flex`, `flex_col`, ...): style refinements commute here, so
  rendering is unchanged.
- Check: build, then screenshot every screen before/after (the workshop `--workshop` and a pixel diff are
  enough). Do it crate by crate, `ui` first.

### C2. `Debug` boilerplate (about -300 lines)

`[workspace.lints.rust] missing_debug_implementations = "warn"` forces a hand-written `Debug` on every GPUI
component that holds a closure: 53 impls, 522 lines. About 17 are the same 11-line shape in
`crates/ui/src/components/**` (`Button`, `Slider`, `VSlider`, `Switch`, `Surface`, `Dropdown`, `TrackRow`,
`PlayToggle`, `MenuItem`, ...), plus `installer/src/ui/widgets.rs`, `desktop/src/system/tray.rs`,
`theme/src/watch.rs`, `provider/src/lib.rs:136` (`AudioSource`, 24 lines).

A small `macro_rules! debug_struct!(Type { id, value })` generating
`f.debug_struct("Type").field("id", &self.id)...finish_non_exhaustive()` turns each into 1 to 3 lines.
**Keep as is** the impls that exist to hide secrets: `share/src/crypto/keys.rs` `Identity`, the `Credentials`
of the providers.

### C3. Provider stubs (about -250 lines)

`provider-applemusic` (160 lines), `provider-deezer` (159), `provider-tidal` (158) are the same file with
different constants: same `Provider` impl returning `Error::Unsupported`, same three tests, same `Credentials`
enum shape. `diff` of two of them shows only names, URLs and auth-mode labels. They exist for
`docs/providers-futurs.md` and the "coming soon" card (`app/src/shell/screens/planned.rs`).

Replace them with one `PlannedProvider { id, auth_modes, api_base }` plus three `const` descriptors in
`mixtape-provider` (or keep one `provider-planned` crate). The Accounts page output (names, auth modes,
`Maturity::Planned`) stays the same. This also removes 3 crates from the workspace, the layer table in
`xtask/src/main.rs`, `docs/crates.md`, and the `applemusic`/`deezer`/`tidal` features of `crates/app`
(`providers.rs` loses its two `#[allow(unused_mut, vec_init_then_push)]`).
Risk is low but not nil: it changes the crate layout the docs promise, so it is a small design decision.

### C4. Duplicate no-op integration (-48 lines)

`installer/src/engine/system.rs:267-314` (`other_impl::SystemIntegration`) is a byte-for-byte copy of
`NoIntegration` (lines 46-85): every method returns `Ok(())`/`None`. Replace the module with
`#[cfg(not(windows))] pub use NoIntegration as SystemIntegration;`.

### C5. Dead fields in `demo.rs` (about -80 lines)

The four `#[allow(dead_code)]` hide fields the compiler reports as never read (confirmed by removing them):

- `DemoPlaylist`: `status`, `card_meta`, `minutes`, `online`, `description` (and the matching data in
  `playlists()` and `details()`);
- `DemoTrack`: `added_by`, `when`;
- `DemoPeer`: `link`, so the whole `PeerLink` enum (`demo.rs:66`) and the `DemoPeer` wrapper can go
  (`friends()`/`peer()` only use `.peer`);
- `PlaylistTrack`: `provider`, `duration_ms`, `added_by`, `state`.

Delete the fields, the `allow`s and their sample data. `demo::peers()`, `lyrics()` are only used inside
`demo.rs`; they can become private/inlined.

### C6. Items used only by tests, or by nothing (about -60 lines)

Referenced nowhere in production code:

| Item | Where | Note |
|---|---|---|
| `APP_NAME`, `URL_SCHEME` | `core/src/layout.rs:10,16` | no reference at all |
| `FAST`, `SLOW` | `motion/src/widgets.rs:18,22` | no reference at all (`BASE`, `SOFT` are used) |
| `Platform::in_memory` | `platform/src/lib.rs:56` | no reference at all |
| `EqPreset::from_id` | `audio/src/dsp.rs:107` | tests only |
| `latency_frames`, `stretch_speed` | `audio/src/dsp.rs:456,757` | tests only |
| `resume_file` | `core/src/layout.rs:84` | tests only |
| `pre_number`, `is_newer` | `core/src/version.rs:170,230` | tests only |
| `embedded_sources` | `i18n/src/lib.rs:36` | tests only |
| `join_listening_link` | `p2p/src/listening/session.rs:339` | tests only |
| `is_success` | `platform/src/http.rs:130` | tests only |
| `debug_browse` | `provider-ytmusic/src/lib.rs:259` | tests only |
| `local_only` | `share/src/config.rs:126` | tests only |
| `adopt_user_key` | `share/src/crypto/keys.rs:182` | tests only |

For "tests only": either delete the function and its test, or move it under `#[cfg(test)]`. Keep `FAST`/`SLOW`
if the duration scale is meant to stay complete (decision of taste: 4 lines).

### C7. Re-implemented helpers (about -45 lines, plus fewer subtle differences)

- **Write to a temp file then rename**: `mixtape_core::atomic_write` (`core/src/lib.rs:19`) exists, yet the same
  write-tmp-then-rename is repeated in `userdata/src/artwork.rs:187-191` and `:411-414`,
  `app/src/shell/integrations/import_page.rs:92-98`, `lyrics/src/net/cache.rs:99-103`, and similar shapes in
  `desktop/src/update.rs:147`, `provider-ytmusic/src/ytdlp.rs:150`. Reuse it. (Temp file extensions differ
  today: `.part`, `.json.tmp`, `.tmp`; only the transient name changes.)
- **Unix time in seconds**: `lyrics/src/net/cache.rs:34`, `app/src/shell/integrations/discord.rs:29`,
  `app/src/shell/player/listening.rs:65` are three identical `SystemTime...duration_since(UNIX_EPOCH)` helpers;
  `mixtape_core::now_ms() / 1000` already exists. 23 places use `SystemTime::now()`/`UNIX_EPOCH` in total.
- **Hex encoding**: `desktop/src/update.rs:151` and `installer/src/bin/pack.rs:58` re-implement
  `mixtape_share::crypto::codec::hex` (`data_encoding`); `provider-ytmusic/src/ytdlp.rs:144` inlines the same
  `format!("{b:02x}")` collect for its SHA-256 check.

### C8. Unused dependencies

Declared but never named in the crate sources:

- `mixtape-core` in `provider-spotify`, `provider-soundcloud`, `provider-applemusic`, `provider-deezer`,
  `provider-tidal` (they go through `mixtape-provider`'s re-exports);
- `js-sys` in `crates/audio` (wasm-only dependency: remove, then `cargo check -p mixtape-audio --target
  wasm32-unknown-unknown`; it may still be needed for its feature unification);
- `getrandom_02` / `getrandom_04` in `crates/share` are **intentional** (wasm feature switches): keep.

`cargo machete` / `cargo udeps` in CI would keep this clean.

## 4. Needs a decision (no code is wrong, but it costs lines)

| # | What | Lines | Note |
|---|---|---|---|
| B | `third_party/gpui-pre-windows` vendored for a 6-line patch | -13,449 | not "own" code |
| B' | `third_party/gpui-pre-web` + `gpui-pre-platform` vendored for a one-word change | -9,860 | needed for wasm |
| D | Component workshop (`--workshop`) shipped in the release binary | 1,710 | dev tool |
| E | `crates/app-web`: wasm spike, fake data, not built in CI | 226 | spike |
| F | Installer re-implements UI widgets, palette and glow | about 675 | intentional |

### B. Vendored `gpui-pre-windows` (13,449 lines for 6 lines)

`diff` against the published 0.3.14 crate: the only change is in `src/platform.rs` (about line 468), 6 lines
that skip a window handle that is already destroyed (`IsWindow(...)` check, comment "Mixtape"). It only avoids an
"Invalid window handle" log line on every vsync.

Options: propose the patch upstream and drop `[patch.crates-io] gpui-pre-windows` once released; or point
`[patch]` at a tiny git fork. Either deletes 13.4k lines from this repository. The application keeps working;
the only visible difference is the log noise already mentioned (Windows only, **not verifiable from Linux**).

### B'. Vendored `gpui-pre-web` and `gpui-pre-platform`

The only change in both is `default = ["multithreaded"]` to `default = []` in `Cargo.toml` (so wasm builds on
stable Rust). Cargo unifies default features across dependents, so a plain dependency override cannot do it.
Same two options as B (fork by git, or upstream change). If the wasm prototype is dropped (E), these 9.9k lines
can go with it, with `[patch]` entries and the CI "wasm target" job.

### D. Workshop in the release binary (1,710 lines)

`crates/app/src/dev/` (`workshop.rs` 646, `workshop_gallery.rs` 1,064) is a component gallery opened with
`mixtape --workshop` (`app-desktop/src/main.rs:41`). It is compiled into every release build. Options:
put it behind a cargo feature (`workshop`, on in CI/dev, off in release: smaller binary, same lines), or delete
it. Deleting changes one hidden CLI flag, nothing else. `demo.rs` is **not** workshop-only: `AppShell` uses
`demo::tracks()` and `demo::friends()`, so only the dead parts of it go (C5).

### E. `crates/app-web` (226 lines)

Its README says "Spike, not a product", shows fake data, is not in the CI wasm job list, and "the application
itself does not yet compile to wasm". Keeping it costs the crate, `third_party/gpui-pre-web` and
`-platform` (B'), the `wasm_js` rustflags in `xtask`, and the wasm branches in `audio`, `platform`, `share`.
That whole web branch is the largest piece of speculative code; whether to keep it is a roadmap question.

### F. Installer parallel UI (about 675 lines)

`installer/src/ui/{widgets,palette,glow}.rs` (456 + 120 + 99) duplicate `Button`, `logo`, `badge`,
`focus_ring`, the amber glow image (`mixtape-ui` `render/glow.rs`) and the color tokens. The installer
deliberately does not depend on `mixtape-ui` (see its `Cargo.toml` comment and `palette.rs` header), most likely
for binary size and build independence. I would **not** touch this without checking those reasons and without a
screenshot comparison of every installer screen.

## 5. What looks redundant but should stay

- `#![allow(clippy::too_many_lines)]` in `app/src/lib.rs`: 67 functions exceed 100 lines (19 exceed 200,
  e.g. `playlist_edit_page` about 490, `onboarding` about 480, `listen_page` about 470) because GPUI views are
  declarative. Splitting them would not reduce lines, only move them.
- `#[allow(unused_mut, clippy::vec_init_then_push)]` in `app/src/providers.rs`: needed when none of the three
  provider features is enabled (goes away with C3).
- `getrandom_*` wasm dependencies in `share`; `Debug` impls that redact secrets (C2).
- Tests (8,789 lines) and doc comments.

## 6. Proposed order

Each step is independent and ends green (`cargo clippy --workspace --all-targets`, `cargo test --workspace`,
`cargo run -p xtask -- check-layers`, `cargo run -p xtask -- check-english`).

1. **C4, C5, C6, C7, C8**: small, compiler-checked, about -230 lines. One commit each.
2. **C2** (macro) then **C3** (stubs).
3. **C1** helpers in `mixtape-ui`, then replace in `ui`, `installer`, `app` (one commit per crate, with
   before/after screenshots).
4. **A** last, as a pure `cargo fmt` commit (so the earlier diffs stay readable).
5. Section 4 once decided (B first: biggest and the least risky for users).

Expected result for steps 1-4: about **73,000 lines** instead of 79,146, with the same binary behavior.
Note that `crates/app` stays the largest crate (about 27,000 lines): its size is features, not waste.
