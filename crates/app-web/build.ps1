# Compile le spike web et prépare crates/app-web/www (servi par `serve`).
# Prérequis : rustup target add wasm32-unknown-unknown ; cargo install wasm-bindgen-cli --version 0.2.130
param([switch]$Release)
$ErrorActionPreference = "Stop"
$root = Resolve-Path "$PSScriptRoot\..\.."
$profile = if ($Release) { "release" } else { "debug" }
$flag = if ($Release) { @("--release") } else { @() }
Push-Location $root
# `getrandom` n'a pas de source d'aléa par défaut en wasm (clés ed25519 de `mixtape-share`).
$env:RUSTFLAGS = '--cfg getrandom_backend="wasm_js"'
cargo build -p mixtape-app-web --target wasm32-unknown-unknown @flag
wasm-bindgen --target web --no-typescript --out-dir "$PSScriptRoot\www\pkg" "target\wasm32-unknown-unknown\$profile\mixtape_app_web.wasm"
Pop-Location
Write-Host "OK : cd crates/app-web/www ; python -m http.server 8080"
