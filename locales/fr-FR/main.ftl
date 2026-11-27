# Typographie française : espace insécable (U+00A0) après « et avant » ; ! ? :
# Les tests refusent une espace ordinaire à ces endroits.

language-name = Français

playlist-tracks = { $count ->
    [one] { $count } piste
   *[other] { $count } pistes
}
share-invite = { $friend } vous a invité à « { $playlist } »

## Prototype (milestone 2)

app-name = Mixtape
search-placeholder = Titres, artistes, albums sur les trois services
greeting-evening = Bonsoir, { $name }
proto-title = Prototype GPUI
proto-subtitle = Vérifie les risques techniques avant de construire les écrans.
section-theme = Thème
section-language = Langue
section-colors = Couleurs
section-buttons = Boutons
section-services = Icônes de service
section-type = Typographie
theme-follow-system = Suivre le système
button-primary = Principal
button-secondary = Secondaire
button-quiet = Discret
button-danger = Danger
pseudo-locale = Pseudo-localisation
fonts-status = { $count ->
    [0] Polices de l’interface introuvables : police système utilisée.
   *[other] { $count } fichiers de police chargés.
}
theme-hot-reload = Modifiez un fichier .toml dans { $dir } : le thème se recharge aussitôt.
theme-error = Thème non appliqué : { $error }
glass-title = Surface en verre
glass-body = Surface semi-transparente posée sur le dégradé ambiant. GPUI n’a pas de flou d’arrière-plan : les images de fond sont floutées une fois, au chargement.

## Structure de l'app (milestone 3)

nav-home = Accueil
nav-search = Recherche
nav-library = Bibliothèque
nav-queue = File d’attente
nav-queue-short = File
nav-friends = Amis
nav-settings = Réglages
nav-import = Importer depuis Spotify
sidebar-shared = Playlists partagées
sidebar-new-playlist = Nouvelle playlist
presence-online-direct = En ligne · direct
friends-online = { $count ->
    [one] { $count } ami en ligne
   *[other] { $count } amis en ligne
}
home-added-by-friends = Ajouté par vos amis
player-like = Ajouter aux titres aimés
player-shuffle = Aléatoire
player-previous = Piste précédente
player-play = Lecture
player-pause = Pause
player-next = Piste suivante
player-repeat = Répéter
player-lyrics = Paroles
player-queue = File d’attente
player-volume = Volume
player-position = Position de lecture
player-session = Session · { $count }
player-via = via { $service } · repli depuis { $origin }
screen-soon-title = Bientôt
screen-soon-body = Cet écran arrive dans un prochain milestone. La navigation, la barre latérale et le lecteur fonctionnent déjà.

## Lecture (milestone 4)

provider-local = Fichier local
track-unknown-artist = Artiste inconnu
player-nothing = Rien en lecture
player-add-files = Ajouter des fichiers
player-repeat-all = Répéter la file
player-repeat-one = Répéter ce titre
files-prompt = Choisir des fichiers audio
files-analyzing = { $count ->
    [one] Analyse de { $count } fichier…
   *[other] Analyse de { $count } fichiers…
}
audio-unavailable = Sortie audio indisponible
playback-error = Impossible de lire ce titre
home-your-files = Vos fichiers
home-files-empty-title = Aucun fichier pour l’instant
home-files-empty-body = Ajoutez des fichiers audio ou déposez-les sur la fenêtre. Les services de streaming arrivent aux prochains milestones.
home-preview = Aperçu
queue-count = { $count ->
    [one] { $count } titre · { $duration }
   *[other] { $count } titres · { $duration }
}
queue-empty-title = La file d’attente est vide
queue-empty-body = Ajoutez des fichiers audio, ou déposez des fichiers et des dossiers sur la fenêtre.
queue-remove = Retirer de la file
queue-drag-hint = Glissez un titre sur un autre pour le déplacer.
