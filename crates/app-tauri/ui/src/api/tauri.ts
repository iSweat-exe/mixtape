// The only file that knows about Tauri.
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { confirm, open, save } from "@tauri-apps/plugin-dialog";

import type { Api } from "./api";

const AUDIO = ["mp3", "flac", "ogg", "opus", "wav", "m4a", "aac"];
const PICTURES = ["jpg", "jpeg", "png", "webp"];
const VIDEOS = ["mp4", "webm"];
const PROFILE = [{ name: "Mixtape", extensions: ["mixtape-profile"] }];

const pick = (name: string, extensions: string[]) =>
  open({ multiple: false, directory: false, filters: [{ name, extensions }] });
const address = (path: string | null) => (path ? convertFileSrc(path) : null);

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
    history: (period) => invoke("history", { period }),
    clearHistory: () => invoke("clear_history"),
    pickAudioFiles: async () => {
      const paths = await open({ multiple: true, filters: [{ name: "Audio", extensions: AUDIO }] });
      return paths ? invoke("local_files", { paths }) : [];
    },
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
    choosePhoto: async () => {
      const path = await pick("Image", PICTURES);
      // The file keeps its name from one photo to the next: the query defeats the cache.
      const shown = path ? address(await invoke("set_photo", { path })) : null;
      return shown && `${shown}?${Date.now()}`;
    },
    removePhoto: () => invoke("remove_photo"),
    openSource: () => invoke("open_source"),
  },
  window: {
    minimize: () => getCurrentWindow().minimize(),
    toggleMaximize: () => getCurrentWindow().toggleMaximize(),
    close: () => getCurrentWindow().close(),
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
  app: {
    confirm: (message) => confirm(message, { title: "Mixtape", kind: "warning" }),
    boot: () => invoke("boot"),
    checkUpdate: () => invoke("check_update"),
    openRelease: (url) => invoke("open_release", { url }),
    openProfile: (id) => invoke("open_profile", { id }),
    addProfile: (name) => invoke("add_profile", { name }),
    renameProfile: (name) => invoke("rename_profile", { name }),
    switchProfile: () => invoke("switch_profile"),
    settings: () => invoke("settings"),
    setSettings: (settings) => invoke("set_settings", { settings }),
    applyNetwork: (relays, dns, pseudo) => invoke("apply_network", { relays, dns, pseudo }),
    diagnostics: () => invoke("diagnostics"),
    outputs: () => invoke("outputs"),
    playbackTools: () => invoke("playback_tools"),
    installPlaybackTools: () => invoke("install_playback_tools"),
    equalizerPresets: () => invoke("equalizer_presets"),
    about: () => invoke("about"),
  },
};
