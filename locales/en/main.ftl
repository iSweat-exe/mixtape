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
like-local-unsupported = Local files can't be added to liked tracks yet.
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
player-session = Friends · { $count }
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
search-idle-body = Type at least two characters. Results come from YouTube Music, and from SoundCloud if it’s set up. Paste a Spotify track link to play it through YouTube Music.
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
status-spotify-premium = Spotify · Premium
status-spotify-fallback = Spotify · via YouTube Music
status-ytmusic = YouTube Music
status-sc-web = SoundCloud · web
status-sc-api = SoundCloud · API
status-sc-off = SoundCloud · not connected
status-deezer = Deezer · search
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
search-singles = EPs & singles
search-kind-songs = Songs
search-sort-by = Sort by
search-sort-relevance = Relevance
search-sort-name = Name
search-sort-title = Title
search-sort-artist = Artist
search-sort-year = Newest
search-sort-duration = Duration
search-release-single = Single
search-release-ep = EP
search-kind-empty-title = Nothing of this kind
search-kind-empty-body = Try another type above, or another search.
search-artist-meta = { $count ->
    [one] { $count } track in the results
   *[other] { $count } tracks in the results
}

## YouTube Music and cross-service fallback

fallback-not-found = This track could not be found on YouTube Music.
fallback-uncertain-title = Please confirm the match
fallback-uncertain-body = “{ $original }” can’t be played on { $service }. The closest track on YouTube Music is “{ $candidate }” ({ $score }% similar).
fallback-accept = Play this one
fallback-other = Another suggestion ({ $index }/{ $count })
fallback-skip = Skip this track
ytm-session-expired = Your Google session has expired. Sign in again in Settings › Accounts.
ytm-login-window = Sign in to YouTube Music
ytm-signed-in = Google account connected.
ytm-sign-in-cancelled = Sign-in cancelled.
ytm-signed-out = Google account disconnected.
ytm-status-signed-in = Signed in
ytm-status-anonymous = No account
ytm-sign-in = Sign in with Google
ytm-sign-out = Sign out
ytm-account-note = Search and playback work without an account. Signing in with Google, in a temporary window, gives access to your library; the session is kept in the system keychain. Unofficial: a change on YouTube’s side can break it.
ytm-ytdlp-found = yt-dlp is installed: it takes over when YouTube refuses the direct stream.
ytm-ytdlp-missing = yt-dlp is not installed. Many tracks need it to play: install it here, or let Mixtape offer it when a track needs it.
ytm-library-signed-out-title = Your YouTube Music library
ytm-library-signed-out-body = Connect your Google account to see your playlists and liked songs.
ytm-library-empty-title = Your library is empty
ytm-library-empty-body = Playlists and liked songs from your YouTube Music account will show up here.
ytm-library-playlists = Playlists
ytm-library-liked = Liked songs
browse-back = Back
browse-error = Couldn’t load this page
browse-retry = Try again
browse-play-all = Play all
browse-artist = Artist
browse-artist-meta = { $songs ->
    [one] 1 popular song
   *[other] { $songs } popular songs
} · { $albums ->
    [one] 1 album
   *[other] { $albums } albums
}
browse-top-songs = Popular songs
browse-album = Album
browse-playlist = Playlist
browse-album-meta = { $count ->
    [one] 1 song
   *[other] { $count } songs
}, { $duration }

## Queue

queue-clear = Clear queue
queue-now-playing = Now playing
queue-via = via { $service }
queue-added-title = Added to queue
queue-added-meta = { $count ->
    [one] 1 track
   *[other] { $count } tracks
} · played before the rest of the playlist
queue-next = Up next
queue-next-from = Up next · { $title }
queue-open-artist = Open artist
queue-open-album = Open album
queue-open-playlist = Open playlist
queue-nothing-next = Nothing else to play after this track.
player-via-fallback = via { $service } · fallback from { $origin }
session-title = Listening session
session-participants = { $count ->
    [one] 1 participant
   *[other] { $count } participants
}
session-you = { $name } (you)
session-host = Host
session-live = Listening live
session-relay = Via relay · slight delay
session-shared = Shared control
session-shared-body = Everyone can add, skip and reorder.
session-leave = Leave session
field-show = Show
field-hide = Hide

## Spotify (milestone 6)

sp-status-off = Not connected
sp-status-premium = Premium · direct playback
sp-status-free = Free account
sp-status-web-only = Library only
sp-account-note = Mixtape reads Spotify through your own Spotify app: create one on developer.spotify.com (Dashboard › Create app, tick “Web API”), then paste its Client ID here. No secret is needed. Direct playback requires a Premium account; otherwise your songs play through YouTube Music.
sp-client-id = Client ID of your Spotify app
sp-client-id-placeholder = 32 characters, e.g. 1a2b3c…
sp-redirect-note = In your Spotify app settings, add this redirect URI: { $uri }
sp-client-id-missing = Paste your Spotify app’s Client ID first.
sp-sign-in = Sign in to Spotify
sp-sign-out = Sign out
sp-cancel = Cancel
sp-signing-in = Finish signing in in your browser. With a Premium account, a second page then opens for playback.
sp-signed-in = Signed in as { $name }.
sp-sign-in-cancelled = Sign-in cancelled.
sp-signed-out = Spotify account signed out.
sp-session-expired = Your Spotify session expired. Sign in again in Settings › Accounts.
sp-connected-as = Signed in as { $name }. Tokens and credentials are kept in the system keychain.
sp-free-title = Spotify playback requires Premium
sp-free-body = Spotify does not allow playback outside its own app for free accounts. Your playlists and liked songs are still here: Mixtape plays them through YouTube Music.
sp-premium-required = This account is not Premium: songs will play through YouTube Music.
sp-playback-unavailable = Direct playback unavailable: songs will play through YouTube Music.
sp-playback-failed = Could not connect playback ({ $error }). Songs will play through YouTube Music.
sp-playback-error-title = Spotify playback unavailable
sp-library-signed-out-title = Your Spotify library
sp-library-signed-out-body = Connect your account in Settings to see your playlists and liked songs.
sp-open-settings = Open settings
sp-library-fallback-title = Playing through YouTube Music
sp-library-fallback-body = Without Premium, each Spotify song is played from YouTube Music.
sp-library-empty-title = Empty library
sp-library-empty-body = Your Spotify playlists and liked songs will show up here.
sp-playlist-empty-title = Empty playlist
sp-playlist-empty-body = This playlist has no playable songs (episodes and local files are skipped).
sp-playlist-subtitle = { $count ->
    [one] { $owner } · 1 song
   *[other] { $owner } · { $count } songs
}
sp-liked-context = Spotify liked songs

## Maquettes Réglages, Bibliothèque, Playlist, lecteur plein écran, dialogues et menus

you = You
you-capital = You
presence-offline = Offline
dialog-cancel = Cancel
dialog-close = Close
decimal-separator = .
percent = { $value } %
pixels = { $value } px
duration-hm = { $h } h { $m }
duration-m = { $m } min
key-enter = Enter
key-alt-enter = Alt Enter
key-alt-up = Alt ↑
key-alt-down = Alt ↓
key-ctrl-c = Ctrl C
key-delete = Del
key-escape = Esc
settings-tab-network = Network
settings-background = Background
settings-background-body = Shown behind the sidebar, the cards and the player. It is part of the theme and can travel with it.
settings-live-preview = Live preview
theme-kind-dark = Dark
theme-kind-light = Light
theme-sub-default = { $kind } · default
theme-sub-user = { $kind } · user theme
theme-file-error = { $error }. The previous theme is kept; the file is read again as soon as it changes.
bg-artwork = Artwork
bg-artwork-sub = Current track
bg-image = Image
bg-image-sub = JPG, PNG, WebP
bg-video = Video
bg-video-sub = Looping MP4, WebM
bg-visualizer = Visualizer
bg-visualizer-sub = Blurred, follows the sound
bg-gradient = Gradient
bg-gradient-sub = Theme colours
bg-plain = Plain
bg-plain-sub = Surface only
bg-dim = Dim
bg-blur = Blur
sw-accent = Accent from artwork
sw-accent-body = Replaces the theme accent while playing
sw-motion = Reduce motion
sw-motion-body = Still background, short transitions
sw-system-body = Light or dark, like the system
preview-artwork = The current artwork, enlarged and blurred, fades at every track. The accent can follow it too, with a contrast guard.
preview-image = An image from the theme folder, dimmed and blurred once when loaded.
preview-video = A looping video from the theme folder, paused when motion is reduced.
preview-gradient = Two soft halos in the theme colours drift slowly behind the interface.
preview-visualizer = Blurred audio bars that move with the music, behind everything.
preview-plain = The theme surface alone, without halo or image.
toml-dim = black veil
toml-blur = px, computed when loaded
lang-system = System language
lang-detected = { $name } (detected)
lang-fr = French
lang-en = English
full-close = Close the player
full-lyrics = Lyrics
full-credits = Credits
full-lyrics-source = Lyrics provided by { $service } · synced locally
full-no-lyrics = No lyrics for this track
full-no-lyrics-body = Synced lyrics will appear here when a service provides them.
full-up-next = Up next
full-queue-empty = Nothing after this track.
credits-title = Title
credits-artist = Artist
credits-album = Album
credits-source = Source
credits-duration = Duration
lib-tab-playlists = Playlists
lib-tab-albums = Albums
lib-tab-artists = Artists
lib-filter-all = All
lib-filter-shared = Shared
lib-filter-local = Local
lib-filter-imported = Imported
lib-sort = Sort: { $sort }
lib-sort-recent = Recently played
lib-sort-name = Name
lib-sort-size = Size
lib-pinned = Pinned
lib-tracks = { $count ->
    [one] 1 track
   *[other] { $count } tracks
}
lib-services = { $count ->
    [one] 1 service
   *[other] { $count } services
}
lib-liked-meta = { $tracks ->
    [one] 1 track
   *[other] { $tracks } tracks
} · { $services ->
    [one] 1 service
   *[other] { $services } services
}
lib-card-meta = { $tracks ->
    [one] 1 track
   *[other] { $tracks } tracks
} · { $duration }
lib-online = { $count } online
lib-on-device = On this device
lib-imported-from = Imported from { $service }
lib-files = Files on this device
lib-liked-empty-title = No liked tracks yet
lib-liked-empty-body = Like tracks on YouTube Music or Spotify: they show up here.
lib-liked-signed-out = Connect YouTube Music or Spotify to see your liked tracks.
lib-collections-soon = Albums and artists from your services arrive in a later milestone.
pl-eyebrow-owner = Shared playlist · you are the owner
pl-eyebrow-shared = Shared playlist
pl-eyebrow-local = Local playlist
pl-eyebrow-imported = Imported playlist
pl-meta = { $tracks ->
    [one] 1 track
   *[other] { $tracks } tracks
} · { $duration }
pl-peers-online = { $count ->
    [one] 1 peer online · up to date
   *[other] { $count } peers online · up to date
}
pl-peers-offline = No peers online
pl-play = Play
pl-pause = Pause
pl-resume = Resume
pl-shuffle = Shuffle
pl-invite = Invite
pl-together = Listen together
pl-filter = Filter the playlist
pl-col-title = Title
pl-col-source = Source
pl-col-added = Added by
pl-col-duration = Duration
pl-read-via = played via { $service }
pl-needs-premium = Spotify Premium required for you. Match found on YouTube Music ({ $score } %).
pl-pending = Added offline · shared when you reconnect
pl-use = Use
pl-compare = Compare
pl-members = Members · { $count }
pl-devices = { $count ->
    [one] 1 device
   *[other] { $count } devices
}
pl-history = History
pl-history-clear = Clear all
pl-history-empty = Nothing new since you joined.
pl-history-remove = Remove from history
role-owner = Owner
role-editor = Editor
role-editor-f = Editor
role-reader = Listener
role-reader-f = Listener
np-title = New playlist
np-name = Name
np-name-placeholder = Road trip, Sunday dinner…
np-color = Colour
np-shared = Shared
np-shared-body = Invite friends afterwards.
np-local = Local
np-local-body = Stays on this device.
np-create = Create playlist
atp-title = Add to a playlist
atp-search = Search a playlist
atp-confirm = { $count ->
    [0] Add
    [one] Add to 1 playlist
   *[other] Add to { $count } playlists
}
atp-meta-shared = { $tracks } tracks · { $members ->
    [one] 1 member
   *[other] { $members } members
}
atp-meta-local = { $tracks } tracks · local
share-title = Share “{ $title }”
share-copy = Copy
share-expiry = Link expires
share-expiry-7d = In 7 days
share-role = Offered role
share-members = Members · { $count }
share-you = { $name } (you)
share-remove = Remove from the playlist
palette-placeholder = Search or type a command
palette-playlists = Playlists
palette-actions = Actions
palette-create = Create “{ $query }” as a new playlist
palette-search = Search “{ $query }” on all three services
out-title = Audio output
out-default = System default
out-format = { $khz } kHz · { $channels } channels
out-none = No audio output found
invite-title = { $name } invites you to “{ $playlist }”
invite-meta = { $tracks } tracks · { $members } members · offered role: { $role }
invite-body = You will be able to add, remove and reorder tracks. A copy is kept on this device and stays available offline.
invite-decline = Decline
invite-join = Join
delete-title = Delete “{ $title }”?
delete-for-all = For everyone
delete-for-all-body = { $count ->
    [one] The other member will lose it at their next connection.
   *[other] The { $count } other members will lose it at their next connection.
}
delete-for-me = Only for me
delete-for-me-body = You leave the playlist; it goes on for the others.
delete-confirm-all = Delete for everyone
delete-confirm-me = Leave the playlist
replace-title = Listen to another version?
replace-premium = Premium required
replace-score = { $score } %
replace-remember = Remember this choice on this device (the shared playlist does not change)
replace-skip = Skip the track
replace-use = Play this version
theme-shared-title = { $name } shares the theme “{ $theme }”
theme-shared-kind = { $kind } · text contrast { $contrast }:1
theme-shared-image = Background: image
theme-shared-safe = Colours and an image, no executable code
theme-shared-ignore = Ignore
theme-shared-try = Try
theme-shared-install = Install
connect-sp-title = Play Spotify tracks
connect-sp-sub = A Premium account is required for playback
connect-premium = I have Premium
connect-premium-body = Sign in in your browser. Credentials kept in the system vault.
connect-free = No Premium
connect-free-body = Spotify tracks will play via YouTube Music when a match exists.
connect-unofficial = Unofficial access. It may stop working if Spotify changes its protocol.
update-version = Version
update-ready = ready
update-body = Restart to install it. Playback will resume at { $position }, your playlists are already saved.
update-later = On next launch
update-restart = Restart
menu-play-now = Play now
menu-play-next = Play next
menu-add-queue = Add to queue
menu-add-playlist = Add to a playlist
menu-add-to = Add to…
menu-add-named = Add “{ $title }”
menu-save-spotify = Save to Spotify
menu-save-spotify-detail = Will be added to your liked songs
menu-listen-on = Listen on…
menu-opens-browser = Opens in the browser
menu-view-artist = View artist
menu-view-album = View album
menu-share = Share
menu-copy-link = Copy link
menu-remove-playlist = Remove from playlist
menu-unavailable-notice = Unavailable on Spotify. Available on YouTube Music and SoundCloud.
menu-play-on = Play on { $service }
menu-find-equivalent = Find an equivalent version
menu-notify = Tell { $name }
menu-selected = { $count ->
    [one] 1 track selected
   *[other] { $count } tracks selected
}
menu-move-up = Move up
menu-move-down = Move down
menu-remove-n = { $count ->
    [one] Remove 1 track
   *[other] Remove { $count } tracks
}
menu-move-first = Move to top
menu-move-last = Move to bottom
menu-remove-queue = Remove from queue
menu-play = Play
menu-shuffle = Shuffle play
menu-sync = Synced listening
menu-sync-with = With { $names }
menu-edit = Edit details
menu-invite = Invite friends
menu-copy-invite = Copy invite link
menu-members = View members
menu-owner-only = Owner only
menu-pin = Pin to top
menu-leave = Leave playlist
menu-delete-playlist = Delete playlist
menu-delete = Delete
menu-profile = View profile
menu-listen-with = Listen with { $name }
menu-listen-with-detail = Joins { $playlist }
menu-send-playlist = Send a playlist
menu-invite-to = Invite to a playlist
menu-mute = Mute notifications
menu-unfriend = Remove friend
menu-block = Block
menu-new-playlist = New playlist…
menu-already-in = { $count ->
    [one] Already in 1 playlist
   *[other] Already in { $count } playlists
}
menu-manage = Manage…
menu-send-to = Send to { $name }
friend-online-on = Online · { $service }
gallery-share = Share a playlist
gallery-track-menu = Track menu
gallery-palette = Command palette
gallery-invite = Invitation received
gallery-destructive = Destructive confirmation
gallery-replace = Replacing an unavailable track
gallery-theme = Theme received from a friend
gallery-connect = Connecting a service
gallery-update = Update ready
gallery-m-title = Track
gallery-m-title-note = right click on a row
gallery-m-picker-note = submenu with search
gallery-m-unavailable = Unavailable track
gallery-m-unavailable-note = on your service
gallery-m-multi = Multiple selection
gallery-m-multi-note = Shift click, Ctrl click
gallery-m-playlist = Playlist
gallery-m-playlist-note = owner · guest
gallery-m-friend = Friend
gallery-m-friend-note = avatar, activity, list
gallery-m-queue-note = drag to reorder
gallery-m-anchored = Anchored menu
gallery-m-anchored-note = button at the bottom of the screen
gallery-m-anatomy = Anatomy and states
gallery-m-anatomy-note = one item, nine states
gallery-anchor-title = Placement
gallery-anchor-1 = 8 px from the anchor, aligned to the button’s right edge.
gallery-anchor-2 = Not enough room below: the menu opens upwards.
gallery-anchor-3 = Beyond 70 % of the height: internal scrolling.
gallery-keys = ↑ ↓ move · → submenu · ← close submenu · Enter activate · Esc close · A–Z jump by letter
bg-file-error = Cannot read this background: { $error }
bg-video-missing = Video backgrounds need ffmpeg in the PATH.
bg-video-unreadable = ffmpeg could not read this video.
bg-pick-image = Choose a background image
bg-pick-video = Choose a background video
full-lyrics-loading = Looking for lyrics…
full-lyrics-failed = Lyrics unavailable right now
full-lyrics-source-plain = Lyrics provided by { $service } · not synced

## Partage P2P (milestone 9)
sidebar-shared-status = Owner · { $count } members
sidebar-shared-member = Member · { $count } members
sidebar-shared-revoked = Access removed
share-starting = Starting peer-to-peer sharing…
share-failed-title = Sharing could not start
share-not-ready = Sharing is not ready yet
share-error = Sharing error: { $error }
share-forbidden = Not allowed: { $error }
share-copied = Link copied
shared-missing = This shared playlist is not on this device
shared-eyebrow = Shared playlist · { $role }
shared-meta = { $tracks } tracks · { $duration } · { $members } members · { $online } online
shared-add-current = Add current track
shared-empty-title = No tracks yet
shared-empty-body = Play a track from any service, then add it here. Your friends see it as soon as you are both online.
shared-empty-reader = The owner and editors haven’t added anything yet.
shared-revoked = You no longer have access to this playlist. Your local copy stays until you leave it.
invite-single-use = Single use
invite-expiry-note = The link works for 7 days. It contains this device’s address, so the first connection does not need the directory.
invite-link-hint = Choose a role, then create a link to send to a friend.
invite-create-link = Create link
invite-new-link = New link
join-title = Join with a link
join-hint = Paste the invitation link a friend sent you.
join-meta = { $tracks } tracks · offered role: { $role }
join-invalid = This invitation link is invalid or damaged
join-expired = This invitation has expired
edit-title = Edit playlist
edit-description = Description
edit-note = Changes sync to every member, even if they are offline now.
edit-save = Save
conflicts-button = Conflicts · { $count }
conflicts-title = Conflicts
conflicts-intro = Every change is signed by its author and checked before it is applied. Changes refused here are refused the same way on every member’s device.
conflicts-none-title = No conflicts
conflicts-none-body = Every change received was applied.
conflict-row = { $count } changes from { $name }
conflict-not-member = Author is not a member (yet): waiting for their arrival
conflict-read-only = Author is a reader and cannot edit
conflict-revoked = Made after the owner removed or demoted this member
conflict-missing = Depends on changes that are missing or refused
conflicts-rules = How edits merge
conflicts-rule-move = A track deleted by one member while another moves it comes back at its new position, for everyone: the move wins.
conflicts-rule-moves = Two members moving the same track end up with one single position, identical for everyone, without duplicates.
conflicts-rule-revoke = When the owner removes a member, the changes the owner had already seen stay; later ones are refused everywhere.
conflicts-rule-grant = A role granted later only applies to changes made after it.
net-section = Network
net-relay = Relays
net-relay-default = n0 public relays (default)
net-dns = DNS directory
net-relay-note = Leave empty for n0’s defaults, type off to disable, or enter your own iroh-relay URLs and iroh-dns-server host.
net-pseudo = Name shown to members
net-pseudo-placeholder = Your first name or a nickname
net-apply = Apply and restart sharing
net-applied = Saved, sharing is restarting
net-invalid = Invalid setting: { $error }
net-diagnostic = Network diagnostic
net-starting = Starting
net-failed = Error
net-online = Online
net-offline = Offline
net-work-offline = Work offline
net-work-offline-body = No connection to peers. Your edits are kept and sent when you go back online.
net-device = Device key
net-user = User key
net-home-relay = Home relay
net-no-home-relay = None (relays disabled or not reached yet)
net-connected = Connected
net-not-connected = Not connected
net-disabled = Disabled
net-direct = Direct addresses
net-none = None
net-peers = Peers
net-no-peers = No other device shares your playlists yet.
net-sync-now = Sync now
net-connecting = Connecting
net-peer-offline = Offline
sync-ago-now = just now
sync-ago-min = { $n } min ago
sync-ago-h = { $n } h ago

## Écoute synchronisée et social (milestone 10)
crumb-playlists = Playlists
settings-tab-notifications = Notifications
listen-title = Listen together
listen-together = Listen together
listen-together-body = Everyone plays the track with their own account, at the same time.
listen-start-eyebrow = Start a listening session
listen-start = Start a session
listen-start-alone = Start alone
listen-start-with = { $count ->
    [one] Start with 1 friend
   *[other] Start with { $count } friends
}
listen-shared-switch = Shared control for all participants
listen-no-friends = No friends yet: share a playlist first, or start alone and send the link.
listen-via-relay = Via relay
listen-none-title = No listening session
listen-none-body = Start a session from a shared playlist or a friend's page. Invitations you receive also show up here.
listen-synced = Synced · max drift { $ms } ms
listen-drifting = Drifting · up to { $ms } ms
listen-connecting = Connecting to the host…
listen-waiting = Waiting for the host
listen-you-host = You are the host: your controls apply to everyone.
listen-host-drives = The host controls playback. You can suggest and vote for tracks.
listen-shared-control = Shared control: your play, pause and skip apply to everyone.
listen-participants = Participants · { $count }
listen-invite = Invite
listen-host = Host
listen-substitute = { $service } · equivalent version used
listen-version-mismatch = A participant uses another version of Mixtape. Playback may not stay in sync until you all update.
peer-version-older = Older version of Mixtape
peer-version-newer = Newer version of Mixtape
listen-resync = Resync
profile-section = Profile
profile-photo-pick = Choose a photo
profile-photo-change = Change photo
profile-photo-remove = Remove
profile-photo-note = Shown to your friends next to your name. Cropped to a square.
profile-photo-saved = Profile photo updated.
profile-photo-failed = Couldn't use this image: { $error }
listen-make-host = Make host
listen-new-host = { $name } is now the host.
listen-you-are-host = You are now the host.
listen-status-listening = Listening
listen-status-buffering = Buffering
listen-status-paused = Paused
listen-status-drifted = Out of sync
listen-upcoming = Up next
listen-vote = vote
listen-upcoming-empty = Nothing queued after this track.
listen-settings = Session settings
listen-who-controls = Who can control
listen-control-host = Host only
listen-control-all = All participants
listen-missing = Tracks not found
listen-missing-equivalent = Equivalent version
listen-leave = Leave the session
listen-group-radio = Group radio
listen-group-radio-on = On
listen-group-radio-off = Off
listen-group-radio-added = Group radio: { $count } tracks added from the tastes of { $people } listeners.
listen-group-radio-empty = Group radio found nothing to add. It will try again.
listen-end = End the session
listen-local-only = Local files can't be shared in the session.
listen-proposed = Suggested to the host: added to up next.
listen-invite-offline = { $count ->
    [one] 1 friend is offline and didn't get the invitation: send them the link.
   *[other] { $count } friends are offline and didn't get the invitation: send them the link.
}
activity-title = Activity
activity-intro = Everything members did in the playlist, live. Every change can be undone.
activity-all = All
activity-adds = Additions
activity-removes = Removals
activity-listens = Listens
activity-members = Members
activity-today = Today
activity-yesterday = Yesterday
activity-empty = Nothing here yet.
activity-you = You
activity-you-suffix = { $name } · you
activity-adds-by = Tracks added by each member
activity-undo = Undo
activity-created = { $you ->
    [true] created the playlist
   *[other] created the playlist
}
activity-joined = { $you ->
    [true] joined the playlist from a link
   *[other] joined the playlist from a link
}
activity-role = made { $name } { $role }
activity-revoked = removed { $name } from the playlist
activity-added-one = { $you ->
    [true] added a track
   *[other] added a track
}
activity-added = { $you ->
    [true] added { $count } tracks
   *[other] added { $count } tracks
}
activity-removed = { $you ->
    [true] removed
   *[other] removed
}
activity-moved = { $you ->
    [true] moved
   *[other] moved
}
activity-moved-first = to the top
activity-moved-to = to position { $position }
activity-renamed = { $you ->
    [true] renamed the playlist to
   *[other] renamed the playlist to
}
activity-old-name = Previous name: { $name }
activity-description = { $you ->
    [true] changed the description
   *[other] changed the description
}
activity-listened = listened to
activity-with-you = with you
activity-listen-detail = { $minutes ->
    [one] Listen together · 1 minute
   *[other] Listen together · { $minutes } minutes
}
friends-intro = Everyone you share a playlist with. Nothing goes through a server: what they listen to comes from their device when you are both online.
friends-empty-title = No friends yet
friends-empty-body = Invite someone to a shared playlist: they show up here once they join.
friend-common = { $count ->
    [one] 1 playlist in common
   *[other] { $count } playlists in common
}
friend-listening = Listening to { $title }
friend-missing = This friend is no longer in your shared playlists
friend-now = Listening to { $title } · { $artist }
friend-listen-with = Listen with { $name }
friend-invite-playlist = Invite to a playlist
friend-stat-playlists = playlists in common
friend-stat-added = tracks added by { $name }
friend-stat-common = of their tracks you also added
friend-stat-listens = listen-together sessions this week
friend-playlists = Playlists in common
friend-tracks = { $count ->
    [one] 1 track
   *[other] { $count } tracks
}
friend-recent = Recent additions by { $name }
friend-recent-window = Last 7 days
friend-recent-empty = No additions in the last 7 days.
friend-remove-title = Remove { $name } from your friends
friend-remove-body = Leaves the shared playlists you own. Their additions stay.
friend-remove = Remove
friend-invite-title = Invite { $name } to a playlist
friend-invite-body = Choose one of your playlists, then send the invitation link.
friend-invite-none = You don't own any shared playlist yet.
notif-eyebrow = Reliability
notif-title = System notifications
notif-intro = Short, quiet and with a useful action. Grouped by playlist, never more than one notification per minute per friend.
notif-when = When to notify me
notif-pref-joined = A friend joins a playlist
notif-pref-joined-desc = Once per friend per day
notif-pref-added = New tracks added
notif-pref-added-desc = Grouped every 5 minutes
notif-pref-listen = Invitation to listen together
notif-pref-listen-desc = With Join and Ignore actions in the window
notif-pref-conflict = Sync conflict
notif-pref-conflict-desc = Only if it needs a choice
notif-pref-offline = Connection lost
notif-pref-offline-desc = After 60 seconds offline
notif-pref-quiet = Do not disturb during playback
notif-pref-quiet-desc = Shown in the window only
notif-preview = Preview · desktop
notif-preview-count = { $count ->
    [one] 1 notification
   *[other] { $count } notifications
}
notif-preview-empty = Notifications sent show up here.
notif-ignore = Ignore
notif-listen-title = { $name } invites you to listen together
notif-listen-body = Listen together · { $title }.
notif-joined-title = { $name } joined “{ $playlist }”
notif-joined-body = Open the playlist to listen together.
notif-added-title = { $count ->
    [one] { $name } added 1 track
   *[other] { $name } added { $count } tracks
}
notif-added-body = { $list } in “{ $playlist }”.
notif-two = { $a } and { $b }
notif-many = { $count ->
    [one] { $a }, { $b } and 1 more
   *[other] { $a }, { $b } and { $count } more
}
notif-offline-title = Connection lost
notif-offline-body = { $count ->
    [0] Playback continues. Your changes will be sent once you're back online.
    [one] 1 change waits to be sent. Playback continues.
   *[other] { $count } changes wait to be sent. Playback continues.
}

## Données réelles, import et finitions (milestones 8 et 11)
greeting-morning = Good morning, { $name }
greeting-afternoon = Good afternoon, { $name }
home-no-playlists = No playlists yet: create one, join a friend's, or import your Spotify playlists.
home-no-adds = Tracks your friends add to your shared playlists will show up here.
home-reco-more = Show more
home-reco-less = Show less
home-reco-loading = Loading more…
home-reco-end = That is all for now.
home-reco-failed = Could not load more.
home-reco-retry = Retry
peers-pending = { $count ->
    [one] 1 change waiting
   *[other] { $count } changes waiting
}
lib-offline = Offline
lib-local = Local
lib-imported = Local · imported
lib-card-shared = { $tracks } tracks · with { $names }
lib-albums-empty = No albums yet
lib-artists-empty = No artists yet
lib-collections-body = They come from your liked tracks on YouTube Music and Spotify.
lib-liked-count = { $count ->
    [one] 1 liked track
   *[other] { $count } liked tracks
}
import-eyebrow = Import · Spotify data export
import-title-empty = Import from Spotify
import-title-liked = Liked songs
import-title-liked-and = { $count ->
    [one] Liked songs and 1 playlist
   *[other] Liked songs and { $count } playlists
}
import-title-playlists = { $count ->
    [one] 1 playlist
   *[other] { $count } playlists
}
import-intro = Only titles and artists are copied, then each track is found on YouTube Music. No Spotify subscription is needed to listen afterwards.
import-step-files = 1 · Files
import-step-matching = 2 · Matching
import-step-review = 3 · Review
import-step-done = 4 · Done
import-drop-title = Drop the files of your Spotify export
import-drop-body = Request your data from the Privacy page of your Spotify account, then drop Playlist1.json and YourLibrary.json here.
import-choose = Choose files…
import-link-title = Or the link of a public playlist
import-link-body = Copy the link in Spotify (Share › Copy link). A public page lists about a hundred tracks at most.
import-link-go = Add
import-bad-link = This is not a Spotify playlist link.
import-bad-files = Unreadable files: { $files }
import-no-tracks = No playlists in these files.
import-found = Playlists found · { $count }
import-found-none = Nothing yet.
import-destination = Destination
import-dest-mixtape = Mixtape playlists
import-dest-mixtape-body = No Google account. Shareable with your friends.
import-dest-youtube = Also in my YouTube Music library
import-dest-youtube-body = Private playlists. Requires a Google sign-in.
import-dest-youtube-signin = Sign in to Google in the settings to enable this option.
import-start = Start matching
import-matching = Matching in the background
import-matched = Matching done
import-matching-note = Requests are spaced out to avoid being blocked · resumes after an interruption
import-auto = Automatic
import-review = To confirm
import-not-found = Not found
import-review-count = To confirm · { $count }
import-keys = Shortcuts: 1–3 choose, Enter confirm, S skip
import-review-wait = Uncertain tracks will show up here while matching runs.
import-review-none = Nothing to confirm.
import-kind-album = Album
import-kind-single = Single
import-kind-live = Live
import-kind-video = Video
import-ignore = Skip
import-search-other = Search differently…
import-confirm = Confirm
import-search = Search
import-search-for = Search for “{ $title }” by { $artist }
import-search-placeholder = Title and artist
import-search-empty = No results for this search.
import-missing = Not found · { $count }
import-missing-note = They stay in the list with their original Spotify reference, to retry later.
import-missing-title = { $count ->
    [one] 1 track without a match
   *[other] { $count } tracks without a match
}
import-missing-body = { $found } of { $total } tracks were matched on YouTube Music.
import-finish = Finish the import
import-restart = Start over
import-liked-name = Spotify liked songs
import-untitled = Imported playlist
import-done-title = Import finished
import-done-body = { $found } tracks found, { $missing } without a match (kept with their Spotify reference).
import-again = Import something else
import-youtube-failed = Copying to YouTube Music failed: { $error }
key-space = Space
key-shift = Shift
keys-title = Keyboard shortcuts
keys-subtitle = Windows and Linux. On Mac, Ctrl becomes ⌘ and Alt becomes ⌥.
keys-playback = Playback
keys-navigation = Navigation
keys-playlists = Playlists
keys-window = Window
keys-play-pause = Play / pause
keys-next = Next track
keys-previous = Previous track
keys-forward = Forward 5 s
keys-back = Back 5 s
keys-volume = Volume + / −
keys-shuffle = Shuffle
keys-repeat = Repeat
keys-palette = Command palette
keys-search = Search
keys-home = Home
keys-library = Library
keys-queue = Queue
keys-settings = Settings
keys-go-back = Go back
keys-panel = Show this panel
keys-new-playlist = New playlist
keys-add-to = Add to a playlist
keys-remove = Remove the track
keys-move = Move up / down
keys-select-all = Select all
keys-invite = Invite a friend
keys-undo = Undo the change
keys-mini = Mini player
keys-sidebar = Collapse the sidebar
keys-fullscreen = Full screen
keys-lyrics = Lyrics
keys-listen = Listen together
palette-commands = Commands
palette-tracks = Tracks
palette-friends = Friends
palette-new-playlist = New playlist
palette-invite = Invite a friend
palette-diagnostics = Open the network diagnostic
palette-light = Switch to the light theme
palette-dark = Switch to the dark theme
palette-shortcuts = Show the shortcuts
palette-kind-playlist = Playlist
palette-kind-track = Track
palette-kind-friend = Friend
palette-none = No results for “{ $query }”
palette-none-body = Try the name of a playlist, a friend or a track.
palette-navigate = navigate
palette-open = open
palette-close = close
mini-with = { $artist } · with { $names }
mini-listening = { $count ->
    [one] 1 friend listening
   *[other] { $count } friends listening
}
mini-next = Up next
mini-open = Open mixtape
update-available = Version { $version } available
update-download = Download
update-downloading = Downloading { $version }
update-background = In the background, the music keeps playing.
update-progress = { $done } / { $total } MB · { $percent } % about { $seconds } s
update-ready-title = Version { $version } ready
update-ready-body = Restart to install it. Your playlists are already saved.
update-failed = The update could not be completed
ob-headline = Your playlists, shared with your friends.
ob-point-accounts = Everyone listens with their own Spotify, YouTube Music or SoundCloud account.
ob-point-sync = Playlists sync directly between your devices, and merge after a disconnection.
ob-point-private = No mixtape account to create, no audio exchanged.
ob-version = Version { $version }
ob-step = Step { $n } of 3
ob-skip = Skip
ob-back = Back
ob-continue = Continue
ob-finish = Finish
ob-step1-title = Who are you?
ob-step1-sub = A name is enough: no mixtape account is created.
ob-name-note = Your friends will see this name and color in shared playlists.
ob-name-label = Your first name or nickname
ob-color = Color
ob-step2-title = Connect your services
ob-step2-sub = You can add or remove them later in the settings.
ob-spotify-sub = Premium required for playback
ob-yt-sub = Google sign-in for your library
ob-connected = Connected
ob-sc-sub = No account needed, plays from the web
ob-connect = Connect
ob-ready = Ready
ob-enabled = Enabled
ob-step3-title = Where to start?
ob-step3-sub = Pick an option, or skip and explore the home page.
ob-create = Create a playlist
ob-create-body = Start alone, invite your friends later.
ob-create-button = Create
ob-join = Join with a link
ob-join-body = Paste the link a friend sent you.
ob-join-button = Paste
ob-import = Import from Spotify
ob-import-body = Get your existing playlists back.
ob-import-button = Import
wn-eyebrow = v{ $version } · What's new
wn-prev = Previous
wn-next = Next
wn-go = Let's go
wn-1-title = Listen together
wn-1-body = Start a session from a shared playlist: your friends follow the same track at the same moment, each with their own account.
wn-1-a = Only the playback state travels, never the audio
wn-1-b = The host chooses who can pause, skip or add
wn-1-c = No server to install
wn-2-title = Shared playlists and friends
wn-2-a = Activity feed: every change can be undone
wn-2-b = A page for each friend, with your playlists in common
wn-2-c = System notifications, short and grouped
wn-2-body = Edit a playlist together, even offline: everything merges when you reconnect.
wn-3-title = Spotify import
wn-3-body = Drop your Spotify export or paste a public playlist link: each track is found on YouTube Music.
wn-3-a = Resumes automatically after a disconnection
wn-3-b = Keyboard review of uncertain tracks
wn-3-c = The original Spotify reference is kept

## Écrans complétés d'après la maquette (création, édition, conflits, diagnostic, états)
activity-owner = handed ownership to { $name }
activity-links-revoked = revoked the invitation links
np-cover-color = Cover color
np-cover-import = Import an image
np-cover-remove = Remove the image
np-cover-failed = Unreadable image: { $error }
np-desc = Description · optional
np-desc-placeholder = Add a sentence to set the tone
np-visibility = Visibility
np-invite-friends = Invite friends
np-friends-placeholder = Search for a friend
np-note = Everyone listens with their own service. Tracks are matched automatically.
np-name-required = Give the playlist a name to continue.
np-invite-offline = { $count ->
    [one] 1 friend is offline: send them the link.
   *[other] { $count } friends are offline: send them the link.
}
vis-private = Private
vis-friends = Friends
vis-link = Link
vis-private-note = Only invited people can see it.
vis-friends-note = Your friends can find and join it.
vis-link-note = Anyone with the link can join it.
pe-eyebrow = Editing
pe-intro = One page, four blocks. Roles decide what can be changed: an editor sees the details read-only, a reader only sees the participants. Irreversible actions stay apart at the bottom.
pe-details = Details
pe-details-note = Visible to all participants.
pe-read-only = Only the owner changes the details and the rights.
pe-participants = Participants
pe-participants-note = { $count } people · { $online } online. Everyone listens with their own service.
pe-rights = Rights
pe-rights-note = What editors can do.
pe-editors-add = Editors can add tracks
pe-editors-add-note = Readers can only listen.
pe-notify = Notify me when someone adds a track
pe-duplicates = Allow duplicates
pe-duplicates-note = A track already in the playlist is flagged before it is added.
pe-danger = Danger zone
pe-danger-note = These actions affect every participant.
pe-transfer = Transfer ownership
pe-transfer-note = You stay an editor of the playlist.
pe-transfer-choose = Choose a friend
pe-transfer-to = Hand over to { $name }
pe-delete = Delete
pe-delete-note = Deleted for the { $count } participants. Tracks stay in your services. This cannot be undone.
pe-leave-note = Your local copy is removed; the playlist goes on for the others.
pe-confirm-placeholder = Type the name to confirm
pe-unsaved = Unsaved changes · { $fields }
pe-saved = Changes saved
invite-dialog-title = Invite to “{ $title }”
invite-dialog-body = Send the link any way you like. It opens Mixtape directly.
invite-role-editor = Adds, removes, reorders
invite-role-reader = Listens without changing
invite-expires = Expires after
invite-24h = 24 hours
invite-7d = 7 days
invite-never = Never
invite-link-label = Invitation link
invite-link-note = The link holds your device's address and a signed permission. If you are offline, another online member can welcome your friend.
invite-owner-only = Only the owner can create a link.
invite-revoke = Revoke active links ({ $count })
invite-revoked = Links revoked: members already in stay.
invite-done = Done
notif-offer-body = Open the invitation to join the playlist.
changes-crumb = What changed
changes-title = What changed while you were away
changes-offline = { $count ->
    [0] You were offline from { $from } to { $to }. Changes were merged automatically.
    [one] You were offline from { $from } to { $to }. Changes were merged automatically, except one that needs your input.
   *[other] You were offline from { $from } to { $to }. Changes were merged automatically, except { $count } that need your input.
}
changes-since = { $count ->
    [0] Since your last visit ({ $when }), changes were merged automatically.
   *[other] Since your last visit ({ $when }), changes were merged automatically; { $count } need your input.
}
changes-all = { $count ->
    [0] All changes were merged automatically.
   *[other] { $count } changes need your input.
}
changes-conflict-sub = Changed by two people
changes-sync-note = Your choice will be synced with { $names }.
changes-keep = Keep “{ $title }”
changes-remove = Remove “{ $title }”
changes-merged = Merged changes
changes-none = Nothing new.
changes-history = Version history
changes-version = “{ $title }” · { $count } tracks
changes-restore = Restore
changes-how = How merging works
changes-how-body = Each device keeps its list of changes. On reconnection they are replayed in order. A conflict only shows up when two people decided incompatible things about the same track.
merged-eyebrow = Merged changes
merged-title = Two changes crossed
merged-moved = Moved “{ $title }”
merged-position = Position { $from } → { $to }
merged-removed = Removed “{ $title }”
merged-moved-by = { $name } moved it (position { $from } → { $to }).
merged-removed-by = { $name } removed it.
merged-result-kept = Merge result: “{ $title }” stays in the playlist, at its new place.
merged-result-removed = Merge result: “{ $title }” was removed from the playlist.
merged-restore = Restore “{ $title }”
merged-remove = Remove “{ $title }”
merged-keep = Keep the merge
diag-intro = Check that your friends can see you and that your playlists sync. Nothing is sent to a mixtape server.
diag-ok = Everything works
diag-offline = You are working offline
diag-nobody = No friend reachable right now
diag-summary = { $connected } of { $total } devices connected.
diag-peers = Friends' devices
diag-run = Run the diagnostic
diag-services = Services
diag-svc-search-only = Search only
diag-svc-ready = Ready
diag-svc-no-premium = Connected, no Premium (YouTube Music fallback)
diag-svc-off = Not connected
diag-svc-guest = No account (search and playback)
diag-journal = Log
diag-journal-empty = Nothing yet.
journal-connected = Connected to { $who } (direct)
journal-connected-relay = Connected to { $who } (relay)
journal-disconnected = Disconnected from { $who }
journal-failed = { $who } unreachable: { $error }
journal-refused = Connection refused: { $reason }
journal-joined = { $who } joined “{ $playlist }”
journal-online = Back online
journal-offline = Went offline
journal-error = Error: { $message }
pl-empty-title = This playlist is empty
pl-empty-body = Add a first track from any service. Your friends will see it appear live.
pl-empty-add = Add tracks
pl-empty-invite = Invite friends
home-nobody-title = Nobody is listening with you yet
home-nobody-body = Invite a friend by link. They don't need a mixtape account, only their music service.
home-nobody-invite = Invite a friend
home-nobody-later = Later
lib-empty-title = Your library is empty
lib-empty-body = Create a playlist to listen with your friends, or get back the ones you already have on Spotify.
queue-nothing-title = Nothing after this track
queue-nothing-body = Playback will stop at the end of “{ $title }”.
queue-shuffle-all = Shuffle
queue-replay = Replay the queue
search-empty-body = Check the spelling or broaden the search. The connected services were searched.
search-clear = Clear the search
offline-title = { $count ->
    [one] You are offline. 1 change is waiting to be sent.
   *[other] You are offline. { $count } changes are waiting to be sent.
}
offline-body = Playback continues. Everything merges automatically when you are back.
offline-added = “{ $title }” added
offline-removed = “{ $title }” removed
offline-moved = 1 track moved
offline-pending = waiting
svc-expired-title = Your Spotify session expired
svc-expired-body = Spotify tracks play through YouTube Music meanwhile. No data is lost.
svc-reconnect = Reconnect
import-partial = { $done } of { $total } imported
import-retry = Retry
import-see-list = See the list
drag-tracks = { $count } tracks
drop-add = { $count ->
    [one] Release to add 1 track
   *[other] Release to add { $count } tracks
}
drop-read-only = Read-only playlist
drop-title = Drop here to import
drop-body = An .m3u list becomes a local playlist, a Spotify export goes to the import, audio files go to the queue.
ytm-ytdlp-install = Install yt-dlp
ytdlp-title = Install yt-dlp?
ytdlp-body = YouTube does not give a direct link for this track. yt-dlp, a free tool, can fetch it.
ytdlp-detail = It will be downloaded from the project's official releases (about 20 MB), checked, then stored in Mixtape's data folder. Nothing is installed on your system.
ytdlp-install = Download and install
ytdlp-later = Not now
ytdlp-downloading = Downloading yt-dlp…
ytdlp-progress = { $done } / { $total } MB · { $percent }%
ytdlp-failed = yt-dlp could not be installed
ytdlp-retry = Try again
ytdlp-missing = This track needs yt-dlp, which is not installed. You can install it from Settings › Accounts.
ytdlp-unsupported = yt-dlp has no automatic download for this computer: install it yourself, then restart Mixtape.
deezer-enable = Search on Deezer
deezer-enable-desc = Public catalog, no account needed. Deezer tracks play through YouTube Music.

planned-title = Coming soon
planned-body = These services are planned: sign-in comes later. Until then, their tracks received from a friend play through an equivalent on a playable service.
planned-soon = Soon
planned-official = Official
planned-unofficial = Unofficial
auth-applemusic-musickit = MusicKit key from your Apple developer account
auth-tidal-developer = Tidal client ID (developer platform)
auth-tidal-device-code = Device code (another app's client ID)
sp-mode-official = Official (my Spotify app)
sp-mode-unofficial = Unofficial (no Client ID)
sp-unofficial-title = Unofficial access
sp-unofficial-body = Playback goes through librespot, which uses another app's client ID. It may stop working if Spotify changes its protocol, and goes against Spotify's terms of use.
sp-unofficial-note = One sign-in page, no Client ID to create. A Premium account is needed for playback. Playlists and liked tracks are not available in this mode: choose the official mode for those.
sp-signing-in-unofficial = Finish signing in in your browser.
sp-signed-in-unofficial = Connected for playback (unofficial access).
sp-connected-playback = Connected for playback. Credentials are kept in the system vault.
auth-spotify-app = Your own Spotify app (Client ID, PKCE)
auth-spotify-librespot = librespot sign-in (another app's client ID)
full-lyrics-source-words = Lyrics provided by { $service } · synced word by word

invite-friends = Invite a friend
invite-friends-empty = Add friends to invite them here in one click.
invite-friend-send = Invite
invite-friend-sent = Sent
invite-sent-ok = Invitation sent to { $name }.
invite-sent-fail = { $name } is offline: send them the link instead.
invite-or-link = Or share a link

menu-role-header = Role in this playlist
menu-kick = Remove from playlist
menu-ban = Ban from playlist
menu-ban-detail = Cannot be invited back
pl-banned = Banned · { $count }
pl-unban = Unban

## Discord Rich Presence
settings-tab-discord = Discord
discord-eyebrow = Sharing
discord-title = Discord Rich Presence
discord-intro = Show what you are listening to on your Discord profile. Nothing is shared unless you turn it on, and it only goes through the Discord app running on this computer.
discord-enable = Show on Discord
discord-enable-desc = Needs the Discord app to be running
discord-unavailable = This build has no Discord application ID, so Rich Presence cannot be turned on.
discord-show = What to show
discord-show-title = Title
discord-show-title-desc = Otherwise a neutral text takes its place
discord-show-artist = Artist
discord-show-artist-desc = Under the title
discord-show-album = Album
discord-show-album-desc = Shown when hovering the cover
discord-show-artwork = Cover
discord-show-artwork-desc = Otherwise the Mixtape logo
discord-show-progress = Progress
discord-show-progress-desc = Elapsed time and progress bar
discord-show-service = Service
discord-show-service-desc = Small Spotify or YouTube Music icon
discord-show-link = “Listen on…” button
discord-show-link-desc = Opens the track for people who see your profile
discord-behavior = Behavior
discord-keep-paused = Keep while paused
discord-keep-paused-desc = Clears itself after 10 minutes
discord-share-local = Local files
discord-share-local-desc = Also show files from this computer
discord-preview = Preview
discord-preview-listening = Listening to Mixtape
discord-preview-none = With these choices nothing would be shown right now.
discord-hidden-title = Listening to music
discord-paused = Paused
discord-button = Listen on { $service }
discord-sample-title = Sample title
discord-sample-artist = Sample artist
discord-sample-album = Sample album

# --- Settings › Playback -------------------------------------------------------------------
settings-tab-playback = Playback
playback-title = Playback
playback-intro = Crossfade, equalizer, loudness, speed and pitch. Changes apply right away.
crossfade-title = Crossfade
crossfade-enable = Crossfade between tracks
crossfade-enable-desc = The end of a track blends into the start of the next one. The next track has to be ready in time, otherwise it simply follows.
crossfade-length = Length
crossfade-seconds = { $seconds } s
eq-title = Equalizer
eq-enable = Enable the equalizer
eq-enable-desc = Ten bands from 31 Hz to 16 kHz, for every service. Double-click a band to bring it back to zero.
eq-preset = Preset
eq-preset-custom = Custom
eq-preset-flat = Flat
eq-preset-bass-boost = Bass boost
eq-preset-treble-boost = Treble boost
eq-preset-vocal = Vocal
eq-preset-rock = Rock
eq-preset-pop = Pop
eq-preset-jazz = Jazz
eq-preset-classical = Classical
eq-preset-electronic = Electronic
eq-preset-acoustic = Acoustic
eq-preset-loudness = Loudness
eq-preamp = Preamp
eq-db = { $db } dB
eq-reset = Reset
sound-title = Sound
limiter-enable = Prevent clipping
limiter-enable-desc = Keeps the level under full scale, so boosting a band does not distort the sound.
normalize-enable = Even out the volume
normalize-enable-desc = Brings every track to a similar loudness. It is measured while the track plays, so the first seconds are not corrected yet.
speed-title = Speed and pitch
speed-label = Speed
speed-value = { $speed }×
speed-keep-pitch = Keep the pitch
speed-keep-pitch-desc = On: the pitch stays the same when the speed changes. Off: it follows the speed, like a tape.
pitch-label = Pitch
pitch-value = { $semitones } st
speed-reset = Reset
radio-title = Autoplay
radio-enable = Keep playing similar tracks
radio-enable-desc = When the queue ends, Mixtape adds tracks close to the last ones you listened to.

## Settings › System
settings-tab-system = System
system-title = System
system-intro = How Mixtape fits in with your computer: media keys, notification area, shortcuts, history and Last.fm.
system-integration = Integration
system-media-keys = Media keys and system controls
system-media-keys-desc = Play, pause and skip with the keyboard's media keys, and from the system's now-playing panel.
system-tray = Notification-area icon
system-tray-desc = Keep an icon next to the clock with a quick menu (play, pause, skip, quit).
system-shortcuts = Global shortcuts
system-shortcuts-desc = Control playback even when Mixtape is not the active window.
system-shortcuts-list = Ctrl+Alt+Space: play or pause · Ctrl+Alt+Right: next · Ctrl+Alt+Left: previous. (Not available on Wayland.)
history-title = Listening history
history-record = Remember what I listen to
history-record-desc = Keeps a history and statistics on this device only. Turn it off to stop recording; the existing history stays until you clear it.
lastfm-title = Last.fm
lastfm-intro = Send what you listen to to your Last.fm profile. Mixtape ships no Last.fm key: create your own application on last.fm/api and paste its details below.
lastfm-api-key = API key
lastfm-shared = Shared secret
lastfm-username = Last.fm username
lastfm-password = Last.fm password
lastfm-note = Your password is only sent to Last.fm, once, to open a session. It is never saved; the session and the shared secret are stored in your system's vault.
lastfm-connect = Connect
lastfm-connecting = Connecting…
lastfm-disconnect = Disconnect
lastfm-connected = Connected as { $user }. Tracks are scrobbled after half their length (or four minutes).
lastfm-need-fields = Fill in the API key, the shared secret, your username and your password.
lastfm-failed = Could not connect: { $error }
lastfm-session-lost = Last.fm session expired
lastfm-offline = Could not reach Last.fm

## Listening history and statistics
lib-tab-history = History
history-stats-title = Your listening
history-period-week = 7 days
history-period-month = 30 days
history-period-all = All time
history-stat-time = Listening time
history-stat-listens = Tracks played
history-stat-distinct = Different tracks
history-top-artists = Top artists
history-top-tracks = Most played
history-recent = Recently played
history-clear = Clear history
history-empty-title = Nothing here yet
history-empty-body = What you listen to will show up here, with your statistics.
history-off = History is turned off. Turn it back on in Settings › System.
history-listens = { $count ->
    [one] { $count } play
   *[other] { $count } plays
}
history-hours-minutes = { $h } h { $m } min
history-minutes = { $m } min
history-ago-now = just now
history-ago-minutes = { $m } min ago
history-ago-hours = { $h } h ago
history-ago-days = { $d } d ago

## Notices
notice-radio-started = Radio started
notice-radio-body = Similar tracks to { $title } were added to the queue.
notice-radio-failed = Could not find similar tracks

## System integration
tray-show = Open Mixtape
tray-play-pause = Play / Pause
tray-quit = Quit
system-media-failed = Media keys are not available
system-tray-failed = Could not show the notification-area icon
system-shortcuts-failed = Global shortcuts are not available

## Settings › About
settings-tab-about = About
about-title = About Mixtape
about-intro = The version you are running, whether an update is available, and where Mixtape keeps its files.
about-updates = Updates
about-app = Application
about-version = Version
about-channel = Channel
about-platform = Platform
about-config = Settings folder
about-data = Data folder
about-cache = Cache folder
about-logs = Logs folder
about-license = License
about-check = Check for updates
about-checking = Checking…
about-up-to-date = Mixtape is up to date.
about-not-checked = Updates are checked at launch, then every six hours.
about-check-failed = Could not check for updates: { $error }
about-no-feed = This build has no update feed.
about-copy = Copy details
about-source = Source code

## Profiles: who is listening, export and import, cloud backup

settings-tab-profile = Profile
profile-title = Profile
profile-default-name = Me
profile-name-placeholder = Name
profile-intro = Each profile has its own settings, likes, history, accounts and sharing identity. Switching profile restarts Mixtape on the "Who’s listening today?" screen.
profile-switch = Switch profile
profile-save = Save
profile-renamed = Profile renamed.
profile-action-failed = That didn’t work: { $error }
profile-picker-title = Who’s listening today?
profile-manage-title = Manage profiles
profile-add-title = New profile
profile-rename-title = Edit profile
profile-delete-title = Delete this profile?
profile-delete-body = “{ $name }” will lose its settings, likes and listening history on this device. Backups in a cloud folder are not touched.
profile-add = Add profile
profile-create = Create
profile-cancel = Cancel
profile-delete = Delete
profile-manage = Manage profiles
profile-done = Done
profile-import = Import a profile…
profile-import-pick = Choose a profile file
profile-imported-name = Imported profile
profile-imported = “{ $name }” was added.
profile-imported-here = “{ $name }” was added. Use “Switch profile” to open it.
profile-restore-from-cloud = Restore “{ $name }” from the cloud
profile-files-title = Export and import
profile-files-body = A profile file holds your settings, likes, history and picture. It never holds your account sessions, keys or shared playlists, so you can keep it anywhere. Importing adds a new profile and never replaces the one in use.
profile-export = Export this profile…
profile-exported = Profile saved to { $path }.
backup-title = Cloud backup
backup-body = Mixtape saves your profile in a folder that Google Drive, OneDrive, Dropbox, iCloud Drive or any other cloud service keeps in sync. Install that service on your computer, then pick its folder here. On another computer, restore the backup from the same folder.
backup-auto = Back up automatically
backup-auto-body = At launch, every few minutes when something changed, and when Mixtape closes.
backup-folder = Folder: { $path }
backup-no-folder = No folder chosen yet.
backup-choose = Choose a folder…
backup-use = Use { $service }
backup-now = Back up now
backup-pick-folder = Choose the synchronized folder
backup-done = Backup saved.
backup-failed = The backup failed: { $error }
backup-not-yet = Nothing saved yet in this session.
backup-last = Last backup: { $time }
backup-available = Backups of other profiles in this folder
backup-restore = Restore
