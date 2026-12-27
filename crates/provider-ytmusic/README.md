# YouTube Music provider

What asks for a stream, in order: the application clients of `clients.json` (`src/stream.rs`),
the television client read by yt-dlp's scripts where a JavaScript engine is available
(`src/solver.rs`), then `yt-dlp` on computers.

## When YouTube stops serving a client

The `Extractors` workflow finds out every week. To repair the installed applications without
a new version:

1. In `clients.json`, change the clients and raise `serial` (the date and a number:
   `2026122500`). An application ignores a list whose serial is not above its own.
2. Check it: `cargo test -p mixtape-provider-ytmusic --test live -- --ignored --nocapture direct_streams`.
3. Push it to `main`. The `YouTube clients` workflow signs it and puts it in the `updates`
   release. Applications ask for it when a track starts, at most every twelve hours, and
   again when nothing plays any more.

The list only holds names and versions. It cannot carry an address or code.

## The key, once

Until this is done, `clients.pub` is empty, applications only use their built-in list, and
the workflow does nothing. The secret key belongs to whoever publishes: it must never be in
the repository. Whoever holds it can change which clients every application uses.

```sh
openssl rand -hex 32 > ../mixtape-clients.key       # outside of the repository; keep a copy
export MIXTAPE_CLIENTS_KEY=$(cat ../mixtape-clients.key)
cargo run -p mixtape-provider-ytmusic --no-default-features --bin youtube-clients -- key \
  > crates/provider-ytmusic/clients.pub
gh secret set MIXTAPE_CLIENTS_KEY < ../mixtape-clients.key
```

The key only counts for versions published after `clients.pub` is committed. A lost key is
replaced the same way, with a new version of the application.

## Scripts from yt-dlp

`js/` holds the two minified files of [yt-dlp/ejs](https://github.com/yt-dlp/ejs) 0.9.0
(Unlicense; they include astring, MIT, and meriyah, ISC). Take new ones from its releases, and
compare their SHA3-512 with `yt_dlp/extractor/youtube/jsc/_builtin/vendor/_info.py` in yt-dlp.
The television client of `clients.json` follows `tv_downgraded` in yt-dlp's `_base.py`.

They are only the starting point: once a day, the application asks GitHub for the latest
release of yt-dlp/ejs, checks the SHA-256 GitHub gives for each file and keeps it in its cache
(`src/scripts.rs`). When a player cannot be read, it looks for a newer release at once, then
goes back to the files of `js/`. On computers, the copy of `yt-dlp` that Mixtape installed
updates itself the same way (`src/ytdlp.rs`); one installed by the person is left alone.

`restricted_stream` in `tests/live.rs` checks a track reserved for adults, with the session
of an adult account in `MIXTAPE_YT_COOKIE`.
