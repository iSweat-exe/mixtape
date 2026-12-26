// What the screens may ask of the application. Tauri implements it (tauri.ts); tests fake it.
import type * as T from "./types";

export type Unsubscribe = () => void;
export interface WindowState {
  maximized: boolean;
  focused: boolean;
}

export interface Api {
  player: {
    snapshot(): Promise<T.Snapshot>;
    /** Levels from 0 to 1, bass to treble, of what is being heard. */
    spectrum(): Promise<number[]>;
    subscribe(listener: (state: T.Snapshot) => void): Promise<Unsubscribe>;
    playList(tracks: T.Track[], index: number): Promise<void>;
    playNext(track: T.Track): Promise<void>;
    enqueue(track: T.Track): Promise<void>;
    jump(index: number): Promise<void>;
    remove(index: number): Promise<void>;
    move(from: number, to: number): Promise<void>;
    clearUpcoming(): Promise<void>;
    next(): Promise<void>;
    previous(): Promise<void>;
    toggle(): Promise<void>;
    seek(ms: number): Promise<void>;
    setVolume(volume: number): Promise<void>;
    toggleShuffle(): Promise<void>;
    cycleRepeat(): Promise<void>;
    choose(index: number | null): Promise<void>;
  };
  catalog: {
    search(provider: string, query: string): Promise<T.SearchPage>;
    home(next: string | null): Promise<T.Shelves>;
    artist(id: string): Promise<T.Page>;
    album(id: string): Promise<T.Page>;
    podcast(id: string): Promise<T.Podcast>;
    /** Episodes older than those already read of the podcast named `show`. */
    podcastMore(show: string, next: string): Promise<T.Episodes>;
    artistPhoto(name: string): Promise<T.Tile | null>;
    accountLibrary(): Promise<T.AccountLibrary>;
    signOut(): Promise<void>;
    /** Google's sign-in page in a window of its own. False when it is closed first. */
    signIn(title: string): Promise<boolean>;
    /** Signs in with the `Cookie` header of a browser. */
    youtubeCookies(header: string): Promise<void>;
    /** Saves and tries the SoundCloud access: tracks found, or null when it is off. */
    setSoundcloud(account: T.SoundCloudSettings, secret: string): Promise<number | null>;
    lyrics(track: T.Track): Promise<T.Lyrics | null>;
    /** RGBA pixels of a reduced cover, to take a colour from. */
    artworkSample(url: string): Promise<number[]>;
  };
  library: {
    likes(): Promise<T.Track[]>;
    toggleLike(track: T.Track): Promise<boolean>;
    /** Followed podcasts. */
    podcasts(): Promise<T.Tile[]>;
    /** Podcast episodes started or finished. */
    episodes(): Promise<T.Episode[]>;
    /** Likes, podcasts, history or settings came from another device of this person. */
    onReceived(listener: () => void): Promise<Unsubscribe>;
    /** Follows a podcast or stops following it. */
    togglePodcast(show: T.Show): Promise<boolean>;
    history(period: T.Period): Promise<T.History>;
    clearHistory(): Promise<void>;
    pickAudioFiles(): Promise<T.Track[]>;
  };
  /** Files dragged over the window from the system. */
  files: {
    onDrag(listener: (event: T.FileDrag) => void): Promise<Unsubscribe>;
    open(paths: string[]): Promise<T.Dropped>;
  };
  playlists: {
    subscribe(listener: () => void): Promise<Unsubscribe>;
    list(): Promise<T.PlaylistList>;
    get(id: string): Promise<T.Playlist>;
    recentAdditions(): Promise<T.Addition[]>;
    create(title: string): Promise<string>;
    leave(id: string): Promise<void>;
    rename(id: string, title: string, description: string): Promise<void>;
    add(id: string, track: T.Track): Promise<void>;
    remove(id: string, index: number): Promise<void>;
    move(id: string, from: number, to: number): Promise<void>;
    invite(id: string, role: "editor" | "reader"): Promise<string>;
    join(link: string): Promise<string>;
    setRole(id: string, user: string, role: "editor" | "reader" | ""): Promise<void>;
    /** An image file as base64, or null to take the picture away. Owner only. */
    setCover(id: string, picture: string | null): Promise<void>;
    setVisibility(id: string, visibility: T.Visibility): Promise<void>;
    /** Playlists friends offer to share. */
    offers(): Promise<T.Offer[]>;
    acceptOffer(id: string): Promise<string>;
    declineOffer(id: string): Promise<void>;
    /** The latest changes, most recent first. */
    activity(id: string): Promise<T.Change[]>;
    undo(id: string, change: string): Promise<void>;
  };
  profile: {
    /** Asks where to save, then writes the profile there. False when cancelled. */
    export(): Promise<boolean>;
    /** Asks for a profile file; the profiles afterwards, or null when cancelled. */
    import(): Promise<T.Profile[] | null>;
    remove(id: string): Promise<T.Profile[]>;
    cloudFolders(): Promise<T.CloudFolder[]>;
    chooseFolder(): Promise<string | null>;
    backupNow(): Promise<string>;
    /** Address of the chosen background picture or video. */
    background(video: boolean): Promise<string | null>;
    chooseBackground(video: boolean): Promise<string | null>;
    photo(): Promise<string | null>;
    /** The photos of the members and friends, by user. */
    memberPhotos(): Promise<Record<string, string>>;
    /** Asks for a picture; null when cancelled. */
    choosePhoto(): Promise<string | null>;
    removePhoto(): Promise<void>;
    openSource(): Promise<void>;
  };
  /** The small window kept above the others; computers only. */
  mini: {
    toggle(): Promise<void>;
    resize(extended: boolean): Promise<void>;
    /** Back to the main window, closing this one. */
    showMain(): Promise<void>;
  };
  window: {
    minimize(): Promise<void>;
    toggleMaximize(): Promise<void>;
    close(): Promise<void>;
    /** Android's back gesture or button; the system no longer handles it meanwhile. */
    onBack(listener: () => void): Promise<Unsubscribe>;
    /** Calls the listener with the current state, then on each change. */
    subscribe(listener: (state: WindowState) => void): Promise<Unsubscribe>;
  };
  integrations: {
    onNotice(listener: (notice: T.Notice) => void): Promise<Unsubscribe>;
    /** A notification of the system. */
    notify(title: string, body: string): Promise<void>;
    discordAvailable(): Promise<boolean>;
    /** Shows what plays on Discord, or with `preview` only says how it would look. */
    discordPresence(
      listening: T.Listening | null,
      texts: T.PresenceTexts,
      settings: T.DiscordSettings,
      preview: boolean,
    ): Promise<T.PresenceCard | null>;
  };
  spotify: {
    status(): Promise<T.SpotifyStatus>;
    /** Opens Spotify's page in the browser and waits for the answer. */
    signIn(mode: T.SpotifyMode, clientId: string): Promise<void>;
    cancelSignIn(): Promise<void>;
    signOut(): Promise<void>;
    library(): Promise<T.SpotifyLibrary>;
    playlist(id: string): Promise<T.Page>;
  };
  importer: {
    state(): Promise<T.ImportState>;
    subscribe(listener: (state: T.ImportState) => void): Promise<Unsubscribe>;
    /** The content of one JSON file of a Spotify data export. */
    addExport(json: string): Promise<void>;
    addLink(link: string): Promise<void>;
    select(playlist: number, selected: boolean): Promise<void>;
    start(): Promise<void>;
    choose(playlist: number, item: number, option: number): Promise<void>;
    confirm(playlist: number, item: number): Promise<void>;
    skip(playlist: number, item: number): Promise<void>;
    search(playlist: number, item: number, query: string): Promise<void>;
    finish(names: { liked: string; untitled: string }, youtube: boolean): Promise<void>;
    reset(): Promise<void>;
  };
  listen: {
    state(): Promise<T.ListenState>;
    subscribe(listener: (state: T.ListenState) => void): Promise<Unsubscribe>;
    onNotice(listener: (notice: T.ListenNotice) => void): Promise<Unsubscribe>;
    start(title: string, sharedControl: boolean, friends: string[]): Promise<void>;
    join(link: string): Promise<void>;
    accept(session: string): Promise<void>;
    decline(session: string): Promise<void>;
    leave(): Promise<void>;
    link(): Promise<string>;
    setShared(sharedControl: boolean): Promise<void>;
    transfer(user: string): Promise<void>;
    setGroupRadio(on: boolean): Promise<void>;
    vote(key: string): Promise<void>;
  };
  lastfm: {
    status(): Promise<T.LastfmStatus>;
    connect(apiKey: string, sharedSecret: string, user: string, password: string): Promise<void>;
    disconnect(): Promise<void>;
    /** Last.fm stopped accepting the account. */
    onLost(listener: () => void): Promise<Unsubscribe>;
  };
  /** The person's other devices. */
  devices: {
    list(): Promise<T.OwnDevice[]>;
    /** Exchanges with them now; answers how many were reached. */
    sync(): Promise<number>;
  };
  pairing: {
    /** On a computer: shows a new code. */
    start(): Promise<T.PairingCode>;
    state(): Promise<T.PairingState>;
    answer(accept: boolean): Promise<void>;
    stop(): Promise<void>;
    /** On a phone: reads a code with the camera, which shows behind the page. */
    scan(): Promise<string>;
    cancelScan(): Promise<void>;
    /** On a phone: takes in the profile of the computer showing `link`, then starts again. */
    receive(link: string): Promise<void>;
    /** The number to compare with the one the computer shows. */
    onCode(listener: (code: string) => void): Promise<Unsubscribe>;
  };
  system: {
    /** Turns media keys, the tray icon and global shortcuts on or off. Computers only. */
    apply(wanted: T.Settings["system"], labels: T.TrayLabels): Promise<T.SystemFailures>;
  };
  app: {
    boot(): Promise<T.Boot>;
    openProfile(id: string): Promise<void>;
    addProfile(name: string): Promise<T.Profile[]>;
    renameProfile(name: string): Promise<void>;
    switchProfile(): Promise<void>;
    settings(): Promise<T.SettingsState>;
    setSettings(settings: T.Settings): Promise<void>;
    applyNetwork(relays: string, dns: string, pseudo: string): Promise<void>;
    diagnostics(): Promise<[string, string][]>;
    /** The friends connected right now. */
    peers(): Promise<T.Peer[]>;
    outputs(): Promise<string[]>;
    playbackTools(): Promise<T.PlaybackTools>;
    /** Downloads `yt-dlp` and what it needs: only when the user asks. */
    installPlaybackTools(): Promise<T.PlaybackTools>;
    equalizerPresets(): Promise<T.EqualizerPreset[]>;
    about(): Promise<T.About>;
    checkUpdate(): Promise<T.NewVersion | null>;
    /** Installs the downloaded update and closes the application. */
    installUpdate(): Promise<void>;
    /** Opens the page of a release in the browser. */
    openRelease(url: string): Promise<void>;
  };
}
