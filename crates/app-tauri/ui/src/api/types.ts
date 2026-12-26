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

/** Where a podcast episode was left. */
export interface Episode {
  /** Service and id, as `trackKey` gives them. */
  key: string;
  positionMs: number;
  durationMs: number | null;
  done: boolean;
}

/** Another device of the same person. */
export interface OwnDevice {
  id: string;
  /** `windows`, `android`…; empty before the first exchange. */
  system: string;
  /** Milliseconds since the Unix epoch. */
  syncedAt: number | null;
}

export interface Tile {
  id: string;
  kind: "album" | "artist" | "podcast";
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
  podcasts: Tile[];
  episodes: Track[];
}

/** Episodes of a podcast, the latest first; `next` asks for the older ones. */
export interface Episodes {
  tracks: Track[];
  next: string | null;
}

export interface Podcast extends Episodes {
  title: string;
  author: string;
  image: string | null;
}

/** What is kept of a followed podcast. */
export interface Show {
  id: string;
  title: string;
  author: string;
  image: string | null;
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
  /** Downloaded and checked: restarting installs it. */
  ready: boolean;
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
    keep_playing: boolean;
  };
  backup: { enabled: boolean; folder: string | null };
  system: {
    history: boolean;
    media_keys: boolean;
    tray_icon: boolean;
    global_shortcuts: boolean;
  };
  spotify: { mode: SpotifyMode; client_id: string };
  lastfm: { enabled: boolean; api_key: string; username: string };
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

export type FileDrag = { type: "over" } | { type: "leave" } | { type: "drop"; paths: string[] };

/** What the files dropped on the window brought. */
export interface Dropped {
  /** Audio files, to be queued. */
  tracks: Track[];
  /** The playlist made from a list of links. */
  playlist: string | null;
  /** A Spotify export was read. */
  imported: boolean;
}

export interface PlaylistSummary {
  /** Tracks may be added to it. */
  canEdit: boolean;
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

/** Who added a track. */
export interface Author {
  user: string;
  name: string;
  me: boolean;
}

export interface Playlist {
  id: string;
  title: string;
  description: string;
  myRole: Role;
  /** The picture chosen for it, as a data URL. */
  cover: string | null;
  visibility: Visibility;
  tracks: Track[];
  /** Who added each track, in the order of `tracks`. */
  addedBy: (Author | null)[];
  members: Member[];
}

/** A friend who is connected, and the round trip to their nearest device. */
export interface Peer {
  user: string;
  rttMs: number | null;
  relay: boolean;
}

/** Who may find a playlist. */
export type Visibility = "private" | "friends" | "link";

/** A playlist a friend offers to share. */
export interface Offer {
  id: string;
  title: string;
  from: string;
  trackCount: number;
}

/** One change made to a playlist. */
export interface Change {
  id: string;
  name: string;
  mine: boolean;
  /** Milliseconds since the Unix epoch. */
  at: number;
  kind:
    | "created"
    | "joined"
    | "role"
    | "revoked"
    | "added"
    | "removed"
    | "moved"
    | "renamed"
    | "description"
    | "owner"
    | "linksRevoked"
    | "listened";
  tracks: Track[];
  target: string | null;
  role: Role;
  old: string | null;
  title: string | null;
  position: number | null;
  minutes: number | null;
  undoable: boolean;
}

export interface Addition {
  track: Track;
  by: string;
  /** The key of that person. */
  user: string;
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

export type SpotifyMode = "official" | "unofficial";

export interface SpotifyStatus {
  /** Library and search are available (official sign-in). */
  connected: boolean;
  signedIn: boolean;
  name: string | null;
  playback: "ready" | "premium" | "unavailable" | "failed";
  error: string | null;
  /** This build plays Spotify itself and offers the sign-in without a Client ID. */
  canPlay: boolean;
  redirectUri: string;
}

export interface SpotifyPlaylist {
  id: string;
  title: string;
  owner: string;
  image: string | null;
  trackCount: number | null;
}

export interface SpotifyLibrary {
  playlists: SpotifyPlaylist[];
  liked: Track[];
}

export interface ImportState {
  step: "files" | "matching" | "review" | "done";
  playlists: { name: string; liked: boolean; selected: boolean; count: number }[];
  total: number;
  done: number;
  matched: number;
  toReview: number;
  notFound: number;
  review: {
    playlist: number;
    item: number;
    title: string;
    artist: string;
    options: { track: Track; score: number }[];
    choice: number;
  } | null;
  missing: { title: string; artist: string }[];
  created: { id: string; title: string }[];
}

export interface ListenSession {
  title: string;
  amHost: boolean;
  connected: boolean;
  /** Guests may pause and change track. */
  sharedControl: boolean;
  myRights: { pause: boolean; skip: boolean; add: boolean };
  upcoming: { track: Track; key: string; votes: number; voted: boolean }[];
  participants: {
    user: string;
    name: string;
    status: "listening" | "buffering" | "paused" | "drifted";
    offsetMs: number | null;
    me: boolean;
    host: boolean;
    substitute: boolean;
  }[];
  unreadable: boolean;
}

export interface ListenState {
  session: ListenSession | null;
  invites: { session: string; title: string; host: string; hostUser: string }[];
  friends: { user: string; name: string; online: boolean }[];
  /** The host refills the queue from everyone's tastes. */
  groupRadio: boolean;
}

export type ListenNotice =
  | { kind: "invited"; name: string; title: string }
  | { kind: "ended" }
  | { kind: "host" }
  | { kind: "radio"; count: number; people: number }
  | { kind: "radioEmpty" };

export interface LastfmStatus {
  connected: boolean;
  username: string;
  /** The shared secret is already kept: it does not have to be typed again. */
  has_secret: boolean;
}

export interface TrayLabels {
  show: string;
  playPause: string;
  next: string;
  previous: string;
  quit: string;
}

/** What the system refused. */
export interface SystemFailures {
  mediaKeys: string | null;
  trayIcon: string | null;
  globalShortcuts: string | null;
}

/** The code a computer shows to pair a phone. */
export interface PairingCode {
  /** What the QR code holds. */
  link: string;
  /** The QR code, as SVG. */
  image: string;
}

export type PairingState =
  | { state: "closed" | "waiting" | "sending" | "done" | "refused" | "expired" }
  | { state: "asking"; code: string }
  | { state: "failed"; message: string };
