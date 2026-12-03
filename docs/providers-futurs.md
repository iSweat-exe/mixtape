# Providers à ajouter : pistes, et connexion officielle ou non

État au 2026-12-02. Aujourd'hui : Spotify (librespot + API Web), YouTube Music
(API web interne, `yt-dlp` en secours), SoundCloud (API officielle *ou* `client_id`
web, signalé « non officiel » dans les réglages). Voir la section 2 de
`docs/architecture.md`.

> Les points marqués **(à vérifier)** viennent de ma connaissance des services, pas
> d'un essai : conditions d'API, quotas et CGU changent. À contrôler avant de coder.

## État du code : Apple Music, Deezer, Tidal sont prévus

Squelettes en place (2026-12-02), **sans communication avec les services** :

| Service | Crate | Connexion officielle | Connexion non officielle |
| --- | --- | --- | --- |
| Apple Music | `crates/provider-applemusic` | Jeton de développeur signé avec sa propre clé MusicKit (`DeveloperToken`) | aucune prévue |
| Deezer | `crates/provider-deezer` | Application créée par l'utilisateur, OAuth 2 (`OAuthCode`) | Cookie `arl` d'une session web (`WebviewCookies`) |
| Tidal | `crates/provider-tidal` | Identifiant client, OAuth PKCE (`OAuthPkce`) | Code d'appareil (`DeviceCode`) |

Ce qui existe déjà :

- `ProviderId::{AppleMusic, Deezer, Tidal}` (`crates/core`), avec `PLANNED` et
  `is_planned()` : le code les connaît, leurs pistes peuvent voyager dans une
  playlist partagée et passent par le **repli** vers un service jouable.
- `AuthKind`, `AuthMode` et `Maturity` dans `mixtape-provider`, et
  `Provider::auth_modes()` / `Provider::maturity()`.
- Un crate par service (types d'identifiants sans secret dans les journaux,
  capacités, points d'entrée du trait qui répondent « pas encore disponible »),
  derrière une feature du crate `app` (`applemusic`, `deezer`, `tidal`).
- `crates/app/src/providers.rs` (`planned()`), et la carte « Bientôt disponibles »
  de Réglages › Comptes, qui affiche les modes de connexion, le non officiel signalé.
- Icônes et noms d'affichage.

Pour terminer un service : écrire recherche, métadonnées et flux dans son crate,
passer `maturity()` à `Ready`, ajouter son cas dans `provider_usable`
(`shell/integrations/ytmusic.rs`) et dans `load_current` (`shell/player/playback.rs`), remplacer la
ligne de la carte « Bientôt » par une vraie carte de connexion, et stocker les
secrets dans le coffre du système (`keyring`).

**Apple Music : point dur.** Le flux est protégé (DRM) et lu seulement par les
kits d'Apple. Sans voie légale de lecture pour un lecteur Rust, ce provider
resterait limité à la recherche, aux métadonnées et aux playlists.

## Spotify : deux voies, déjà en place

Réglages › Comptes › Spotify propose le choix, comme SoundCloud :

- **Officiel** : application Spotify de l'utilisateur (Client ID, PKCE) pour l'API Web (playlists, titres likés), puis librespot pour la lecture.
- **Non officiel** : librespot seul, **sans Client ID**. Lecture avec un compte Premium, métadonnées publiques de la piste ; pas de playlists ni de titres likés. Il repose sur l'identifiant client d'un autre logiciel et peut cesser de marcher.

Piste non retenue pour l'instant : une session web (cookie `sp_dc`) donnerait la bibliothèque à un compte gratuit sans Client ID, mais exige des secrets que Spotify fait tourner ; à étudier si la demande existe.

## Principe : deux voies de connexion par provider

Comme SoundCloud, chaque provider peut proposer :

| Voie | Quand | Ce qu'on affiche |
| --- | --- | --- |
| **Officielle** | API publique documentée : clé fournie par l'utilisateur, OAuth (PKCE ou code d'appareil), serveur auto-hébergé | Rien de spécial |
| **Non officielle** | Interface web ou mobile du service : cookies d'une webview (comme YouTube Music), `client_id` du site, lecture de la page publique | Bandeau « non officiel : peut cesser de marcher, CGU du service » dans Réglages › Comptes |

Règle : **l'officielle est toujours l'option par défaut quand elle existe**, la non
officielle est un choix explicite de l'utilisateur. Aucun secret embarqué dans le
binaire (une app open source ne peut pas en cacher un).

### Ajouter un service

`AuthKind` / `AuthMode` existent déjà dans `mixtape-provider` (voir plus haut). Par nouveau
service : une variante de `ProviderId` (`crates/core/src/track.rs`, y compris `ALL` et
`SERVICES`), un crate `crates/provider-<nom>` derrière une feature du crate `app`, une
icône dans `assets/icons/` et dans `crates/ui/src/foundation/icons.rs`, le nom dans
`shell/chrome/player_bar.rs`, les chaînes i18n, et une carte dans la page Comptes. Les secrets
vont dans le coffre du système (`keyring`), jamais dans `settings.toml`.

## Candidats, par ordre d'intérêt

| # | Service | Pourquoi | Voie officielle | Voie non officielle | Risque | Effort |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | **Subsonic / Navidrome / Jellyfin** (serveur perso) | Sa propre bibliothèque, à distance, sans abonnement. Public technique de l'app. | API Subsonic ouverte (jeton + sel) ; API Jellyfin (clé API ou connexion) | — | Nul | Faible |
| 2 | **Audius** | Catalogue ouvert et gratuit, flux complet, sans compte pour écouter | API publique d'Audius **(à vérifier : clé/nom d'app)** | — | Faible | Faible |
| 3 | **Jamendo** | Musique sous licence libre, flux MP3 complets, légal | API v3 avec `client_id` gratuit **(à vérifier : usage non commercial)** | — | Faible | Faible |
| 4 | **Bandcamp** | Beaucoup d'indépendants ; écoute libre, achats retrouvables | Aucune API publique de lecture **(à vérifier)** | Lecture de la page publique (JSON embarqué dans la page), cookie `identity` pour la collection achetée | Moyen (page qui change) | Moyen |
| 5 | **Deezer** | Gros catalogue, autre langue que Spotify | API publique : métadonnées et extraits de 30 s seulement **(à vérifier : inscription de nouvelles apps)** | Session web (cookie) pour le flux complet : zone grise, flux chiffrés | **Élevé** pour le flux complet | Élevé |
| 6 | **Tidal** | Qualité sans perte, public audiophile | API développeur de Tidal pour le catalogue et les playlists **(à vérifier : lecture)** | Connexion par code d'appareil avec l'identifiant d'un autre logiciel (comme librespot) | Élevé (CGU) | Élevé |
| 7 | **Radio Browser** (webradios) | Gratuit, ouvert, des milliers de flux directs ; pas de « durée » : cas à part | API communautaire ouverte | — | Nul | Faible |
| 8 | **Podcast Index / RSS** | Les flux sont des MP3 directs ; même moteur | API Podcast Index (clé gratuite) | — | Nul | Moyen (modèle « épisode » ≠ « piste ») |
| 9 | **Qobuz** | Sans perte, achat de fichiers | Aucune API publique de lecture **(à vérifier)** | Identifiants extraits du lecteur web, utilisés par des outils tiers | **Élevé** | Élevé |
| 10 | **Apple Music** | Très gros catalogue | MusicKit (compte développeur payant, lecture DRM dans leurs kits) | — | Élevé, et lecture hors de portée pour un lecteur Rust | Très élevé |

### Mon ordre de travail

1. **Subsonic/Navidrome/Jellyfin** : zéro risque juridique, forte valeur, et ça
   force à écrire proprement `AuthKind::ServerLogin` (adresse du serveur + compte).
2. **Audius** et **Jamendo** : deux sources légales et gratuites, utiles pour que
   l'app soit utilisable *sans aucun abonnement*. Ils valident `AuthKind::None` /
   `ApiKey`.
3. **Bandcamp** : premier vrai cas « non officiel » pour exercer le bandeau et le
   choix de voie, avec peu de risque.
4. **Deezer**, **Tidal**, **Qobuz** : seulement si la demande est là, et en
   voie officielle d'abord ; la voie non officielle y touche à des flux protégés.
   Décision juridique à prendre (même logique que `docs/legal/licences-tierces.md`).

### Points d'attention communs

- **Repli entre services** (`crates/provider/src/matching.rs`) : un nouveau service
  sans ISRC cherchable (`isrc_search: false`) tombe sur la correspondance par
  titre, artiste et durée. Prévoir des jeux de tests par service.
- **Écoute partagée** : un invité doit pouvoir lire la piste de l'hôte avec *son*
  compte. Un service sans équivalent chez l'invité passe par le repli ; plus il y
  a de services, plus ce repli compte.
- **Import** (`crates/provider/src/import.rs`) : chaque service qui expose des
  playlists devrait pouvoir servir de source d'import, pas seulement Spotify.
