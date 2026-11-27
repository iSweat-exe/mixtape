# Reference language: every key used by the app must exist here.
# Other languages fall back to this file for any missing key.

language-name = English

playlist-tracks = { $count ->
    [one] { $count } track
   *[other] { $count } tracks
}
share-invite = { $friend } invited you to “{ $playlist }”

## Prototype (milestone 2)

app-name = Mixtape
search-placeholder = Tracks, artists, albums across the three services
greeting-evening = Good evening, { $name }
proto-title = GPUI prototype
proto-subtitle = Checks the technical risks before the screens are built.
section-theme = Theme
section-language = Language
section-colors = Colors
section-buttons = Buttons
section-services = Service icons
section-type = Type
theme-follow-system = Follow system
button-primary = Primary
button-secondary = Secondary
button-quiet = Quiet
button-danger = Danger
pseudo-locale = Pseudo-localization
fonts-status = { $count ->
    [0] Interface fonts not found: system font in use.
   *[other] { $count } font files loaded.
}
theme-hot-reload = Edit a .toml file in { $dir } and the theme reloads instantly.
theme-error = Theme not applied: { $error }
glass-title = Glass surface
glass-body = Semi-transparent surface over the ambient gradient. GPUI has no backdrop blur, so background images are blurred once when loaded.

## Structure de l'app (milestone 3)

nav-home = Home
nav-search = Search
nav-library = Library
nav-queue = Queue
nav-queue-short = Queue
nav-friends = Friends
nav-settings = Settings
nav-import = Import from Spotify
sidebar-shared = Shared playlists
sidebar-new-playlist = New playlist
presence-online-direct = Online · direct
friends-online = { $count ->
    [one] { $count } friend online
   *[other] { $count } friends online
}
home-added-by-friends = Added by your friends
player-like = Add to liked tracks
player-shuffle = Shuffle
player-previous = Previous track
player-play = Play
player-pause = Pause
player-next = Next track
player-repeat = Repeat
player-lyrics = Lyrics
player-queue = Queue
player-volume = Volume
player-position = Playback position
player-session = Session · { $count }
player-via = via { $service } · fallback from { $origin }
screen-soon-title = Coming soon
screen-soon-body = This screen arrives in a later milestone. The navigation, the sidebar and the player already work.

## Lecture (milestone 4)

provider-local = Local file
track-unknown-artist = Unknown artist
player-nothing = Nothing playing
player-add-files = Add files
player-repeat-all = Repeat queue
player-repeat-one = Repeat this track
files-prompt = Choose audio files
files-analyzing = { $count ->
    [one] Analyzing { $count } file…
   *[other] Analyzing { $count } files…
}
audio-unavailable = Audio output unavailable
playback-error = Cannot play this track
home-your-files = Your files
home-files-empty-title = No files yet
home-files-empty-body = Add audio files or drop them on the window. Streaming services arrive in the next milestones.
home-preview = Preview
queue-count = { $count ->
    [one] { $count } track · { $duration }
   *[other] { $count } tracks · { $duration }
}
queue-empty-title = The queue is empty
queue-empty-body = Add audio files, or drop files and folders on the window.
queue-remove = Remove from queue
queue-drag-hint = Drag a track onto another to move it.

## Recherche et SoundCloud (milestone 5)

search-hint = Esc
search-all = All
search-best = Top result
search-tracks = Tracks
search-loading = Searching…
search-idle-title = Search your services
search-idle-body = Type at least two characters. SoundCloud is available now; Spotify and YouTube Music arrive in the next milestones.
search-no-results = No track on this service for this search.
search-not-configured-title = SoundCloud is not set up
search-not-configured-body = Add your own SoundCloud key, or a client_id, in Settings › Accounts.
search-open-settings = Open settings
search-soon = Arrives in a later milestone
search-track-meta = Track · { $artist } · { $duration }
search-play = Play
queue-add = Add to queue
settings-tab-appearance = Appearance
settings-tab-language = Language
settings-tab-accounts = Accounts
settings-theme = Theme
settings-language-ui = Interface language
sc-status-off = Not set up
sc-status-official = Official API
sc-status-web = Unofficial
sc-mode-off = Disabled
sc-mode-official = Official API (your key)
sc-mode-web = client_id (unofficial)
sc-client-id = Application client ID
sc-secret = Application secret
sc-secret-note = The secret is stored in the system keychain, never in the settings file.
sc-official-note = Requires your own SoundCloud app (Artist Pro account), created on developers.soundcloud.com.
sc-web-id = client_id
sc-web-warning-title = Unofficial mode
sc-web-warning = Uses the SoundCloud website API with a client_id you provide. It may stop working at any time and may breach SoundCloud's terms of use.
sc-save = Save and test
sc-test-ok = SoundCloud answered with { $count } results.
sc-test-failed = SoundCloud refused: { $error }
sc-saved-off = SoundCloud is disabled.
sc-save-failed = Could not save: { $error }

## Accueil et recherche fidèles à la maquette

status-spotify-off = Spotify · not connected
status-ytmusic = YouTube Music
status-sc-web = SoundCloud · web
status-sc-api = SoundCloud · API
status-sc-off = SoundCloud · not connected
peers-title = Peers
peers-synced = All up to date
peers-note = Changes made offline merge automatically when you reconnect. No audio ever travels between friends.
peer-direct = Direct connection
peer-relay = Via relay
peer-seen = { $days ->
    [one] Seen { $days } day ago
   *[other] Seen { $days } days ago
}
search-artists = Artists
search-albums = Albums
search-artist-meta = { $count ->
    [one] { $count } track in the results
   *[other] { $count } tracks in the results
}
