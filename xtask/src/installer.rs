//! `installer` : construit l'installeur Windows `dist/Mixtape_<version>_x64-setup.exe`.
//! Remplace `scripts/build-installer.ps1`, étape par étape.
//!
//! 1. compile l'application (`mixtape-app-desktop`) et l'outil `mixtape-pack` ;
//! 2. lit la clé publique depuis `MIXTAPE_SIGNING_KEY` (si définie) et la grave dans l'installeur ;
//! 3. compile l'installeur `mixtape-setup` ;
//! 4. assemble application, locales et thèmes, signe, et accole le tout à l'installeur.
//!
//! Sans `MIXTAPE_SIGNING_KEY`, l'installeur n'est pas signé (test local seulement).
//! Générer une clé : 32 octets aléatoires en hexadécimal (`mixtape-pack` n'en crée pas),
//! puis la ranger dans le secret GitHub `MIXTAPE_SIGNING_KEY`.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use crate::{cargo, root, root_command, run, target_dir};

const HELP: &str = "\
Usage : cargo run -p xtask -- installer [--out-dir <dossier>]

Construit dist/Mixtape_<version>_x64-setup.exe (dist par défaut).
Signature : définir MIXTAPE_SIGNING_KEY (64 caractères hexadécimaux).
";

pub fn run_cmd(args: &[String]) -> Result<ExitCode, String> {
    let mut out_dir = PathBuf::from("dist");
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--out-dir" => {
                let dir = iter.next().ok_or("--out-dir attend un dossier")?;
                out_dir = PathBuf::from(dir);
            }
            "-h" | "--help" => {
                print!("{HELP}");
                return Ok(ExitCode::SUCCESS);
            }
            autre => return Err(format!("option inconnue pour `installer` : {autre}")),
        }
    }

    let version = workspace_version()?;
    println!("Mixtape {version}");

    // 1. Application et outil de publication.
    run(root_command(cargo()).args(["build", "--release", "-p", "mixtape-app-desktop"]))?;
    run(root_command(cargo()).args([
        "build",
        "--release",
        "-p",
        "mixtape-installer",
        "--bin",
        "mixtape-pack",
    ]))?;

    // 2. Clé publique, transmise aux compilations suivantes (elle est intégrée à l'installeur).
    let mut signing_pubkey: Option<String> = None;
    if env::var_os("MIXTAPE_SIGNING_KEY").is_some_and(|k| !k.is_empty()) {
        let pack = bin("mixtape-pack");
        let sortie = root_command(&pack)
            .arg("key")
            .output()
            .map_err(|e| format!("impossible de lancer {} : {e}", pack.display()))?;
        if !sortie.status.success() {
            let erreur = String::from_utf8_lossy(&sortie.stderr);
            return Err(format!("clé de signature invalide : {}", erreur.trim()));
        }
        let pubkey = String::from_utf8_lossy(&sortie.stdout).trim().to_owned();
        println!("Signature : clé publique {pubkey}");
        signing_pubkey = Some(pubkey);
    } else {
        eprintln!("avertissement : MIXTAPE_SIGNING_KEY absent : installeur NON signé.");
    }

    // 3. Installeur.
    let mut setup = root_command(cargo());
    setup.args(["build", "--release", "-p", "mixtape-installer", "--bin", "mixtape-setup"]);
    if let Some(pubkey) = &signing_pubkey {
        setup.env("MIXTAPE_SIGNING_PUBKEY", pubkey);
    }
    run(&mut setup)?;

    // 4. Charge utile (application + locales + thèmes), signature, assemblage.
    let dossier = root().join(&out_dir);
    fs::create_dir_all(&dossier)
        .map_err(|e| format!("impossible de créer {} : {e}", dossier.display()))?;
    let sortie = dossier.join(format!("Mixtape_{version}_x64-setup.exe"));
    run(root_command(bin("mixtape-pack"))
        .arg("build")
        .arg("--setup")
        .arg(bin("mixtape-setup"))
        .arg("--app")
        .arg(bin("mixtape"))
        .args(["--include", "locales=locales", "--include", "themes=themes"])
        .arg("--out")
        .arg(&sortie))?;

    println!("Prêt : {}", sortie.display());
    Ok(ExitCode::SUCCESS)
}

/// Exécutable de la compilation `--release`, avec le suffixe de la plateforme (`.exe`).
fn bin(nom: &str) -> PathBuf {
    let fichier = format!("{nom}{}", std::env::consts::EXE_SUFFIX);
    target_dir().join("release").join(fichier)
}

/// Première ligne `version = "..."` de `Cargo.toml` (celle de `[workspace.package]`).
fn workspace_version() -> Result<String, String> {
    let chemin = root().join("Cargo.toml");
    let texte = fs::read_to_string(&chemin)
        .map_err(|e| format!("impossible de lire {} : {e}", chemin.display()))?;
    texte
        .lines()
        .find_map(|ligne| {
            let reste = ligne.strip_prefix("version")?.trim_start();
            let valeur = reste.strip_prefix('=')?.trim();
            valeur.strip_prefix('"')?.strip_suffix('"').map(str::to_owned)
        })
        .ok_or_else(|| "version introuvable dans Cargo.toml".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_version_du_workspace_est_lue() {
        let version = workspace_version().ok();
        assert!(version.is_some_and(|v| !v.is_empty()));
    }
}
