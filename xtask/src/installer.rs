//! `installer`: builds the Windows installer `dist/Mixtape_<version>_x64-setup.exe`.
//! Replaces `scripts/build-installer.ps1`, step by step.
//!
//! 1. builds the app (`mixtape-app-desktop`) and the `mixtape-pack` tool;
//! 2. reads the public key from `MIXTAPE_SIGNING_KEY` (if set) and bakes it into the installer;
//! 3. builds the `mixtape-setup` installer;
//! 4. assembles app, locales and themes, signs, and appends everything to the installer.
//!
//! Without `MIXTAPE_SIGNING_KEY`, the installer is not signed (local test only).
//! To generate a key: 32 random bytes in hexadecimal (`mixtape-pack` does not create one),
//! then store it in the GitHub secret `MIXTAPE_SIGNING_KEY`.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use crate::{cargo, root, root_command, run, target_dir};

const HELP: &str = "\
Usage: cargo run -p xtask -- installer [--out-dir <folder>]

Builds dist/Mixtape_<version>_x64-setup.exe (dist by default).
Signing: set MIXTAPE_SIGNING_KEY (64 hexadecimal characters).
";

pub fn run_cmd(args: &[String]) -> Result<ExitCode, String> {
    let mut out_dir = PathBuf::from("dist");
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--out-dir" => {
                let dir = iter.next().ok_or("--out-dir expects a folder")?;
                out_dir = PathBuf::from(dir);
            }
            "-h" | "--help" => {
                print!("{HELP}");
                return Ok(ExitCode::SUCCESS);
            }
            other => return Err(format!("unknown option for `installer`: {other}")),
        }
    }

    let version = workspace_version()?;
    println!("Mixtape {version}");

    // 1. Application and release tool.
    run(root_command(cargo()).args(["build", "--release", "-p", "mixtape-app-desktop"]))?;
    run(root_command(cargo()).args([
        "build",
        "--release",
        "-p",
        "mixtape-installer",
        "--bin",
        "mixtape-pack",
    ]))?;

    // 2. Public key, passed to the following builds (it is baked into the installer).
    let mut signing_pubkey: Option<String> = None;
    if env::var_os("MIXTAPE_SIGNING_KEY").is_some_and(|k| !k.is_empty()) {
        let pack = bin("mixtape-pack");
        let output = root_command(&pack)
            .arg("key")
            .output()
            .map_err(|e| format!("could not run {}: {e}", pack.display()))?;
        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            return Err(format!("invalid signing key: {}", error.trim()));
        }
        let pubkey = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        println!("Signing: public key {pubkey}");
        signing_pubkey = Some(pubkey);
    } else {
        eprintln!("warning: MIXTAPE_SIGNING_KEY missing: installer NOT signed.");
    }

    // 3. Installer.
    let mut setup = root_command(cargo());
    setup.args(["build", "--release", "-p", "mixtape-installer", "--bin", "mixtape-setup"]);
    if let Some(pubkey) = &signing_pubkey {
        setup.env("MIXTAPE_SIGNING_PUBKEY", pubkey);
    }
    run(&mut setup)?;

    // 4. Payload (app + locales + themes), signature, assembly.
    let dir = root().join(&out_dir);
    fs::create_dir_all(&dir).map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let output = dir.join(format!("Mixtape_{version}_x64-setup.exe"));
    run(root_command(bin("mixtape-pack"))
        .arg("build")
        .arg("--setup")
        .arg(bin("mixtape-setup"))
        .arg("--app")
        .arg(bin("mixtape"))
        .args(["--include", "locales=locales", "--include", "themes=themes"])
        .arg("--out")
        .arg(&output))?;

    println!("Ready: {}", output.display());
    Ok(ExitCode::SUCCESS)
}

/// Executable of the `--release` build, with the platform suffix (`.exe`).
fn bin(name: &str) -> PathBuf {
    let file = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    target_dir().join("release").join(file)
}

/// First `version = "..."` line of `Cargo.toml` (the one under `[workspace.package]`).
fn workspace_version() -> Result<String, String> {
    let path = root().join("Cargo.toml");
    let text =
        fs::read_to_string(&path).map_err(|e| format!("could not read {}: {e}", path.display()))?;
    text.lines()
        .find_map(|line| {
            let rest = line.strip_prefix("version")?.trim_start();
            let value = rest.strip_prefix('=')?.trim();
            value.strip_prefix('"')?.strip_suffix('"').map(str::to_owned)
        })
        .ok_or_else(|| "version not found in Cargo.toml".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_version_is_read() {
        let version = workspace_version().ok();
        assert!(version.is_some_and(|v| !v.is_empty()));
    }
}
