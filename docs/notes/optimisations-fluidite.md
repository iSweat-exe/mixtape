# Smoothness optimizations (to do)

> [!NOTE]
> Historical. This was written about the GPUI interface, removed in version 1.1.1: most of the files it names are gone. It is kept for the record.

Survey of 2026-11-28. Principle to keep in mind: `AppShell` is a single GPUI
view; every `cx.notify()`, every scroll and every animation frame rebuilds
**the whole** displayed page. The cost of a render is therefore paid on every
scroll, and 5 times per second during playback.

Already done: animated background drift removed, equalizer and loading icon
animated by the GPU, dependencies optimized in development (`Cargo.toml`).

## Done (branch `motion-juice`)

- 1 and 2: `Sharing::activity_of` / `versions_of` keep the Loro replay until `refresh_sharing`.
- 3: the position is only redrawn in 500 ms steps (`needs_redraw`); fullscreen: on each playback, and word-by-word lyrics have their clock smoothed (`PlayClock`).
- 5: search works on references. 6: already memoized (`present`).
- 8: drag-and-drop payload shared (`Arc`).
- Remaining: 4 (video background), 7 (virtualized lists), 9 to 25.

## Priority 1: big gain, simple

1. **History version replayed on every render** —
   `shell/p2p/sync_view.rs:343` (`changes_page`) calls `node().versions()`, which rebuilds a Loro document and re-imports the whole history. Same for
   `changes_since` / `conflicts_of` (`node().activity()`, full replay).
   → compute when the screen opens and when the playlist changes, keep in cache.
2. **Offline banner** — `shell/screens/states.rs:215-240` is evaluated on every render
   of the whole app; offline with pending changes, it replays
   `node().activity()` for **each** playlist.
   → compute in `sharing_tick` when the state changes, store the result.
3. **Full render 5×/s during playback** — `shell/player/playback.rs:181-185`:
   the status contains the position, so it changes on every tick (200 ms).
   → only notify if something visible changes (displayed second,
   state), or isolate the player bar in its own view.
4. **Video background: full render at 15 Hz** — `shell/player/visuals.rs:266-295`, plus
   a copy of 518 KB per frame (`:255`).
   → separate view for the background, or reduced rate; avoid the copy.
5. **Search: catalog copied twice per render** — `shell/screens/search.rs:782-793`
   (`.cloned()` of all results). → work on references.
6. **Cover art: one system call per row and per render** — `artwork.rs:38-40`
   (`is_file()`), called for each result row. → memoize the URLs
   already present in the cache.

## Priority 2: long lists

7. **No virtualized list** (no `uniform_list`/`list`): playlist
   (`playlist_page.rs:300-542`), queue (`queue_page.rs:547-630`),
   local files (`library_page.rs:526-542`), results (`search.rs:891`),
   activity feed (`social.rs:1083`, unbounded), friends (`social.rs:1340`).
   → only display the visible rows. Most profitable: playlist and queue.
8. **Per-row work in playlists** — `playlist_page.rs:426-443`: the drag-and-drop
   payload (`DraggedTracks`, with a copy of the tracks) is built for each row on
   every render, and in O(rows × selection) with a multi-selection. → store only
   the index, resolve on drop.
   Minor: `format_duration`, string clones, two `cx.listener` per row.
9. **Queue** — `queue_page.rs:166-277`: clones of title/artist/monogram
   and `t!("queue-remove")` per row. → move the constants out of the loop.

## Priority 3: repeated computations on every render

10. `journal_card` (`sync_view.rs:513`) copies the whole journal then keeps 40.
11. Home: `friend_adds()` copies and sorts all friends' additions to keep
    8 (`home.rs:206-221`); `online_friends()` rebuilds (`mod.rs:398`);
    `peers_panel` copies the friends and calls `unsent_edits()` (`home.rs:317-321`).
12. Friends: `friends_page` copies the whole list (`social.rs:1328`);
    `friend_page` builds a set of all tracks of all playlists (`social.rs:1399-1406`);
    `activity_page` copies the feed (`social.rs:1015`).
13. Library: `service_cards()` copies all service playlists, called three times
    (`library_page.rs:69-107`, `:402`, `:718-728`); sort with
    `to_lowercase()` in the key (`:388-394`, allocation on every comparison →
    `sort_by_cached_key`); `collections_tab` rebuilds a `BTreeMap` (`:559-601`).
14. `now_playing()` called several times per render, and `playing_via` allocates
    a string on each call (`ytmusic.rs:357-363`). → compute once per render.
15. `Local::now()` for each displayed date (`widgets.rs:138-160`). → once per render.
16. `toast_layer()` computed twice in narrow mode (`mod.rs:703`, `:711`).
17. Fullscreen player: lyrics copied and the "up next" list rebuilt on
    every render (`mod.rs:433-466`).
18. `sync_visuals()` on every tick copies the settings and does `format!`
    (`visuals.rs:118-163`, `:338-348`).

## Priority 4: painting

19. 1500×860 glow on each playlist page (`playlist_page.rs:780`), blurred shadows
    of the cover and the button (`:55-96`). To measure before touching.
20. Glow cache never cleared (`ui/src/glow.rs:19-35`): one entry per
    cover color; 192×192 generation on the interface thread when missing.

## Priority 5: I/O on the interface thread (occasional stutters)

21. Import save (JSON + write) at each step (`import_page.rs:83-92`).
22. Reading dropped files (JSON, m3u) at drop time (`playback.rs:403-417`).
23. Decoding and resizing of the imported cover on the main thread
    (`manage.rs:219-222`: `cx.spawn` instead of `background_executor`).
24. Launching `ffmpeg` for the video background from the tick (`visuals.rs:214-242`).
25. Writing the settings on each change (`persist_settings`): small, but synchronous.
