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
