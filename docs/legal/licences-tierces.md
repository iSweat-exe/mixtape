# Dependency licenses (inventory for legal review)

Generated from `cargo metadata` on 28 November 2026. This inventory prepares the review; it does not replace it.

1133 third-party crates, all platforms combined.

## Breakdown

| License | Crates |
| --- | --- |
| MIT OR Apache-2.0 | 492 |
| MIT | 277 |
| Apache-2.0 OR MIT | 90 |
| MIT/Apache-2.0 | 47 |
| Apache-2.0 | 45 |
| Zlib OR Apache-2.0 OR MIT | 31 |
| MPL-2.0 | 23 |
| Unicode-3.0 | 22 |
| Unlicense OR MIT | 11 |
| BSD-3-Clause | 11 |
| Apache-2.0/MIT | 10 |
| MIT OR Apache-2.0 OR Zlib | 7 |
| Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | 7 |
| BSD-2-Clause | 5 |
| ISC | 5 |
| Unlicense | 3 |
| Zlib | 3 |
| Apache-2.0 OR ISC OR MIT | 3 |
| CC0-1.0 OR MIT-0 OR Apache-2.0 | 2 |
| MIT / Apache-2.0 | 2 |
| MPL-2.0+ | 2 |
| MIT OR Zlib OR Apache-2.0 | 2 |
| BSD-3-Clause OR Apache-2.0 | 2 |
| CC0-1.0 | 2 |
| BSD-3-Clause OR MIT OR Apache-2.0 | 2 |
| MIT OR Apache-2.0 OR LGPL-2.1-or-later | 2 |
| Unlicense/MIT | 2 |
| (MIT OR Apache-2.0) AND Unicode-3.0 | 2 |
| CDLA-Permissive-2.0 | 2 |
| BSD-2-Clause OR Apache-2.0 OR MIT | 2 |
| 0BSD OR MIT OR Apache-2.0 | 1 |
| 0BSD OR Apache-2.0 | 1 |
| CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception | 1 |
| Apache-2.0 AND MIT | 1 |
| (Apache-2.0 OR MIT) AND BSD-3-Clause | 1 |
| MIT OR Apache-2.0 OR BSD-1-Clause | 1 |
| Apache-2.0 / MIT | 1 |
| CC0-1.0 OR Apache-2.0 | 1 |
| (MIT OR Apache-2.0) AND NCSA | 1 |
| BSD-2-Clause OR MIT OR Apache-2.0 | 1 |
| LGPL-3.0-or-later OR MPL-2.0 | 1 |
| Apache-2.0 AND ISC | 1 |
| Apache-2.0 OR BSL-1.0 | 1 |
| Apache-2.0 OR GPL-2.0-only | 1 |
| Apache-2.0 WITH LLVM-exception | 1 |
| Zlib OR MIT OR Apache-2.0 | 1 |
| BSL-1.0 | 1 |

## To look at closely

Reciprocal licenses (GPL, LGPL, MPL, etc.) or undeclared:

| Crate | Version | License |
| --- | --- | --- |
| cbindgen | 0.28.0 | MPL-2.0 |
| cssparser | 0.38.0 | MPL-2.0 |
| cssparser-macros | 0.7.1 | MPL-2.0 |
| dtoa-short | 0.3.5 | MPL-2.0 |
| dwrote | 0.11.5 | MPL-2.0 |
| imbl | 7.0.2 | MPL-2.0+ |
| imbl-sized-chunks | 0.2.0 | MPL-2.0+ |
| option-ext | 0.2.0 | MPL-2.0 |
| priority-queue | 2.7.0 | LGPL-3.0-or-later OR MPL-2.0 |
| r-efi | 5.3.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later |
| r-efi | 6.0.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later |
| selectors | 0.41.0 | MPL-2.0 |
| self_cell | 1.3.0 | Apache-2.0 OR GPL-2.0-only |
| symphonia | 0.6.1 | MPL-2.0 |
| symphonia-bundle-flac | 0.6.1 | MPL-2.0 |
| symphonia-bundle-mp3 | 0.6.1 | MPL-2.0 |
| symphonia-codec-aac | 0.6.1 | MPL-2.0 |
| symphonia-codec-adpcm | 0.6.1 | MPL-2.0 |
| symphonia-codec-alac | 0.6.1 | MPL-2.0 |
| symphonia-codec-pcm | 0.6.1 | MPL-2.0 |
| symphonia-codec-vorbis | 0.6.1 | MPL-2.0 |
| symphonia-common | 0.6.1 | MPL-2.0 |
| symphonia-core | 0.6.1 | MPL-2.0 |
| symphonia-format-caf | 0.6.1 | MPL-2.0 |
| symphonia-format-isomp4 | 0.6.1 | MPL-2.0 |
| symphonia-format-mkv | 0.6.1 | MPL-2.0 |
| symphonia-format-ogg | 0.6.1 | MPL-2.0 |
| symphonia-format-riff | 0.6.1 | MPL-2.0 |
| symphonia-metadata | 0.6.1 | MPL-2.0 |

## Review points (milestone 11, to be done by a qualified person)

- [ ] License of the project itself (none is declared in `Cargo.toml`).
- [ ] Compatibility of the licenses above with the chosen license and binary distribution.
- [ ] Terms of service of Spotify (librespot), YouTube (stream extraction) and SoundCloud (web `client_id`).
- [ ] DMCA takedown risk for librespot and YouTube extraction.
- [ ] Inter and JetBrains Mono fonts (OFL): license files shipped with the packages.
- [ ] Notices to display in the app and in the packages.

## Lyrics data (outside the crates)

Added on 2 December 2026 (`crates/lyrics/`). New dependencies: `roxmltree` (MIT OR Apache-2.0), `serde_yaml_ng` (MIT).

| Source | Data | Terms adopted |
| --- | --- | --- |
| LRCLIB (`lrclib.net`) | Lyrics, LRC, Lyricsfile YAML | Open service, no key; no attribution condition announced in its documentation (server code under MIT). Client identified by its `User-Agent`, limits respected (`Retry-After`). |
| Unison (`unison.betterlyrics.org`) | Community lyrics, word-by-word TTML | "Unison Community License 1.0": use permitted to open-source projects (public, OSI license) whose Unison lyrics remain free for everyone; **mandatory attribution** "Lyrics from Unison · submitted by …", both parties linked, before 7 February 2027 (displayed under the lyrics); no sale or paid access; removal on request by rights holders (`unison-takedown@boidu.dev`). |

- [ ] Confirm that the project (GPL-3.0, public source) falls within the uses permitted by Unison's data license.
- [ ] Rights to the texts themselves: they belong to the authors and publishers; Mixtape only stores them in a local cache (30 days) and does not redistribute them.

## Scripts embedded in the application (outside the crates)

Added on 25 December 2026 (`crates/provider-ytmusic/js/`).

| Source | Data | License |
| --- | --- | --- |
| [yt-dlp/ejs](https://github.com/yt-dlp/ejs) 0.9.0 | `yt.solver.core.min.js`, `yt.solver.lib.min.js` | Unlicense |
| astring 1.9.0 (inside `yt.solver.lib.min.js`) | JavaScript code generator | MIT (notice kept in the file) |
| meriyah (inside `yt.solver.lib.min.js`) | JavaScript parser | ISC (notice kept in the file) |
