# Optimisations de fluidité (à faire)

Relevé du 28/11/2026. Principe à garder en tête : `AppShell` est une seule vue
GPUI ; chaque `cx.notify()`, chaque défilement et chaque image d'animation
reconstruit **toute** la page affichée. Le coût d'un rendu se paie donc à chaque
défilement, et 5 fois par seconde pendant la lecture.

Déjà fait : dérive animée du fond supprimée, égaliseur et icône de chargement
animés par le GPU, dépendances optimisées en développement (`Cargo.toml`).

## Fait (branche `motion-juice`)

- 1 et 2 : `Sharing::activity_of` / `versions_of` gardent le rejeu Loro jusqu'à `refresh_sharing`.
- 3 : la position n'est redessinée que par pas de 500 ms (`needs_redraw`) ; plein écran : à chaque lecture, et les paroles mot à mot ont leur horloge lissée (`PlayClock`).
- 5 : la recherche travaille sur des références. 6 : déjà mémorisé (`present`).
- 8 : charge de glisser-déposer partagée (`Arc`).
- Reste : 4 (fond vidéo), 7 (listes virtualisées), 9 à 25.

## Priorité 1 : gros gain, simple

1. **Version de l'historique rejouée à chaque rendu** —
   `shell/p2p/sync_view.rs:343` (`changes_page`) appelle `node().versions()`, qui
   reconstruit un document Loro et réimporte toute l'histoire. Idem
   `changes_since` / `conflicts_of` (`node().activity()`, rejeu complet).
   → calculer à l'ouverture de l'écran et au changement de la playlist, garder en cache.
2. **Bandeau hors ligne** — `shell/screens/states.rs:215-240` est évalué à chaque rendu
   de toute l'app ; hors ligne avec des modifications en attente, il rejoue
   `node().activity()` de **chaque** playlist.
   → calculer dans `sharing_tick` quand l'état change, stocker le résultat.
3. **Rendu complet 5×/s pendant la lecture** — `shell/player/playback.rs:181-185` :
   le statut contient la position, donc change à chaque tick (200 ms).
   → ne notifier que si quelque chose de visible change (seconde affichée,
   état), ou isoler la barre de lecture dans sa propre vue.
4. **Fond vidéo : rendu complet à 15 Hz** — `shell/player/visuals.rs:266-295`, plus
   une copie de 518 Ko par image (`:255`).
   → vue séparée pour le fond, ou cadence réduite ; éviter la copie.
5. **Recherche : catalogue copié deux fois par rendu** — `shell/screens/search.rs:782-793`
   (`.cloned()` de tous les résultats). → travailler sur des références.
6. **Pochettes : un appel système par ligne et par rendu** — `artwork.rs:38-40`
   (`is_file()`), appelé pour chaque ligne de résultat. → mémoriser les URL
   déjà présentes en cache.

## Priorité 2 : listes longues

7. **Aucune liste virtualisée** (pas de `uniform_list`/`list`) : playlist
   (`playlist_page.rs:300-542`), file d'attente (`queue_page.rs:547-630`),
   fichiers locaux (`library_page.rs:526-542`), résultats (`search.rs:891`),
   fil d'activité (`social.rs:1083`, sans limite), amis (`social.rs:1340`).
   → n'afficher que les lignes visibles. Le plus rentable : playlist et file.
8. **Travail par ligne de playlist** — `playlist_page.rs:426-443` : la charge
   utile de glisser-déposer (`DraggedTracks`, avec copie des pistes) est
   construite pour chaque ligne à chaque rendu, et en O(lignes × sélection)
   avec une multi-sélection. → ne stocker que l'index, résoudre au dépôt.
   Mineurs : `format_duration`, clones de chaînes, deux `cx.listener` par ligne.
9. **File d'attente** — `queue_page.rs:166-277` : clones de titre/artiste/monogramme
   et `t!("queue-remove")` par ligne. → sortir les constantes de la boucle.

## Priorité 3 : calculs répétés à chaque rendu

10. `journal_card` (`sync_view.rs:513`) copie tout le journal puis en garde 40.
11. Accueil : `friend_adds()` copie et trie tous les ajouts des amis pour en
    garder 8 (`home.rs:206-221`) ; `online_friends()` reconstruit (`mod.rs:398`) ;
    `peers_panel` copie les amis et appelle `unsent_edits()` (`home.rs:317-321`).
12. Amis : `friends_page` copie toute la liste (`social.rs:1328`) ;
    `friend_page` construit un ensemble de toutes les pistes de toutes les
    playlists (`social.rs:1399-1406`) ; `activity_page` copie le fil (`social.rs:1015`).
13. Bibliothèque : `service_cards()` copie toutes les playlists des services,
    appelée trois fois (`library_page.rs:69-107`, `:402`, `:718-728`) ; tri avec
    `to_lowercase()` dans la clé (`:388-394`, allocation à chaque comparaison →
    `sort_by_cached_key`) ; `collections_tab` reconstruit une `BTreeMap` (`:559-601`).
14. `now_playing()` appelé plusieurs fois par rendu, et `playing_via` alloue
    une chaîne à chaque appel (`ytmusic.rs:357-363`). → calculer une fois par rendu.
15. `Local::now()` à chaque date affichée (`widgets.rs:138-160`). → une fois par rendu.
16. `toast_layer()` calculé deux fois en mode étroit (`mod.rs:703`, `:711`).
17. Lecteur plein écran : paroles copiées et liste « à suivre » reconstruite à
    chaque rendu (`mod.rs:433-466`).
18. `sync_visuals()` à chaque tick fait une copie des réglages et des `format!`
    (`visuals.rs:118-163`, `:338-348`).

## Priorité 4 : peinture

19. Halo de 1500×860 sur chaque page playlist (`playlist_page.rs:780`), ombres
    floues de la pochette et du bouton (`:55-96`). À mesurer avant de toucher.
20. Cache des halos jamais vidé (`ui/src/glow.rs:19-35`) : une entrée par
    couleur de pochette ; génération de 192×192 sur le fil de l'interface en cas d'absence.

## Priorité 5 : I/O sur le fil de l'interface (saccades ponctuelles)

21. Sauvegarde de l'import (JSON + écriture) à chaque étape (`import_page.rs:83-92`).
22. Lecture des fichiers déposés (JSON, m3u) au moment du dépôt (`playback.rs:403-417`).
23. Décodage et redimensionnement de la pochette importée sur le fil principal
    (`manage.rs:219-222` : `cx.spawn` au lieu de `background_executor`).
24. Lancement d'`ffmpeg` pour le fond vidéo depuis le tick (`visuals.rs:214-242`).
25. Écriture des réglages à chaque changement (`persist_settings`) : petit, mais synchrone.
