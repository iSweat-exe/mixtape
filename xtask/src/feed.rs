//! `feed`: generates the update feed from GitHub releases.
//!
//! CI runs `gh api repos/<repo>/releases --paginate`, then `cargo run -p xtask -- feed`: the feed is
//! rebuilt entirely at each publication, with no state to keep. The format is that of
//! [`mixtape_core::feed`].
//!
//! Rules:
//! - the version number is that of the tag (`v0.6.0-beta.2`) and it alone sets the channel,
//!   never GitHub's "pre-release" checkbox;
//! - a release marked "pre-release" whose number is final is ignored (it must not reach
//!   stable channel subscribers);
//! - drafts are ignored; a file without a SHA-256 digest is ignored;
//! - each channel keeps the newest of its releases.

use std::collections::BTreeMap;
use std::process::ExitCode;

use mixtape_core::feed::{Asset, Entry, Feed, SCHEMA};
use mixtape_core::version::{Channel, Version};
use serde::Deserialize;

/// Value of a `--name value` option (the last one wins).
pub fn option<'a>(
    args: &'a [String],
    name: &str,
) -> Option<&'a str> {
    args.windows(2).rev().find(|w| w[0] == name).map(|w| w[1].as_str())
}

pub fn run_cmd(args: &[String]) -> Result<ExitCode, String> {
    let required = |name: &str| option(args, name).ok_or(format!("option {name} missing"));
    let (releases, out) = (required("--releases")?, required("--out")?);
    let json = std::fs::read_to_string(releases).map_err(|e| format!("{releases}: {e}"))?;
    let feed = build_feed(&parse_releases(&json).map_err(|e| format!("{releases}: {e}"))?);
    let text = serde_json::to_string_pretty(&feed).map_err(|e| e.to_string())?;
    // `--legacy`: a copy for clients from before channels, which read the same head fields.
    for path in std::iter::once(out).chain(option(args, "--legacy")) {
        std::fs::write(path, &text).map_err(|e| format!("{path}: {e}"))?;
    }
    println!("feed written: {out} ({} channels)", feed.channels.len());
    Ok(ExitCode::SUCCESS)
}

/// Maximum length of the notes copied into the feed.
const MAX_NOTES: usize = 1500;

#[derive(Debug, Clone, Deserialize)]
pub struct GhAsset {
    pub name: String,
    #[serde(default)]
    pub size: u64,
    pub browser_download_url: String,
    /// `sha256:<hex>`, provided by GitHub for uploaded files.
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

/// Reads the GitHub API response (an array of releases; `--paginate` may concatenate several:
/// `[…][…]`).
pub fn parse_releases(json: &str) -> Result<Vec<GhRelease>, serde_json::Error> {
    let mut all = Vec::new();
    for page in serde_json::Deserializer::from_str(json).into_iter::<Vec<GhRelease>>() {
        all.extend(page?);
    }
    Ok(all)
}

/// Platform of a release file, from its name. `None`: not an installer (checksum, `.deb`,
/// the feed itself...).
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

/// SHA-256 digest in lowercase hex, from `sha256:<hex>`.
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

/// Feed entry of a release, or `None` if it cannot be published.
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

/// Builds the feed: the newest release of each channel, and at the head the latest stable
/// for clients from before channels.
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
        // No stable: old clients must not be offered anything.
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
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;

    #[test]
    fn the_command_writes_the_feed_and_its_copy() {
        let dir = std::env::temp_dir().join(format!("mixtape-feed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = |name: &str| dir.join(name).to_string_lossy().into_owned();
        let digest = "a".repeat(64);
        std::fs::write(
            path("releases.json"),
            format!(
                r#"[{{"tag_name":"v9.9.9","assets":[{{"name":"Mixtape_9.9.9_x64-setup.exe","size":1,
                "browser_download_url":"https://x/y.exe","digest":"sha256:{digest}"}}]}}]"#
            ),
        )
        .unwrap();
        let args: Vec<String> = [
            "--releases",
            &path("releases.json"),
            "--out",
            &path("update.json"),
            "--legacy",
            &path("latest.json"),
        ]
        .map(str::to_owned)
        .into();
        assert_eq!(run_cmd(&args).unwrap(), ExitCode::SUCCESS);
        let written = std::fs::read(path("update.json")).unwrap();
        assert_eq!(serde_json::from_slice::<Feed>(&written).unwrap().version, "9.9.9");
        assert_eq!(written, std::fs::read(path("latest.json")).unwrap());
        assert!(run_cmd(&args[..2]).is_err(), "--out is required");
        std::fs::remove_dir_all(&dir).unwrap();
    }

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
        // The head fields take the latest stable.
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
                asset("Mixtape_0.5.0_aarch64.dmg", Some("not-a-hash")),
                asset("Mixtape_0.5.0_x86_64.AppImage", Some(HEX_B)),
            ],
        );
        let feed = build_feed(&[release]);
        let platforms = &feed.channels["stable"].platforms;
        assert_eq!(platforms.len(), 1);
        // Digest normalized to lowercase.
        assert_eq!(platforms["linux-x86_64"].sha256, HEX_B.to_ascii_lowercase());
        assert_eq!(platforms["linux-x86_64"].size, 1234);
    }

    #[test]
    fn a_release_without_any_usable_file_is_dropped() {
        let empty = release("v0.5.0", vec![asset("notes.txt", Some(HEX_A))]);
        let feed = build_feed(&[empty]);
        assert!(feed.channels.is_empty());
        // Without stable, old clients see nothing to install.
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
        // Unicode test data: multi-byte characters must not break the cut.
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
            "extra":"ignored","assets":[{"name":"a.exe","size":1,
            "browser_download_url":"https://x/a.exe","digest":null}]}]"#;
        let two_pages = format!("{page}\n{page}");
        assert_eq!(parse_releases(page).unwrap().len(), 1);
        assert_eq!(parse_releases(&two_pages).unwrap().len(), 2);
        assert!(parse_releases("not json").is_err());
        assert!(parse_releases("[]").unwrap().is_empty());
    }

    #[test]
    fn the_feed_serializes_to_the_documented_shape() {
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
