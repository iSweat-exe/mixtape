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
like-local-unsupported = Les fichiers locaux ne peuvent pas encore être aimés.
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
player-session = Amis · { $count }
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

## Recherche et SoundCloud (milestone 5)

search-hint = Échap
search-all = Tous
search-best = Meilleur résultat
search-tracks = Titres
search-loading = Recherche…
search-idle-title = Cherchez sur vos services
search-idle-body = Tapez au moins deux caractères. Les titres viennent de YouTube Music, et de SoundCloud s’il est configuré. Collez un lien de piste Spotify pour l’écouter via YouTube Music.
search-no-results = Aucun titre sur ce service pour cette recherche.
search-not-configured-title = SoundCloud n’est pas configuré
search-not-configured-body = Ajoutez votre propre clé SoundCloud, ou un client_id, dans Réglages › Comptes.
search-open-settings = Ouvrir les réglages
search-soon = Arrive dans un prochain milestone
search-track-meta = Titre · { $artist } · { $duration }
search-play = Lire
queue-add = Ajouter à la file
settings-tab-appearance = Apparence
settings-tab-language = Langue
settings-tab-accounts = Comptes
settings-theme = Thème
settings-language-ui = Langue de l’interface
sc-status-off = Non configuré
sc-status-official = API officielle
sc-status-web = Non officiel
sc-mode-off = Désactivé
sc-mode-official = API officielle (votre clé)
sc-mode-web = client_id saisi (non officiel)
sc-client-id = Identifiant de l’application
sc-secret = Secret de l’application
sc-secret-note = Le secret est rangé dans le coffre du système, jamais dans le fichier de réglages.
sc-official-note = Demande votre propre application SoundCloud (compte Artist Pro), créée sur developers.soundcloud.com.
sc-web-id = client_id
sc-web-warning-title = Mode non officiel
sc-web-warning = Utilise l’API du site SoundCloud avec un client_id que vous fournissez. L’accès peut cesser à tout moment et peut contrevenir aux conditions d’utilisation de SoundCloud.
sc-save = Enregistrer et tester
sc-test-ok = SoundCloud a répondu avec { $count } résultats.
sc-test-failed = SoundCloud a refusé : { $error }
sc-saved-off = SoundCloud est désactivé.
sc-save-failed = Enregistrement impossible : { $error }

## Accueil et recherche fidèles à la maquette

status-spotify-off = Spotify · non connecté
status-spotify-premium = Spotify · Premium
status-spotify-fallback = Spotify · via YouTube Music
status-ytmusic = YouTube Music
status-sc-web = SoundCloud · web
status-sc-api = SoundCloud · API
status-sc-off = SoundCloud · non connecté
status-deezer = Deezer · recherche
peers-title = Pairs
peers-synced = Tout est à jour
peers-note = Les modifications faites hors ligne fusionnent automatiquement à la reconnexion. Aucune piste audio ne circule entre amis.
peer-direct = Connexion directe
peer-relay = Via relais
peer-seen = { $days ->
    [one] Vu il y a { $days } jour
   *[other] Vu il y a { $days } jours
}
search-artists = Artistes
search-albums = Albums
search-singles = EP et singles
search-kind-songs = Titres
search-sort-by = Trier par
search-sort-relevance = Pertinence
search-sort-name = Nom
search-sort-title = Titre
search-sort-artist = Artiste
search-sort-year = Plus récents
search-sort-duration = Durée
search-release-single = Single
search-release-ep = EP
search-kind-empty-title = Rien de ce type
search-kind-empty-body = Essayez un autre type ci-dessus, ou une autre recherche.
search-artist-meta = { $count ->
    [one] { $count } piste dans les résultats
   *[other] { $count } pistes dans les résultats
}

## YouTube Music et repli entre services

fallback-not-found = Ce titre est introuvable sur YouTube Music.
fallback-uncertain-title = Correspondance à confirmer
fallback-uncertain-body = « { $original } » ne peut pas être lu sur { $service }. Sur YouTube Music, le plus proche est « { $candidate } » (ressemblance { $score } %).
fallback-accept = Lire celle-ci
fallback-other = Autre proposition ({ $index }/{ $count })
fallback-skip = Passer ce titre
ytm-session-expired = La session Google a expiré. Reconnectez-vous dans Réglages › Comptes.
ytm-login-window = Connexion à YouTube Music
ytm-signed-in = Compte Google connecté.
ytm-sign-in-cancelled = Connexion annulée.
ytm-signed-out = Compte Google déconnecté.
ytm-status-signed-in = Connecté
ytm-status-anonymous = Sans compte
ytm-sign-in = Se connecter avec Google
ytm-sign-out = Se déconnecter
ytm-account-note = La recherche et l’écoute marchent sans compte. La connexion Google, dans une fenêtre temporaire, sert à la bibliothèque ; la session est gardée dans le coffre du système. Mode non officiel : un changement chez YouTube peut le casser.
ytm-ytdlp-found = yt-dlp est installé : il prend le relais quand YouTube refuse le flux direct.
ytm-ytdlp-missing = yt-dlp n’est pas installé. Beaucoup de titres en ont besoin pour jouer : installez-le ici, ou laissez Mixtape le proposer quand un titre en a besoin.
ytm-library-signed-out-title = Votre bibliothèque YouTube Music
ytm-library-signed-out-body = Connectez votre compte Google pour retrouver vos playlists et vos titres aimés.
ytm-library-empty-title = Bibliothèque vide
ytm-library-empty-body = Les playlists et les titres aimés de votre compte YouTube Music apparaîtront ici.
ytm-library-playlists = Playlists
ytm-library-liked = Titres aimés
browse-back = Retour
browse-error = Impossible de charger cette page
browse-retry = Réessayer
browse-play-all = Tout lire
browse-artist = Artiste
browse-artist-meta = { $songs ->
    [one] 1 titre populaire
   *[other] { $songs } titres populaires
} · { $albums ->
    [one] 1 album
   *[other] { $albums } albums
}
browse-top-songs = Titres populaires
browse-album = Album
browse-playlist = Playlist
browse-album-meta = { $count ->
    [one] 1 titre
   *[other] { $count } titres
}, { $duration }

## File d’attente

queue-clear = Vider la file
queue-now-playing = En cours de lecture
queue-via = via { $service }
queue-added-title = Ajouté à la file
queue-added-meta = { $count ->
    [one] 1 piste
   *[other] { $count } pistes
} · lues avant la suite de la playlist
queue-next = Ensuite
queue-next-from = Ensuite · { $title }
queue-open-artist = Ouvrir l’artiste
queue-open-album = Ouvrir l’album
queue-open-playlist = Ouvrir la playlist
queue-nothing-next = Rien d’autre à lire après ce titre.
player-via-fallback = via { $service } · repli depuis { $origin }
session-title = Session d’écoute
session-participants = { $count ->
    [one] 1 participant
   *[other] { $count } participants
}
session-you = { $name } (vous)
session-host = Hôte
session-live = Écoute en direct
session-relay = Via relais · léger décalage
session-shared = Contrôle partagé
session-shared-body = Chacun peut ajouter, passer et réordonner.
session-leave = Quitter la session
field-show = Afficher
field-hide = Masquer

## Spotify (milestone 6)

sp-status-off = Non connecté
sp-status-premium = Premium · lecture directe
sp-status-free = Compte gratuit
sp-status-web-only = Bibliothèque seulement
sp-account-note = Mixtape lit Spotify avec votre propre application Spotify : créez-la sur developer.spotify.com (Dashboard › Create app, cochez « Web API »), puis collez son Client ID ici. Aucun secret n’est demandé. La lecture directe demande un compte Premium ; sinon, vos titres passent par YouTube Music.
sp-client-id = Client ID de votre application Spotify
sp-client-id-placeholder = 32 caractères, par exemple 1a2b3c…
sp-redirect-note = Dans les réglages de l’application Spotify, ajoutez cette adresse de redirection : { $uri }
sp-client-id-missing = Collez d’abord le Client ID de votre application Spotify.
sp-sign-in = Se connecter à Spotify
sp-sign-out = Se déconnecter
sp-cancel = Annuler
sp-signing-in = Terminez la connexion dans le navigateur. Avec un compte Premium, une seconde page s’ouvre ensuite pour la lecture.
sp-signed-in = Connecté en tant que { $name }.
sp-sign-in-cancelled = Connexion annulée.
sp-signed-out = Compte Spotify déconnecté.
sp-session-expired = La connexion Spotify a expiré. Reconnectez-vous dans Réglages › Comptes.
sp-connected-as = Connecté en tant que { $name }. Jetons et identifiants sont gardés dans le coffre du système.
sp-free-title = Lecture Spotify réservée aux comptes Premium
sp-free-body = Spotify ne permet pas la lecture hors de son application pour un compte gratuit. Vos playlists et vos titres likés restent disponibles : Mixtape les joue via YouTube Music.
sp-premium-required = Ce compte n’est pas Premium : la lecture passera par YouTube Music.
sp-playback-unavailable = Lecture directe indisponible : les titres passeront par YouTube Music.
sp-playback-failed = Connexion de la lecture impossible ({ $error }). Les titres passeront par YouTube Music.
sp-playback-error-title = Lecture Spotify indisponible
sp-library-signed-out-title = Votre bibliothèque Spotify
sp-library-signed-out-body = Connectez votre compte dans les réglages pour retrouver vos playlists et vos titres likés.
sp-open-settings = Ouvrir les réglages
sp-library-fallback-title = Lecture via YouTube Music
sp-library-fallback-body = Sans Premium, chaque titre Spotify est rejoué depuis YouTube Music.
sp-library-empty-title = Bibliothèque vide
sp-library-empty-body = Les playlists et les titres likés de votre compte Spotify apparaîtront ici.
sp-playlist-empty-title = Playlist vide
sp-playlist-empty-body = Cette playlist ne contient aucun titre lisible (épisodes et fichiers locaux sont ignorés).
sp-playlist-subtitle = { $count ->
    [one] { $owner } · 1 titre
   *[other] { $owner } · { $count } titres
}
sp-liked-context = Titres likés Spotify

## Maquettes Réglages, Bibliothèque, Playlist, lecteur plein écran, dialogues et menus

you = vous
you-capital = Vous
presence-offline = Hors ligne
dialog-cancel = Annuler
dialog-close = Fermer
decimal-separator = ,
percent = { $value } %
pixels = { $value } px
duration-hm = { $h } h { $m }
duration-m = { $m } min
key-enter = Entrée
key-alt-enter = Alt Entrée
key-alt-up = Alt ↑
key-alt-down = Alt ↓
key-ctrl-c = Ctrl C
key-delete = Suppr
key-escape = Échap
settings-tab-network = Réseau
settings-background = Arrière-plan
settings-background-body = Visible derrière la barre latérale, les cartes et le lecteur. Il fait partie du thème et peut voyager avec lui.
settings-live-preview = Aperçu en direct
theme-kind-dark = Sombre
theme-kind-light = Clair
theme-sub-default = { $kind } · défaut
theme-sub-user = { $kind } · thème utilisateur
theme-file-error = { $error }. Le thème précédent est conservé ; le fichier est relu dès qu’il change.
bg-artwork = Pochette
bg-artwork-sub = Piste en cours
bg-image = Image
bg-image-sub = JPG, PNG, WebP
bg-video = Vidéo
bg-video-sub = MP4, WebM en boucle
bg-visualizer = Visualiseur
bg-visualizer-sub = Flou, suit le son
bg-gradient = Dégradé
bg-gradient-sub = Couleurs du thème
bg-plain = Uni
bg-plain-sub = Surface seule
bg-dim = Assombrir
bg-blur = Flou
sw-accent = Accent tiré de la pochette
sw-accent-body = Remplace l’accent du thème pendant la lecture
sw-motion = Réduire les animations
sw-motion-body = Arrière-plan figé, transitions courtes
sw-system-body = Clair ou sombre, comme le système
preview-artwork = La pochette en cours, agrandie et floutée, change en fondu à chaque piste. L’accent peut aussi en être dérivé, avec un garde-fou de contraste.
preview-image = Une image du dossier du thème, voilée et floutée une fois au chargement.
preview-video = Une vidéo en boucle du dossier du thème, figée si les animations sont réduites.
preview-gradient = Deux halos doux aux couleurs du thème dérivent lentement derrière l’interface.
preview-visualizer = Des barres audio floutées qui bougent avec la musique, derrière l'interface.
preview-plain = La surface du thème seule, sans halo ni image.
toml-dim = voile noir
toml-blur = px, calculé au chargement
lang-system = Langue du système
lang-detected = { $name } (détecté)
lang-fr = Français
lang-en = Anglais
full-close = Fermer le lecteur
full-lyrics = Paroles
full-credits = Crédits
full-lyrics-source = Paroles fournies par { $service } · synchronisées localement
full-no-lyrics = Pas de paroles pour cette piste
full-no-lyrics-body = Les paroles synchronisées s’afficheront ici quand un service les fournit.
full-up-next = À suivre
full-queue-empty = Rien après cette piste.
credits-title = Titre
credits-artist = Artiste
credits-album = Album
credits-source = Source
credits-duration = Durée
lib-tab-playlists = Playlists
lib-tab-albums = Albums
lib-tab-artists = Artistes
lib-filter-all = Toutes
lib-filter-shared = Partagées
lib-filter-local = Locales
lib-filter-imported = Importées
lib-sort = Tri : { $sort }
lib-sort-recent = Récemment jouées
lib-sort-name = Nom
lib-sort-size = Taille
lib-pinned = Épinglée
lib-tracks = { $count ->
    [one] 1 piste
   *[other] { $count } pistes
}
lib-services = { $count ->
    [one] 1 service
   *[other] { $count } services
}
lib-liked-meta = { $tracks ->
    [one] 1 piste
   *[other] { $tracks } pistes
} · { $services ->
    [one] 1 service
   *[other] { $services } services
}
lib-card-meta = { $tracks ->
    [one] 1 piste
   *[other] { $tracks } pistes
} · { $duration }
lib-online = { $count } en ligne
lib-on-device = Sur cet appareil
lib-imported-from = Importée de { $service }
lib-files = Fichiers sur cet appareil
lib-liked-empty-title = Aucun titre aimé pour l’instant
lib-liked-empty-body = Aimez des titres sur YouTube Music ou Spotify : ils apparaîtront ici.
lib-liked-signed-out = Connectez YouTube Music ou Spotify pour voir vos titres aimés.
lib-collections-soon = Les albums et artistes de vos services arriveront dans un prochain jalon.
pl-eyebrow-owner = Playlist partagée · vous êtes propriétaire
pl-eyebrow-shared = Playlist partagée
pl-eyebrow-local = Playlist locale
pl-eyebrow-imported = Playlist importée
pl-meta = { $tracks ->
    [one] 1 piste
   *[other] { $tracks } pistes
} · { $duration }
pl-peers-online = { $count ->
    [one] 1 pair en ligne · à jour
   *[other] { $count } pairs en ligne · à jour
}
pl-peers-offline = Aucun pair en ligne
pl-play = Lecture
pl-pause = Pause
pl-resume = Reprendre
pl-shuffle = Aléatoire
pl-invite = Inviter
pl-together = Écouter ensemble
pl-filter = Filtrer la playlist
pl-col-title = Titre
pl-col-source = Source
pl-col-added = Ajouté par
pl-col-duration = Durée
pl-read-via = lu via { $service }
pl-needs-premium = Spotify Premium requis pour vous. Équivalent trouvé sur YouTube Music ({ $score } %).
pl-pending = Ajoutée hors ligne · sera partagée à la reconnexion
pl-use = Utiliser
pl-compare = Comparer
pl-members = Membres · { $count }
pl-devices = { $count ->
    [one] 1 appareil
   *[other] { $count } appareils
}
pl-history = Historique
pl-history-clear = Tout effacer
pl-history-empty = Rien de nouveau depuis votre arrivée.
pl-history-remove = Retirer de l’historique
role-owner = Propriétaire
role-editor = Éditeur
role-editor-f = Éditrice
role-reader = Lecteur
role-reader-f = Lectrice
np-title = Nouvelle playlist
np-name = Nom
np-name-placeholder = Road trip, dîner du dimanche…
np-color = Couleur
np-shared = Partagée
np-shared-body = Invitez des amis ensuite.
np-local = Locale
np-local-body = Reste sur cet appareil.
np-create = Créer la playlist
atp-title = Ajouter à une playlist
atp-search = Chercher une playlist
atp-confirm = { $count ->
    [0] Ajouter
    [one] Ajouter à 1 playlist
   *[other] Ajouter à { $count } playlists
}
atp-meta-shared = { $tracks } pistes · { $members ->
    [one] 1 membre
   *[other] { $members } membres
}
atp-meta-local = { $tracks } pistes · locale
share-title = Partager « { $title } »
share-copy = Copier
share-expiry = Le lien expire
share-expiry-7d = Dans 7 jours
share-role = Rôle proposé
share-members = Membres · { $count }
share-you = { $name } (vous)
share-remove = Retirer de la playlist
palette-placeholder = Chercher ou taper une commande
palette-playlists = Playlists
palette-actions = Actions
palette-create = Créer « { $query } » comme nouvelle playlist
palette-search = Chercher « { $query } » sur les trois services
out-title = Sortie audio
out-default = Par défaut du système
out-format = { $khz } kHz · { $channels } canaux
out-none = Aucune sortie audio trouvée
invite-title = { $name } vous invite à « { $playlist } »
invite-meta = { $tracks } pistes · { $members } membres · rôle proposé : { $role }
invite-body = Vous pourrez ajouter, retirer et réordonner les pistes. Une copie est gardée sur cet appareil et reste disponible hors ligne.
invite-decline = Refuser
invite-join = Rejoindre
delete-title = Supprimer « { $title } » ?
delete-for-all = Pour tout le monde
delete-for-all-body = { $count ->
    [one] L’autre membre la perdra à sa prochaine connexion.
   *[other] Les { $count } autres membres la perdront à leur prochaine connexion.
}
delete-for-me = Seulement pour moi
delete-for-me-body = Vous quittez la playlist ; elle continue chez les autres.
delete-confirm-all = Supprimer pour tous
delete-confirm-me = Quitter la playlist
replace-title = Écouter une autre version ?
replace-premium = Premium requis
replace-score = { $score } %
replace-remember = Retenir ce choix sur cet appareil (la playlist partagée ne change pas)
replace-skip = Passer la piste
replace-use = Écouter cette version
theme-shared-title = { $name } partage le thème « { $theme } »
theme-shared-kind = { $kind } · contraste du texte { $contrast }:1
theme-shared-image = Fond : image
theme-shared-safe = Des couleurs et une image, aucun code exécutable
theme-shared-ignore = Ignorer
theme-shared-try = Essayer
theme-shared-install = Installer
connect-sp-title = Lire les pistes Spotify
connect-sp-sub = Un compte Premium est nécessaire pour la lecture
connect-premium = J’ai Premium
connect-premium-body = Connexion dans votre navigateur. Identifiants gardés dans le coffre du système.
connect-free = Pas de Premium
connect-free-body = Les pistes Spotify seront lues via YouTube Music quand un équivalent existe.
connect-unofficial = Accès non officiel. Il peut cesser de fonctionner si Spotify change son protocole.
update-version = Version
update-ready = prête
update-body = Redémarrer pour l’installer. La lecture reprendra à { $position }, vos playlists sont déjà enregistrées.
update-later = Au prochain lancement
update-restart = Redémarrer
menu-play-now = Lire maintenant
menu-play-next = Lire ensuite
menu-add-queue = Ajouter à la file
menu-add-playlist = Ajouter à une playlist
menu-add-to = Ajouter à…
menu-add-named = Ajouter « { $title } »
menu-save-spotify = Enregistrer dans Spotify
menu-save-spotify-detail = Sera ajouté à vos titres likés
menu-listen-on = Écouter dans…
menu-opens-browser = S’ouvre dans le navigateur
menu-view-artist = Voir l’artiste
menu-view-album = Voir l’album
menu-share = Partager
menu-copy-link = Copier le lien
menu-remove-playlist = Retirer de la playlist
menu-unavailable-notice = Indisponible sur Spotify. Disponible sur YouTube Music et SoundCloud.
menu-play-on = Lire sur { $service }
menu-find-equivalent = Chercher une version équivalente
menu-notify = Signaler à { $name }
menu-selected = { $count ->
    [one] 1 titre sélectionné
   *[other] { $count } titres sélectionnés
}
menu-move-up = Déplacer vers le haut
menu-move-down = Déplacer vers le bas
menu-remove-n = { $count ->
    [one] Retirer 1 titre
   *[other] Retirer { $count } titres
}
menu-move-first = Placer en premier
menu-move-last = Placer en dernier
menu-remove-queue = Retirer de la file
menu-play = Lire
menu-shuffle = Lire en aléatoire
menu-sync = Écoute synchronisée
menu-sync-with = Avec { $names }
menu-edit = Modifier les détails
menu-invite = Inviter des amis
menu-copy-invite = Copier le lien d’invitation
menu-members = Voir les participants
menu-owner-only = Réservé au propriétaire
menu-pin = Épingler en haut
menu-leave = Quitter la playlist
menu-delete-playlist = Supprimer la playlist
menu-delete = Supprimer
menu-profile = Voir le profil
menu-listen-with = Écouter avec { $name }
menu-listen-with-detail = Rejoint { $playlist }
menu-send-playlist = Envoyer une playlist
menu-invite-to = Inviter dans une playlist
menu-mute = Notifications en sourdine
menu-unfriend = Retirer des amis
menu-block = Bloquer
menu-new-playlist = Nouvelle playlist…
menu-already-in = { $count ->
    [one] Déjà dans 1 playlist
   *[other] Déjà dans { $count } playlists
}
menu-manage = Gérer…
menu-send-to = Envoyer à { $name }
friend-online-on = En ligne · { $service }
gallery-share = Partager une playlist
gallery-track-menu = Menu d’une piste
gallery-palette = Palette de commandes
gallery-invite = Invitation reçue
gallery-destructive = Confirmation destructive
gallery-replace = Remplacement d’une piste indisponible
gallery-theme = Thème reçu d’un ami
gallery-connect = Connexion à un service
gallery-update = Mise à jour prête
gallery-m-title = Titre
gallery-m-title-note = clic droit sur une ligne
gallery-m-picker-note = sous-menu avec recherche
gallery-m-unavailable = Titre indisponible
gallery-m-unavailable-note = sur votre service
gallery-m-multi = Sélection multiple
gallery-m-multi-note = Maj clic, Ctrl clic
gallery-m-playlist = Playlist
gallery-m-playlist-note = propriétaire · invité
gallery-m-friend = Ami
gallery-m-friend-note = avatar, activité, liste
gallery-m-queue-note = glisser pour réordonner
gallery-m-anchored = Menu ancré
gallery-m-anchored-note = bouton en bas d’écran
gallery-m-anatomy = Anatomie et états
gallery-m-anatomy-note = une entrée, neuf états
gallery-anchor-title = Positionnement
gallery-anchor-1 = 8 px de l’ancre, aligné à droite du bouton.
gallery-anchor-2 = Pas assez de place sous : le menu s’ouvre vers le haut.
gallery-anchor-3 = Au-delà de 70 % de la hauteur : défilement interne.
gallery-keys = ↑ ↓ naviguer · → sous-menu · ← fermer le sous-menu · Entrée activer · Échap fermer · A–Z saut par lettre
bg-file-error = Impossible de lire ce fond : { $error }
bg-video-missing = Le fond vidéo a besoin de ffmpeg dans le PATH.
bg-video-unreadable = ffmpeg n’a pas pu lire cette vidéo.
bg-pick-image = Choisir une image de fond
bg-pick-video = Choisir une vidéo de fond
full-lyrics-loading = Recherche des paroles…
full-lyrics-failed = Paroles indisponibles pour l’instant
full-lyrics-source-plain = Paroles fournies par { $service } · non synchronisées

## Partage P2P (milestone 9)
sidebar-shared-status = Propriétaire · { $count } membres
sidebar-shared-member = Membre · { $count } membres
sidebar-shared-revoked = Accès retiré
share-starting = Démarrage du partage entre pairs…
share-failed-title = Le partage n’a pas pu démarrer
share-not-ready = Le partage n’est pas encore prêt
share-error = Erreur de partage : { $error }
share-forbidden = Action non autorisée : { $error }
share-copied = Lien copié
shared-missing = Cette playlist partagée n’est pas sur cet appareil
shared-eyebrow = Playlist partagée · { $role }
shared-meta = { $tracks } pistes · { $duration } · { $members } membres · { $online } en ligne
shared-add-current = Ajouter la piste en cours
shared-empty-title = Aucune piste pour l’instant
shared-empty-body = Lancez une piste de n’importe quel service, puis ajoutez-la ici. Vos amis la voient dès que vous êtes en ligne en même temps.
shared-empty-reader = Le propriétaire et les éditeurs n’ont encore rien ajouté.
shared-revoked = Vous n’avez plus accès à cette playlist. Votre copie locale reste jusqu’à ce que vous la quittiez.
invite-single-use = Usage unique
invite-expiry-note = Le lien vaut 7 jours. Il contient l’adresse de cet appareil : la première connexion ne dépend pas de l’annuaire.
invite-link-hint = Choisissez un rôle, puis créez un lien à envoyer à un ami.
invite-create-link = Créer le lien
invite-new-link = Nouveau lien
join-title = Rejoindre par un lien
join-hint = Collez le lien d’invitation qu’un ami vous a envoyé.
join-meta = { $tracks } pistes · rôle proposé : { $role }
join-invalid = Ce lien d’invitation est invalide ou abîmé
join-expired = Cette invitation a expiré
edit-title = Modifier la playlist
edit-description = Description
edit-note = Les changements se synchronisent chez tous les membres, même s’ils sont hors ligne en ce moment.
edit-save = Enregistrer
conflicts-button = Conflits · { $count }
conflicts-title = Conflits
conflicts-intro = Chaque modification est signée par son auteur et vérifiée avant d’être appliquée. Ce qui est refusé ici l’est de la même façon chez tous les membres.
conflicts-none-title = Aucun conflit
conflicts-none-body = Toutes les modifications reçues ont été appliquées.
conflict-row = { $count } modifications de { $name }
conflict-not-member = Auteur pas (encore) membre : en attente de son arrivée
conflict-read-only = Auteur lecteur, sans droit de modification
conflict-revoked = Faites après que le propriétaire a retiré ou rétrogradé ce membre
conflict-missing = Dépend de modifications absentes ou refusées
conflicts-rules = Comment les modifications se fusionnent
conflicts-rule-move = Une piste supprimée par un membre pendant qu’un autre la déplace réapparaît à sa nouvelle place, chez tout le monde : le déplacement l’emporte.
conflicts-rule-moves = Deux membres qui déplacent la même piste obtiennent une seule position finale, identique pour tous, sans doublon.
conflicts-rule-revoke = Quand le propriétaire retire un membre, les modifications qu’il avait déjà reçues restent ; les suivantes sont refusées partout.
conflicts-rule-grant = Un rôle accordé après coup ne vaut que pour les modifications qui suivent.
net-section = Réseau
net-relay = Relais
net-relay-default = Relais publics n0 (par défaut)
net-dns = Annuaire DNS
net-relay-note = Laissez vide pour les valeurs de n0, tapez off pour désactiver, ou indiquez vos propres URL iroh-relay et l’hôte de votre iroh-dns-server.
net-pseudo = Nom montré aux membres
net-pseudo-placeholder = Votre prénom ou un pseudo
net-apply = Appliquer et redémarrer le partage
net-applied = Enregistré, le partage redémarre
net-invalid = Réglage invalide : { $error }
net-diagnostic = Diagnostic réseau
net-starting = Démarrage
net-failed = Erreur
net-online = En ligne
net-offline = Hors ligne
net-work-offline = Travailler hors ligne
net-work-offline-body = Aucune connexion aux pairs. Vos modifications sont gardées et envoyées au retour en ligne.
net-device = Clé de l’appareil
net-user = Clé d’utilisateur
net-home-relay = Relais de rattachement
net-no-home-relay = Aucun (relais désactivés ou pas encore joints)
net-connected = Connecté
net-not-connected = Non connecté
net-disabled = Désactivé
net-direct = Adresses directes
net-none = Aucune
net-peers = Pairs
net-no-peers = Aucun autre appareil ne partage encore vos playlists.
net-sync-now = Synchroniser maintenant
net-connecting = Connexion…
net-peer-offline = Hors ligne
sync-ago-now = à l’instant
sync-ago-min = il y a { $n } min
sync-ago-h = il y a { $n } h

## Écoute synchronisée et social (milestone 10)
crumb-playlists = Playlists
settings-tab-notifications = Notifications
listen-title = Écoute synchronisée
listen-together = Écouter ensemble
listen-together-body = Chacun lit la piste avec son propre compte, en même temps.
listen-start-eyebrow = Démarrer une session d'écoute
listen-start = Démarrer une session
listen-start-alone = Démarrer seul
listen-start-with = { $count ->
    [one] Démarrer avec 1 ami
   *[other] Démarrer avec { $count } amis
}
listen-shared-switch = Contrôle partagé pour tous les participants
listen-no-friends = Pas encore d'amis : partagez d'abord une playlist, ou démarrez seul et envoyez le lien.
listen-via-relay = Via relais
listen-none-title = Aucune session d'écoute
listen-none-body = Démarrez une session depuis une playlist partagée ou la fiche d'un ami. Les invitations reçues s'affichent aussi ici.
listen-synced = Synchronisé · écart maximal { $ms } ms
listen-drifting = Décalage · jusqu'à { $ms } ms
listen-connecting = Connexion à l'hôte…
listen-waiting = En attente de l'hôte
listen-you-host = Vous êtes l’hôte : vos commandes s’appliquent à tous.
listen-host-drives = L’hôte pilote la lecture. Vous pouvez proposer et voter pour des titres.
listen-shared-control = Contrôle partagé : lecture, pause et titre suivant s’appliquent à tous.
listen-participants = Participants · { $count }
listen-invite = Inviter
listen-host = Hôte
listen-substitute = { $service } · version équivalente utilisée
listen-version-mismatch = Un participant utilise une autre version de Mixtape. La lecture peut se désynchroniser tant que vous n’avez pas tous mis à jour.
peer-version-older = Ancienne version de Mixtape
peer-version-newer = Version de Mixtape plus récente
listen-make-host = Passer l’hôte
listen-new-host = { $name } est maintenant l’hôte.
listen-you-are-host = Vous êtes maintenant l’hôte.
profile-section = Profil
profile-photo-pick = Choisir une photo
profile-photo-change = Changer de photo
profile-photo-remove = Retirer
profile-photo-note = Visible par vos amis à côté de votre nom. Recadrée au carré.
profile-photo-saved = Photo de profil mise à jour.
profile-photo-failed = Impossible d’utiliser cette image : { $error }
listen-resync = Resynchroniser
listen-status-listening = Écoute
listen-status-buffering = Mise en mémoire
listen-status-paused = En pause
listen-status-drifted = Décalée
listen-upcoming = Prochains titres
listen-vote = vote
listen-upcoming-empty = Rien d’autre dans la file après ce titre.
listen-settings = Réglages de la session
listen-who-controls = Qui peut contrôler
listen-control-host = Hôte seulement
listen-control-all = Tous les participants
listen-missing = Titres introuvables
listen-missing-equivalent = Version équivalente
listen-leave = Quitter la session
listen-group-radio = Radio de groupe
listen-group-radio-on = Activée
listen-group-radio-off = Désactivée
listen-group-radio-added = Radio de groupe : { $count } titres ajoutés d’après les goûts de { $people } participants.
listen-group-radio-empty = La radio de groupe n’a rien trouvé à ajouter. Elle réessaiera.
listen-end = Terminer la session
listen-local-only = Les fichiers locaux ne peuvent pas être partagés dans la session.
listen-proposed = Proposé à l’hôte : ajouté à la suite.
listen-invite-offline = { $count ->
    [one] 1 ami est hors ligne et n’a pas reçu l’invitation : envoyez-lui le lien.
   *[other] { $count } amis sont hors ligne et n’ont pas reçu l’invitation : envoyez-leur le lien.
}
activity-title = Activité
activity-intro = Tout ce que les membres ont fait dans la playlist, en direct. Chaque modification peut être annulée.
activity-all = Tout
activity-adds = Ajouts
activity-removes = Retraits
activity-listens = Écoutes
activity-members = Membres
activity-today = Aujourd’hui
activity-yesterday = Hier
activity-empty = Rien pour l’instant.
activity-you = Vous
activity-you-suffix = { $name } · vous
activity-adds-by = Titres ajoutés par chacun
activity-undo = Annuler
activity-created = { $you ->
    [true] avez créé la playlist
   *[other] a créé la playlist
}
activity-joined = { $you ->
    [true] avez rejoint la playlist depuis un lien
   *[other] a rejoint la playlist depuis un lien
}
activity-role = a nommé { $name } { $role }
activity-revoked = a retiré { $name } de la playlist
activity-added-one = { $you ->
    [true] avez ajouté 1 titre
   *[other] a ajouté 1 titre
}
activity-added = { $you ->
    [true] avez ajouté { $count } titres
   *[other] a ajouté { $count } titres
}
activity-removed = { $you ->
    [true] avez retiré
   *[other] a retiré
}
activity-moved = { $you ->
    [true] avez déplacé
   *[other] a déplacé
}
activity-moved-first = en première position
activity-moved-to = en position { $position }
activity-renamed = { $you ->
    [true] avez renommé la playlist en
   *[other] a renommé la playlist en
}
activity-old-name = Ancien nom : { $name }
activity-description = { $you ->
    [true] avez modifié la description
   *[other] a modifié la description
}
activity-listened = a écouté
activity-with-you = avec vous
activity-listen-detail = { $minutes ->
    [one] Écoute synchronisée · 1 minute
   *[other] Écoute synchronisée · { $minutes } minutes
}
friends-intro = Toutes les personnes avec qui vous partagez une playlist. Rien ne passe par un serveur : ce qu’elles écoutent vient de leur appareil quand vous êtes en ligne en même temps.
friends-empty-title = Pas encore d’amis
friends-empty-body = Invitez quelqu’un dans une playlist partagée : la personne apparaît ici dès qu’elle la rejoint.
friend-common = { $count ->
    [one] 1 playlist en commun
   *[other] { $count } playlists en commun
}
friend-listening = Écoute { $title }
friend-missing = Cette personne n’est plus dans vos playlists partagées
friend-now = Écoute { $title } · { $artist }
friend-listen-with = Écouter avec { $name }
friend-invite-playlist = Inviter dans une playlist
friend-stat-playlists = playlists en commun
friend-stat-added = titres ajoutés par { $name }
friend-stat-common = de titres en commun
friend-stat-listens = écoutes synchronisées cette semaine
friend-playlists = Playlists en commun
friend-tracks = { $count ->
    [one] 1 piste
   *[other] { $count } pistes
}
friend-recent = Ajouts récents de { $name }
friend-recent-window = 7 derniers jours
friend-recent-empty = Aucun ajout ces 7 derniers jours.
friend-remove-title = Retirer { $name } de vos amis
friend-remove-body = Quitte les playlists partagées dont vous êtes propriétaire. Ses ajouts restent.
friend-remove = Retirer
friend-invite-title = Inviter { $name } dans une playlist
friend-invite-body = Choisissez une de vos playlists, puis envoyez le lien d’invitation.
friend-invite-none = Vous n’êtes propriétaire d’aucune playlist partagée pour l’instant.
notif-eyebrow = Fiabilité
notif-title = Notifications système
notif-intro = Courtes, sans bruit et avec une action utile. Regroupées par playlist, jamais plus d’une notification par minute et par ami.
notif-when = Quand me prévenir
notif-pref-joined = Un ami rejoint une playlist
notif-pref-joined-desc = Une fois par ami et par jour
notif-pref-added = Nouveaux titres ajoutés
notif-pref-added-desc = Regroupés toutes les 5 minutes
notif-pref-listen = Invitation à une écoute synchronisée
notif-pref-listen-desc = Avec les actions Rejoindre et Ignorer
notif-pref-conflict = Conflit de synchronisation
notif-pref-conflict-desc = Uniquement s’il demande un choix
notif-pref-offline = Connexion perdue
notif-pref-offline-desc = Après 60 secondes hors ligne
notif-pref-quiet = Ne pas déranger pendant la lecture
notif-pref-quiet-desc = Affichées dans la fenêtre seulement
notif-preview = Aperçu · bureau
notif-preview-count = { $count ->
    [one] 1 notification
   *[other] { $count } notifications
}
notif-preview-empty = Les notifications envoyées s’affichent ici.
notif-ignore = Ignorer
notif-listen-title = { $name } vous invite à écouter ensemble
notif-listen-body = Écoute synchronisée · { $title }.
notif-joined-title = { $name } a rejoint « { $playlist } »
notif-joined-body = Ouvrez la playlist pour écouter ensemble.
notif-added-title = { $count ->
    [one] { $name } a ajouté 1 titre
   *[other] { $name } a ajouté { $count } titres
}
notif-added-body = { $list } dans « { $playlist } ».
notif-two = { $a } et { $b }
notif-many = { $count ->
    [one] { $a }, { $b } et 1 autre
   *[other] { $a }, { $b } et { $count } autres
}
notif-offline-title = Connexion perdue
notif-offline-body = { $count ->
    [0] La lecture continue. Vos modifications partiront au retour en ligne.
    [one] 1 modification attend d’être envoyée. La lecture continue.
   *[other] { $count } modifications attendent d’être envoyées. La lecture continue.
}

## Données réelles, import et finitions (milestones 8 et 11)
greeting-morning = Bonjour, { $name }
greeting-afternoon = Bon après-midi, { $name }
home-no-playlists = Aucune playlist pour l’instant : créez-en une, rejoignez celle d’un ami ou importez vos playlists Spotify.
home-no-adds = Les titres que vos amis ajoutent dans vos playlists communes apparaîtront ici.
home-reco-more = Afficher plus
home-reco-less = Réduire
home-reco-loading = Chargement de la suite…
home-reco-end = C’est tout pour le moment.
home-reco-failed = Impossible de charger la suite.
home-reco-retry = Réessayer
peers-pending = { $count ->
    [one] 1 modification en attente
   *[other] { $count } modifications en attente
}
lib-offline = Hors ligne
lib-local = Locale
lib-imported = Locale · importée
lib-card-shared = { $tracks } pistes · avec { $names }
lib-albums-empty = Aucun album pour l’instant
lib-artists-empty = Aucun artiste pour l’instant
lib-collections-body = Ils sont tirés de vos titres aimés sur YouTube Music et Spotify.
lib-liked-count = { $count ->
    [one] 1 titre aimé
   *[other] { $count } titres aimés
}
import-eyebrow = Import · export de données Spotify
import-title-empty = Importer depuis Spotify
import-title-liked = Titres aimés
import-title-liked-and = { $count ->
    [one] Titres aimés et 1 playlist
   *[other] Titres aimés et { $count } playlists
}
import-title-playlists = { $count ->
    [one] 1 playlist
   *[other] { $count } playlists
}
import-intro = On copie seulement les titres et artistes, puis on retrouve chaque piste sur YouTube Music. Aucun abonnement Spotify n’est nécessaire pour écouter ensuite.
import-step-files = 1 · Fichiers
import-step-matching = 2 · Correspondance
import-step-review = 3 · Révision
import-step-done = 4 · Terminé
import-drop-title = Glissez les fichiers de votre export Spotify
import-drop-body = Demandez vos données sur la page Confidentialité de votre compte Spotify, puis glissez ici Playlist1.json et YourLibrary.json.
import-choose = Choisir des fichiers…
import-link-title = Ou le lien d’une playlist publique
import-link-body = Copiez le lien depuis Spotify (Partager › Copier le lien). Une page publique liste au plus une centaine de pistes.
import-link-go = Ajouter
import-bad-link = Ce n’est pas un lien de playlist Spotify.
import-bad-files = Fichiers illisibles : { $files }
import-no-tracks = Aucune playlist dans ces fichiers.
import-found = Playlists trouvées · { $count }
import-found-none = Rien pour l’instant.
import-destination = Destination
import-dest-mixtape = Playlists Mixtape
import-dest-mixtape-body = Sans compte Google. Partageables avec vos amis.
import-dest-youtube = Aussi dans ma bibliothèque YouTube Music
import-dest-youtube-body = Playlists privées. Demande une connexion Google.
import-dest-youtube-signin = Connectez votre compte Google dans les réglages pour activer cette option.
import-start = Lancer la correspondance
import-matching = Correspondance en arrière-plan
import-matched = Correspondance terminée
import-matching-note = Requêtes espacées pour ne pas être bloqué · reprend après une interruption
import-auto = Automatiques
import-review = À confirmer
import-not-found = Introuvables
import-review-count = À confirmer · { $count }
import-keys = Raccourcis : 1–3 choisir, Entrée confirmer, S ignorer
import-review-wait = Les pistes incertaines apparaîtront ici pendant la correspondance.
import-review-none = Rien à confirmer.
import-kind-album = Album
import-kind-single = Single
import-kind-live = Live
import-kind-video = Clip
import-ignore = Ignorer
import-search-other = Chercher autrement…
import-confirm = Confirmer
import-search = Chercher
import-search-for = Chercher « { $title } » de { $artist }
import-search-placeholder = Titre et artiste
import-search-empty = Aucun résultat pour cette recherche.
import-missing = Introuvables · { $count }
import-missing-note = Elles restent dans la liste avec leur référence Spotify d’origine, pour réessayer plus tard.
import-missing-title = { $count ->
    [one] 1 piste sans équivalent
   *[other] { $count } pistes sans équivalent
}
import-missing-body = { $found } pistes sur { $total } ont été associées à YouTube Music.
import-finish = Terminer l’import
import-restart = Recommencer
import-liked-name = Titres aimés Spotify
import-untitled = Playlist importée
import-done-title = Import terminé
import-done-body = { $found } pistes retrouvées, { $missing } sans équivalent (gardées avec leur référence Spotify).
import-again = Importer autre chose
import-youtube-failed = La copie dans YouTube Music a échoué : { $error }
key-space = Espace
key-shift = Maj
keys-title = Raccourcis clavier
keys-subtitle = Windows et Linux. Sur Mac, Ctrl devient ⌘ et Alt devient ⌥.
keys-playback = Lecture
keys-navigation = Navigation
keys-playlists = Playlists
keys-window = Fenêtre
keys-play-pause = Lecture / pause
keys-next = Titre suivant
keys-previous = Titre précédent
keys-forward = Avancer de 5 s
keys-back = Reculer de 5 s
keys-volume = Volume + / −
keys-shuffle = Aléatoire
keys-repeat = Répéter
keys-palette = Palette de commandes
keys-search = Rechercher
keys-home = Accueil
keys-library = Bibliothèque
keys-queue = File d’attente
keys-settings = Réglages
keys-go-back = Retour
keys-panel = Afficher ce panneau
keys-new-playlist = Nouvelle playlist
keys-add-to = Ajouter à une playlist
keys-remove = Retirer le titre
keys-move = Monter / descendre
keys-select-all = Sélectionner tout
keys-invite = Inviter un ami
keys-undo = Annuler la modification
keys-mini = Mini-lecteur
keys-sidebar = Replier la barre latérale
keys-fullscreen = Plein écran
keys-lyrics = Paroles
keys-listen = Écoute synchronisée
palette-commands = Commandes
palette-tracks = Titres
palette-friends = Amis
palette-new-playlist = Nouvelle playlist
palette-invite = Inviter un ami
palette-diagnostics = Ouvrir le diagnostic réseau
palette-light = Passer en thème clair
palette-dark = Passer en thème sombre
palette-shortcuts = Afficher les raccourcis
palette-kind-playlist = Playlist
palette-kind-track = Titre
palette-kind-friend = Ami
palette-none = Aucun résultat pour « { $query } »
palette-none-body = Essayez le nom d’une playlist, d’un ami ou d’un titre.
palette-navigate = naviguer
palette-open = ouvrir
palette-close = fermer
mini-with = { $artist } · avec { $names }
mini-listening = { $count ->
    [one] 1 ami écoute
   *[other] { $count } amis écoutent
}
mini-next = Ensuite
mini-open = Ouvrir mixtape
update-available = Version { $version } disponible
update-download = Télécharger
update-downloading = Téléchargement de la { $version }
update-background = En arrière-plan, la musique continue.
update-progress = { $done } / { $total } Mo · { $percent } % environ { $seconds } s
update-ready-title = Version { $version } prête
update-ready-body = Redémarrer pour l’installer. Vos playlists sont déjà enregistrées.
update-failed = La mise à jour n’a pas pu se faire
ob-headline = Vos playlists, partagées avec vos amis.
ob-point-accounts = Chacun écoute avec son propre compte Spotify, YouTube Music ou SoundCloud.
ob-point-sync = Les playlists se synchronisent directement entre vos appareils, et fusionnent après une coupure.
ob-point-private = Aucun compte mixtape à créer, aucune piste audio échangée.
ob-version = Version { $version }
ob-step = Étape { $n } sur 3
ob-skip = Passer
ob-back = Retour
ob-continue = Continuer
ob-finish = Terminer
ob-step1-title = Qui êtes-vous ?
ob-step1-sub = Un nom suffit : aucun compte mixtape n’est créé.
ob-name-note = Vos amis verront ce nom et cette couleur dans les playlists partagées.
ob-name-label = Votre prénom ou pseudo
ob-color = Couleur
ob-step2-title = Connectez vos services
ob-step2-sub = Vous pouvez en ajouter ou en retirer plus tard dans les réglages.
ob-spotify-sub = Premium requis pour la lecture
ob-yt-sub = Connexion Google pour votre bibliothèque
ob-connected = Connecté
ob-sc-sub = Aucun compte requis, lecture via le web
ob-connect = Connecter
ob-ready = Prêt
ob-enabled = Activé
ob-step3-title = Par où commencer ?
ob-step3-sub = Choisissez une option, ou passez et explorez l’accueil.
ob-create = Créer une playlist
ob-create-body = Commencez seul, invitez vos amis ensuite.
ob-create-button = Créer
ob-join = Rejoindre avec un lien
ob-join-body = Collez le lien envoyé par un ami.
ob-join-button = Coller
ob-import = Importer depuis Spotify
ob-import-body = Retrouvez vos playlists existantes.
ob-import-button = Importer
wn-eyebrow = v{ $version } · Nouveautés
wn-prev = Précédent
wn-next = Suivant
wn-go = C’est parti
wn-1-title = Écouter ensemble
wn-1-body = Lancez une session depuis une playlist partagée : vos amis suivent la même piste, au même moment, chacun avec son propre compte.
wn-1-a = Seul l’état de lecture circule, jamais l’audio
wn-1-b = L’hôte choisit qui peut mettre en pause, passer ou ajouter
wn-1-c = Aucun serveur à installer
wn-2-title = Playlists partagées et amis
wn-2-a = Fil d’activité : chaque modification peut être annulée
wn-2-b = Fiche de chaque ami, avec vos playlists communes
wn-2-c = Notifications système, courtes et regroupées
wn-2-body = Éditez une playlist à plusieurs, même hors ligne : tout fusionne à la reconnexion.
wn-3-title = Import Spotify
wn-3-body = Glissez votre export Spotify ou collez le lien d’une playlist publique : chaque piste est retrouvée sur YouTube Music.
wn-3-a = Reprise automatique après une coupure
wn-3-b = Révision au clavier des pistes incertaines
wn-3-c = La référence Spotify d’origine est gardée

## Écrans complétés d'après la maquette (création, édition, conflits, diagnostic, états)
activity-owner = a confié la propriété à { $name }
activity-links-revoked = a révoqué les liens d’invitation
np-cover-color = Couleur de la pochette
np-cover-import = Importer une image
np-cover-remove = Retirer l’image
np-cover-failed = Image illisible : { $error }
np-desc = Description · facultatif
np-desc-placeholder = Ajoutez une phrase pour donner le ton
np-visibility = Visibilité
np-invite-friends = Inviter des amis
np-friends-placeholder = Rechercher un ami
np-note = Chacun l’écoute avec son propre service. Les titres sont retrouvés automatiquement.
np-name-required = Donnez un nom à la playlist pour continuer.
np-invite-offline = { $count ->
    [one] 1 ami est hors ligne : l’invitation partira quand vous serez connectés en même temps, ou envoyez-lui le lien.
   *[other] { $count } amis sont hors ligne : envoyez-leur le lien.
}
vis-private = Privée
vis-friends = Amis
vis-link = Lien
vis-private-note = Seules les personnes invitées la voient.
vis-friends-note = Vos amis peuvent la trouver et la rejoindre.
vis-link-note = Toute personne qui a le lien peut la rejoindre.
pe-eyebrow = Édition
pe-intro = Une seule page, quatre blocs. Les rôles décident ce qui est modifiable : un éditeur voit les détails en lecture seule, un lecteur ne voit que les participants. Les actions irréversibles restent isolées en bas.
pe-details = Détails
pe-details-note = Visibles par tous les participants.
pe-read-only = Seul le propriétaire modifie les détails et les droits.
pe-participants = Participants
pe-participants-note = { $count } personnes · { $online } en ligne. Chacun écoute avec son propre service.
pe-rights = Droits
pe-rights-note = Ce que peuvent faire les éditeurs.
pe-editors-add = Les éditeurs peuvent ajouter des titres
pe-editors-add-note = Les lecteurs peuvent seulement écouter.
pe-notify = Notifier quand quelqu’un ajoute un titre
pe-duplicates = Autoriser les doublons
pe-duplicates-note = Un titre déjà présent est signalé avant l’ajout.
pe-danger = Zone sensible
pe-danger-note = Ces actions concernent tous les participants.
pe-transfer = Transférer la propriété
pe-transfer-note = Vous restez éditeur de la playlist.
pe-transfer-choose = Choisir un ami
pe-transfer-to = Confier à { $name }
pe-delete = Supprimer
pe-delete-note = Supprimée pour les { $count } participants. Les titres restent dans vos services. Action irréversible.
pe-leave-note = Votre copie locale est retirée ; la playlist continue pour les autres.
pe-confirm-placeholder = Saisir le nom pour confirmer
pe-unsaved = Modifications non enregistrées · { $fields }
pe-saved = Modifications enregistrées
invite-dialog-title = Inviter dans « { $title } »
invite-dialog-body = Envoyez le lien par le moyen de votre choix. Il ouvre Mixtape directement.
invite-role-editor = Ajoute, retire, réordonne
invite-role-reader = Écoute sans modifier
invite-expires = Expire après
invite-24h = 24 heures
invite-7d = 7 jours
invite-never = Jamais
invite-link-label = Lien d’invitation
invite-link-note = Le lien contient l’adresse de votre appareil et une autorisation signée. Si vous êtes hors ligne, un autre membre en ligne peut accueillir votre ami.
invite-owner-only = Seul le propriétaire peut créer un lien.
invite-revoke = Révoquer les liens actifs ({ $count })
invite-revoked = Liens révoqués : les membres déjà là restent.
invite-done = Terminé
notif-offer-body = Ouvrez l’invitation pour rejoindre la playlist.
changes-crumb = Ce qui a changé
changes-title = Ce qui a changé pendant votre absence
changes-offline = { $count ->
    [0] Vous étiez hors ligne de { $from } à { $to }. Les modifications ont été fusionnées automatiquement.
    [one] Vous étiez hors ligne de { $from } à { $to }. Les modifications ont été fusionnées automatiquement, sauf une qui demande votre avis.
   *[other] Vous étiez hors ligne de { $from } à { $to }. Les modifications ont été fusionnées automatiquement, sauf { $count } qui demandent votre avis.
}
changes-since = { $count ->
    [0] Depuis votre dernière visite ({ $when }), les modifications ont été fusionnées automatiquement.
   *[other] Depuis votre dernière visite ({ $when }), les modifications ont été fusionnées automatiquement ; { $count } demandent votre avis.
}
changes-all = { $count ->
    [0] Toutes les modifications ont été fusionnées automatiquement.
   *[other] { $count } modifications demandent votre avis.
}
changes-conflict-sub = Modifié par deux personnes
changes-sync-note = Votre choix sera synchronisé avec { $names }.
changes-keep = Garder « { $title } »
changes-remove = Retirer « { $title } »
changes-merged = Modifications fusionnées
changes-none = Rien de nouveau.
changes-history = Historique des versions
changes-version = « { $title } » · { $count } pistes
changes-restore = Restaurer
changes-how = Comment la fusion fonctionne
changes-how-body = Chaque appareil garde sa liste de modifications. À la reconnexion, elles sont rejouées dans l’ordre. Un conflit n’apparaît que lorsque deux personnes ont décidé de choses incompatibles sur le même titre.
merged-eyebrow = Modifications fusionnées
merged-title = Deux modifications se sont croisées
merged-moved = A déplacé « { $title } »
merged-position = Position { $from } → { $to }
merged-removed = A retiré « { $title } »
merged-moved-by = { $name } l’a déplacé (position { $from } → { $to }).
merged-removed-by = { $name } l’a retiré.
merged-result-kept = Résultat de la fusion : « { $title } » reste dans la playlist, à sa nouvelle place.
merged-result-removed = Résultat de la fusion : « { $title } » a été retirée de la playlist.
merged-restore = Restaurer « { $title } »
merged-remove = Retirer « { $title } »
merged-keep = Garder la fusion
diag-intro = Vérifiez que vos amis vous voient et que vos playlists se synchronisent. Rien n’est envoyé à un serveur mixtape.
diag-ok = Tout fonctionne
diag-offline = Vous travaillez hors ligne
diag-nobody = Aucun ami joignable pour l’instant
diag-summary = { $connected } appareils connectés sur { $total }.
diag-peers = Appareils des amis
diag-run = Lancer le diagnostic
diag-services = Services
diag-svc-search-only = Recherche seule
diag-svc-ready = Prêt
diag-svc-no-premium = Connecté, sans Premium (repli YouTube Music)
diag-svc-off = Non connecté
diag-svc-guest = Sans compte (recherche et lecture)
diag-journal = Journal
diag-journal-empty = Rien pour l’instant.
journal-connected = Connecté à { $who } (direct)
journal-connected-relay = Connecté à { $who } (relais)
journal-disconnected = Déconnecté de { $who }
journal-failed = { $who } injoignable : { $error }
journal-refused = Connexion refusée : { $reason }
journal-joined = { $who } a rejoint « { $playlist } »
journal-online = Retour en ligne
journal-offline = Passage hors ligne
journal-error = Erreur : { $message }
pl-empty-title = Cette playlist est vide
pl-empty-body = Ajoutez un premier titre depuis n’importe quel service. Vos amis le verront apparaître en direct.
pl-empty-add = Ajouter des titres
pl-empty-invite = Inviter des amis
home-nobody-title = Personne n’écoute encore avec vous
home-nobody-body = Invitez un ami par lien. Il n’a pas besoin de compte mixtape, seulement de son service de musique.
home-nobody-invite = Inviter un ami
home-nobody-later = Plus tard
lib-empty-title = Votre bibliothèque est vide
lib-empty-body = Créez une playlist pour l’écouter avec vos amis, ou retrouvez celles que vous avez déjà sur Spotify.
queue-nothing-title = Rien après ce titre
queue-nothing-body = La lecture s’arrêtera à la fin de « { $title } ».
queue-shuffle-all = Lecture aléatoire
queue-replay = Relancer la file
search-empty-body = Vérifiez l’orthographe ou élargissez la recherche. Les services connectés ont été interrogés.
search-clear = Effacer la recherche
offline-title = { $count ->
    [one] Vous êtes hors ligne. 1 modification attend d’être envoyée.
   *[other] Vous êtes hors ligne. { $count } modifications attendent d’être envoyées.
}
offline-body = La lecture continue. Tout fusionnera automatiquement au retour.
offline-added = « { $title } » ajouté
offline-removed = « { $title } » retiré
offline-moved = 1 titre déplacé
offline-pending = en attente
svc-expired-title = Votre session Spotify a expiré
svc-expired-body = Les titres Spotify passent par YouTube Music en attendant. Aucune donnée n’est perdue.
svc-reconnect = Reconnecter
import-partial = { $done } sur { $total } importés
import-retry = Réessayer
import-see-list = Voir la liste
drag-tracks = { $count } titres
drop-add = { $count ->
    [one] Relâcher pour ajouter 1 titre
   *[other] Relâcher pour ajouter { $count } titres
}
drop-read-only = Playlist en lecture seule
drop-title = Déposez ici pour importer
drop-body = Une liste .m3u devient une playlist locale, un export Spotify part à l’import, des fichiers audio vont dans la file.
ytm-ytdlp-install = Installer yt-dlp
ytdlp-title = Installer yt-dlp ?
ytdlp-body = YouTube ne donne pas de lien direct pour ce titre. yt-dlp, un outil libre, peut le récupérer.
ytdlp-detail = Il sera téléchargé depuis les versions officielles du projet (environ 20 Mo), vérifié, puis rangé dans le dossier de données de Mixtape. Rien n’est installé dans votre système.
ytdlp-install = Télécharger et installer
ytdlp-later = Pas maintenant
ytdlp-downloading = Téléchargement de yt-dlp…
ytdlp-progress = { $done } / { $total } Mo · { $percent } %
ytdlp-failed = L’installation de yt-dlp a échoué
ytdlp-retry = Réessayer
ytdlp-missing = Ce titre a besoin de yt-dlp, qui n’est pas installé. Vous pouvez l’installer depuis Réglages › Comptes.
ytdlp-unsupported = yt-dlp n’a pas de téléchargement automatique pour cet ordinateur : installez-le vous-même, puis relancez Mixtape.
deezer-enable = Chercher sur Deezer
deezer-enable-desc = Catalogue public, sans compte. Les titres Deezer sont lus via YouTube Music.

planned-title = Bientôt disponibles
planned-body = Ces services sont prévus : leur connexion arrive plus tard. En attendant, leurs titres reçus d’un ami passent par un équivalent sur un service jouable.
planned-soon = Bientôt
planned-official = Officiel
planned-unofficial = Non officiel
auth-applemusic-musickit = Clé MusicKit de votre compte développeur Apple
auth-tidal-developer = Identifiant client Tidal (plateforme développeur)
auth-tidal-device-code = Code d’appareil (identifiant d’un autre logiciel)
sp-mode-official = Officiel (mon application Spotify)
sp-mode-unofficial = Non officiel (sans Client ID)
sp-unofficial-title = Accès non officiel
sp-unofficial-body = La lecture passe par librespot, qui utilise l’identifiant client d’un autre logiciel. Elle peut cesser de fonctionner si Spotify change son protocole, et va à l’encontre des conditions d’utilisation de Spotify.
sp-unofficial-note = Une seule page de connexion, aucun Client ID à créer. Un compte Premium est nécessaire pour la lecture. Les playlists et les titres likés ne sont pas disponibles dans ce mode : choisissez le mode officiel pour les retrouver.
sp-signing-in-unofficial = Terminez la connexion dans le navigateur.
sp-signed-in-unofficial = Connecté pour la lecture (accès non officiel).
sp-connected-playback = Connecté pour la lecture. Les identifiants sont gardés dans le coffre du système.
auth-spotify-app = Votre propre application Spotify (Client ID, PKCE)
auth-spotify-librespot = Connexion librespot (identifiant client d’un autre logiciel)
full-lyrics-source-words = Paroles fournies par { $service } · synchronisées mot à mot

invite-friends = Inviter un ami
invite-friends-empty = Ajoutez des amis pour les inviter ici en un clic.
invite-friend-send = Inviter
invite-friend-sent = Envoyée
invite-sent-ok = Invitation envoyée à { $name }.
invite-sent-fail = { $name } est hors ligne : envoyez-lui plutôt le lien.
invite-or-link = Ou partager un lien

menu-role-header = Rôle dans cette playlist
menu-kick = Retirer de la playlist
menu-ban = Bannir de la playlist
menu-ban-detail = Ne pourra plus être réinvité
pl-banned = Bannis · { $count }
pl-unban = Débannir

## Discord Rich Presence
settings-tab-discord = Discord
discord-eyebrow = Partage
discord-title = Discord Rich Presence
discord-intro = Montrez ce que vous écoutez sur votre profil Discord. Rien n’est partagé tant que vous ne l’activez pas, et tout passe par l’application Discord lancée sur cet ordinateur.
discord-enable = Afficher sur Discord
discord-enable-desc = Nécessite que l’application Discord soit lancée
discord-unavailable = Cette version n’a pas d’identifiant d’application Discord : le Rich Presence ne peut pas être activé.
discord-show = Ce qui s’affiche
discord-show-title = Titre
discord-show-title-desc = Sinon, un texte neutre prend sa place
discord-show-artist = Artiste
discord-show-artist-desc = Sous le titre
discord-show-album = Album
discord-show-album-desc = Visible au survol de la pochette
discord-show-artwork = Pochette
discord-show-artwork-desc = Sinon, le logo de Mixtape
discord-show-progress = Progression
discord-show-progress-desc = Temps écoulé et barre de progression
discord-show-service = Service
discord-show-service-desc = Petite icône Spotify ou YouTube Music
discord-show-link = Bouton « Écouter sur… »
discord-show-link-desc = Ouvre la piste pour ceux qui voient votre profil
discord-behavior = Comportement
discord-keep-paused = Garder pendant une pause
discord-keep-paused-desc = S’efface seule au bout de 10 minutes
discord-share-local = Fichiers locaux
discord-share-local-desc = Montrer aussi les fichiers de cet ordinateur
discord-preview = Aperçu
discord-preview-listening = Écoute Mixtape
discord-preview-none = Avec ces choix, rien ne s’afficherait pour l’instant.
discord-hidden-title = Écoute de la musique
discord-paused = En pause
discord-button = Écouter sur { $service }
discord-sample-title = Titre d’exemple
discord-sample-artist = Artiste d’exemple
discord-sample-album = Album d’exemple

# --- Réglages › Lecture --------------------------------------------------------------------
settings-tab-playback = Lecture
playback-title = Lecture
playback-intro = Fondu enchaîné, égaliseur, volume perçu, vitesse et hauteur. Les changements s’appliquent tout de suite.
crossfade-title = Fondu enchaîné
crossfade-enable = Fondu enchaîné entre les titres
crossfade-enable-desc = La fin d’un titre se mêle au début du suivant. Le titre suivant doit être prêt à temps, sinon il enchaîne simplement.
crossfade-length = Durée
crossfade-seconds = { $seconds } s
eq-title = Égaliseur
eq-enable = Activer l’égaliseur
eq-enable-desc = Dix bandes de 31 Hz à 16 kHz, pour tous les services. Double-cliquez sur une bande pour la remettre à zéro.
eq-preset = Préréglage
eq-preset-custom = Personnalisé
eq-preset-flat = Plat
eq-preset-bass-boost = Basses renforcées
eq-preset-treble-boost = Aigus renforcés
eq-preset-vocal = Voix
eq-preset-rock = Rock
eq-preset-pop = Pop
eq-preset-jazz = Jazz
eq-preset-classical = Classique
eq-preset-electronic = Électro
eq-preset-acoustic = Acoustique
eq-preset-loudness = Loudness
eq-preamp = Préampli
eq-db = { $db } dB
eq-reset = Réinitialiser
sound-title = Son
limiter-enable = Éviter la saturation
limiter-enable-desc = Garde le niveau sous le maximum : renforcer une bande ne fait pas saturer le son.
normalize-enable = Égaliser le volume
normalize-enable-desc = Amène tous les titres à un volume perçu proche. La mesure se fait pendant l’écoute : les premières secondes ne sont pas encore corrigées.
speed-title = Vitesse et hauteur
speed-label = Vitesse
speed-value = { $speed }×
speed-keep-pitch = Garder la hauteur
speed-keep-pitch-desc = Activé : la hauteur reste la même quand la vitesse change. Désactivé : elle suit la vitesse, comme une cassette.
pitch-label = Hauteur
pitch-value = { $semitones } st
speed-reset = Réinitialiser
radio-title = Lecture automatique
radio-enable = Continuer avec des titres similaires
radio-enable-desc = Quand la file se termine, Mixtape ajoute des titres proches des derniers écoutés.

## Réglages › Système
settings-tab-system = Système
system-title = Système
system-intro = Comment Mixtape s'intègre à votre ordinateur : touches multimédia, zone de notification, raccourcis, historique et Last.fm.
system-integration = Intégration
system-media-keys = Touches multimédia et commandes système
system-media-keys-desc = Lecture, pause et piste suivante avec les touches multimédia du clavier et depuis le panneau de lecture du système.
system-tray = Icône de la zone de notification
system-tray-desc = Garde une icône près de l'horloge avec un menu rapide (lecture, pause, suivant, quitter).
system-shortcuts = Raccourcis globaux
system-shortcuts-desc = Contrôlez la lecture même quand Mixtape n'est pas la fenêtre active.
system-shortcuts-list = Ctrl+Alt+Espace : lecture ou pause · Ctrl+Alt+Droite : suivant · Ctrl+Alt+Gauche : précédent. (Indisponibles sous Wayland.)
history-title = Historique d'écoute
history-record = Se souvenir de ce que j'écoute
history-record-desc = Garde un historique et des statistiques sur cet appareil uniquement. Désactivez pour arrêter l'enregistrement ; l'historique existant reste tant que vous ne l'effacez pas.
lastfm-title = Last.fm
lastfm-intro = Envoie ce que vous écoutez sur votre profil Last.fm. Mixtape ne fournit aucune clé Last.fm : créez votre propre application sur last.fm/api et collez ses informations ci-dessous.
lastfm-api-key = Clé d'API
lastfm-shared = Secret partagé
lastfm-username = Nom d'utilisateur Last.fm
lastfm-password = Mot de passe Last.fm
lastfm-note = Votre mot de passe n'est envoyé qu'à Last.fm, une seule fois, pour ouvrir une session. Il n'est jamais enregistré ; la session et le secret partagé sont stockés dans le coffre de votre système.
lastfm-connect = Se connecter
lastfm-connecting = Connexion…
lastfm-disconnect = Se déconnecter
lastfm-connected = Connecté en tant que { $user }. Les titres sont scrobblés après la moitié de leur durée (ou quatre minutes).
lastfm-need-fields = Renseignez la clé d'API, le secret partagé, votre nom d'utilisateur et votre mot de passe.
lastfm-failed = Connexion impossible : { $error }
lastfm-session-lost = La session Last.fm a expiré
lastfm-offline = Last.fm est injoignable

## Historique d'écoute et statistiques
lib-tab-history = Historique
history-stats-title = Votre écoute
history-period-week = 7 jours
history-period-month = 30 jours
history-period-all = Depuis toujours
history-stat-time = Temps d'écoute
history-stat-listens = Titres écoutés
history-stat-distinct = Titres différents
history-top-artists = Artistes les plus écoutés
history-top-tracks = Titres les plus écoutés
history-recent = Écoutés récemment
history-clear = Effacer l'historique
history-empty-title = Rien ici pour l'instant
history-empty-body = Ce que vous écoutez apparaîtra ici, avec vos statistiques.
history-off = L'historique est désactivé. Réactivez-le dans Réglages › Système.
history-listens = { $count ->
    [one] { $count } écoute
   *[other] { $count } écoutes
}
history-hours-minutes = { $h } h { $m } min
history-minutes = { $m } min
history-ago-now = à l'instant
history-ago-minutes = il y a { $m } min
history-ago-hours = il y a { $h } h
history-ago-days = il y a { $d } j

## Notifications
notice-radio-started = Radio lancée
notice-radio-body = Des titres similaires à { $title } ont été ajoutés à la file.
notice-radio-failed = Impossible de trouver des titres similaires

## Intégration au système
tray-show = Ouvrir Mixtape
tray-play-pause = Lecture / Pause
tray-quit = Quitter
system-media-failed = Les touches multimédia sont indisponibles
system-tray-failed = Impossible d'afficher l'icône de la zone de notification
system-shortcuts-failed = Les raccourcis globaux sont indisponibles

## Réglages › À propos
settings-tab-about = À propos
about-title = À propos de Mixtape
about-intro = La version que vous utilisez, la disponibilité d'une mise à jour et l'emplacement des fichiers de Mixtape.
about-updates = Mises à jour
about-app = Application
about-version = Version
about-channel = Canal
about-platform = Plateforme
about-config = Dossier des réglages
about-data = Dossier des données
about-cache = Dossier du cache
about-logs = Dossier des journaux
about-license = Licence
about-check = Rechercher des mises à jour
about-checking = Recherche en cours…
about-up-to-date = Mixtape est à jour.
about-not-checked = Les mises à jour sont recherchées au lancement, puis toutes les six heures.
about-check-failed = Impossible de rechercher les mises à jour : { $error }
about-no-feed = Cette version n'a pas de flux de mises à jour.
about-copy = Copier les détails
about-source = Code source

## Profils : qui écoute, export et import, sauvegarde dans le cloud

settings-tab-profile = Profil
profile-title = Profil
profile-default-name = Moi
profile-name-placeholder = Nom
profile-intro = Chaque profil a ses propres réglages, titres aimés, historique, comptes et identité de partage. Changer de profil relance Mixtape sur l’écran « Qui écoute aujourd’hui ? ».
profile-switch = Changer de profil
profile-save = Enregistrer
profile-renamed = Profil renommé.
profile-action-failed = Ça n’a pas marché : { $error }
profile-picker-title = Qui écoute aujourd’hui ?
profile-manage-title = Gérer les profils
profile-add-title = Nouveau profil
profile-rename-title = Modifier le profil
profile-delete-title = Supprimer ce profil ?
profile-delete-body = « { $name } » perdra ses réglages, ses titres aimés et son historique d’écoute sur cet appareil. Les sauvegardes dans un dossier cloud ne sont pas touchées.
profile-add = Ajouter un profil
profile-create = Créer
profile-cancel = Annuler
profile-delete = Supprimer
profile-manage = Gérer les profils
profile-done = Terminé
profile-import = Importer un profil…
profile-import-pick = Choisir un fichier de profil
profile-imported-name = Profil importé
profile-imported = « { $name } » a été ajouté.
profile-imported-here = « { $name } » a été ajouté. Utilisez « Changer de profil » pour l’ouvrir.
profile-restore-from-cloud = Restaurer « { $name } » depuis le cloud
profile-files-title = Export et import
profile-files-body = Un fichier de profil contient vos réglages, titres aimés, historique et photo. Il ne contient jamais vos sessions de comptes, vos clés ni vos playlists partagées : vous pouvez le ranger où vous voulez. L’import ajoute un nouveau profil et ne remplace jamais celui en cours.
profile-export = Exporter ce profil…
profile-exported = Profil enregistré dans { $path }.
backup-title = Sauvegarde dans le cloud
backup-body = Mixtape enregistre votre profil dans un dossier que Google Drive, OneDrive, Dropbox, iCloud Drive ou tout autre service cloud garde synchronisé. Installez ce service sur votre ordinateur, puis choisissez son dossier ici. Sur un autre ordinateur, restaurez la sauvegarde depuis le même dossier.
backup-auto = Sauvegarder automatiquement
backup-auto-body = Au lancement, toutes les quelques minutes quand quelque chose a changé, et à la fermeture de Mixtape.
backup-folder = Dossier : { $path }
backup-no-folder = Aucun dossier choisi pour l’instant.
backup-choose = Choisir un dossier…
backup-use = Utiliser { $service }
backup-now = Sauvegarder maintenant
backup-pick-folder = Choisir le dossier synchronisé
backup-done = Sauvegarde enregistrée.
backup-failed = La sauvegarde a échoué : { $error }
backup-not-yet = Rien d’enregistré pour l’instant dans cette session.
backup-last = Dernière sauvegarde : { $time }
backup-available = Sauvegardes d’autres profils dans ce dossier
backup-restore = Restaurer
