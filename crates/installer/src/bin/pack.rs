//! Outil de publication de l'installeur.
//!
//! ```text
//! mixtape-pack key                                  # clé publique de MIXTAPE_SIGNING_KEY
//! mixtape-pack build --setup <installeur> --app <mixtape.exe>
//!                    [--include nom=chemin]... --out <Setup.exe>
//! mixtape-pack feed  --releases <releases.json> --out <update.json> [--legacy <latest.json>]
//! ```
//!
//! `build` assemble le zip (application + `--include`, dossiers récursifs), le
//! signe avec la clé secrète `MIXTAPE_SIGNING_KEY` (graine ed25519 de 32 octets
//! en hexadécimal ; sans elle, le résultat n'est pas signé) et l'accole à
//! l'installeur. `feed` produit le flux de mises à jour depuis la réponse de
//! `gh api repos/<dépôt>/releases --paginate`.

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

use std::path::PathBuf;
use std::process::ExitCode;

use ed25519_dalek::SigningKey;
use mixtape_installer::payload::{build_zip, parse_hex_32, write_payload};
use mixtape_installer::release_feed::{build_feed, parse_releases};

const KEY_VAR: &str = "MIXTAPE_SIGNING_KEY";

/// Valeur d'une option `--nom valeur` (la dernière l'emporte).
fn option(
    args: &[String],
    name: &str,
) -> Option<String> {
    args.windows(2).rev().find(|w| w[0] == name).map(|w| w[1].clone())
}

/// Toutes les valeurs d'une option répétable.
fn options(
    args: &[String],
    name: &str,
) -> Vec<String> {
    args.windows(2).filter(|w| w[0] == name).map(|w| w[1].clone()).collect()
}

fn required(
    args: &[String],
    name: &str,
) -> Result<String, String> {
    option(args, name).ok_or_else(|| format!("option {name} manquante"))
}

fn signing_key() -> Result<Option<SigningKey>, String> {
    match std::env::var(KEY_VAR) {
        Ok(hex) if !hex.trim().is_empty() => parse_hex_32(&hex)
            .map(|seed| Some(SigningKey::from_bytes(&seed)))
            .ok_or_else(|| format!("{KEY_VAR} doit être 32 octets en hexadécimal (64 caractères)")),
        _ => Ok(None),
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("key") => {
            let key = signing_key()?.ok_or_else(|| format!("{KEY_VAR} n'est pas défini"))?;
            // Sortie destinée à un script : ce n'est pas un log.
            #[allow(clippy::print_stdout)]
            {
                println!("{}", hex(&key.verifying_key().to_bytes()));
            }
            Ok(())
        }
        Some("build") => {
            let setup = PathBuf::from(required(args, "--setup")?);
            let app = PathBuf::from(required(args, "--app")?);
            let out = PathBuf::from(required(args, "--out")?);
            let mut entries = vec![(mixtape_core::layout::APP_EXE.to_owned(), app)];
            for include in options(args, "--include") {
                let (name, path) = include
                    .split_once('=')
                    .ok_or_else(|| format!("--include attend nom=chemin, reçu « {include} »"))?;
                entries.push((name.to_owned(), PathBuf::from(path)));
            }
            let zip = out.with_extension("payload.zip");
            let count = build_zip(&entries, &zip).map_err(|e| format!("zip : {e}"))?;
            let key = signing_key()?;
            let result = write_payload(&setup, &zip, key.as_ref(), &out);
            let _ = std::fs::remove_file(&zip);
            result.map_err(|e| format!("{} : {e}", out.display()))?;
            log(&format!(
                "{count} fichiers, {} : {}",
                if key.is_some() { "signé" } else { "NON signé" },
                out.display()
            ));
            Ok(())
        }
        Some("feed") => {
            let releases = PathBuf::from(required(args, "--releases")?);
            let out = PathBuf::from(required(args, "--out")?);
            let json = std::fs::read_to_string(&releases)
                .map_err(|e| format!("{} : {e}", releases.display()))?;
            let feed = build_feed(&parse_releases(&json).map_err(|e| format!("JSON : {e}"))?);
            let text = serde_json::to_string_pretty(&feed).map_err(|e| e.to_string())?;
            std::fs::write(&out, &text).map_err(|e| format!("{} : {e}", out.display()))?;
            if let Some(legacy) = option(args, "--legacy") {
                // Copie pour les clients d'avant les canaux : mêmes champs de tête.
                std::fs::write(&legacy, &text).map_err(|e| format!("{legacy} : {e}"))?;
            }
            log(&format!("flux écrit : {} ({} canaux)", out.display(), feed.channels.len()));
            Ok(())
        }
        _ => Err("commande attendue : key, build ou feed (voir l'en-tête de pack.rs)".into()),
    }
}

/// Message de l'outil en ligne de commande.
#[allow(clippy::print_stderr)]
fn log(message: &str) {
    eprintln!("mixtape-pack : {message}");
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            log(&format!("erreur : {e}"));
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn reads_options_and_repeated_options() {
        let a =
            args(&["build", "--out", "a", "--include", "x=1", "--include", "y=2", "--out", "b"]);
        assert_eq!(option(&a, "--out").as_deref(), Some("b"));
        assert_eq!(options(&a, "--include"), ["x=1", "y=2"]);
        assert!(required(&a, "--setup").is_err());
    }

    #[test]
    fn hex_encodes_bytes() {
        assert_eq!(hex(&[0, 15, 255]), "000fff");
    }

    #[test]
    fn unknown_commands_fail_cleanly() {
        assert!(run(&args(&["nimporte-quoi"])).is_err());
        assert!(run(&[]).is_err());
    }

    #[test]
    fn build_then_feed_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let setup = dir.path().join("setup.exe");
        std::fs::write(&setup, vec![1u8; 300]).unwrap();
        let app = dir.path().join("mixtape.exe");
        std::fs::write(&app, vec![2u8; 3000]).unwrap();
        let locales = dir.path().join("locales");
        std::fs::create_dir_all(&locales).unwrap();
        std::fs::write(locales.join("en.ftl"), b"x = y").unwrap();
        let out = dir.path().join("Mixtape_9.9.9_x64-setup.exe");
        let a = args(&[
            "build",
            "--setup",
            setup.to_str().unwrap(),
            "--app",
            app.to_str().unwrap(),
            "--include",
            &format!("locales={}", locales.display()),
            "--out",
            out.to_str().unwrap(),
        ]);
        run(&a).unwrap();
        let payload = mixtape_installer::payload::Payload::from_file(&out).unwrap().unwrap();
        assert_eq!(payload.entries().len(), 2);
        assert_eq!(payload.lean_len(), 300);
        assert!(!dir.path().join("Mixtape_9.9.9_x64-setup.payload.zip").exists());

        let releases = dir.path().join("releases.json");
        std::fs::write(
            &releases,
            r#"[{"tag_name":"v9.9.9","assets":[{"name":"Mixtape_9.9.9_x64-setup.exe","size":1,
            "browser_download_url":"https://x/y.exe",
            "digest":"sha256:aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}]}]"#,
        )
        .unwrap();
        let feed = dir.path().join("update.json");
        let legacy = dir.path().join("latest.json");
        run(&args(&[
            "feed",
            "--releases",
            releases.to_str().unwrap(),
            "--out",
            feed.to_str().unwrap(),
            "--legacy",
            legacy.to_str().unwrap(),
        ]))
        .unwrap();
        let written: mixtape_core::feed::Feed =
            serde_json::from_str(&std::fs::read_to_string(&feed).unwrap()).unwrap();
        assert_eq!(written.version, "9.9.9");
        assert_eq!(std::fs::read(&feed).unwrap(), std::fs::read(&legacy).unwrap());
    }

    #[test]
    fn build_refuses_an_include_without_a_name() {
        let dir = tempfile::tempdir().unwrap();
        let a = args(&[
            "build",
            "--setup",
            "s",
            "--app",
            "a",
            "--include",
            "sans-egal",
            "--out",
            dir.path().join("o").to_str().unwrap(),
        ]);
        assert!(run(&a).unwrap_err().contains("nom=chemin"));
    }
}
