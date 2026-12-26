// An application that answers from memory and records what it was asked.
import type { Api } from "../api/api";
import type { Episode, Notice, OwnDevice, Settings, Snapshot, Track } from "../api/types";
import { IDLE } from "../state/playerStore";

export const track = (id: string, title = `Title ${id}`): Track => ({
  provider: "ytmusic",
  id,
  title,
  artist: "Artist",
  durationMs: 185_000,
  artworkUrl: null,
  isrc: null,
});

const SETTINGS: Settings = {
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
    equalizer: { enabled: false, preamp_db: 0, gains_db: Array<number>(10).fill(0) },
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

export interface Fake {
  api: Api;
  calls: unknown[][];
  /** Sends a new playback state, as the application does. */
  emit: (state: Partial<Snapshot>) => void;
  /** Tells the interface something happened in a shared playlist. */
  tell: (notice: Notice) => void;
  /** Tells the interface that another device sent something. */
  receive: () => void;
}

export function fakeApi(
  given: {
    state?: Partial<Snapshot>;
    search?: Track[];
    profiles?: number;
    episodes?: Episode[];
    devices?: OwnDevice[];
  } = {},
): Fake {
  const calls: unknown[][] = [];
  const listeners = new Set<(state: Snapshot) => void>();
  const receivers = new Set<() => void>();
  const watchers = new Set<(notice: Notice) => void>();
  let state: Snapshot = { ...IDLE, ...given.state };
  const record =
    <T>(name: string, answer: T) =>
    (...args: unknown[]) => {
      calls.push([name, ...args]);
      return Promise.resolve(answer);
    };
  const nothing = (name: string) => record(name, undefined);
  const stop = () => Promise.resolve(() => {});
  const profiles = Array.from({ length: given.profiles ?? 1 }, (_, i) => ({
    id: `p${i}`,
    name: `User ${i}`,
  }));

  const api: Api = {
    player: {
      snapshot: () => Promise.resolve(state),
      spectrum: record("spectrum", [0.2, 0.9, 0.5]),
      subscribe: (listener) => {
        listeners.add(listener);
        return Promise.resolve(() => void listeners.delete(listener));
      },
      playList: nothing("playList"),
      playNext: nothing("playNext"),
      enqueue: nothing("enqueue"),
      jump: nothing("jump"),
      remove: nothing("remove"),
      move: nothing("move"),
      clearUpcoming: nothing("clearUpcoming"),
      next: nothing("next"),
      previous: nothing("previous"),
      toggle: nothing("toggle"),
      seek: nothing("seek"),
      setVolume: nothing("setVolume"),
      toggleShuffle: nothing("toggleShuffle"),
      cycleRepeat: nothing("cycleRepeat"),
      choose: nothing("choose"),
    },
    catalog: {
      search: (provider) =>
        Promise.resolve({
          tracks: provider === "ytmusic" ? (given.search ?? []) : [],
          albums: [],
          artists: [],
          podcasts: [],
          episodes: [],
        }),
      home: record("home", { shelves: [], next: null }),
      artist: record("artist", { title: "", subtitle: "", image: null, tracks: [], albums: [] }),
      album: record("album", { title: "", subtitle: "", image: null, tracks: [], albums: [] }),
      podcast: record("podcast", { title: "", author: "", image: null, tracks: [], next: null }),
      podcastMore: record("podcastMore", { tracks: [], next: null }),
      artistPhoto: record("artistPhoto", null),
      accountLibrary: () => Promise.resolve({ playlists: [], liked: [] }),
      signOut: nothing("signOut"),
      signIn: record("signIn", true),
      youtubeCookies: nothing("youtubeCookies"),
      setSoundcloud: record("setSoundcloud", 5),
      lyrics: record("lyrics", null),
      artworkSample: record("artworkSample", [200, 30, 90, 255]),
    },
    library: {
      likes: () => Promise.resolve([]),
      toggleLike: record("toggleLike", true),
      podcasts: () => Promise.resolve([]),
      episodes: () => Promise.resolve(given.episodes ?? []),
      onReceived: (listener) => {
        receivers.add(listener);
        return Promise.resolve(() => receivers.delete(listener));
      },
      togglePodcast: record("togglePodcast", true),
      history: record("history", {
        listens: 0,
        minutes: 0,
        distinctTracks: 0,
        topArtists: [],
        topTracks: [],
        recent: [],
      }),
      clearHistory: nothing("clearHistory"),
      pickAudioFiles: record("pickAudioFiles", []),
    },
    files: {
      onDrag: stop,
      open: () => Promise.resolve({ tracks: [], playlist: null, imported: false }),
    },
    playlists: {
      subscribe: stop,
      list: () => Promise.resolve({ state: "ready", items: [] }),
      get: record("get", {
        id: "x",
        title: "Mix",
        description: "",
        myRole: "owner" as const,
        cover: null,
        visibility: "private" as const,
        tracks: [],
        addedBy: [],
        members: [],
      }),
      recentAdditions: () => Promise.resolve([]),
      create: record("create", "new-id"),
      leave: nothing("leave"),
      rename: nothing("rename"),
      add: nothing("add"),
      remove: nothing("playlistRemove"),
      move: nothing("playlistMove"),
      invite: record("invite", "mixtape://join/abc"),
      join: record("join", "x"),
      setRole: nothing("setRole"),
      setCover: nothing("setCover"),
      setVisibility: nothing("setVisibility"),
      offers: () => Promise.resolve([]),
      acceptOffer: record("acceptOffer", "x"),
      declineOffer: nothing("declineOffer"),
      activity: () => Promise.resolve([]),
      undo: nothing("undo"),
    },
    profile: {
      export: record("export", true),
      import: record("import", null),
      remove: record("removeProfile", profiles),
      cloudFolders: () => Promise.resolve([]),
      chooseFolder: record("chooseFolder", null),
      backupNow: record("backupNow", "file"),
      background: () => Promise.resolve(null),
      chooseBackground: record("chooseBackground", null),
      photo: () => Promise.resolve(null),
      memberPhotos: () => Promise.resolve({}),
      choosePhoto: record("choosePhoto", null),
      removePhoto: nothing("removePhoto"),
      openSource: nothing("openSource"),
    },
    mini: {
      toggle: nothing("miniToggle"),
      resize: nothing("miniResize"),
      showMain: nothing("showMain"),
    },
    window: {
      minimize: nothing("minimize"),
      toggleMaximize: nothing("toggleMaximize"),
      close: nothing("close"),
      onBack: stop,
      subscribe: stop,
    },
    integrations: {
      onNotice: (listener) => {
        watchers.add(listener);
        return Promise.resolve(() => void watchers.delete(listener));
      },
      notify: nothing("notify"),
      discordAvailable: () => Promise.resolve(true),
      discordPresence: record("discordPresence", null),
    },
    spotify: {
      status: () =>
        Promise.resolve({
          connected: false,
          signedIn: false,
          name: null,
          playback: "unavailable" as const,
          error: null,
          canPlay: true,
          redirectUri: "http://127.0.0.1:8899/callback",
        }),
      signIn: nothing("spotifySignIn"),
      cancelSignIn: nothing("spotifyCancel"),
      signOut: nothing("spotifySignOut"),
      library: () => Promise.resolve({ playlists: [], liked: [] }),
      playlist: record("spotifyPlaylist", {
        title: "",
        subtitle: "",
        image: null,
        tracks: [],
        albums: [],
      }),
    },
    importer: {
      state: () =>
        Promise.resolve({
          step: "files" as const,
          playlists: [],
          total: 0,
          done: 0,
          matched: 0,
          toReview: 0,
          notFound: 0,
          review: null,
          missing: [],
          created: [],
        }),
      subscribe: stop,
      addExport: nothing("addExport"),
      addLink: nothing("addLink"),
      select: nothing("importSelect"),
      start: nothing("importStart"),
      choose: nothing("importChoose"),
      confirm: nothing("importConfirm"),
      skip: nothing("importSkip"),
      search: nothing("importSearch"),
      finish: nothing("importFinish"),
      reset: nothing("importReset"),
    },
    listen: {
      state: () => Promise.resolve({ session: null, invites: [], friends: [], groupRadio: false }),
      subscribe: stop,
      onNotice: stop,
      start: nothing("listenStart"),
      join: nothing("listenJoin"),
      accept: nothing("listenAccept"),
      decline: nothing("listenDecline"),
      leave: nothing("listenLeave"),
      link: record("listenLink", "mixtape://listen/abc"),
      setShared: nothing("listenSetShared"),
      transfer: nothing("listenTransfer"),
      setGroupRadio: nothing("listenGroupRadio"),
      vote: nothing("listenVote"),
    },
    lastfm: {
      status: () => Promise.resolve({ connected: false, username: "", has_secret: false }),
      connect: nothing("lastfmConnect"),
      disconnect: nothing("lastfmDisconnect"),
      onLost: stop,
    },
    devices: {
      list: () => Promise.resolve(given.devices ?? []),
      sync: record("syncDevices", 1),
    },
    pairing: {
      start: record("pairingStart", { link: "mixtape://pair/test", image: "<svg></svg>" }),
      state: () => Promise.resolve({ state: "asking" as const, code: "123 456" }),
      answer: nothing("pairingAnswer"),
      stop: nothing("pairingStop"),
      scan: () => Promise.resolve("mixtape://pair/scanned"),
      cancelScan: nothing("pairingCancelScan"),
      receive: nothing("pairingReceive"),
      onCode: stop,
    },
    system: {
      apply: record("applySystem", {
        mediaKeys: null,
        trayIcon: null,
        globalShortcuts: null,
      }),
    },
    app: {
      boot: () =>
        Promise.resolve({
          profiles,
          active: profiles.length === 1 ? (profiles[0]?.id ?? "") : null,
          first_run: false,
        }),
      openProfile: nothing("openProfile"),
      checkUpdate: () => Promise.resolve(null),
      installUpdate: nothing("installUpdate"),
      openRelease: nothing("openRelease"),
      addProfile: record("addProfile", profiles),
      renameProfile: nothing("renameProfile"),
      switchProfile: nothing("switchProfile"),
      settings: () => Promise.resolve({ settings: structuredClone(SETTINGS), signed_in: false }),
      setSettings: nothing("setSettings"),
      applyNetwork: nothing("applyNetwork"),
      diagnostics: () => Promise.resolve([["peers", "0"]] as [string, string][]),
      peers: () => Promise.resolve([]),
      outputs: () => Promise.resolve([]),
      playbackTools: () => Promise.resolve({ ytDlp: null, runtime: null, canInstall: true }),
      installPlaybackTools: () =>
        Promise.resolve({ ytDlp: "2026.12.12", runtime: "deno 2.9.0", canInstall: true }),
      equalizerPresets: () => Promise.resolve([]),
      about: record("about", { version: "1", channel: "rc", platform: "test", folders: [] }),
    },
  };
  return {
    api,
    calls,
    tell: (notice) => {
      for (const watcher of watchers) watcher(notice);
    },
    receive: () => {
      for (const receiver of receivers) receiver();
    },
    emit: (change) => {
      state = { ...state, ...change };
      for (const listener of listeners) listener(state);
    },
  };
}
