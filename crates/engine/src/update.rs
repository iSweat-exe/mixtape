//! Is there a newer version? The releases of the project's repository are asked: phones have
//! their own tags (`mobile-vX.Y.Z`), computers the plain ones (`vX.Y.Z`).

use std::time::Duration;

use mixtape_core::version::Version;
use serde::{Deserialize, Serialize};

const RELEASES: &str = "https://api.github.com/repos/iSweat-exe/mixtape/releases?per_page=30";
/// The prefix of the tags of phone releases.
pub const PHONE_TAG: &str = "mobile-v";
/// The prefix of the tags of computer releases.
pub const COMPUTER_TAG: &str = "v";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NewVersion {
    pub version: String,
    /// The page of the release, where it can be downloaded.
    pub url: String,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    draft: bool,
}

/// The newest release after `current`, among those tagged with `prefix`. Blocking.
pub fn check_update(
    current: &str,
    prefix: &str,
) -> Result<Option<NewVersion>, String> {
    let agent: ureq::Agent =
        ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).build().into();
    let body = agent
        .get(RELEASES)
        // GitHub refuses a request that names no application.
        .header("User-Agent", "mixtape")
        .call()
        .and_then(|mut response| response.body_mut().read_to_string())
        .map_err(|e| e.to_string())?;
    newest(&body, current, prefix)
}

fn newest(
    releases: &str,
    current: &str,
    prefix: &str,
) -> Result<Option<NewVersion>, String> {
    let releases: Vec<Release> = serde_json::from_str(releases).map_err(|e| e.to_string())?;
    let current = Version::parse(current).ok_or_else(|| format!("unknown version {current}"))?;
    Ok(releases
        .into_iter()
        .filter(|release| !release.draft)
        .filter_map(|release| {
            let version = Version::parse(release.tag_name.strip_prefix(prefix)?)?;
            Some((version, release))
        })
        .filter(|(version, _)| *version > current)
        .max_by(|(a, _), (b, _)| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
        .map(|(version, release)| NewVersion {
            version: version.to_string(),
            url: release.html_url,
        }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"[
        {"tag_name": "v2.0.0", "html_url": "pc"},
        {"tag_name": "mobile-v1.1.0-rc.2", "html_url": "rc2"},
        {"tag_name": "mobile-v1.1.0", "html_url": "stable"},
        {"tag_name": "mobile-v1.3.0", "html_url": "draft", "draft": true},
        {"tag_name": "updates", "html_url": "feed"}
    ]"#;

    #[test]
    fn each_kind_of_device_hears_of_its_own_releases() {
        let phone = newest(LIST, "1.1.0-rc.1", PHONE_TAG).unwrap().unwrap();
        assert_eq!((phone.version.as_str(), phone.url.as_str()), ("1.1.0", "stable"));
        assert_eq!(newest(LIST, "1.1.0", PHONE_TAG).unwrap(), None);
        assert_eq!(newest(LIST, "1.1.0", COMPUTER_TAG).unwrap().unwrap().url, "pc");
    }
}
