# Providers to add: candidates, and official or unofficial connection

Status as of 2026-12-02. Today: Spotify (librespot + Web API), YouTube Music
(internal web API, `yt-dlp` as fallback), SoundCloud (official API *or* `client_id`
from the web, flagged "unofficial" in the settings). See section 2 of
`docs/architecture.md`.

> Points marked **(to verify)** come from my knowledge of the services, not from
> testing: API terms, quotas and terms of service change. To check before coding.

## Code status: Deezer search is in place, Apple Music and Tidal are planned

Deezer (`crates/provider-deezer`) searches the public API without an account. Its
streams are not read: its tracks play through the fallback.

Stubs in place (2026-12-02), **with no communication with the services**:

| Service | Crate | Official connection | Unofficial connection |
| --- | --- | --- | --- |
| Apple Music | `crates/provider-applemusic` | Developer token signed with its own MusicKit key (`DeveloperToken`) | none planned |
| Tidal | `crates/provider-tidal` | Client ID, OAuth PKCE (`OAuthPkce`) | Device code (`DeviceCode`) |

What already exists:

- `ProviderId::{AppleMusic, Deezer, Tidal}` (`crates/core`), with `PLANNED` and
  `is_planned()`: the code knows them, their tracks can travel in a shared
  playlist and go through the **fallback** to a playable service.
- `AuthKind`, `AuthMode` and `Maturity` in `mixtape-provider`, and
  `Provider::auth_modes()` / `Provider::maturity()`.
- One crate per service (credential types without secrets in logs,
  capabilities, trait entry points that answer "not available yet"),
  behind a feature of the `app` crate (`applemusic`, `deezer`, `tidal`).
- `crates/app/src/providers.rs` (`planned()`), and the "Coming soon" card of
  Settings › Accounts, which shows the login modes, with the unofficial flag.
- Icons and display names.

To finish a service: write search, metadata and streams in its crate, set
`maturity()` to `Ready`, add its case to `provider_usable`
(`shell/integrations/ytmusic.rs`) and to `load_current` (`shell/player/playback.rs`), replace its
line in the "Coming soon" card with a real login card, and store secrets in the
system vault (`keyring`).

**Apple Music: hard point.** The stream is protected (DRM) and only read by
Apple's kits. Without a legal way to play for a Rust player, this provider
would stay limited to search, metadata and playlists.

## Spotify: two paths, already in place

Settings › Accounts › Spotify offers the choice, like SoundCloud:

- **Official**: the user's Spotify application (Client ID, PKCE) for the Web API (playlists, liked tracks), then librespot for playback.
- **Unofficial**: librespot alone, **without a Client ID**. Playback with a Premium account, public track metadata; no playlists or liked tracks. It relies on the client ID of another software and may stop working.

Option not retained for now: a web session (`sp_dc` cookie) would give the library to a free account without a Client ID, but requires secrets that Spotify rotates; to study if there is demand.

## Principle: two connection paths per provider

Like SoundCloud, each provider can offer:

| Path | When | What is shown |
| --- | --- | --- |
| **Official** | Documented public API: key provided by the user, OAuth (PKCE or device code), self-hosted server | Nothing special |
| **Unofficial** | The service's web or mobile interface: webview cookies (like YouTube Music), the site's `client_id`, reading the public page | Banner "unofficial: may stop working, service terms" in Settings › Accounts |

Rule: **the official path is always the default option when it exists**; the
unofficial one is an explicit choice by the user. No secret embedded in the
binary (an open source app cannot hide one).

### Adding a service

`AuthKind` / `AuthMode` already exist in `mixtape-provider` (see above). For each new
service: a variant of `ProviderId` (`crates/core/src/track.rs`, including `ALL` and
`SERVICES`), a crate `crates/provider-<name>` behind a feature of the `app` crate, an
icon in `assets/icons/` and in `crates/ui/src/foundation/icons.rs`, the name in
`shell/chrome/player_bar.rs`, the i18n strings, and a card on the Accounts page. Secrets
go in the system vault (`keyring`), never in `settings.toml`.

## Candidates, by order of interest

| # | Service | Why | Official path | Unofficial path | Risk | Effort |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | **Subsonic / Navidrome / Jellyfin** (personal server) | Your own library, remotely, without a subscription. The app's technical audience. | Open Subsonic API (token + salt); Jellyfin API (API key or login) | — | None | Low |
| 2 | **Audius** | Open and free catalog, full streams, no account needed to listen | Audius public API **(to verify: key/app name)** | — | Low | Low |
| 3 | **Jamendo** | Free-licensed music, full MP3 streams, legal | API v3 with a free `client_id` **(to verify: non-commercial use)** | — | Low | Low |
| 4 | **Bandcamp** | Many independent artists; free listening, purchases retrievable | No public playback API **(to verify)** | Reading the public page (JSON embedded in the page), `identity` cookie for the purchased collection | Medium (page changes) | Medium |
| 5 | **Deezer** | Large catalog, different from Spotify | Public API: metadata and 30 s previews only **(to verify: registration of new apps)** | Web session (cookie) for full streams: grey area, encrypted streams | **High** for full streams | High |
| 6 | **Tidal** | Lossless quality, audiophile audience | Tidal developer API for catalog and playlists **(to verify: playback)** | Connection by device code with another software's ID (like librespot) | High (terms) | High |
| 7 | **Radio Browser** (web radios) | Free, open, thousands of live streams; no "duration": special case | Open community API | — | None | Low |
| 8 | **Podcast Index / RSS** | Streams are direct MP3s; same engine | Podcast Index API (free key) | — | None | Medium ("episode" model ≠ "track") |
| 9 | **Qobuz** | Lossless, file purchases | No public playback API **(to verify)** | Credentials extracted from the web player, used by third-party tools | **High** | High |
| 10 | **Apple Music** | Very large catalog | MusicKit (paid developer account, DRM playback in their kits) | — | High, and playback out of reach for a Rust player | Very high |

### My work order

1. **Subsonic/Navidrome/Jellyfin**: zero legal risk, high value, and it forces
   a clean implementation of `AuthKind::ServerLogin` (server address + account).
2. **Audius** and **Jamendo**: two legal and free sources, useful so that the
   app can be used *without any subscription*. They validate `AuthKind::None` /
   `ApiKey`.
3. **Bandcamp**: first real "unofficial" case to exercise the banner and the
   path choice, with little risk.
4. **Deezer**, **Tidal**, **Qobuz**: only if there is demand, and official path
   first; the unofficial path there touches protected streams.
   Legal decision to make (same logic as `docs/legal/licences-tierces.md`).

### Common points of attention

- **Fallback between services** (`crates/provider/src/matching.rs`): a new service
  without searchable ISRC (`isrc_search: false`) falls back to matching by
  title, artist and duration. Plan test sets for each service.
- **Shared listening**: a guest must be able to play the host's track with *their*
  account. A service with no equivalent for the guest goes through the fallback; the
  more services there are, the more this fallback matters.
- **Import** (`crates/provider/src/import.rs`): each service that exposes playlists
  should be able to serve as an import source, not only Spotify.
