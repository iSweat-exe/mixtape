# Contribuer à Mixtape

## Prérequis

- **Rust** : une version stable au moins égale au champ `rust-version` du `Cargo.toml` racine (1.100.1). Une mise à jour de `rustup` suffit ; l'option `--ignore-rust-version` ne doit pas être nécessaire.
- **Linux** : les paquets système à installer sont listés dans `.github/workflows/ci.yml` (étape « Dépendances système (Linux) »).
- **Windows** : la cible principale du bureau. La CI teste aussi macOS.
- **Cible wasm** (facultatif, pour le prototype web) : `rustup target add wasm32-unknown-unknown`.

## Commandes

```sh
cargo clippy --workspace --all-targets   # la CI compile avec RUSTFLAGS=-D warnings
cargo test --workspace
cargo test -p mixtape-ui --test no_hardcoded_text   # aucun texte en dur dans le crate ui
cargo run -p xtask -- check-layers       # respect des couches de dépendances
cargo run -p xtask -- web                # build du prototype navigateur (RUSTFLAGS wasm_js inclus)
```

Lancer l'application : `cargo run -p mixtape-app-desktop`.

## Documentation

- [docs/crates.md](docs/crates.md) : la carte des crates, leurs couches et les règles de dépendances.
- [docs/architecture.md](docs/architecture.md) : les choix d'architecture (partage P2P, providers, thèmes, traductions).
