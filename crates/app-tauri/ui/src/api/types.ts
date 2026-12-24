// The shapes exchanged with the Rust side (see crates/engine and crates/app-tauri).

export interface Track {
  provider: string;
  id: string;
  title: string;
  artist: string;
  durationMs: number | null;
  artworkUrl: string | null;
  isrc: string | null;
}

export type Repeat = "off" | "all" | "one";

export interface Snapshot {
  queue: Track[];
  current: number | null;
  loading: boolean;
  playing: boolean;
  positionMs: number;
  durationMs: number | null;
  volume: number;
  shuffle: boolean;
  repeat: Repeat;
  via: string | null;
  error: string | null;
  choices: { track: Track; score: number }[];
}

export interface Tile {
  id: string;
  kind: "album" | "artist";
  title: string;
  subtitle: string;
  image: string | null;
}

export interface Shelf {
  title: string;
  tracks: Track[];
  tiles: Tile[];
}

export interface Shelves {
  shelves: Shelf[];
  next: string | null;
}

export interface SearchPage {
  tracks: Track[];
  albums: Tile[];
  artists: Tile[];
}

export interface Page {
  title: string;
  subtitle: string;
  image: string | null;
  tracks: Track[];
  albums: Tile[];
}

export interface LikedTrack {
  track: Track;
  album: string | null;
  albumId: string | null;
  artistId: string | null;
}

export interface AccountLibrary {
  playlists: Tile[];
  liked: LikedTrack[];
}

export type Period = "week" | "month" | "all";

export interface Ranked {
  name: string;
  detail: string;
  listens: number;
}

export interface History {
  listens: number;
  minutes: number;
  distinctTracks: number;
  topArtists: Ranked[];
  topTracks: Ranked[];
  /** `at` is in seconds. */
  recent: { track: Track; at: number }[];
}

export interface Profile {
  id: string;
  name: string;
}

export interface Boot {
  profiles: Profile[];
  active: string | null;
  /** Nothing was ever set up. */
  first_run: boolean;
}

export interface NewVersion {
  version: string;
  url: string;
}

export type Background = "artwork" | "image" | "video" | "visualizer" | "gradient" | "plain";

export interface Equalizer {
  enabled: boolean;
  preamp_db: number;
  gains_db: number[];
}

/** `settings.toml`, shared with the desktop application: unknown keys are sent back as read. */
export interface Settings {
  deezer: { enabled: boolean };
  soundcloud: SoundCloudSettings;
  appearance: {
    background: Background | null;
    dim: number;
    blur: number;
    accent_from_artwork: boolean;
    reduce_motion: boolean;
    image_path: string | null;
    video_path: string | null;
  };
  network: {
    relay: { mode: "default" | "custom" | "disabled"; urls?: string[] };
    dns: { mode: "default" | "custom" | "disabled"; host?: string };
    pseudo: string;
    offline: boolean;
  };
  audio: {
    output: string | null;
    crossfade: boolean;
    crossfade_secs: number;
    normalize: boolean;
    limiter: boolean;
    equalizer: Equalizer;
    speed: number;
    preserve_pitch: boolean;
    semitones: number;
    radio: boolean;
  };
  backup: { enabled: boolean; folder: string | null };
  system: { history: boolean };
  notifications: NotificationSettings;
  discord: DiscordSettings;
}

export interface SoundCloudSettings {
  mode: "off" | "official" | "web-client-id";
  client_id: string;
}

export interface NotificationSettings {
  friend_joined: boolean;
  new_tracks: boolean;
  connection_lost: boolean;
  quiet_while_playing: boolean;
}

export interface DiscordSettings {
  enabled: boolean;
  show_title: boolean;
  show_artist: boolean;
  show_artwork: boolean;
  show_progress: boolean;
  show_service: boolean;
  show_link: boolean;
  keep_when_paused: boolean;
  share_local_files: boolean;
}

/** Something in the shared playlists worth telling. */
export type Notice =
  | { kind: "joined"; name: string; playlist: string }
  | { kind: "added"; name: string; playlist: string; titles: string[]; count: number }
  | { kind: "offline"; unsent: number };

export interface Listening {
  track: Track;
  service: string;
  playing: boolean;
  positionMs: number;
  durationMs: number;
}

export interface PresenceTexts {
  hiddenTitle: string;
  paused: string;
  button: string;
}

/** The activity as Discord shows it. */
export interface PresenceCard {
  details: string;
  state: string | null;
  largeText: string | null;
  smallText: string | null;
  button: string | null;
  progress: boolean;
  artwork: string | null;
}

export interface SettingsState {
  settings: Settings;
  signed_in: boolean;
}

export interface EqualizerPreset {
  id: string;
  gains_db: number[];
  preamp_db: number;
}

export interface CloudFolder {
  service: string;
  path: string;
}

export interface About {
  channel: string;
  version: string;
  platform: string;
  folders: [string, string][];
}

export interface PlaylistSummary {
  id: string;
  title: string;
  trackCount: number;
  members: number;
  image: string | null;
}

export interface PlaylistList {
  /** `starting`, `ready`, or why sharing failed. */
  state: string;
  items: PlaylistSummary[];
}

export type Role = "owner" | "editor" | "reader" | "";

export interface Member {
  user: string;
  name: string;
  role: Role;
  me: boolean;
  online: boolean;
}

export interface Playlist {
  id: string;
  title: string;
  description: string;
  myRole: Role;
  tracks: Track[];
  members: Member[];
}

export interface Addition {
  track: Track;
  by: string;
  playlistId: string;
  playlist: string;
  /** Milliseconds. */
  at: number;
}

export interface LyricWord {
  text: string;
  startMs: number;
  endMs: number;
}

export interface LyricLine {
  /** Null when the text is not synchronized. */
  startMs: number | null;
  text: string;
  /** Empty when the lyrics are only synchronized line by line. */
  words: LyricWord[];
}

export interface Lyrics {
  lines: LyricLine[];
  source: string;
  submitter: string | null;
}

export interface PlaybackTools {
  ytDlp: string | null;
  runtime: string | null;
  canInstall: boolean;
}
