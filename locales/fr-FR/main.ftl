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
