# Contributing to Mixtape

## Prerequisites

- **Rust**: a stable version at least equal to the `rust-version` field of the root `Cargo.toml` (1.100.1). Updating `rustup` is enough; the `--ignore-rust-version` option should not be needed.
- **Linux**: the system packages to install are listed in `.github/workflows/ci.yml` (step "System dependencies (Linux)").
- **Bun** 1.5 or newer, for the interface.
- **Windows**: the main desktop target. CI also tests macOS.
- **wasm target** (optional: CI checks that the lower layers build for it): `rustup target add wasm32-unknown-unknown`.

## Commands

```sh
cargo clippy --workspace --all-targets   # CI builds with RUSTFLAGS=-D warnings
cargo test --workspace
cargo run -p xtask -- check-layers       # respects the dependency layers
cargo run -p xtask -- check-english      # no accented letters outside the translations
bun run --cwd crates/app-tauri/ui verify # interface: types, lint, format, tests
bun run --cwd crates/app-tauri/ui e2e    # interface: end to end, in a browser
```

Run the application, from `crates/app-tauri`:

```sh
bun install --cwd ui
./ui/node_modules/.bin/tauri dev
```

## Services

`.github/workflows/extractors.yml` checks every week that search and streams still work for real. The SoundCloud step needs a client ID, in the repository secret `MIXTAPE_SC_CLIENT_ID` (Settings > Secrets and variables > Actions). Without it the step is skipped with a warning.

## Skills for coding agents

`.claude/skills` holds two skills taken from [Metrolist](https://github.com/MetrolistGroup/Metrolist/tree/main/skills): `ponytail` for code, `unslop` for texts. A third one, `mixtape-brand`, says how to use the logo, colours and icons of `assets/brand`. Read it before changing anything people see.

## Documentation

- [docs/crates.md](docs/crates.md): the crate map, their layers and the dependency rules.
- [docs/architecture.md](docs/architecture.md): architecture choices (P2P sharing, providers, interface, translations).
