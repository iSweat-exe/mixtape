# Contributing to Mixtape

## Prerequisites

- **Rust**: a stable version at least equal to the `rust-version` field of the root `Cargo.toml` (1.100.1). Updating `rustup` is enough; the `--ignore-rust-version` option should not be needed.
- **Linux**: the system packages to install are listed in `.github/workflows/ci.yml` (step "System dependencies (Linux)").
- **Windows**: the main desktop target. CI also tests macOS.
- **wasm target** (optional, for the web prototype): `rustup target add wasm32-unknown-unknown`.

## Commands

```sh
cargo clippy --workspace --all-targets   # CI builds with RUSTFLAGS=-D warnings
cargo test --workspace
cargo test -p mixtape-ui --test no_hardcoded_text   # no hardcoded text in the ui crate
cargo run -p xtask -- check-layers       # respects the dependency layers
cargo run -p xtask -- check-english      # no accented letters outside locales/
cargo run -p xtask -- web                # builds the browser prototype (RUSTFLAGS wasm_js included)
```

Run the application: `cargo run -p mixtape-app-desktop`.

## Documentation

- [docs/crates.md](docs/crates.md): the crate map, their layers and the dependency rules.
- [docs/architecture.md](docs/architecture.md): architecture choices (P2P sharing, providers, themes, translations).
