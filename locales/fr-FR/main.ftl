# Typographie française : espace insécable (U+00A0) après « et avant » ; ! ? :
# Les tests refusent une espace ordinaire à ces endroits.

language-name = Français

playlist-tracks = { $count ->
    [one] { $count } piste
   *[other] { $count } pistes
}
share-invite = { $friend } vous a invité à « { $playlist } »
