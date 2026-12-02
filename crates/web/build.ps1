# Compile le spike web et prépare crates/web/www (servi par `serve`).
# Prérequis : rustup target add wasm32-unknown-unknown ; cargo install wasm-bindgen-cli --version 0.2.130
param([switch]$Release)
$ErrorActionPreference = "Stop"
$root = Resolve-Path "$PSScriptRoot\..\.."
$profile = if ($Release) { "release" } else { "debug" }
$flag = if ($Release) { @("--release") } else { @() }
Push-Location $root
cargo build -p mixtape-web --target wasm32-unknown-unknown @flag
wasm-bindgen --target web --no-typescript --out-dir "$PSScriptRoot\www\pkg" "target\wasm32-unknown-unknown\$profile\mixtape_web.wasm"
Pop-Location
Write-Host "OK : cd crates/web/www ; python -m http.server 8080"
