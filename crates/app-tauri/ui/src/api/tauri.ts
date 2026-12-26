// The only file that knows about Tauri.
import { onBackButtonPress } from "@tauri-apps/api/app";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";

import { ANDROID } from "../lib/platform";
import type { Api } from "./api";

const AUDIO = ["mp3", "flac", "ogg", "opus", "wav", "m4a", "aac"];
const PICTURES = ["jpg", "jpeg", "png", "webp"];
const VIDEOS = ["mp4", "webm"];
const PROFILE = [{ name: "Mixtape", extensions: ["mixtape-profile"] }];

const pick = (name: string, extensions: string[]) =>
  open({ multiple: false, directory: false, filters: [{ name, extensions }] });
const address = (path: string | null) => (path ? convertFileSrc(path) : null);

/** The camera of a phone, through the scanner plugin. */
async function scan(): Promise<string> {
  type Permission = { camera: "granted" | "denied" | "prompt" };
  let permission = await invoke<Permission>("plugin:barcode-scanner|check_permissions");
  if (permission.camera !== "granted") {
    permission = await invoke<Permission>("plugin:barcode-scanner|request_permissions");
  }
  if (permission.camera !== "granted") throw new Error("camera access was refused");
  const found = await invoke<{ content: string }>("plugin:barcode-scanner|scan", {
    windowed: true,
    formats: ["QR_CODE"],
  });
  return found.content;
}

export const tauriApi: Api = {
  player: {
    snapshot: () => invoke("snapshot"),
    spectrum: () => invoke("spectrum"),
    subscribe: (listener) => listen("state", (event) => listener(event.payload as never)),
    playList: (tracks, index) => invoke("play_list", { tracks, index }),
    playNext: (track) => invoke("play_next", { track }),
    enqueue: (track) => invoke("enqueue", { track }),
    jump: (index) => invoke("jump", { index }),
    remove: (index) => invoke("remove", { index }),
    move: (from, to) => invoke("move_track", { from, to }),
    clearUpcoming: () => invoke("clear_upcoming"),
    next: () => invoke("skip_next"),
    previous: () => invoke("skip_previous"),
    toggle: () => invoke("toggle"),
    seek: (ms) => invoke("seek", { ms }),
    setVolume: (volume) => invoke("set_volume", { volume }),
    toggleShuffle: () => invoke("toggle_shuffle"),
    cycleRepeat: () => invoke("cycle_repeat"),
    choose: (index) => invoke("choose", { index }),
  },
  catalog: {
    search: (provider, query) => invoke("search", { provider, query }),
    home: (next) => invoke("home", { next }),
    artist: (id) => invoke("artist", { id }),
    album: (id) => invoke("album", { id }),
    podcast: (id) => invoke("podcast", { id }),
    podcastMore: (show, next) => invoke("podcast_more", { show, next }),
    artistPhoto: (name) => invoke("artist_photo", { name }),
    accountLibrary: () => invoke("account_library"),
    signOut: () => invoke("sign_out"),
    signIn: (title) => invoke("sign_in_youtube", { title }),
    youtubeCookies: (header) => invoke("youtube_cookies", { header }),
    setSoundcloud: (account, secret) => invoke("set_soundcloud", { account, secret }),
    lyrics: (track) => invoke("lyrics", { track }),
    artworkSample: (url) => invoke("artwork_sample", { url }),
  },
  library: {
    likes: () => invoke("likes"),
    toggleLike: (track) => invoke("toggle_like", { track }),
    podcasts: () => invoke("podcasts"),
    episodes: () => invoke("episodes"),
    onReceived: (listener) => listen("library", () => listener()),
    togglePodcast: (show) => invoke("toggle_podcast", { show }),
    history: (period) => invoke("history", { period }),
    clearHistory: () => invoke("clear_history"),
    pickAudioFiles: async () => {
      const paths = await open({ multiple: true, filters: [{ name: "Audio", extensions: AUDIO }] });
      return paths ? invoke("local_files", { paths }) : [];
    },
  },
  files: {
    onDrag: (listener) =>
      getCurrentWebview().onDragDropEvent(({ payload }) => {
        // A drag without files is one made inside the window.
        if (payload.type === "drop") listener({ type: "drop", paths: payload.paths });
        else if (payload.type === "leave") listener({ type: "leave" });
        else if (payload.type === "enter" && payload.paths.length) listener({ type: "over" });
      }),
    open: (paths) => invoke("open_dropped", { paths }),
  },
  playlists: {
    subscribe: (listener) => listen("playlists", () => listener()),
    list: () => invoke("playlists"),
    get: (id) => invoke("playlist", { id }),
    recentAdditions: () => invoke("recent_additions"),
    create: (title) => invoke("create_playlist", { title }),
    leave: (id) => invoke("leave_playlist", { id }),
    rename: (id, title, description) => invoke("rename_playlist", { id, title, description }),
    add: (id, track) => invoke("add_to_playlist", { id, track }),
    remove: (id, index) => invoke("remove_from_playlist", { id, index }),
    move: (id, from, to) => invoke("move_in_playlist", { id, from, to }),
    invite: (id, role) => invoke("invite", { id, role }),
    join: (link) => invoke("join", { link }),
    setRole: (id, user, role) => invoke("set_role", { id, user, role }),
    setCover: (id, picture) => invoke("set_playlist_cover", { id, picture }),
    setVisibility: (id, visibility) => invoke("set_playlist_visibility", { id, visibility }),
    offers: () => invoke("playlist_offers"),
    acceptOffer: (id) => invoke("accept_offer", { id }),
    declineOffer: (id) => invoke("decline_offer", { id }),
    activity: (id) => invoke("playlist_activity", { id }),
    undo: (id, activity) => invoke("undo_activity", { id, activity }),
  },
  profile: {
    export: async () => {
      const path = await save({ filters: PROFILE });
      if (path) await invoke("export_profile", { path });
      return path !== null;
    },
    import: async () => {
      const path = await open({ multiple: false, directory: false, filters: PROFILE });
      return path ? invoke("import_profile", { path }) : null;
    },
    remove: (id) => invoke("remove_profile", { id }),
    cloudFolders: () => invoke("cloud_folders"),
    chooseFolder: () => open({ directory: true }),
    backupNow: () => invoke("backup_now"),
    background: async (video) => address(await invoke("background_file", { video })),
    chooseBackground: (video) => (video ? pick("Video", VIDEOS) : pick("Image", PICTURES)),
    photo: async () => address(await invoke("photo")),
    memberPhotos: async () => {
      const paths = Object.entries(await invoke<Record<string, string>>("member_photos"));
      return Object.fromEntries(paths.map(([user, path]) => [user, convertFileSrc(path)]));
    },
    choosePhoto: async () => {
      const path = await pick("Image", PICTURES);
      // The file keeps its name from one photo to the next: the query defeats the cache.
      const shown = path ? address(await invoke("set_photo", { path })) : null;
      return shown && `${shown}?${Date.now()}`;
    },
    removePhoto: () => invoke("remove_photo"),
    openSource: () => invoke("open_source"),
  },
  mini: {
    toggle: () => invoke("toggle_mini"),
    resize: (extended) => invoke("resize_mini", { extended }),
    showMain: () => invoke("show_main"),
  },
  window: {
    minimize: () => getCurrentWindow().minimize(),
    toggleMaximize: () => getCurrentWindow().toggleMaximize(),
    close: () => getCurrentWindow().close(),
    onBack: async (listener) => {
      if (!ANDROID) return () => {};
      const registered = await onBackButtonPress(listener);
      return () => void registered.unregister();
    },
    subscribe: async (listener) => {
      const current = getCurrentWindow();
      const report = async () =>
        listener({
          maximized: await current.isMaximized(),
          focused: await current.isFocused(),
        });
      const stops = await Promise.all([
        current.onResized(() => void report()),
        current.onFocusChanged(() => void report()),
      ]);
      await report();
      return () => stops.forEach((stop) => stop());
    },
  },
  integrations: {
    onNotice: (listener) => listen("notice", (event) => listener(event.payload as never)),
    notify: (title, body) => invoke("notify", { title, body }),
    discordAvailable: () => invoke("discord_available"),
    discordPresence: (listening, texts, settings, preview) =>
      invoke("discord_presence", { listening, texts, settings, preview }),
  },
  spotify: {
    status: () => invoke("spotify_status"),
    signIn: (mode, clientId) => invoke("spotify_sign_in", { mode, clientId }),
    cancelSignIn: () => invoke("spotify_cancel_sign_in"),
    signOut: () => invoke("spotify_sign_out"),
    library: () => invoke("spotify_library"),
    playlist: (id) => invoke("spotify_playlist", { id }),
  },
  importer: {
    state: () => invoke("import_state"),
    subscribe: (listener) => listen("import", (event) => listener(event.payload as never)),
    addExport: (json) => invoke("import_export", { json }),
    addLink: (link) => invoke("import_link", { link }),
    select: (playlist, selected) => invoke("import_select", { playlist, selected }),
    start: () => invoke("import_start"),
    choose: (playlist, item, option) => invoke("import_choose", { playlist, item, option }),
    confirm: (playlist, item) => invoke("import_confirm", { playlist, item }),
    skip: (playlist, item) => invoke("import_skip", { playlist, item }),
    search: (playlist, item, query) => invoke("import_search", { playlist, item, query }),
    finish: (names, youtube) => invoke("import_finish", { names, youtube }),
    reset: () => invoke("import_reset"),
  },
  listen: {
    state: () => invoke("listen_state"),
    subscribe: (listener) => listen("listen", (event) => listener(event.payload as never)),
    onNotice: (listener) => listen("listen-notice", (event) => listener(event.payload as never)),
    start: (title, sharedControl, friends) =>
      invoke("listen_start", { title, sharedControl, friends }),
    join: (link) => invoke("listen_join", { link }),
    accept: (session) => invoke("listen_accept", { session }),
    decline: (session) => invoke("listen_decline", { session }),
    leave: () => invoke("listen_leave"),
    link: () => invoke("listen_link"),
    setShared: (sharedControl) => invoke("listen_set_shared", { sharedControl }),
    transfer: (user) => invoke("listen_transfer", { user }),
    setGroupRadio: (on) => invoke("listen_group_radio", { on }),
    vote: (key) => invoke("listen_vote", { key }),
  },
  lastfm: {
    status: () => invoke("lastfm_status"),
    connect: (apiKey, sharedSecret, username, password) =>
      invoke("lastfm_connect", { apiKey, sharedSecret, username, password }),
    disconnect: () => invoke("lastfm_disconnect"),
    onLost: (listener) => listen("lastfm-lost", () => listener()),
  },
  devices: {
    list: () => invoke("own_devices"),
    sync: () => invoke("sync_own_devices"),
  },
  pairing: {
    start: () => invoke("pairing_start"),
    state: () => invoke("pairing_state"),
    answer: (accept) => invoke("pairing_answer", { accept }),
    stop: () => invoke("pairing_stop"),
    scan,
    cancelScan: () => invoke("plugin:barcode-scanner|cancel"),
    receive: async (link) => {
      await invoke("pairing_receive", { link });
      window.location.reload();
    },
    onCode: (listener) => listen<string>("pairing-code", (event) => listener(event.payload)),
  },
  system: {
    apply: (wanted, labels) => invoke("apply_system", { wanted, labels }),
  },
  app: {
    boot: () => invoke("boot"),
    checkUpdate: () => invoke("check_update"),
    installUpdate: () => invoke("install_update"),
    openRelease: (url) => invoke("open_release", { url }),
    openProfile: (id) => invoke("open_profile", { id }),
    addProfile: (name) => invoke("add_profile", { name }),
    renameProfile: (name) => invoke("rename_profile", { name }),
    switchProfile: () => invoke("switch_profile"),
    settings: () => invoke("settings"),
    setSettings: (settings) => invoke("set_settings", { settings }),
    applyNetwork: (relays, dns, pseudo) => invoke("apply_network", { relays, dns, pseudo }),
    diagnostics: () => invoke("diagnostics"),
    peers: () => invoke("peers"),
    outputs: () => invoke("outputs"),
    playbackTools: () => invoke("playback_tools"),
    installPlaybackTools: () => invoke("install_playback_tools"),
    equalizerPresets: () => invoke("equalizer_presets"),
    about: () => invoke("about"),
  },
};
