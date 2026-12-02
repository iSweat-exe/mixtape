//! Génération du flux de mises à jour à partir des releases GitHub.
//!
//! La CI exécute `gh api repos/<dépôt>/releases --paginate`, puis
//! `mixtape-pack feed` : le flux est reconstruit en entier à chaque publication,
//! sans état à conserver. Le format est celui de [`mixtape_core::feed`].
//!
//! Règles :
//! - le numéro de version est celui de l'étiquette (`v0.6.0-beta.2`) et lui seul
//!   fixe le canal, jamais la case « préversion » de GitHub ;
//! - une release marquée « préversion » mais dont le numéro est final est ignorée
//!   (elle ne doit pas atteindre les abonnés du canal stable) ;
//! - brouillons ignorés ; un fichier sans empreinte SHA-256 est ignoré ;
//! - chaque canal retient la plus récente de ses releases.

use std::collections::BTreeMap;

use mixtape_core::feed::{Asset, Entry, Feed, SCHEMA};
use mixtape_core::version::{Channel, Version};
use serde::Deserialize;

/// Longueur maximale des notes recopiées dans le flux.
const MAX_NOTES: usize = 1500;

#[derive(Debug, Clone, Deserialize)]
pub struct GhAsset {
    pub name: String,
    #[serde(default)]
    pub size: u64,
    pub browser_download_url: String,
    /// `sha256:<hex>`, fourni par GitHub pour les fichiers déposés.
    #[serde(default)]
    pub digest: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GhRelease {
    pub tag_name: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub assets: Vec<GhAsset>,
}

/// Lit la réponse de l'API GitHub (un tableau de releases ; `--paginate` peut en
/// concaténer plusieurs : `[…][…]`).
pub fn parse_releases(json: &str) -> Result<Vec<GhRelease>, serde_json::Error> {
    let mut all = Vec::new();
    for page in serde_json::Deserializer::from_str(json).into_iter::<Vec<GhRelease>>() {
        all.extend(page?);
    }
    Ok(all)
}

/// Plateforme d'un fichier de release d'après son nom. `None` : ce n'est pas un
/// installeur (somme de contrôle, `.deb`, le flux lui-même…).
pub fn platform_of(asset_name: &str) -> Option<&'static str> {
    let name = asset_name.to_ascii_lowercase();
    let arm = name.contains("aarch64") || name.contains("arm64");
    let intel = name.contains("x64") || name.contains("x86_64") || name.contains("amd64");
    if name.ends_with(".exe") {
        Some(if arm { "windows-aarch64" } else { "windows-x86_64" })
    } else if name.ends_with(".dmg") {
        Some(if intel && !arm { "darwin-x86_64" } else { "darwin-aarch64" })
    } else if name.ends_with(".appimage") {
        Some(if arm { "linux-aarch64" } else { "linux-x86_64" })
    } else {
        None
    }
}

/// Empreinte SHA-256 en hexadécimal minuscule, depuis `sha256:<hex>`.
fn sha256_of(digest: &str) -> Option<String> {
    let hex = digest.strip_prefix("sha256:")?.to_ascii_lowercase();
    (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then_some(hex)
}

fn notes_of(body: &Option<String>) -> String {
    let body = body.as_deref().unwrap_or("").trim();
    match body.char_indices().nth(MAX_NOTES) {
        Some((cut, _)) => format!("{}…", body[..cut].trim_end()),
        None => body.to_owned(),
    }
}

/// Entrée de flux d'une release, ou `None` si elle n'est pas publiable.
fn entry_of(release: &GhRelease) -> Option<(Version, Entry)> {
    if release.draft {
        return None;
    }
    let version = Version::parse(&release.tag_name)?;
    if release.prerelease && !version.is_prerelease() {
        return None;
    }
    let mut platforms = BTreeMap::new();
    for asset in &release.assets {
        let (Some(platform), Some(sha256)) =
            (platform_of(&asset.name), asset.digest.as_deref().and_then(sha256_of))
        else {
            continue;
        };
        platforms.insert(
            platform.to_owned(),
            Asset {
                url: asset.browser_download_url.clone(),
                sha256,
                size: asset.size,
            },
        );
    }
    if platforms.is_empty() {
        return None;
    }
    let entry = Entry {
        version: version.to_string(),
        notes: notes_of(&release.body),
        platforms,
    };
    Some((version, entry))
}

/// Construit le flux : la plus récente release de chaque canal, et en tête le
/// dernier stable pour les clients d'avant les canaux.
pub fn build_feed(releases: &[GhRelease]) -> Feed {
    let mut best: BTreeMap<Channel, (Version, Entry)> = BTreeMap::new();
    for (version, entry) in releases.iter().filter_map(entry_of) {
        let channel = version.channel();
        if best.get(&channel).is_none_or(|(current, _)| version > *current) {
            best.insert(channel, (version, entry));
        }
    }
    let head = best.get(&Channel::Stable).map(|(_, e)| e.clone());
    let (version, notes, platforms) = match head {
        Some(e) => (e.version, e.notes, e.platforms),
        // Aucun stable : les anciens clients ne doivent rien se voir proposer.
        None => ("0.0.0".to_owned(), String::new(), BTreeMap::new()),
    };
    Feed {
        schema: SCHEMA,
        version,
        notes,
        platforms,
        channels: best
            .into_iter()
            .map(|(channel, (_, entry))| (channel.label().to_owned(), entry))
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEX_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const HEX_B: &str = "BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB";

    fn asset(
        name: &str,
        digest: Option<&str>,
    ) -> GhAsset {
        GhAsset {
            name: name.into(),
            size: 1234,
            browser_download_url: format!("https://github.com/o/r/releases/download/x/{name}"),
            digest: digest.map(|d| format!("sha256:{d}")),
        }
    }

    fn release(
        tag: &str,
        assets: Vec<GhAsset>,
    ) -> GhRelease {
        GhRelease {
            tag_name: tag.into(),
            draft: false,
            prerelease: false,
            body: Some(format!("notes {tag}")),
            assets,
        }
    }

    fn win(tag: &str) -> GhRelease {
        let v = tag.trim_start_matches('v');
        release(tag, vec![asset(&format!("Mixtape_{v}_x64-setup.exe"), Some(HEX_A))])
    }

    #[test]
    fn maps_asset_names_to_platforms() {
        assert_eq!(platform_of("Mixtape_0.5.0_x64-setup.exe"), Some("windows-x86_64"));
        assert_eq!(platform_of("Mixtape_0.5.0_arm64-setup.exe"), Some("windows-aarch64"));
        assert_eq!(platform_of("Mixtape_0.5.0_aarch64.dmg"), Some("darwin-aarch64"));
        assert_eq!(platform_of("Mixtape_0.5.0_x64.dmg"), Some("darwin-x86_64"));
        assert_eq!(platform_of("Mixtape_0.5.0_x86_64.AppImage"), Some("linux-x86_64"));
        assert_eq!(platform_of("mixtape_0.5.0_amd64.deb"), None);
        assert_eq!(platform_of("update.json"), None);
        assert_eq!(platform_of("SHA256SUMS.txt"), None);
    }

    #[test]
    fn keeps_the_newest_release_of_each_channel() {
        let releases = vec![
            win("v0.4.0"),
            win("v0.5.0"),
            win("v0.4.5"),
            win("v0.6.0-beta.2"),
            win("v0.6.0-beta.11"),
            win("v0.6.0-beta.3"),
            win("v0.6.0-rc.1"),
            win("v0.7.0-alpha.1"),
            win("v0.7.0-dev.4"),
        ];
        let feed = build_feed(&releases);
        let version = |channel: &str| feed.channels.get(channel).map(|e| e.version.as_str());
        assert_eq!(version("stable"), Some("0.5.0"));
        assert_eq!(version("rc"), Some("0.6.0-rc.1"));
        assert_eq!(version("beta"), Some("0.6.0-beta.11"));
        assert_eq!(version("alpha"), Some("0.7.0-alpha.1"));
        assert_eq!(version("dev"), Some("0.7.0-dev.4"));
        // Les champs de tête reprennent le dernier stable.
        assert_eq!(feed.version, "0.5.0");
        assert_eq!(feed.schema, SCHEMA);
    }

    #[test]
    fn ignores_drafts_unparseable_tags_and_fake_stable_prereleases() {
        let mut draft = win("v9.0.0");
        draft.draft = true;
        let mut fake = win("v8.0.0");
        fake.prerelease = true;
        let junk = win("nightly");
        let feed = build_feed(&[win("v0.5.0"), draft, fake, junk]);
        assert_eq!(feed.channels.len(), 1);
        assert_eq!(feed.version, "0.5.0");
    }

    #[test]
    fn a_real_prerelease_flag_is_fine_for_a_prerelease_tag() {
        let mut beta = win("v0.6.0-beta.1");
        beta.prerelease = true;
        let feed = build_feed(&[win("v0.5.0"), beta]);
        assert_eq!(feed.channels["beta"].version, "0.6.0-beta.1");
    }

    #[test]
    fn skips_assets_without_a_valid_checksum() {
        let release = release(
            "v0.5.0",
            vec![
                asset("Mixtape_0.5.0_x64-setup.exe", None),
                asset("Mixtape_0.5.0_aarch64.dmg", Some("pas-un-hash")),
                asset("Mixtape_0.5.0_x86_64.AppImage", Some(HEX_B)),
            ],
        );
        let feed = build_feed(&[release]);
        let platforms = &feed.channels["stable"].platforms;
        assert_eq!(platforms.len(), 1);
        // Empreinte normalisée en minuscules.
        assert_eq!(platforms["linux-x86_64"].sha256, HEX_B.to_ascii_lowercase());
        assert_eq!(platforms["linux-x86_64"].size, 1234);
    }

    #[test]
    fn a_release_without_any_usable_file_is_dropped() {
        let empty = release("v0.5.0", vec![asset("notes.txt", Some(HEX_A))]);
        let feed = build_feed(&[empty]);
        assert!(feed.channels.is_empty());
        // Sans stable, les anciens clients ne voient rien à installer.
        assert_eq!(feed.version, "0.0.0");
        assert!(feed.platforms.is_empty());
        assert!(feed.update_for("0.1.0", Channel::Stable, "windows-x86_64").is_none());
    }

    #[test]
    fn the_generated_feed_drives_the_updater_end_to_end() {
        let feed = build_feed(&[win("v0.5.0"), win("v0.6.0-beta.1"), win("v0.6.0-rc.1")]);
        let pick = |current: &str, channel| {
            feed.update_for(current, channel, "windows-x86_64").map(|r| r.version)
        };
        assert_eq!(pick("0.4.0", Channel::Stable).as_deref(), Some("0.5.0"));
        assert_eq!(pick("0.5.0", Channel::Stable), None);
        assert_eq!(pick("0.5.0", Channel::Beta).as_deref(), Some("0.6.0-rc.1"));
        assert_eq!(pick("0.6.0-beta.1", Channel::Beta).as_deref(), Some("0.6.0-rc.1"));
        assert_eq!(pick("0.6.0-rc.1", Channel::Rc), None);
    }

    #[test]
    fn notes_are_trimmed_and_capped() {
        let mut long = win("v0.5.0");
        long.body = Some(format!("  {}  ", "é".repeat(5000)));
        let feed = build_feed(&[long]);
        let notes = &feed.channels["stable"].notes;
        assert!(notes.chars().count() <= MAX_NOTES + 1);
        assert!(notes.ends_with('…'));
        let mut none = win("v0.5.0");
        none.body = None;
        assert_eq!(build_feed(&[none]).channels["stable"].notes, "");
    }

    #[test]
    fn parses_github_json_including_paginated_output() {
        let page = r#"[{"tag_name":"v0.5.0","draft":false,"prerelease":false,"body":"x",
            "extra":"ignoré","assets":[{"name":"a.exe","size":1,
            "browser_download_url":"https://x/a.exe","digest":null}]}]"#;
        let two_pages = format!("{page}\n{page}");
        assert_eq!(parse_releases(page).unwrap().len(), 1);
        assert_eq!(parse_releases(&two_pages).unwrap().len(), 2);
        assert!(parse_releases("pas du json").is_err());
        assert!(parse_releases("[]").unwrap().is_empty());
    }

    #[test]
    fn the_feed_serialises_to_the_documented_shape() {
        let feed = build_feed(&[win("v0.5.0")]);
        let json: serde_json::Value = serde_json::to_value(&feed).unwrap();
        assert_eq!(json["schema"], 2);
        assert_eq!(json["version"], "0.5.0");
        assert_eq!(json["channels"]["stable"]["platforms"]["windows-x86_64"]["sha256"], HEX_A);
        assert!(
            json["platforms"]["windows-x86_64"]["url"]
                .as_str()
                .unwrap()
                .ends_with("setup.exe")
        );
    }
}
