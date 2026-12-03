# Architecture P2P, providers audio, thèmes et i18n

Nov 27, 2026 · @iSweat

L'application est un lecteur de bureau en Rust qui joue YouTube Music, SoundCloud et Spotify au même endroit, et qui partage des playlists collaboratives entre amis sans aucun serveur à héberger. Ce document explique les choix techniques et leurs raisons.

**Validé le 27 novembre 2026 par Claude Opus 5.5 (effort high).** Le document a été relu et corrigé ; les erreurs corrigées et les points encore ouverts sont listés dans la section « Validation », en fin de document.

## 1. Vision et contraintes

| Contrainte | Décision |
| --- | --- |
| Langage | Rust, open source |
| Interface | GPUI (pas de Tauri, pas d'Electron, pas de webview pour le lecteur) |
| Design | Design system maison, moderne, avec thèmes personnalisables |
| Langues | Français (fr-FR) et anglais (en) dès la v1, extensible |
| Réseau | Serverless : aucun backend à nous, aucun coût d'hébergement. On s'appuie au départ sur les relais et l'annuaire DNS publics d'iroh, gérés par n0, et remplaçables par les nôtres |
| APIs | Aucune API payante ; on privilégie les accès gratuits, même non officiels |
| Partage | Playlists partagées entre amis, éditables à plusieurs |

**Principe directeur : on ne transporte jamais d'audio entre amis.** On partage des références de pistes (fournisseur + identifiant). Chaque utilisateur lit l'audio avec ses propres comptes. Cela réduit le risque juridique et rend le P2P léger, puisque seules de petites métadonnées circulent.

## 2. Providers audio : quelle API, et pourquoi

Aucun des trois services n'offre d'accès officiel, gratuit et ouvert à la lecture dans une app tierce. On utilise donc les moyens suivants, chacun isolé derrière un trait `Provider` pour qu'une cassure ne touche qu'un module.

| Provider | Moyen d'accès | Prérequis utilisateur | Coût pour nous | Fragilité |
| --- | --- | --- | --- | --- |
| Spotify | [librespot](https://github.com/librespot-org/librespot) (lecture, Spotify Connect) + API Web en mode développeur (métadonnées, playlists) | Compte Spotify Premium | Aucun | Moyenne : protocole non documenté |
| YouTube Music | API web interne de music.youtube.com (recherche, bibliothèque) + extraction des flux façon yt-dlp | Aucun pour la recherche ; connexion Google pour la bibliothèque | Aucun | Élevée : YouTube change ses protections régulièrement |
| SoundCloud | API officielle (clé Artist Pro) ou `client_id` du site web | Aucun pour l'écoute publique | Aucun avec le `client_id` web | Moyenne à élevée |

### Spotify : librespot

librespot est une bibliothèque Rust (MIT) qui fait de notre app un appareil Spotify Connect et joue l'audio directement. Elle ne fonctionne qu'avec un compte Premium, et ses mainteneurs ont dit que cela ne changera pas. L'API Web officielle est devenue très restrictive pour les nouveaux projets : depuis février 2026, le mode développeur limite chaque app à 5 utilisateurs et exige un compte Premium ([TechCrunch](https://techcrunch.com/2026/02/06/spotify-changes-developer-mode-api-to-require-premium-accounts-limits-test-users/)), et l'accès étendu est réservé aux apps déjà établies. La lecture passe par librespot, qui a son propre flux de connexion : il n'utilise pas le Client ID de l'utilisateur, car le streaming exige des droits que les apps de développeur ordinaires n'ont généralement pas (le client spotatui le note dans son code source). Les projets qui intègrent librespot réutilisent donc l'identifiant client d'un autre logiciel, ce qui s'ajoute au risque CGU. Pour les métadonnées et les playlists, l'utilisateur peut créer son propre Client ID (flux PKCE, sans secret embarqué) : il a déjà Premium, condition imposée aux développeurs depuis février 2026. On évaluera aussi la lecture des métadonnées par la session librespot elle-même, pour moins dépendre de l'API Web.

### YouTube Music : leçons de ytm-rs

[ytm-rs](https://github.com/grapedjuice/ytm-rs) est un client de bureau non officiel en Rust (licence GPL-3.0), construit sur egui avec rodio et Symphonia pour l'audio. C'est la référence la plus proche de notre besoin. Ce qu'on en retient :

- **Navigation et bibliothèque** : elles viennent de l'API web interne de YouTube Music, la même que celle du site. La recherche marche sans connexion.
- **Flux audio** : les URL sont décodées avec le résolveur EJS de yt-dlp, exécuté dans QuickJS. C'est la partie la plus fragile, car elle suit les changements de YouTube. Pour les titres limités par l'âge sans YouTube Premium, ytm-rs retombe sur yt-dlp (qui exige Node.js).
- **Authentification** : connexion Google dans une webview système temporaire, avec les identifiants stockés dans le coffre de l'OS (Credential Manager, Keychain, GNOME Keyring ou KWallet).
- **À écouter ensemble** : sessions jusqu'à 16 personnes, avec contrôle des droits des invités. Le relais est un Cloudflare Worker (Durable Objects) qui ne transporte que l'état de lecture, jamais l'audio. **Ce n'est donc pas serverless** : il faut héberger ce relais. C'est la raison pour laquelle on choisit iroh (section 3).
- **Extras utiles** : import de playlists Spotify avec confirmation des correspondances incertaines, paroles synchronisées (LRCLib, Musixmatch...), SponsorBlock, Last.fm, Discord Rich Presence, 27 thèmes. Le README du projet le dit lui-même : tout changement côté YouTube peut casser la lecture ou la connexion.
- **Licence** : GPL-3.0. On étudie l'approche, mais on ne copie pas de code dans un projet sous licence permissive. Si on veut réutiliser du code, notre projet doit alors être en GPL-3.0 aussi : **décision à prendre en amont**.

Notre choix : même principe d'accès, mais derrière le trait `Provider`, avec `yt-dlp` comme secours à l'extérieur du binaire (sous-processus facultatif) plutôt qu'embarqué.

### SoundCloud

SoundCloud a rouvert l'inscription à son API en 2026, mais elle exige un compte Artist Pro ([documentation officielle](https://developers.soundcloud.com/docs/api)), donc pas gratuit pour les utilisateurs. Les conditions d'utilisation interdisent aussi l'accès au contenu réservé aux abonnés Go. Autre limite : les ressources publiques de l'API exigent l'authentification client\_credentials, donc un secret client, qu'une app open source ne peut pas embarquer. Avec l'API officielle, chaque utilisateur devrait fournir sa propre clé Artist Pro. On propose donc deux modes : l'API officielle pour qui possède sa propre clé, et, par défaut, un mode `client_id` web pour l'écoute publique, signalé comme non officiel dans les réglages.

### Import Spotify vers YouTube Music (sans Premium)

**Pour qui ne veut pas payer Spotify Premium, l'app importe ses playlists et ses titres aimés Spotify et les fait correspondre à des pistes YouTube Music, que l'on écoute ensuite sans abonnement Spotify.** librespot n'est alors pas nécessaire.

**Pourquoi l'API Spotify ne suffit pas pour ce public.** Depuis février 2026, un développeur doit avoir un compte Premium pour créer une app en mode développeur ([TechCrunch](https://techcrunch.com/2026/02/06/spotify-changes-developer-mode-api-to-require-premium-accounts-limits-test-users/)). Un utilisateur qui refuse Premium ne peut donc pas créer son propre Client ID, et un Client ID partagé par toute l'app serait plafonné à 5 utilisateurs. L'import ne doit donc pas dépendre de l'API Web.

**Comment on lit les données Spotify, par ordre de préférence :**

| Source | Ce qu'elle donne | Compte gratuit | Fiabilité |
| --- | --- | --- | --- |
| Export de données Spotify (fichiers JSON) | Playlists avec titres, artistes et albums ; bibliothèque sauvegardée | À vérifier au prototype | Haute : format stable, officiel, hors ligne |
| Lien de playlist publique collé dans l'app | Les pistes d'une playlist publique, sans connexion | Oui | Moyenne : lecture non officielle de la page publique |
| Connexion Spotify dans une webview système | Playlists et titres aimés | Oui | Moyenne : mécanisme non documenté, à étudier |

Le parcours principal est l'**export officiel** : l'utilisateur le demande dans les paramètres de confidentialité de son compte (« Télécharger vos données »), puis glisse les fichiers dans l'app. Spotify indique que les playlists contiennent le nom de la playlist, la date de modification, les titres, les artistes et les albums, et que la bibliothèque contient les éléments sauvegardés ([Spotify, « Understanding your data »](https://support.spotify.com/in-en/article/understanding-my-data/)). L'export n'est pas instantané : l'app doit l'expliquer clairement. Le collage d'un lien de playlist publique sert de raccourci pour une playlist isolée. ytm-rs propose lui aussi ce lien public sans connexion, ainsi qu'une connexion Spotify dans une webview ([README ytm-rs](https://github.com/grapedjuice/ytm-rs)), mais son fichier ne dit pas comment il lit les données ; on ne copie donc pas ce mécanisme avant de l'avoir compris.

**Chaîne d'import :**

1. **Lecture** : l'app lit les fichiers ou le lien et produit une liste de pistes `{ titre, artistes, album, durée si connue }`.
2. **Recherche** : pour chaque piste, une recherche « titres » sur YouTube Music (accès sans connexion, voir ci-dessus).
3. **Score de correspondance** : similarité du titre et des artistes, écart de durée (±2 secondes) quand elle est connue, et préférence pour la version album plutôt qu'un clip ou un live.
4. **Décision en trois niveaux** : au-dessus du seuil haut, correspondance automatique ; entre les deux seuils, l'utilisateur confirme dans une liste de révision ; sous le seuil bas, la piste est notée « introuvable ». C'est le comportement de ytm-rs, qui demande confirmation quand il n'est pas sûr.
5. **Reprise** : l'import tourne en arrière-plan et mémorise sa progression localement, pour reprendre après une interruption, comme ytm-rs. Les requêtes sont espacées avec un délai croissant en cas d'erreur, pour éviter d'être bloqué par YouTube.
6. **Résultat** : une playlist locale, dans notre propre format (section 4), dont chaque piste est une référence `ytmusic`. On garde la référence Spotify d'origine dans un champ `imported_from`, pour retrouver la piste ou refaire la correspondance.

**Playlist locale d'abord, bibliothèque YouTube ensuite.** La destination par défaut est une playlist de notre app, qui ne demande aucun compte Google et se partage ensuite entre amis comme toute playlist collaborative. Une option permet d'écrire le résultat comme playlist privée dans la bibliothèque YouTube Music de l'utilisateur. Cette option exige une connexion Google : les bibliothèques non officielles comme ytmusicapi créent une playlist et y ajoutent des pistes avec une authentification par en-têtes de navigateur ([documentation ytmusicapi](https://ytmusicapi.readthedocs.io/en/stable/usage.html)), et leur authentification OAuth est signalée comme cassée en amont ([ytmusicapi\_rs](https://docs.rs/crate/ytmusicapi_rs/latest/source/README.md)). Pour cette écriture, on utilise donc la connexion dans une webview système (comme ytm-rs) avec le coffre de l'OS, pas le copier-coller d'en-têtes.

**Limites à annoncer à l'utilisateur :**

- Certaines pistes n'existent pas sur YouTube Music, ou n'existent que dans une autre version : elles apparaissent dans la liste « introuvables ».
- Les titres aimés ne deviennent pas des « J'aime » YouTube, mais une playlist « Titres aimés Spotify ».
- L'import est une copie à un instant donné ; il ne se synchronise pas avec les changements ultérieurs côté Spotify, sauf si l'utilisateur relance un import avec un nouvel export.
- Cette fonction ne contourne pas Spotify : elle ne copie que les métadonnées des playlists, et l'écoute se fait sur YouTube Music, avec ses propres CGU (voir les risques en section 7).

### Contrat du trait `Provider`

```rust
#[async_trait]
pub trait Provider: Send + Sync {
    fn id(&self) -> ProviderId;                       // spotify | ytmusic | soundcloud
    async fn search(&self, q: &str, kind: Kind) -> Result<Vec<Item>>;
    async fn resolve(&self, r: &TrackRef) -> Result<TrackMeta>;
    async fn open_stream(&self, r: &TrackRef) -> Result<AudioSource>; // PCM ou flux décodable
    async fn user_playlists(&self) -> Result<Vec<PlaylistRef>>;
    fn capabilities(&self) -> Capabilities;           // premium requis, seek, gapless...
}
```

Une `TrackRef` se réduit à `{ provider, id }`, plus `isrc` et `titre/artiste/durée` quand ils sont connus. C'est la seule chose qui voyage entre amis.

## 3. Partage P2P serverless

**On utilise [iroh](https://github.com/n0-computer/iroh) comme couche réseau, avec des playlists stockées comme documents CRDT synchronisés directement entre les appareils des amis.** Aucun serveur de compte, de base de données ou de relais de partage n'est à héberger par nous.

### Pourquoi le P2P

- **Coût et pérennité** : pas d'infrastructure à payer ni à maintenir. Si le projet s'arrête, les playlists continuent de se synchroniser, tant que les relais publics d'iroh existent ou avec un relais auto-hébergé (son code est open source).
- **Vie privée** : les playlists et les listes d'amis ne transitent par aucun serveur central.
- **Pas de point de contrôle** : un projet open source qui touche à des services tiers non officiels a intérêt à ne pas héberger de données utilisateur.
- **Les données sont petites** : quelques kilo-octets de références, ce qui convient très bien au P2P.

### Pourquoi iroh

iroh établit des connexions QUIC pair à pair : la voie la plus rapide est une connexion directe, obtenue par hole punching quand c'est possible, avec repli sur des serveurs relais en cas d'échec. On se connecte à une clé publique, pas à une adresse IP. Les points décisifs pour nous :

- **Connexion par clé publique** : on joint un appareil par son identifiant, une clé publique ed25519 de 32 octets, au lieu d'une IP. Cette clé identifie un appareil, pas une personne (voir « Identités et invitations »).
- **Chiffrement de bout en bout** inclus (QUIC, TLS 1.3) : un relais ne peut pas lire le trafic qu'il transmet ([FAQ iroh](https://www.iroh.computer/docs/faq)).
- **Relais et annuaire publics de n0, à remplacer à terme** : par défaut, iroh passe par des relais gratuits mais limités en débit, gérés par la société n0 et non par une communauté, que n0 présente comme destinés au développement et aux tests ([documentation iroh](https://docs.iroh.computer/add-a-relay)). Pour retrouver un appareil à partir de sa clé, iroh publie et résout aussi des enregistrements signés sur le serveur DNS de n0, `dns.iroh.link` ([documentation iroh](https://docs.iroh.computer/connecting/dns-discovery)). Pour quelques kilo-octets de playlists entre amis, ces limites ne devraient pas gêner. On rend toutefois les adresses de relais et de DNS configurables dès la v1, pour pouvoir passer à un relais auto-hébergé (`iroh-relay`) et à notre propre `iroh-dns-server`. Un relais n'est utile qu'au départ et pour le repli : une fois la connexion directe établie, il n'intervient plus.
- **Briques réutilisables** : `iroh-gossip` (publication/abonnement) pour diffuser les changements en direct, et `iroh-blobs` pour d'éventuelles pochettes ou données plus grosses.
- **100 % Rust**, licence MIT/Apache-2.0, version 1.0 publiée.

### Alternatives écartées

| Option | Pourquoi pas |
| --- | --- |
| Relais Cloudflare comme ytm-rs | Simple et fiable, mais il faut héberger et payer un service, ce qui contredit l'objectif serverless |
| libp2p | Très complet mais plus lourd à configurer (NAT, relais, découverte) ; iroh couvre le besoin plus directement |
| WebRTC | Pensé pour le navigateur, nécessite un serveur de signalisation |
| Matrix / ActivityPub | Exigent un serveur ou une fédération |
| Serveur central (Supabase, Firebase) | Coût, comptes, données utilisateur à protéger |

### Identités et invitations

1. Au premier lancement, l'app génère une paire de clés ed25519 d'appareil, stockée dans le coffre de l'OS (comme ytm-rs pour ses identifiants). C'est l'identifiant iroh de cet appareil. Pour qu'un même utilisateur ait plusieurs appareils, une **clé d'utilisateur** distincte signe les clés de ses appareils ; c'est elle qui figure dans la liste `members` des playlists. Un pseudo et un avatar sont facultatifs et voyagent avec le profil.
2. Pour inviter un ami, on génère un **lien d'invitation** (ticket) contenant l'identifiant de la playlist, l'adresse de l'appareil hôte (sa clé, son relais et ses adresses directes) et une capacité signée par le propriétaire : rôle accordé, expiration, usage unique ou non. Comme le ticket contient déjà le relais de l'hôte, la première connexion ne dépend pas de l'annuaire DNS.
3. L'ami ouvre le lien (schéma `monapp://join/...`), l'app se connecte à l'hôte, télécharge le document et s'abonne aux changements.
4. Chaque pair peut ensuite synchroniser avec n'importe quel autre pair qui a la playlist, pas seulement l'hôte, à condition de connaître son identifiant : le document liste les appareils des membres, et les pairs en ligne se retrouvent sur un topic `iroh-gossip` propre à la playlist. Si l'hôte est hors ligne, les amis en ligne continuent d'éditer et de se synchroniser entre eux.

### Hors ligne et disponibilité

Sans serveur, deux appareils ne peuvent échanger que s'ils sont en ligne en même temps. C'est la contrepartie principale du serverless. Atténuation : chaque appareil garde une copie locale complète et les éditions faites hors ligne fusionnent à la reconnexion (section 4). Le rattrapage ne passe pas par `iroh-gossip`, qui ne touche que les pairs en ligne au moment de l'envoi : à chaque connexion, deux pairs échangent leurs vecteurs de version Loro et s'envoient les mises à jour manquantes sur un flux direct. Si l'absence de pair en ligne devient gênante, on pourra proposer un « pair toujours allumé » optionnel (un petit binaire à lancer sur un Raspberry Pi ou un NAS) sans changer le protocole.

### Sessions d'écoute synchronisées

C'est une seconde fonction, plus tard dans la feuille de route : une session « à écouter ensemble » où un hôte pilote la lecture et les invités suivent. Le principe de ytm-rs s'applique : on ne transporte que l'état de lecture (piste courante, position, pause) et chacun joue l'audio avec son propre compte. Ici, le canal est un topic `iroh-gossip` plutôt qu'un Worker Cloudflare, et le dispositif de droits (qui peut pause, passer, ajouter) repose sur les mêmes capacités que les invitations.

## 4. Playlists collaboratives

**Chaque playlist est un document [Loro](https://github.com/loro-dev/loro) (CRDT) : tout le monde peut l'éditer, même hors ligne, et les copies fusionnent sans conflit.** On évite ainsi tout serveur arbitre et tout « dernier qui écrit gagne » qui écraserait le travail d'un ami.

### Pourquoi Loro

Loro est une bibliothèque CRDT en Rust, également disponible en JavaScript et Swift, conçue pour les applications local-first : elle fonctionne hors ligne, fusionne automatiquement les conflits et offre annuler/rétablir et voyage dans le temps. Ses conteneurs couvrent notre besoin : `LoroMovableList` pour une liste réordonnable (glisser-déposer sans dupliquer ni perdre de piste), `LoroMap` pour les métadonnées, et `LoroText` pour le titre et la description. Les alternatives valables sont Automerge et yrs ; Loro nous convient notamment pour sa liste déplaçable et son historique navigable. Le choix reste réversible tant que Loro reste confiné au crate sync et que l'on ne manipule que nos propres types dans le crate `core`.

### Modèle de données

```
Playlist (LoroDoc)
 ├─ meta: Map      { title, description, cover, created_at }
 ├─ members: Map   { <clé publique> -> { role, pseudo, added_by, signature } }
 └─ tracks: MovableList
      └─ Map { provider, id, isrc?, title, artist, duration_ms, added_by, added_at }
```

La liste ne contient que des références, jamais de fichier audio. Les métadonnées de la piste (titre, artiste, durée) sont copiées dans le document pour afficher la playlist sans interroger les trois services, et pour permettre le repli ci-dessous.

### Rôles et permissions

| Rôle | Peut |
| --- | --- |
| Propriétaire | Tout : inviter, changer les rôles, supprimer la playlist |
| Éditeur | Ajouter, retirer, réordonner les pistes |
| Lecteur | Voir et écouter, sans modifier |

Sans serveur, personne ne peut imposer ces rôles : ce sont les applications des pairs qui les vérifient. Loro ne signe pas les opérations et n'en identifie l'auteur que par un PeerID numérique choisi par le client, donc falsifiable. On enveloppe donc chaque mise à jour Loro exportée dans un message signé par la clé de son auteur, vérifié **avant** l'import. Un pair honnête refuse d'importer une mise à jour non signée, ou signée par une clé qui n'est pas éditeur dans la liste `members`, elle-même modifiable seulement par des messages signés du propriétaire. Ce filtre doit donner le même résultat chez tous les pairs, sinon leurs copies divergent. Un changement de rôle concurrent avec des éditions reste un cas ambigu, problème connu du contrôle d'accès dans les CRDT : on fige donc une règle simple et déterministe, testée avant la v1. **Limite assumée** : un participant malveillant avec le droit d'édition peut abîmer la playlist. Le remède est l'historique : n'importe quel éditeur peut revenir à une version antérieure, et le propriétaire peut révoquer une clé. C'est un modèle de confiance entre amis, pas un système contre des attaquants.

### Repli entre services

Un ami n'a peut-être pas Spotify Premium, ou n'a pas de compte SoundCloud. Une piste `spotify:xyz` est alors injouable pour lui. L'app tente un repli dans cet ordre :

1. Le même service avec le compte de l'utilisateur, si disponible.
2. Une piste équivalente sur un autre service, retrouvée par ISRC seulement si le service cible accepte cette recherche (la recherche Spotify le permet ; YouTube Music et SoundCloud n'offrent pas de recherche par ISRC documentée), sinon par recherche titre + artiste + durée (à ±2 secondes).
3. Si la correspondance est incertaine, on demande confirmation à l'utilisateur plutôt que de deviner, comme le fait ytm-rs pour l'import Spotify. Le choix est mémorisé localement, jamais renvoyé dans le document partagé.

### Cas limites à gérer

- **Deux amis déplacent la même piste en même temps** : le conteneur de liste déplaçable choisit une position finale déterministe, identique pour tous.
- **Une piste est supprimée chez l'un et réordonnée chez l'autre** : le déplacement l'emporte. La piste réapparaît à sa nouvelle place, chez tout le monde, sans doublon (règle de `LoroMovableList`, vérifiée par le test `concurrent_delete_and_move_converge_to_moved` du crate sync, qui casse si Loro la change).
- **Piste devenue indisponible sur le service** : elle reste dans la liste, marquée comme indisponible, avec proposition de repli.
- **Croissance de l'historique** : on compacte périodiquement les documents en instantanés.

## 5. Interface GPUI et thèmes personnalisés

**L'interface est en GPUI, avec un design system maison construit sur des jetons sémantiques ; un thème est un simple fichier TOML que l'utilisateur peut écrire, partager et recharger à chaud.**

### GPUI et ses briques

GPUI est le framework d'interface de l'éditeur Zed, en Rust, rendu sur GPU. On utilise les crates gpui-pre publiés sur crates.io, des instantanés du GPUI de Zed, plutôt qu'une dépendance git. GPUI reste avant la 1.0 et les versions successives apportent souvent des changements cassants. **On verrouille donc une version précise dans `Cargo.lock` et on isole l'usage de GPUI dans un crate `ui`**, pour que les mises à jour soient un travail localisé.

Les crates de la famille `gpui-pre-*` avancent ensemble : on les épingle toutes à la même version exacte (`=`), jamais avec une version flottante.

```toml
[dependencies]
gpui = { package = "gpui-pre", version = "=0.3.14" }
gpui_platform = { package = "gpui-pre-platform", version = "=0.3.14", features = ["font-kit", "wayland", "x11"] }
```

- **Version** : au 27 novembre 2026, `gpui-kit` 0.11.0 épingle le cœur à `=0.3.14`. On vérifie la dernière version disponible au démarrage du projet, puis on la fige.
- **Compatibilité (important)** : `gpui-base` et `gpui-component` dépendent eux-mêmes d'une version exacte de `gpui-pre`. Si notre épinglage diffère du leur, Cargo compile deux GPUI dont les types ne correspondent pas, et le projet ne compile plus. On part donc de `gpui-kit`, qui fournit GPUI, `gpui-base` et, en option, `gpui-component` sur un jeu de versions cohérent ; à défaut, on épingle exactement la version de `gpui-pre` exigée par la version de `gpui-base` choisie.
- **Alias** : les crates `gpui-pre-*` gardent les noms de bibliothèque d'origine (par exemple `gpui_platform` pour `gpui-pre-platform`), donc le code écrit `use gpui::*;`. L'alias `package =` ci-dessus est facultatif ; on le garde pour que le nom de la dépendance corresponde au nom utilisé dans le code.
- **Plateformes** : sur macOS, `font-kit` est nécessaire pour dessiner les glyphes ; sur Linux et FreeBSD, il faut au moins `wayland` ou `x11` ; sur Windows, aucune option n'est requise.
- **Rust** : GPUI demande la dernière version stable du compilateur.

Pour ne pas tout reconstruire, on s'appuie sur l'écosystème [gpui-component](https://github.com/longbridge/gpui-component) (plus de 60 composants). Son crate `gpui-base` correspond exactement à notre cas : il fournit le comportement, l'état et les interactions difficiles (focus, clavier, listes, popovers) sans imposer de style, pour que l'application possède son propre design. On utilise `gpui-base` pour le comportement, et notre propre couche pour le rendu.

### Couches du design system

1. **Jetons** (`tokens`) : couleurs, espacements, rayons, ombres, typographie, durées d'animation. Aucun composant n'utilise une valeur en dur.
2. **Thème** (`theme`) : un jeu de valeurs pour ces jetons, chargé depuis un fichier, exposé comme état global GPUI.
3. **Composants** (`ui`) : boutons, curseur de lecture, liste de pistes, carte de playlist, avatar d'ami... écrits en lisant uniquement le thème courant.
4. **Écrans** (`app`) : bibliothèque, recherche, file d'attente, playlists partagées, réglages.

### Jetons sémantiques

Les jetons décrivent un rôle, pas une couleur : `surface`, `surface_raised`, `text_primary`, `text_secondary`, `accent`, `on_accent`, `border`, `focus_ring`, `success`, `warning`, `danger`, `now_playing`. Un composant demande `accent`, jamais « bleu », ce qui permet à un thème de tout restyler sans toucher au code.

### Format d'un thème

```toml
[meta]
id = "aurora"
name = "Aurora"
kind = "dark"            # dark | light
extends = "default-dark" # facultatif : hérite des jetons non définis
schema = 1

[colors]
surface        = "#0E1016"
surface_raised = "#161923"
text_primary   = "#ECEEF4"
text_secondary = "#9AA0B4"
accent         = "#7C5CFF"
on_accent      = "#FFFFFF"

[shape]
radius_sm = 6
radius_md = 12
radius_lg = 20

[type]
font_ui = "Inter"
font_mono = "JetBrains Mono"

[motion]
fast_ms = 120
base_ms = 200
```

### Comportement

- **Dossier utilisateur** : les thèmes sont lus dans le dossier de configuration de l'app (`themes/*.toml`), en plus des thèmes livrés avec l'app.
- **Héritage** : `extends` permet d'écrire un thème de dix lignes qui ne change que l'accent.
- **Validation** : un fichier invalide ne casse pas l'app ; on affiche l'erreur dans les réglages et on garde le thème précédent. Un avertissement signale un contraste texte/fond insuffisant (cible WCAG AA, 4,5:1).
- **Rechargement à chaud** : un observateur de fichiers recharge le thème et redessine l'interface immédiatement, ce qui rend la création de thèmes agréable.
- **Clair / sombre** : l'option « suivre le système » choisit automatiquement le thème clair ou sombre désigné par l'utilisateur.
- **Accent dynamique (facultatif)** : l'accent peut être dérivé de la pochette en cours, avec un garde-fou de contraste.
- **Partage de thèmes** : comme un thème est un petit fichier, il peut voyager par le même canal iroh que les playlists (phase ultérieure), avec une confirmation avant installation. Un thème ne contient que des valeurs, jamais de code exécutable.

## 6. Internationalisation : fr-FR et en

**On utilise [Project Fluent](https://github.com/projectfluent/fluent-rs) : un fichier `.ftl` par langue, géré par un petit crate `i18n` qui isole la bibliothèque choisie.** Fluent est conçu pour les langues qui ont des pluriels, des genres et des accords, ce que de simples tables clé/valeur gèrent mal.

### Pourquoi Fluent plutôt que des clés/valeurs

En français, « 0 piste » et « 1 piste » sont au singulier, « 2 pistes » au pluriel ; en anglais, 0 est au pluriel. Fluent définit ces règles dans la traduction elle-même, donc les traducteurs peuvent les adapter sans toucher au code, et on n'assemble jamais de phrases par concaténation. L'écosystème Rust offre fluent-rs (briques de bas niveau, dont `fluent-bundle`, `fluent-fallback` et un outil de pseudo-localisation) et des surcouches plus pratiques comme [`fluent-i18n`](https://docs.rs/fluent-i18n/) ou `i18n-embed`. Nous branchons une de ces surcouches derrière notre propre macro `t!`. Les surcouches récentes sont encore jeunes : **à valider au démarrage par un petit prototype** (chargement, repli, changement de langue à chaud).

### Organisation des fichiers

```
locales/
 ├─ en/main.ftl      # langue de référence (source des clés)
 └─ fr-FR/main.ftl
```

```fluent
# locales/en/main.ftl
playlist-tracks = { $count ->
    [one] { $count } track
   *[other] { $count } tracks
}
share-invite = { $friend } invited you to "{ $playlist }"

# locales/fr-FR/main.ftl
playlist-tracks = { $count ->
    [one] { $count } piste
   *[other] { $count } pistes
}
share-invite = { $friend } vous a invité à « { $playlist } »
```

### Règles de fonctionnement

- **Détection** : la langue du système est lue au démarrage (crate `sys-locale`), puis négociée avec les langues disponibles. Un réglage permet de la forcer.
- **Chaîne de repli** : `fr-FR` puis `fr` puis `en`. Une clé manquante en français s'affiche en anglais, jamais comme une clé brute.
- **Changement à chaud** : la langue courante est un état global GPUI ; la changer redessine toute l'interface sans redémarrage.
- **Aucun texte en dur** dans les composants. Chaque chaîne visible passe par `t!("cle")`. Une vérification en CI refuse les littéraux dans le crate `ui`.
- **Typographie française** : espaces insécables avant `: ; ! ?` et guillemets «  », écrits dans les fichiers `.ftl` (voir l'exemple ci-dessus).
- **Dates, nombres, durées** : formatés selon la langue (ex. « 3 min 24 s » ou « 3:24 » ; « 1 234,5 » contre « 1,234.5 »), via ICU4X (`icu`) si les besoins dépassent ce que Fluent fait seul.
- **Qualité** : un test vérifie que toutes les clés de `en` existent en `fr-FR` et que les variables correspondent. Un mode de pseudo-localisation (textes allongés et accentués) révèle les débordements de mise en page.
- **Ajout d'une langue** : copier le dossier `en`, traduire, déclarer la langue. Les contributeurs n'ont pas besoin de savoir programmer.
- **Texte venant des services** : titres et artistes viennent de Spotify, YouTube ou SoundCloud et restent dans leur langue d'origine ; on ne les traduit pas.

## 7. Structure du projet, risques et feuille de route

### Workspace Cargo

```
app/            binaire du bureau : ligne de commande, journal, sous-processus de connexion
shell/          l'application : écrans, navigation, dialogues, atelier (GPUI)
data/           réglages, reprise de lecture, titres aimés, pochettes, avatars
lyrics/         paroles : modèle, lecteurs de formats, sources Unison et LRCLIB
desktop/        services du bureau : Discord, notifications système, mises à jour
ui/             composants du design system (lisent le thème)
theme/          jetons, chargement TOML, rechargement à chaud
i18n/           chargement Fluent, macro t!, détection de langue
core/           modèle Track/Playlist/Queue, état du lecteur
audio/          cpal + symphonia, volume, crossfade, file de lecture
providers/
 ├─ spotify/     librespot + API Web
 ├─ ytmusic/     API web interne + extraction des flux
 └─ soundcloud/  API officielle ou client_id web
share/          modèle du partage, portable : clés, rôles, invitations, documents Loro, écoute, amis
sync/           transport : nœud iroh, gossip, session d'écoute (réexporte share)
locales/        fichiers .ftl (en, fr-FR)
themes/         thèmes livrés avec l'app
```

Les dépendances vont toujours vers le bas : `app` dépend de `shell` (et, par lui, de `desktop`, `data`, `lyrics`, `ui`, `sync` et `providers`) ; `sync` dépend de `share`, jamais l'inverse, et `core` ne dépend de rien d'externe. `shell` est la partie que le web partagera avec le bureau ; `app` et `desktop` n'existent que sur un poste. Les services prévus (Apple Music, Deezer, Tidal) sont des **features Cargo** de `app` et `shell`.

### Risques et parades

| Risque | Gravité | Parade |
| --- | --- | --- |
| Contre les CGU des services (librespot, YouTube, `client_id` SoundCloud) | Élevée | Providers en features isolées, mention claire dans le README et l'app, pas de téléchargement ni de copie durable de l'audio, aucun contenu audio hébergé ni relayé par nous |
| Cassure côté YouTube (changements d'extraction) | Élevée | Module dédié, mises à jour rapides, `yt-dlp` en secours externe, tests de bout en bout planifiés |
| Protocole Spotify qui change | Moyenne | Suivre librespot, épingler la version, indiquer le Premium requis |
| Retrait DMCA du dépôt pour contournement de mesure technique : librespot déchiffre les flux Spotify, et l'extraction YouTube déchiffre les signatures des URL de flux (motif invoqué contre youtube-dl en 2020) | Élevée | Ne pas embarquer de code d'extraction copié ; documenter l'architecture ; prévoir un miroir ; garder ces modules optionnels ; faire trancher la question par un juriste avant toute diffusion |
| Licence GPL-3.0 de ytm-rs | Moyenne | Ne pas copier son code, sauf décision d'adopter GPL-3.0 pour tout le projet |
| GPUI instable avant 1.0 | Moyenne | Version verrouillée, usage isolé dans `ui`, mises à jour planifiées |
| Pairs hors ligne ; relais et annuaire publics de n0 limités en débit et sans garantie | Faible à moyenne | Copie locale complète, fusion à la reconnexion, « pair toujours allumé » optionnel ; adresses de relais et de DNS configurables, auto-hébergement possible |
| Éditeur malveillant sur une playlist | Faible | Modèle de confiance entre amis, historique, révocation de clé |

Ce document n'est pas un avis juridique. Avant une diffusion publique, faire relire la question des CGU et des licences par un juriste.

### Feuille de route

&#91;embedded content: feuille de route · 5 phases\]

On livre d'abord un lecteur utilisable seul, puis on ajoute les providers du plus simple au plus fragile. Le partage P2P vient après, quand il y a déjà de la musique à partager.

## Validation

Relecture et validation le 27 novembre 2026 par Claude Opus 5.5 (effort high). Treize idées fausses ont été corrigées dans le texte.

| Section | Idée fausse | Correction |
| --- | --- | --- |
| 1 et 3 | « Aucun serveur », au sens strict | iroh passe par défaut par les relais et le DNS de n0, gratuits mais limités et présentés comme destinés au développement ; adresses configurables, auto-hébergement possible |
| 3 | Relais gérés par « la communauté » | Ils sont gérés par la société n0 |
| 3 | La clé iroh est l'identité de l'utilisateur | Elle identifie un appareil ; une clé d'utilisateur signe les clés de ses appareils |
| 3 | `iroh-gossip` suffit à synchroniser | Gossip ne touche que les pairs en ligne ; rattrapage par échange des vecteurs de version Loro |
| 3 | Pas besoin de l'annuaire pour rejoindre | Le ticket embarque le relais de l'hôte, pour ne pas dépendre du DNS à la première connexion |
| 4 | Chaque opération Loro est signée | Loro ne signe rien et ses PeerID sont falsifiables ; signature à l'enveloppe, vérifiée avant import, filtre identique chez tous les pairs |
| 4 | L'ISRC retrouve une piste partout | Seulement si le service cible accepte la recherche par ISRC ; pas YouTube Music ni SoundCloud |
| 4 | Loro isolé dans `core` | Loro confiné à `sync`, cohérent avec le workspace |
| 2 | librespot lit avec le Client ID de l'utilisateur | librespot a son propre flux de connexion ; le Client ID ne sert qu'à l'API Web |
| 2 | L'API SoundCloud est utilisable telle quelle | Elle exige un secret client, impossible à embarquer dans une app open source |
| 2 | L'import « contourne » Spotify Premium | Il ne copie que des métadonnées ; l'écoute se fait sur YouTube Music |
| 5 | Épingler `gpui-pre` indépendamment de `gpui-base` | Deux versions de GPUI ne compilent pas ensemble ; partir de `gpui-kit` ou aligner les versions |
| 7 | « Pas de contournement de DRM » | Faux : librespot et l'extraction YouTube déchiffrent des flux ou des signatures ; risque relevé à Élevée |

Points encore ouverts, à trancher par prototype ou par un juriste : disponibilité et délai de l'export Spotify pour un compte gratuit ; règle exacte de Loro pour une suppression concurrente d'un déplacement ; choix de la surcouche Fluent ; statut juridique des modules librespot et YouTube.

## Sources

- [ytm-rs (GitHub)](https://github.com/grapedjuice/ytm-rs) : client YouTube Music en Rust, GPL-3.0
- [librespot](https://github.com/librespot-org/librespot) : client Spotify open source, Premium requis
- [Spotify : mise à jour de l'accès développeur (février 2026)](https://developer.spotify.com/blog/2026-02-06-update-on-developer-access-and-platform-security) et [TechCrunch](https://techcrunch.com/2026/02/06/spotify-changes-developer-mode-api-to-require-premium-accounts-limits-test-users/)
- [SoundCloud for Developers : obtenir une clé d'API](https://developers.soundcloud.com/docs/api)
- [iroh](https://github.com/n0-computer/iroh) et [documentation iroh sur docs.rs](https://docs.rs/crate/iroh/latest)
- [Loro (CRDT)](https://github.com/loro-dev/loro) et [documentation sur docs.rs](https://docs.rs/loro)
- [gpui-component](https://github.com/longbridge/gpui-component) et [gpui-base sur docs.rs](https://docs.rs/crate/gpui-base/0.6.0)
- [fluent-rs (Project Fluent)](https://github.com/projectfluent/fluent-rs) et [fluent-i18n](https://docs.rs/fluent-i18n/)

* [gpui-pre sur docs.rs](https://docs.rs/gpui-pre/) et [gpui-kit sur docs.rs](https://docs.rs/gpui-kit/) : famille de crates `gpui-pre-*`, versions et options de plateforme

- [Spotify : comprendre vos données](https://support.spotify.com/in-en/article/understanding-my-data/) : contenu de l'export de playlists et de bibliothèque
- [ytmusicapi](https://ytmusicapi.readthedocs.io/en/stable/usage.html) et [ytmusicapi\_rs](https://docs.rs/crate/ytmusicapi_rs/latest/source/README.md) : création de playlists YouTube Music et authentification

* [iroh : relais](https://docs.iroh.computer/add-a-relay), [découverte DNS](https://docs.iroh.computer/connecting/dns-discovery) et [FAQ](https://www.iroh.computer/docs/faq) : relais publics de n0, annuaire `dns.iroh.link`, chiffrement
* [spotatui, code du lecteur librespot](https://docs.rs/crate/spotatui/0.34.5/source/src/player/streaming.rs) : identifiant client utilisé par librespot
* [SoundCloud : mises à jour de sécurité de l'API](https://developers.soundcloud.com/blog/security-updates-api) : ressources publiques réservées au flux client\_credentials
