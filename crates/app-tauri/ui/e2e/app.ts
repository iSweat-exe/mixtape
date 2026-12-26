// The application the interface talks to, pretended inside the page: it takes the place of
// Tauri's bridge, answers each command and remembers what was asked.
import { expect, type Page, test as base } from "@playwright/test";

type Call = [command: string, args: Record<string, unknown>];

declare global {
  interface Window {
    __CALLS__: Call[];
  }
}

function install() {
  const track = (i: number, title: string, provider = "ytmusic") => ({
    provider,
    id: `${i}`,
    title,
    artist: i === 2 ? "An artist with a remarkably long name & friends" : `Artist ${i}`,
    durationMs: 185_000,
    artworkUrl: null,
    isrc: null,
  });
  const tracks = [
    track(1, "First song"),
    track(2, "A title long enough to need two lines, or an ellipsis, on a narrow screen"),
    track(3, "Third song", "deezer"),
    track(4, "Fourth song", "soundcloud"),
  ];
  const tile = (i: number) => ({
    id: `t${i}`,
    kind: "album",
    title: `Mix ${i}`,
    subtitle: "Playlist",
    image: null,
  });
  const show = { ...tile(0), id: "MPSP1", kind: "podcast", title: "The Show", subtitle: "Ana" };
  const episodes = [track(7, "Episode 3"), track(8, "Episode 2")];
  const settings = {
    deezer: { enabled: true },
    soundcloud: { mode: "off", client_id: "" },
    appearance: {
      background: null,
      dim: 0.35,
      blur: 28,
      accent_from_artwork: false,
      reduce_motion: false,
      image_path: null,
      video_path: null,
    },
    backup: { enabled: false, folder: null },
    network: { relay: { mode: "default" }, dns: { mode: "default" }, pseudo: "", offline: false },
    audio: {
      output: null,
      crossfade: true,
      crossfade_secs: 5,
      normalize: false,
      limiter: true,
      equalizer: { enabled: false, preamp_db: 0, gains_db: Array(10).fill(0) },
      speed: 1,
      preserve_pitch: true,
      semitones: 0,
      keep_playing: true,
    },
    system: { history: true, media_keys: true, tray_icon: false, global_shortcuts: false },
    spotify: { mode: "official", client_id: "" },
    lastfm: { enabled: false, api_key: "", username: "" },
    notifications: {
      friend_joined: true,
      new_tracks: true,
      connection_lost: true,
      quiet_while_playing: false,
    },
    discord: {
      enabled: false,
      show_title: true,
      show_artist: true,
      show_artwork: true,
      show_progress: true,
      show_service: true,
      show_link: true,
      keep_when_paused: true,
      share_local_files: true,
    },
  };
  const firstRun = sessionStorage.getItem("first-run") === "true";
  const answers: Record<string, unknown> = {
    boot: { profiles: [{ id: "p", name: "Sam" }], active: "p", first_run: firstRun },
    check_update: null,
    snapshot: {
      queue: tracks,
      current: 0,
      loading: false,
      playing: false,
      positionMs: 41_000,
      durationMs: 185_000,
      volume: 0.5,
      shuffle: false,
      repeat: "off",
      via: null,
      error: null,
      choices: [],
    },
    settings: { signed_in: !firstRun, settings },
    home: {
      next: "more",
      shelves: [
        { title: "Quick picks", tracks, tiles: [1, 2, 3, 4, 5, 6, 7, 8].map(tile) },
        { title: "New releases", tracks: [], tiles: [9, 10, 11, 12, 13, 14].map(tile) },
      ],
    },
    search: { tracks, albums: [1, 2, 3].map(tile), artists: [], podcasts: [show], episodes },
    podcasts: [show],
    episodes: [{ key: "ytmusic:7", positionMs: 600_000, durationMs: 1_800_000, done: false }],
    own_devices: [{ id: "d1", system: "android", syncedAt: Date.now() - 120_000 }],
    sync_own_devices: 1,
    podcast: { title: "The Show", author: "Ana", image: null, tracks: episodes, next: "older" },
    podcast_more: { tracks: [track(9, "Episode 1")], next: null },
    toggle_podcast: true,
    likes: tracks.slice(0, 2),
    history: {
      listens: 12,
      minutes: 40,
      distinctTracks: 4,
      topArtists: [{ name: "Artist 1", detail: "", listens: 5 }],
      topTracks: [{ name: "First song", detail: "Artist 1", listens: 4 }],
      recent: [{ track: tracks[0], at: 1_700_000_000 }],
    },
    account_library: { playlists: [1, 2, 3].map(tile), liked: [] },
    playlists: {
      state: "ready",
      items: [
        { id: "road", title: "Road trip", trackCount: 4, members: 2, image: null, canEdit: true },
      ],
    },
    playlist: {
      id: "road",
      title: "Road trip",
      description: "Songs for the long way round",
      myRole: "owner",
      cover: null,
      visibility: "private",
      tracks,
      addedBy: tracks.map((_, i) => ({
        user: i % 2 ? "b" : "a",
        name: i % 2 ? "Lea" : "Sam",
        me: i % 2 === 0,
      })),
      members: [
        { user: "a", name: "Sam", role: "owner", me: true, online: true },
        { user: "b", name: "Lea", role: "editor", me: false, online: false },
      ],
    },
    recent_additions: [
      { track: tracks[1], by: "Lea", user: "b", playlistId: "road", playlist: "Road trip", at: 1 },
    ],
    playlist_offers: [],
    invite: "mixtape://join/k7f3m9qxw2hd8rtn",
    peers: [{ user: "b", rttMs: 24, relay: false }],
    playlist_activity: [],
    diagnostics: [
      ["user", "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"],
      ["peers", "1"],
    ],
    outputs: ["Speakers (High Definition Audio Device with a long name)"],
    playback_tools: { ytDlp: "2025.01.01", runtime: null, canInstall: true },
    equalizer_presets: [{ id: "flat", gains_db: Array(10).fill(0), preamp_db: 0 }],
    cloud_folders: [{ service: "OneDrive", path: "C:/Users/sam/OneDrive" }],
    about: {
      version: "1.1.1",
      channel: "rc",
      platform: "windows-x86_64",
      folders: [["settings", "C:/Users/sam/AppData/Roaming/mixtape/settings.toml"]],
    },
    photo: null,
    member_photos: {
      b: "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='8' height='8'%3E%3Crect width='8' height='8' fill='teal'/%3E%3C/svg%3E",
    },
    background_file: null,
    lyrics: {
      source: "Sample",
      submitter: null,
      lines: [
        { startMs: 40_000, text: "A line of the sample", words: [] },
        { startMs: 44_000, text: "And the one after it", words: [] },
      ],
    },
    discord_available: true,
    discord_presence: null,
    set_soundcloud: 5,
    spectrum: Array(32).fill(0.4),
    artwork_sample: [200, 30, 90, 255],
    local_files: [],
    spotify_status: {
      connected: false,
      signedIn: false,
      name: null,
      playback: "unavailable",
      error: null,
      canPlay: true,
      redirectUri: "http://127.0.0.1:8899/callback",
    },
    spotify_library: { playlists: [], liked: [] },
    listen_state: {
      session: null,
      invites: [],
      friends: [{ user: "b", name: "Lea", online: true }],
      groupRadio: false,
    },
    import_state: {
      step: "files",
      playlists: [],
      total: 0,
      done: 0,
      matched: 0,
      toReview: 0,
      notFound: 0,
      review: null,
      missing: [],
      created: [],
    },
    lastfm_status: { connected: false, username: "", has_secret: false },
  };
  window.__CALLS__ = [];
  Object.assign(window, {
    __TAURI_INTERNALS__: {
      metadata: {
        currentWindow: { label: "main" },
        currentWebview: { label: "main", windowLabel: "main" },
      },
      transformCallback: () => 1,
      unregisterCallback: () => {},
      convertFileSrc: (path: string) => path,
      invoke: (command: string, args: Record<string, unknown> = {}) => {
        window.__CALLS__.push([command, args]);
        // What the next visit reads is what was just saved.
        if (command === "set_settings") {
          answers.settings = { signed_in: true, settings: args.settings };
        }
        if (command.startsWith("plugin:")) return Promise.resolve(1);
        return Promise.resolve(structuredClone(answers[command] ?? null));
      },
    },
    __TAURI_EVENT_PLUGIN_INTERNALS__: { unregisterListener: () => {} },
  });
}

/** Every test starts on the home page, and fails on any error of the page. */
export const test = base.extend<{ app: Page }>({
  app: async ({ page }, use) => {
    const errors: string[] = [];
    page.on("pageerror", (error) => errors.push(error.message));
    page.on("console", (message) => {
      if (message.type() === "error") errors.push(message.text());
    });
    await page.addInitScript(install);
    await page.goto("/");
    await expect(page.getByRole("heading", { level: 1 })).toBeVisible();
    await use(page);
    expect(errors).toEqual([]);
  },
});

export { expect };

/** The arguments of each time `command` was asked. */
export function asked(page: Page, command: string): Promise<Record<string, unknown>[]> {
  return page.evaluate(
    (name) => window.__CALLS__.filter(([c]) => c === name).map(([, args]) => args),
    command,
  );
}
