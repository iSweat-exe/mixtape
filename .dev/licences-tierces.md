# Licences des dépendances (inventaire pour la relecture juridique)

Généré à partir de `cargo metadata` le 28 novembre 2026. Cet inventaire prépare la relecture ; il ne la remplace pas.

1133 crates tiers, toutes plateformes confondues.

## Répartition

| Licence | Crates |
| --- | --- |
| MIT OR Apache-2.0 | 492 |
| MIT | 277 |
| Apache-2.0 OR MIT | 90 |
| MIT/Apache-2.0 | 47 |
| Apache-2.0 | 45 |
| Zlib OR Apache-2.0 OR MIT | 31 |
| MPL-2.0 | 23 |
| Unicode-3.0 | 22 |
| Unlicense OR MIT | 11 |
| BSD-3-Clause | 11 |
| Apache-2.0/MIT | 10 |
| MIT OR Apache-2.0 OR Zlib | 7 |
| Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | 7 |
| BSD-2-Clause | 5 |
| ISC | 5 |
| Unlicense | 3 |
| Zlib | 3 |
| Apache-2.0 OR ISC OR MIT | 3 |
| CC0-1.0 OR MIT-0 OR Apache-2.0 | 2 |
| MIT / Apache-2.0 | 2 |
| MPL-2.0+ | 2 |
| MIT OR Zlib OR Apache-2.0 | 2 |
| BSD-3-Clause OR Apache-2.0 | 2 |
| CC0-1.0 | 2 |
| BSD-3-Clause OR MIT OR Apache-2.0 | 2 |
| MIT OR Apache-2.0 OR LGPL-2.1-or-later | 2 |
| Unlicense/MIT | 2 |
| (MIT OR Apache-2.0) AND Unicode-3.0 | 2 |
| CDLA-Permissive-2.0 | 2 |
| BSD-2-Clause OR Apache-2.0 OR MIT | 2 |
| 0BSD OR MIT OR Apache-2.0 | 1 |
| 0BSD OR Apache-2.0 | 1 |
| CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception | 1 |
| Apache-2.0 AND MIT | 1 |
| (Apache-2.0 OR MIT) AND BSD-3-Clause | 1 |
| MIT OR Apache-2.0 OR BSD-1-Clause | 1 |
| Apache-2.0 / MIT | 1 |
| CC0-1.0 OR Apache-2.0 | 1 |
| (MIT OR Apache-2.0) AND NCSA | 1 |
| BSD-2-Clause OR MIT OR Apache-2.0 | 1 |
| LGPL-3.0-or-later OR MPL-2.0 | 1 |
| Apache-2.0 AND ISC | 1 |
| Apache-2.0 OR BSL-1.0 | 1 |
| Apache-2.0 OR GPL-2.0-only | 1 |
| Apache-2.0 WITH LLVM-exception | 1 |
| Zlib OR MIT OR Apache-2.0 | 1 |
| BSL-1.0 | 1 |

## À regarder de près

Licences à réciprocité (GPL, LGPL, MPL…) ou non déclarées :

| Crate | Version | Licence |
| --- | --- | --- |
| cbindgen | 0.28.0 | MPL-2.0 |
| cssparser | 0.38.0 | MPL-2.0 |
| cssparser-macros | 0.7.1 | MPL-2.0 |
| dtoa-short | 0.3.5 | MPL-2.0 |
| dwrote | 0.11.5 | MPL-2.0 |
| imbl | 7.0.2 | MPL-2.0+ |
| imbl-sized-chunks | 0.2.0 | MPL-2.0+ |
| option-ext | 0.2.0 | MPL-2.0 |
| priority-queue | 2.7.0 | LGPL-3.0-or-later OR MPL-2.0 |
| r-efi | 5.3.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later |
| r-efi | 6.0.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later |
| selectors | 0.41.0 | MPL-2.0 |
| self_cell | 1.3.0 | Apache-2.0 OR GPL-2.0-only |
| symphonia | 0.6.1 | MPL-2.0 |
| symphonia-bundle-flac | 0.6.1 | MPL-2.0 |
| symphonia-bundle-mp3 | 0.6.1 | MPL-2.0 |
| symphonia-codec-aac | 0.6.1 | MPL-2.0 |
| symphonia-codec-adpcm | 0.6.1 | MPL-2.0 |
| symphonia-codec-alac | 0.6.1 | MPL-2.0 |
| symphonia-codec-pcm | 0.6.1 | MPL-2.0 |
| symphonia-codec-vorbis | 0.6.1 | MPL-2.0 |
| symphonia-common | 0.6.1 | MPL-2.0 |
| symphonia-core | 0.6.1 | MPL-2.0 |
| symphonia-format-caf | 0.6.1 | MPL-2.0 |
| symphonia-format-isomp4 | 0.6.1 | MPL-2.0 |
| symphonia-format-mkv | 0.6.1 | MPL-2.0 |
| symphonia-format-ogg | 0.6.1 | MPL-2.0 |
| symphonia-format-riff | 0.6.1 | MPL-2.0 |
| symphonia-metadata | 0.6.1 | MPL-2.0 |

## Points de la relecture (milestone 11, à faire par une personne qualifiée)

- [ ] Licence du projet lui-même (aucune n'est déclarée dans `Cargo.toml`).
- [ ] Compatibilité des licences ci-dessus avec la licence choisie et la distribution binaire.
- [ ] CGU de Spotify (librespot), de YouTube (extraction des flux) et de SoundCloud (`client_id` web).
- [ ] Risque de retrait DMCA pour librespot et l'extraction YouTube.
- [ ] Polices Inter et JetBrains Mono (OFL) : fichiers de licence livrés avec les paquets.
- [ ] Mentions à afficher dans l'app et dans les paquets.

## Données de paroles (hors crates)

Ajoutées le 2 décembre 2026 (`crates/app/src/lyrics/`). Nouvelles dépendances : `roxmltree` (MIT OR Apache-2.0), `serde_yaml_ng` (MIT).

| Source | Données | Conditions retenues |
| --- | --- | --- |
| LRCLIB (`lrclib.net`) | Paroles, LRC, Lyricsfile YAML | Service ouvert, sans clé ; aucune condition d'attribution annoncée dans sa documentation (code serveur sous MIT). Client identifié par son `User-Agent`, limites respectées (`Retry-After`). |
| Unison (`unison.betterlyrics.org`) | Paroles communautaires, TTML mot par mot | « Unison Community License 1.0 » : usage permis aux projets libres (publics, licence OSI) dont les paroles Unison restent gratuites pour tous ; **attribution obligatoire** « Lyrics from Unison · submitted by … », les deux parties liées, avant le 7 février 2027 (affichée sous les paroles) ; ni vente ni accès payant ; retrait sur demande des ayants droit (`unison-takedown@boidu.dev`). |

- [ ] Confirmer que le projet (GPL-3.0, source publique) entre bien dans les usages permis par la licence des données d'Unison.
- [ ] Droits sur les textes eux-mêmes : ils appartiennent aux auteurs et éditeurs ; Mixtape ne les stocke qu'en cache local (30 jours) et ne les redistribue pas.
