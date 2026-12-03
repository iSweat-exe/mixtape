<#
.SYNOPSIS
    Construit l'installeur de Mixtape : dist\Mixtape_<version>_x64-setup.exe

.DESCRIPTION
    1. compile l'application et l'outil mixtape-pack ;
    2. lit la clé publique depuis MIXTAPE_SIGNING_KEY (si définie) et la grave dans l'installeur ;
    3. compile l'installeur ;
    4. assemble application + locales + thèmes, signe, et accole le tout à l'installeur.

    Sans MIXTAPE_SIGNING_KEY, l'installeur n'est PAS signé (test local seulement).
    Générer une clé : mixtape-pack n'en crée pas ; prendre 32 octets aléatoires en hexadécimal :
        -join ((1..32) | ForEach-Object { '{0:x2}' -f (Get-Random -Maximum 256) })
    puis la ranger dans le secret GitHub MIXTAPE_SIGNING_KEY.

.EXAMPLE
    .\scripts\build-installer.ps1
    $env:MIXTAPE_SIGNING_KEY = '<64 caractères hexa>'; .\scripts\build-installer.ps1
#>
[CmdletBinding()]
param(
    [string]$OutDir = "dist"
)

$ErrorActionPreference = "Stop"
Set-Location (Split-Path -Parent $PSScriptRoot)

function Invoke-Native {
    param([scriptblock]$Command)
    & $Command
    if ($LASTEXITCODE -ne 0) { throw "échec (code $LASTEXITCODE) : $Command" }
}

$version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"(.+)"' | Select-Object -First 1).Matches.Groups[1].Value
Write-Host "Mixtape $version" -ForegroundColor Cyan

Invoke-Native { cargo build --release -p mixtape-app-desktop }
Invoke-Native { cargo build --release -p mixtape-installer --bin mixtape-pack }

if ($env:MIXTAPE_SIGNING_KEY) {
    $env:MIXTAPE_SIGNING_PUBKEY = (& target\release\mixtape-pack.exe key).Trim()
    if ($LASTEXITCODE -ne 0) { throw "clé de signature invalide" }
    Write-Host "Signature : clé publique $($env:MIXTAPE_SIGNING_PUBKEY)" -ForegroundColor Green
} else {
    Write-Warning "MIXTAPE_SIGNING_KEY absent : installeur NON signé."
}

Invoke-Native { cargo build --release -p mixtape-installer --bin mixtape-setup }

$null = New-Item -ItemType Directory -Force -Path $OutDir
$out = Join-Path $OutDir "Mixtape_${version}_x64-setup.exe"
Invoke-Native {
    target\release\mixtape-pack.exe build `
        --setup target\release\mixtape-setup.exe `
        --app target\release\mixtape.exe `
        --include locales=locales --include themes=themes `
        --out $out
}
Write-Host "Prêt : $out" -ForegroundColor Green
