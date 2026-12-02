# Mixtape · feuille de route par milestones

Nov 27, 2026 · @iSweat

## Vue d'ensemble

Le projet avance par milestones : chacun se termine par un build, des tests et une vérification à l'écran, puis j'attends ton accord avant le suivant. Les milestones 0 à 10 sont faits ; le 11 l'est en partie (voir ses cases et l'audit du 28 novembre).

&#91;embedded content: feuille de route · 12 milestones, 4 terminés\]

Les milestones se lisent de gauche à droite puis rangée par rangée. Les fondations sont faites ; viennent ensuite le lecteur, les trois services, l'import, puis le partage entre amis.

## Milestones terminés (0 à 3)

Quatre milestones sont livrés et commités sur `master`. Chacun a été compilé, testé et, à partir du milestone 2, vérifié à l'écran sous Windows.

| Milestone | Livré | Commit |
| --- | --- | --- |
| 3 · Composants et structure | 16 composants, atelier, structure de l'app sur 3 largeurs | `1d49202` |
| 2 · Thèmes Bobine et prototype GPUI | Jetons de la maquette, fenêtre GPUI, polices | `38611d2` |
| 1 · Thèmes et i18n | Thèmes TOML, traductions Fluent fr-FR et en | `ac984ce` |
| 0 · Workspace | Découpage en 11 crates | `ac984ce` |

### Milestone 0 · Workspace Cargo

- [x] Découper le projet en crates : app, ui, theme, i18n, core, audio, sync, provider, et un crate par service (spotify, ytmusic, soundcloud)
- [x] Rendre les providers optionnels par features Cargo
- [x] Modèle de domaine dans core : TrackRef, ProviderId, Queue, PlayerState
- [x] Trait Provider commun dans son propre crate

### Milestone 1 · Thèmes et internationalisation (sans interface)

- [x] Thèmes TOML : jetons sémantiques, héritage par `extends`, validation
- [x] Avertissement de contraste WCAG AA, repli sur le thème précédent si un fichier casse
- [x] « Suivre le système » pour le clair et le sombre, rechargement à chaud des thèmes utilisateur
- [x] Fluent : fr-FR et en, négociation de la langue, repli vers l'anglais, macro `t!`, pseudo-localisation
- [x] Tests de parité des clés entre langues et de typographie française

### Milestone 2 · Thèmes Bobine et prototype GPUI

- [x] Thèmes Bobine sombre et clair aux valeurs de la maquette, sections `[providers]`, `[syntax]`, `[background]`
- [x] GPUI épinglé via gpui-kit 0.11.0, confiné au crate ui
- [x] Barre de titre maison par plateforme (Windows vérifié)
- [x] Thème et langue en état global, rechargement à chaud visible à l'écran
- [x] Logos de service en couleurs, fond ambiant calculé en image
- [x] Polices Inter 4.1 et JetBrains Mono 2.304 (licence OFL)

### Milestone 3 · Composants et structure de l'app

- [x] Composants : bouton, bouton icône, curseur, interrupteur, badge, avatar, pile de présence, ligne de titre, pochette, logo, bandeau, toast, état vide, égaliseur
- [x] 25 icônes d'interface embarquées dans le binaire
- [x] Focus clavier : anneau visible, Tab et Maj+Tab, Entrée et Espace
- [x] Structure : barre latérale complète ou repliée, barre de lecture simulée, navigation entre écrans
- [x] Trois dispositions : 1 100 px et plus, 720 à 1 100 px, moins de 720 px
- [x] Atelier des composants : `mixtape --atelier`

## Milestones à venir (4 à 11)

Huit milestones restent, dans l'ordre du document d'architecture : d'abord un lecteur utilisable seul, puis les services du plus simple au plus fragile, puis le partage. Chaque écran de la maquette est construit dans le milestone de la fonction qu'il montre.

### Milestone 4 · Moteur audio et file de lecture

Objectif : jouer un vrai fichier audio depuis la barre de lecture, sans aucun service.

- [x] Crate audio : décodage avec symphonia, sortie avec cpal, thread audio dédié
- [x] Commandes : lecture, pause, position, volume, piste suivante et précédente
- [x] Lecture d'un flux HTTP en plus des fichiers locaux (prépare les providers)
- [x] File de lecture : aléatoire, répétition, enchaînement sans blanc si possible
- [x] Brancher la barre de lecture et le mini-lecteur sur le vrai moteur
- [x] Écran File d'attente de la maquette, avec glisser-déposer pour réordonner
- [x] Tests du moteur avec un fichier audio généré

Fini quand : un fichier local se lit, se met en pause, se déplace et enchaîne sur la piste suivante.

### Milestone 5 · Provider SoundCloud et recherche

Objectif : chercher et écouter des titres publics SoundCloud.

- [x] Mode `client_id` web par défaut, signalé comme non officiel dans les réglages
- [x] Mode API officielle avec la clé de l'utilisateur
- [x] Implémenter le trait Provider : recherche, métadonnées, ouverture du flux
- [x] Écran Recherche de la maquette, branché sur SoundCloud
- [x] Pochettes réelles avec cache, en remplacement des monogrammes
- [x] Champ de saisie, composant encore « à faire » dans l'atelier

Fini quand : une recherche SoundCloud renvoie des résultats qui se lisent dans le moteur audio.

### Milestone 6 · Provider Spotify

Objectif : lire Spotify avec un compte Premium.

- [x] Lecture via librespot, avec son propre flux de connexion
- [x] Métadonnées et playlists via l'API Web, avec le Client ID de l'utilisateur (PKCE)
- [x] Identifiants stockés dans le coffre de l'OS
- [x] Réglages : connexion des comptes, état de chaque service
- [x] Message clair quand le compte n'est pas Premium

Fini quand : un compte Premium lit ses playlists depuis l'app.

### Milestone 7 · Provider YouTube Music et repli entre services

Objectif : chercher et écouter YouTube Music, et rejouer une piste d'un autre service quand elle est injouable.

- [x] API web interne de music.youtube.com : recherche, bibliothèque
- [x] Extraction des flux, yt-dlp en secours externe facultatif
- [x] Connexion Google dans une webview système temporaire
- [x] Écran Bibliothèque, pages Artiste et Album de la maquette
- [x] Repli : par ISRC quand le service le permet, sinon titre, artiste et durée (±2 s)
- [x] Confirmation par l'utilisateur quand la correspondance est incertaine

Fini quand : une piste Spotify se joue via YouTube Music pour un compte sans Spotify.

### Milestone 8 · Import Spotify vers YouTube Music

Objectif : récupérer ses playlists Spotify sans abonnement Premium.

- [x] Lecture de l'export officiel Spotify (fichiers JSON glissés dans l'app)
- [x] Lecture d'un lien de playlist publique
- [x] Score de correspondance et décision en trois niveaux : auto, à confirmer, introuvable
- [x] Import en arrière-plan, reprise après interruption, délai croissant en cas d'erreur
- [x] Écran Import de la maquette et liste de révision
- [x] Résultat : playlist locale, avec la référence Spotify d'origine gardée

Fini quand : un export Spotify devient une playlist locale jouable, avec la liste des introuvables.

### Milestone 9 · Partage P2P des playlists

Objectif : éditer une playlist à plusieurs, sans serveur à nous.

- [x] Crate sync : iroh, adresses de relais et de DNS configurables
- [x] Playlists en documents Loro, enregistrées localement
- [x] Clé d'appareil et clé d'utilisateur dans le coffre de l'OS
- [x] Invitations par lien, avec capacité signée (rôle, expiration)
- [x] Mises à jour signées, vérifiées avant import ; rôles propriétaire, éditeur, lecteur
- [x] Rattrapage hors ligne par échange des vecteurs de version
- [x] Tester la règle Loro pour une suppression concurrente d'un déplacement
- [x] Écrans Playlist partagée, Création, Édition, Invitation, Conflits, Diagnostic réseau

Fini quand : deux appareils éditent la même playlist, hors ligne puis en ligne, et convergent.

### Milestone 10 · Écoute synchronisée et social

Objectif : écouter ensemble et suivre l'activité des amis.

- [x] Session d'écoute sur un topic iroh-gossip : l'hôte pilote, les invités suivent
- [x] Droits des invités (pause, passer, ajouter) sur le modèle des invitations
- [x] Écrans Écoute synchronisée, Activité de la playlist, Fiche ami
- [x] Notifications système

Fini quand : trois appareils suivent la même lecture, chacun avec son propre compte.

### Milestone 11 · Finitions et distribution

Objectif : une version installable.

- [x] Polices et ressources embarquées dans le binaire
- [x] Palette de commandes (Ctrl K), raccourcis clavier, menus contextuels
- [x] Accueil de première ouverture (3 étapes), Nouveautés, états de mise à jour
- [ ] Mini-lecteur et barre de menus : mini-lecteur fait (Ctrl M, fenêtre toujours au premier plan) ; barre de menus (icône de la zone de notification) pas encore
- [ ] Barre de titre vérifiée sous macOS et Linux
- [x] CI : tests, clippy, refus des textes en dur dans le crate ui
- [ ] Paquets Windows, macOS et Linux : configuration `cargo-packager` (NSIS, DMG, AppImage, deb), icône, schéma `mixtape://` et workflow de publication écrits ; aucun paquet construit ni installé pour l'instant
- [ ] Relecture juridique des CGU et des licences avant diffusion publique (inventaire des licences prêt : `docs/legal/licences-tierces.md`)

Fini quand : l'app s'installe et se met à jour sur les trois systèmes.

## Audit du 28 novembre 2026

Relecture des milestones cochés contre le code. Corrigé :

- **Playlists de démonstration partout** (milestones 3, 7 et 9) : barre latérale, Bibliothèque, Accueil, page Playlist, palette, historique et membres lisaient des données fictives en mémoire. Toutes les playlists viennent maintenant du nœud de partage : « locale » tant qu'on en est le seul membre, enregistrée sur disque, partageable à tout moment. Création, ajout, retrait, déplacement, suppression et départ agissent sur le vrai document.
- **Accueil** : « Ajouté par vos amis » et le panneau Pairs montrent les vrais amis ; la salutation suit l'heure et le pseudo.
- **Panneau Session de la file** et **lecteur plein écran à vide** : plus de données de démo.
- **Bibliothèque** : compteur « 412 titres aimés » codé en dur retiré ; onglets Albums et Artistes réels (tirés des titres aimés) au lieu de « Bientôt ».
- **Liens** : liens d'invitation et de piste réels (ils étaient inventés).
- **Milestone 8** entièrement fait (il n'avait pas commencé).
- **Drapeau anglais** du sélecteur de langue : fichier absent, désormais embarqué en couleurs.

Restent en données d'exemple : l'aperçu en direct des réglages d'apparence quand rien ne joue, et la liste des sorties audio (le moteur n'énumère pas encore les périphériques).

### Écrans complétés le 28 novembre 2026

D'après la relecture de la maquette, les écrans « codés en partie » sont terminés :

- **Création de playlist** : couleur ou image importée, compteurs (60 et 200), visibilité Privée, Amis ou Lien, amis invités dès la création.
- **Édition** : page en quatre blocs (détails, participants avec rôles, droits, zone sensible), transfert de propriété, suppression en saisissant le nom.
- **Invitation** : rôles décrits, expiration 24 h, 7 jours ou jamais, usage unique, « Révoquer les liens actifs ».
- **Invitation reçue** : dialogue de la maquette, notification système.
- **Ce qui a changé** : période d'absence, choix sur les conflits retrait contre déplacement, modifications fusionnées avec annulation, historique des versions avec « Restaurer », dialogue « Modifications fusionnées ».
- **Diagnostic réseau** : état, appareils des amis avec latence, services, journal avec « Copier ».
- **États vides et d'erreur** : playlist vide avec invitation, accueil sans amis, bibliothèque vide, rien après ce titre, recherche sans résultat par service, hors ligne avec modifications en attente, session Spotify expirée, import partiel avec « Réessayer ».
- **Glisser-déposer** : pistes glissées sur une playlist de la barre latérale (cible valide ou en lecture seule), voile de dépôt de fichier, listes `.m3u`.

Côté partage, le journal des membres gagne le transfert de propriété et la révocation des liens (règles 6 et 7 du module `acl`), et chaque playlist a ses réglages synchronisés (visibilité, couleur, image, droits des éditeurs, doublons).

## Points ouverts

Deux décisions bloquent la diffusion publique ; les autres points sont des dettes connues, prévues dans un milestone.

**Décisions à prendre**

- [ ] Licence du projet : MIT/Apache, ou GPL-3.0 pour pouvoir reprendre du code de ytm-rs. Aucune n'est déclarée dans `Cargo.toml` pour l'instant.
- [ ] Relecture par un juriste avant toute diffusion : CGU des services, et risque de retrait DMCA pour librespot et l'extraction YouTube.

**Dettes connues**

| Point | Prévu au milestone |
| --- | --- |
| Polices lues depuis le dépôt, pas embarquées dans le binaire | fait (11) |
| Toasts sans pile ni minuteur, seulement l'aspect | 9 |
| Menus déroulants et champs de saisie absents (« à faire » dans l'atelier) | 5 |
| Barre de titre jamais testée sous macOS et Linux | 11 |
| Lecture simulée dans la barre de lecture | fait (4) |
| Fins de ligne CRLF sous Windows : ajouter un `.gitattributes` | fait |
| Sorties audio fictives (le moteur n'énumère pas les périphériques) | à prévoir |
| Barre de menus (icône de la zone de notification) | 11 |

**Limites de GPUI rencontrées** : pas de dégradé radial ni de flou d'arrière-plan (contournés par des images calculées) ; les SVG n'héritent pas de la couleur du texte ; les vues ne se redessinent pas seules après `refresh_windows()` ; les éléments ne sont pas dans l'ordre de tabulation par défaut.
