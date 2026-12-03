# YTMUSIC-AUDIT.md

Audit de la crate `mixtape` (provider YouTube Music) — rate limits, age-gate, installation `yt-dlp`, bugs.

---

## Suivi (2026-12-02)

Relecture de l'audit contre le code :

- **Appliqué** — `visitorData` garanti avant `stream()` (`YtMusic::ensure_visitor`) ; clients d'application mémorisés (`stream::ClientHealth`) : le dernier qui a réussi passe en premier, un client dont l'adresse est refusée passe en dernier pendant 3 min. `direct_url_works` reste appelé pour chaque piste (l'adresse est propre à la piste) : le cache « par client » décrit plus bas aurait supprimé ce test, et n'a donc pas été retenu tel quel.
- **Corrigé hors audit** — messages « réservé aux adultes » avec une longue suite d'espaces.
- **Non retenu** — P3 « raison perdue » (déjà conservée dans `Unplayable::Refused`), P3 `Cookies::get` (une valeur de cookie ne contient pas de `;`), P3 debounce (déjà présent dans `shell/search.rs`).
- **Reste à décider** — P2 téléchargement de `yt-dlp` (choix produit : le code le veut « jamais embarqué ») ; P2 `library()` sur `logged_in() == None` (une bibliothèque vide est aujourd'hui volontairement valide).

---

## Contexte

La crate suit la même architecture que `ytm-rs` : navigation via l'API web interne InnerTube (`WEB_REMIX`), flux via clients d'application (`VISIONOS`, `ANDROID_VR`, `IOS`) puis fallback `yt-dlp`. L'architecture est saine. Les problèmes décrits (rate limits, age-gate, installation `yt-dlp`) viennent de causes précises et localisées, listées ci-dessous par priorité.

---

## P1 — Rate limits : cache de `direct_url_works`

### Problème

`stream.rs::open()` appelle `direct_url_works()` **avant chaque lecture**, et pour **chaque client** de la liste `CLIENTS` (jusqu'à 3). Sur une playlist de 50 titres préchargés, cela peut générer 150 à 300 requêtes googlevideo en rafale, exactement le pattern que YouTube identifie comme bot.

```rust
// stream.rs
Ok(Ok(format)) if direct_url_works(&format.url, client.user_agent) => { ... }
```

### Correctif

Ajouter un cache par client dans `YtMusic` :

```rust
// lib.rs, struct YtMusic
client_ok: Mutex<HashMap<&'static str, Instant>>,
```

Dans `stream::open()`, ne tester `direct_url_works` que si le client n'est pas marqué OK récemment (< 5 min). Si un client a réussi il y a 2 minutes, l'utiliser directement sans test.

Passer le cache à `stream::open()` en paramètre (ou exposer une fonction `stream::open_with_cache`).

### Impact attendu

Division par 3 à 6 du trafic googlevideo. C'est la cause n°1 des rate limits observés.

---

## P1 — Rate limits : `visitorData` absent au démarrage

### Problème

`lib.rs::stream()` passe bien `self.visitor` à `stream::open()`, mais `self.visitor` n'est rempli qu'après le **premier appel `music_call`** (dans `YtMusic::call`). Si l'utilisateur lance la lecture avant toute navigation (lien direct, "Listen again" au démarrage), `visitor` est `None` et les 3 requêtes `player` partent **en anonyme sans visitor** → rate limit immédiat.

```rust
// lib.rs
pub fn stream(&self, video_id: &str) -> Result<AudioSource> {
    let visitor = self.visitor.lock()...clone();  // peut être None
    stream::open(&self.endpoints, video_id, visitor.as_deref(), self.cookies.as_ref())
}
```

### Correctif

Garantir un `visitorData` avant tout `stream()`. Au démarrage (ou au premier `stream` si `visitor` est vide), appeler un `browse` léger :

```rust
if self.visitor.lock()...is_none() {
    let _ = self.call("browse", json!({ "browseId": "FEmusic_home" }));
}
```

`ytm-rs` fait exactement ça : visitor obtenu au démarrage, pas à la première navigation.

### Impact attendu

Élimine les échecs de lecture au démarrage et les rate limits sur les premiers titres.

---

## P2 — `yt-dlp` : téléchargement automatique manquant

### Problème

`stream.rs` a `yt_dlp_available()` et le fallback dans `open()`, mais **aucun code ne télécharge `yt-dlp`**. `command()` fait `Command::new("yt-dlp")`, donc dépend du PATH système. Si l'utilisateur ne l'a pas installé, le fallback age-gate est inutilisable.

### Correctif

1. **Télécharger dans le dossier de données** de l'app (`data/bin/`), pas dans le PATH système (pas de root, pas d'installation système) :
   - Windows : `yt-dlp.exe`
   - macOS : `yt-dlp_macos`
   - Linux : `yt-dlp_linux`
   - Depuis `https://github.com/yt-dlp/yt-dlp/releases/latest/download/<binaire>`
   - Vérifier le SHA256 publié dans `SHA2-256SUMS`.
   - `chmod +x` sur Unix.

2. **Prompt UI avec confirmation** avant téléchargement : *"Cette piste nécessite yt-dlp (~15 Mo). Télécharger ?"* — jamais de téléchargement silencieux.

3. **Modifier `command()`** pour chercher en priorité dans le dossier local :

```rust
fn command() -> Command {
    let local = data_dir().join("bin").join(if cfg!(windows) { "yt-dlp.exe" } else { "yt-dlp" });
    let exe = if local.exists() { local } else { PathBuf::from("yt-dlp") };
    Command::new(exe)
}
```

4. **Bouton "Mettre à jour yt-dlp"** dans les réglages (yt-dlp casse régulièrement quand YouTube change).

### Impact attendu

Le fallback age-gate devient réellement utilisable. C'est le pattern exact de `ytm-rs`.

---

## P2 — `library()` : session expirée silencieuse

### Problème

`lib.rs::library()` :

```rust
if api::logged_in(&page) == Some(false) {
    return Err(Error::NotAuthenticated);
}
```

Si YouTube ne renvoie pas `serviceTrackingParams` (peut arriver), `logged_in` retourne `None` et on continue avec une bibliothèque vide au lieu de signaler l'erreur. L'utilisateur voit une bibliothèque vide sans comprendre pourquoi.

### Correctif

```rust
match api::logged_in(&page) {
    Some(false) => return Err(Error::NotAuthenticated),
    None => return Err(Error::Network(
        "réponse YouTube Music sans indicateur de session".into()
    )),
    Some(true) => {}
}
```

### Impact attendu

Message d'erreur explicite au lieu d'une bibliothèque vide trompeuse.

---

## P3 — Age-gate : distinction `AGE_VERIFY` / `LOGIN_REQUIRED`

### Problème

`pick_format` capture `playabilityStatus.status` et `reason`, et le fallback `yt-dlp` gère les deux cas via stderr. Mais **l'info du `reason` du player natif est perdue** : si `VISIONOS` renvoie `AGE_VERIFY` et que `yt-dlp` n'est pas installé, le message final est générique.

### Correctif

Dans `pick_format`, capturer aussi `playabilityStatus.reason` et le propager dans `Unplayable::Refused`. Distinguer :

- `AGE_VERIFY` / reason contient `"inappropriate for some users"` → compte majeur requis.
- `LOGIN_REQUIRED` / reason contient `"confirm you're not a bot"` → simple connexion suffit.

Utiliser cette distinction pour des messages d'erreur plus précis dans `open()`.

### Impact attendu

Messages d'erreur plus actionnables. Non bloquant.

---

## P3 — `Cookies::get` : parsing fragile

### Problème

```rust
fn get(&self, name: &str) -> Option<&str> {
    self.0.split(';').find_map(|kv| {
        let (k, v) = kv.trim().split_once('=')?;
        (k == name).then_some(v)
    })
}
```

Les cookies Google contiennent parfois des `;` dans les valeurs (`__Secure-3PSIDTS` notamment). Le `split(';')` coupe mal dans ce cas.

### Correctif

Utiliser un vrai parser de cookie header, ou au minimum documenter la limitation. Non bloquant en pratique (rare), mais à noter.

---

## P3 — `search_all` : deux appels `search`

### Problème

```rust
pub fn search_all(&self, query: &str) -> Result<SearchResults> {
    let songs = self.search_songs(query)?;                    // appel 1 (filtré)
    let (albums, artists) = match self.call("search", ...) {  // appel 2 (non filtré)
```

Deux requêtes `search` par recherche complète. Non dramatique (search est plus tolérant que player), mais si l'UI appelle `search_all` à chaque frappe (autocomplete) sans debounce, le quota explose.

### Correctif

Vérifier côté UI qu'il y a un debounce (≥ 300 ms) sur l'autocomplete. Optionnel : fusionner les deux appels en un seul `search` non filtré et parser les trois types depuis la même réponse.

### Impact attendu

Réduction du quota search. Non bloquant si debounce présent.

---

## Points forts à conserver

- **`SAPISIDHASH`** : implémentation correcte (`sha1(ts + " " + sapisid + " " + origin)`), format valide.
- **`direct_url_works` avec `Range: 1500000-`** : excellente idée (détection throttle anti-robot au-delà du 1er Mo), identique à `yt-dlp`. **À garder, mais cachez le résultat** (cf. P1).
- **Filtres de recherche hardcodés** (`FILTER_SONGS`, `FILTER_ARTISTS`) : corrects, ce sont les params officiels du site.
- **Messages d'erreur en français, contextualisés** : très bon pour l'UX.
- **`CookieFile` avec `Drop`** : nettoyage propre du fichier temporaire Netscape.
- **`output_within` avec deadline** : un `yt-dlp` bloqué ne fige pas la lecture.

---

## Récapitulatif par priorité

| Priorité | Tâche | Fichier(s) | Impact |
| :--- | :--- | :--- | :--- |
| **P1** | Cache `direct_url_works` par client (5 min) | `stream.rs`, `lib.rs` | Rate limits ÷ 3–6 |
| **P1** | `visitorData` garanti avant `stream()` | `lib.rs` | Échecs au démarrage éliminés |
| **P2** | Téléchargement `yt-dlp` + prompt + checksum | `stream.rs`, UI | Fallback age-gate utilisable |
| **P2** | `library()` : gérer `logged_in() == None` | `lib.rs` | Erreur explicite au lieu de bibliothèque vide |
| **P3** | Distinguer `AGE_VERIFY` / `LOGIN_REQUIRED` | `stream.rs` | Messages plus précis |
| **P3** | Parser cookies robuste | `api.rs` | Robustesse (rare) |
| **P3** | Debounce autocomplete | UI | Quota search préservé |

**Avec P1 seul, les rate limits devraient chuter drastiquement. P1 + P2 rendent la crate pleinement fonctionnelle pour les utilisateurs sans `yt-dlp` préinstallé.**