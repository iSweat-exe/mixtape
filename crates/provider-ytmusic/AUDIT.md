# YTMUSIC-AUDIT.md

Audit of the `mixtape` crate (YouTube Music provider): rate limits, age-gate, `yt-dlp` installation, bugs.

---

## Follow-up (2026-12-02)

Review of the audit against the code:

- **Applied**: `visitorData` guaranteed before `stream()` (`YtMusic::ensure_visitor`); application clients remembered (`stream::ClientHealth`): the one that last succeeded goes first, a client whose URL is refused goes last for 3 min. `direct_url_works` is still called for each track (the URL is specific to the track): the "per client" cache described below would have removed this test, so it was not retained as is.
- **Fixed outside the audit**: "adults only" messages with a long run of spaces.
- **Not retained**: P3 "lost reason" (already kept in `Unplayable::Refused`), P3 `Cookies::get` (a cookie value does not contain `;`), P3 debounce (already present in `shell/search.rs`).
- **Still to decide**: P2 downloading `yt-dlp` (product choice: the code wants it "never embedded"); P2 `library()` on `logged_in() == None` (an empty library is currently intentionally valid).

---

## Context

The crate follows the same architecture as `ytm-rs`: navigation via the internal InnerTube web API (`WEB_REMIX`), streams via application clients (`VISIONOS`, `ANDROID_VR`, `IOS`), then a `yt-dlp` fallback. The architecture is sound. The problems described (rate limits, age-gate, `yt-dlp` installation) come from precise, localized causes, listed below by priority.

---

## P1: Rate limits: `direct_url_works` cache

### Problem

`stream.rs::open()` calls `direct_url_works()` **before each playback**, and for **each client** in the `CLIENTS` list (up to 3). On a playlist of 50 preloaded tracks, this can generate 150 to 300 googlevideo requests in a burst, exactly the pattern YouTube identifies as a bot.

```rust
// stream.rs
Ok(Ok(format)) if direct_url_works(&format.url, client.user_agent) => { ... }
```

### Fix

Add a per-client cache in `YtMusic`:

```rust
// lib.rs, struct YtMusic
client_ok: Mutex<HashMap<&'static str, Instant>>,
```

In `stream::open()`, only test `direct_url_works` if the client is not recently marked OK (< 5 min). If a client succeeded 2 minutes ago, use it directly without testing.

Pass the cache to `stream::open()` as a parameter (or expose a `stream::open_with_cache` function).

### Expected impact

A reduction by a factor of 3 to 6 of googlevideo traffic. This is the number 1 cause of the observed rate limits.

---

## P1: Rate limits: `visitorData` missing at startup

### Problem

`lib.rs::stream()` does pass `self.visitor` to `stream::open()`, but `self.visitor` is only filled after the **first `music_call`** (in `YtMusic::call`). If the user starts playback before any navigation (direct link, "Listen again" at startup), `visitor` is `None` and the 3 `player` requests go out **anonymously without a visitor** → immediate rate limit.

```rust
// lib.rs
pub fn stream(&self, video_id: &str) -> Result<AudioSource> {
    let visitor = self.visitor.lock()...clone();  // may be None
    stream::open(&self.endpoints, video_id, visitor.as_deref(), self.cookies.as_ref())
}
```

### Fix

Guarantee a `visitorData` before any `stream()`. At startup (or at the first `stream` if `visitor` is empty), call a light `browse`:

```rust
if self.visitor.lock()...is_none() {
    let _ = self.call("browse", json!({ "browseId": "FEmusic_home" }));
}
```

`ytm-rs` does exactly this: visitor obtained at startup, not at the first navigation.

### Expected impact

Eliminates playback failures at startup and rate limits on the first tracks.

---

## P2: `yt-dlp`: missing automatic download

### Problem

`stream.rs` has `yt_dlp_available()` and the fallback in `open()`, but **no code downloads `yt-dlp`**. `command()` does `Command::new("yt-dlp")`, so it depends on the system PATH. If the user has not installed it, the age-gate fallback is unusable.

### Fix

1. **Download into the app's data folder** (`data/bin/`), not into the system PATH (no root, no system installation):
   - Windows: `yt-dlp.exe`
   - macOS: `yt-dlp_macos`
   - Linux: `yt-dlp_linux`
   - From `https://github.com/yt-dlp/yt-dlp/releases/latest/download/<binary>`
   - Verify the SHA256 published in `SHA2-256SUMS`.
   - `chmod +x` on Unix.

2. **UI prompt with confirmation** before downloading: *"This track requires yt-dlp (~15 MB). Download?"*: never a silent download.

3. **Change `command()`** to look first in the local folder:

```rust
fn command() -> Command {
    let local = data_dir().join("bin").join(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" });
    let exe = if local.exists() { local } else { PathBuf::from("yt-dlp") };
    Command::new(exe)
}
```

4. **"Update yt-dlp" button** in the settings (yt-dlp breaks regularly when YouTube changes).

### Expected impact

The age-gate fallback becomes really usable. This is the exact pattern of `ytm-rs`.

---

## P2: `library()`: silently expired session

### Problem

`lib.rs::library()`:

```rust
if api::logged_in(&page) == Some(false) {
    return Err(Error::NotAuthenticated);
}
```

If YouTube does not return `serviceTrackingParams` (this can happen), `logged_in` returns `None` and we continue with an empty library instead of reporting the error. The user sees an empty library without understanding why.

### Fix

```rust
match api::logged_in(&page) {
    Some(false) => return Err(Error::NotAuthenticated),
    None => return Err(Error::Network(
        "YouTube Music response without session indicator".into()
    )),
    Some(true) => {}
}
```

### Expected impact

Explicit error message instead of a misleading empty library.

---

## P3: Age-gate: distinguishing `AGE_VERIFY` / `LOGIN_REQUIRED`

### Problem

`pick_format` captures `playabilityStatus.status` and `reason`, and the `yt-dlp` fallback handles both cases via stderr. But **the `reason` from the native player is lost**: if `VISIONOS` returns `AGE_VERIFY` and `yt-dlp` is not installed, the final message is generic.

### Fix

In `pick_format`, also capture `playabilityStatus.reason` and propagate it in `Unplayable::Refused`. Distinguish:

- `AGE_VERIFY` / reason contains `"inappropriate for some users"` → adult account required.
- `LOGIN_REQUIRED` / reason contains `"confirm you're not a bot"` → a simple login is enough.

Use this distinction for more precise error messages in `open()`.

### Expected impact

More actionable error messages. Non-blocking.

---

## P3: `Cookies::get`: fragile parsing

### Problem

```rust
fn get(&self, name: &str) -> Option<&str> {
    self.0.split(';').find_map(|kv| {
        let (k, v) = kv.trim().split_once('=')?;
        (k == name).then_some(v)
    })
}
```

Google cookies sometimes contain `;` in their values (`__Secure-3PSIDTS` in particular). `split(';')` cuts them wrongly in that case.

### Fix

Use a real cookie header parser, or at least document the limitation. Non-blocking in practice (rare), but worth noting.

---

## P3: `search_all`: two `search` calls

### Problem

```rust
pub fn search_all(&self, query: &str) -> Result<SearchResults> {
    let songs = self.search_songs(query)?;                    // call 1 (filtered)
    let (albums, artists) = match self.call("search", ...) {  // call 2 (unfiltered)
```

Two `search` requests per full search. Not dramatic (search is more tolerant than player), but if the UI calls `search_all` on every keystroke (autocomplete) without debounce, the quota explodes.

### Fix

Check on the UI side that there is a debounce (≥ 300 ms) on the autocomplete. Optional: merge both calls into a single unfiltered `search` and parse the three types from the same response.

### Expected impact

Reduced search quota. Non-blocking if the debounce is present.

---

## Strengths to keep

- **`SAPISIDHASH`**: correct implementation (`sha1(ts + " " + sapisid + " " + origin)`), valid format.
- **`direct_url_works` with `Range: 1500000-`**: excellent idea (detects anti-bot throttling beyond the first MB), identical to `yt-dlp`. **Keep it, but cache the result** (see P1).
- **Hardcoded search filters** (`FILTER_SONGS`, `FILTER_ARTISTS`): correct, these are the site's official params.
- **Error messages in French, contextualized**: very good for UX.
- **`CookieFile` with `Drop`**: clean removal of the temporary Netscape file.
- **`output_within` with deadline**: a blocked `yt-dlp` does not freeze playback.

---

## Summary by priority

| Priority | Task | File(s) | Impact |
| :--- | :--- | :--- | :--- |
| **P1** | Per-client `direct_url_works` cache (5 min) | `stream.rs`, `lib.rs` | Rate limits ÷ 3–6 |
| **P1** | `visitorData` guaranteed before `stream()` | `lib.rs` | Startup failures eliminated |
| **P2** | `yt-dlp` download + prompt + checksum | `stream.rs`, UI | Age-gate fallback usable |
| **P2** | `library()`: handle `logged_in() == None` | `lib.rs` | Explicit error instead of empty library |
| **P3** | Distinguish `AGE_VERIFY` / `LOGIN_REQUIRED` | `stream.rs` | More precise messages |
| **P3** | Robust cookie parsing | `api.rs` | Robustness (rare) |
| **P3** | Autocomplete debounce | UI | Search quota preserved |

**With P1 alone, rate limits should drop drastically. P1 + P2 make the crate fully functional for users without a pre-installed `yt-dlp`.**
