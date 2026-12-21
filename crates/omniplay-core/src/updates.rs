//! Automatic updates (OTA) for OmniPlay itself.
//!
//! The signed download/install step is handled by the official
//! `tauri-plugin-updater` in the shell; this module owns the pure
//! decision logic around it, so it can be unit-tested without a GUI:
//!
//! - parse the GitHub Releases list for `Nathplay15/OmniPlay`,
//! - filter it by channel (stable ignores prereleases, prerelease
//!   takes the newest build of either kind),
//! - compare versions (semver, prerelease suffixes included),
//! - refuse downgrades and same-version "updates",
//! - hand the shell the exact `latest.json` asset URL of the chosen
//!   release, which the updater plugin then downloads, signature
//!   checks and installs.
//!
//! Channel handling needs this indirection because GitHub only
//! provides a moving "latest" alias for the newest stable release
//! (`releases/latest/download/latest.json`); there is no equivalent
//! alias for prereleases. Resolving the release through the API
//! first gives both channels the same, explicit behaviour.

use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

/// GitHub repository publishing OmniPlay releases.
pub const RELEASES_REPO: &str = "Nathplay15/OmniPlay";

/// Name of the updater manifest asset tauri-action uploads to every
/// release (see docs/updates.md).
pub const UPDATER_MANIFEST_ASSET: &str = "latest.json";

/// Update channel chosen by the user in Settings → Updates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    /// Only full releases; prereleases are invisible.
    #[default]
    Stable,
    /// Newest build overall, prereleases included.
    Prerelease,
}

impl Channel {
    pub fn parse(text: &str) -> Channel {
        match text.trim().to_ascii_lowercase().as_str() {
            "prerelease" | "pre-release" | "beta" => Channel::Prerelease,
            _ => Channel::Stable,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Channel::Stable => "stable",
            Channel::Prerelease => "prerelease",
        }
    }
}

/// A semantic version, parsed leniently: optional `v` prefix, missing
/// minor/patch default to 0, build metadata (`+...`) ignored for
/// ordering, prerelease suffix (`-beta.1`) ordered below the release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    /// Dot-separated prerelease identifiers; empty for a full release.
    pub prerelease: Vec<String>,
}

impl Version {
    pub fn parse(text: &str) -> Option<Version> {
        let text = text.trim().trim_start_matches(['v', 'V']);
        let (core, _build) = match text.split_once('+') {
            Some((core, build)) => (core, Some(build)),
            None => (text, None),
        };
        let (core, prerelease) = match core.split_once('-') {
            Some((core, pre)) => (core, pre),
            None => (core, ""),
        };
        let mut parts = core.split('.');
        let major = parts.next()?.parse().ok()?;
        let minor = parts.next().map_or(Some(0), |p| p.parse().ok())?;
        let patch = parts.next().map_or(Some(0), |p| p.parse().ok())?;
        if parts.next().is_some() {
            return None;
        }
        let prerelease = if prerelease.is_empty() {
            Vec::new()
        } else {
            prerelease.split('.').map(str::to_string).collect()
        };
        Some(Version {
            major,
            minor,
            patch,
            prerelease,
        })
    }

    pub fn is_prerelease(&self) -> bool {
        !self.prerelease.is_empty()
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        let core =
            (self.major, self.minor, self.patch).cmp(&(other.major, other.minor, other.patch));
        if core != Ordering::Equal {
            return core;
        }
        // Semver: a prerelease is older than the full release, and
        // identifiers compare numerically when both are numeric,
        // lexically otherwise; a shorter list is older when it is a
        // prefix of the longer one.
        match (self.prerelease.is_empty(), other.prerelease.is_empty()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            (false, false) => {
                for (a, b) in self.prerelease.iter().zip(other.prerelease.iter()) {
                    let ord = match (a.parse::<u64>(), b.parse::<u64>()) {
                        (Ok(a), Ok(b)) => a.cmp(&b),
                        (Ok(_), Err(_)) => Ordering::Less,
                        (Err(_), Ok(_)) => Ordering::Greater,
                        (Err(_), Err(_)) => a.cmp(b),
                    };
                    if ord != Ordering::Equal {
                        return ord;
                    }
                }
                self.prerelease.len().cmp(&other.prerelease.len())
            }
        }
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if !self.prerelease.is_empty() {
            write!(f, "-{}", self.prerelease.join("."))?;
        }
        Ok(())
    }
}

/// One asset attached to a GitHub release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseAsset {
    pub name: String,
    pub browser_download_url: String,
}

/// The subset of a GitHub release OmniPlay cares about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub html_url: String,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub assets: Vec<ReleaseAsset>,
}

impl Release {
    pub fn version(&self) -> Option<Version> {
        Version::parse(&self.tag_name)
    }

    /// URL of the signed updater manifest for this release, if the
    /// release workflow uploaded one.
    pub fn updater_manifest_url(&self) -> Option<&str> {
        self.assets
            .iter()
            .find(|a| a.name == UPDATER_MANIFEST_ASSET)
            .map(|a| a.browser_download_url.as_str())
    }

    fn visible_on(&self, channel: Channel) -> bool {
        if self.draft {
            return false;
        }
        match channel {
            Channel::Stable => !self.prerelease,
            Channel::Prerelease => true,
        }
    }
}

/// What the launcher should do after a check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Decision {
    /// Already on the newest build for the channel (or newer:
    /// downgrades are never offered).
    UpToDate { current: String },
    /// A newer build exists; `manifest_url` is the `latest.json`
    /// the updater plugin should verify and install from.
    UpdateAvailable {
        current: String,
        version: String,
        tag: String,
        prerelease: bool,
        notes: Option<String>,
        manifest_url: String,
        release_url: String,
    },
    /// A newer release exists but carries no updater manifest, so
    /// it cannot be installed in-app; point at the release page.
    ManualOnly {
        current: String,
        version: String,
        tag: String,
        release_url: String,
    },
}

/// Parse a GitHub "list releases" API response.
pub fn parse_releases(json: &str) -> Result<Vec<Release>, String> {
    serde_json::from_str(json).map_err(|e| format!("invalid releases response: {e}"))
}

/// Decide, purely, whether an update should be offered.
///
/// Rules, in order: drafts are invisible; the stable channel never
/// sees prereleases; among visible releases the highest version
/// wins; anything not strictly newer than `current` is refused
/// (no downgrades, no reinstalling the same version).
pub fn decide(current: &str, releases: &[Release], channel: Channel) -> Decision {
    let current_version = Version::parse(current);
    let newest = releases
        .iter()
        .filter(|r| r.visible_on(channel))
        .filter_map(|r| r.version().map(|v| (v, r)))
        .max_by(|(a, _), (b, _)| a.cmp(b));

    let Some((version, release)) = newest else {
        return Decision::UpToDate {
            current: current.to_string(),
        };
    };
    if let Some(current_version) = &current_version {
        if version <= *current_version {
            return Decision::UpToDate {
                current: current.to_string(),
            };
        }
    }
    match release.updater_manifest_url() {
        Some(manifest_url) => Decision::UpdateAvailable {
            current: current.to_string(),
            version: version.to_string(),
            tag: release.tag_name.clone(),
            prerelease: release.prerelease,
            notes: release.body.clone().filter(|b| !b.trim().is_empty()),
            manifest_url: manifest_url.to_string(),
            release_url: release.html_url.clone(),
        },
        None => Decision::ManualOnly {
            current: current.to_string(),
            version: version.to_string(),
            tag: release.tag_name.clone(),
            release_url: release.html_url.clone(),
        },
    }
}

/// Fetch the release list from the GitHub API and decide. Network
/// errors are returned as text for the UI; they are never fatal to
/// the launcher.
pub fn check(current: &str, channel: Channel) -> Result<Decision, String> {
    let url = format!("https://api.github.com/repos/{RELEASES_REPO}/releases?per_page=30");
    let mut response = ureq::get(&url)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "OmniPlay")
        .call()
        .map_err(|e| format!("update check failed: {e}"))?;
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("update check failed: {e}"))?;
    let releases = parse_releases(&body)?;
    Ok(decide(current, &releases, channel))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str, prerelease: bool, manifest: bool) -> Release {
        Release {
            tag_name: tag.to_string(),
            name: None,
            prerelease,
            draft: false,
            html_url: format!("https://github.com/{RELEASES_REPO}/releases/tag/{tag}"),
            published_at: None,
            body: Some("notes".to_string()),
            assets: if manifest {
                vec![ReleaseAsset {
                    name: UPDATER_MANIFEST_ASSET.to_string(),
                    browser_download_url: format!(
                        "https://github.com/{RELEASES_REPO}/releases/download/{tag}/latest.json"
                    ),
                }]
            } else {
                Vec::new()
            },
        }
    }

    #[test]
    fn version_parsing_and_ordering() {
        assert_eq!(Version::parse("v1.2.3"), Version::parse("1.2.3"));
        assert_eq!(Version::parse("1.2"), Version::parse("1.2.0"));
        assert!(Version::parse("0.2.0").unwrap() > Version::parse("0.1.9").unwrap());
        assert!(Version::parse("1.0.0-beta.1").unwrap() < Version::parse("1.0.0").unwrap());
        // Numeric identifiers compare numerically: 10 > 2.
        assert!(Version::parse("1.0.0-beta.10").unwrap() > Version::parse("1.0.0-beta.2").unwrap());
        assert_eq!(Version::parse("not-a-version"), None);
        assert_eq!(Version::parse("1.2.3.4"), None);
    }

    #[test]
    fn stable_channel_ignores_prereleases() {
        let releases = vec![
            release("v0.2.0", false, true),
            release("v0.3.0-beta.1", true, true),
        ];
        match decide("0.1.0", &releases, Channel::Stable) {
            Decision::UpdateAvailable { version, .. } => assert_eq!(version, "0.2.0"),
            other => panic!("expected update, got {other:?}"),
        }
        match decide("0.1.0", &releases, Channel::Prerelease) {
            Decision::UpdateAvailable {
                version,
                prerelease,
                ..
            } => {
                assert_eq!(version, "0.3.0-beta.1");
                assert!(prerelease);
            }
            other => panic!("expected prerelease update, got {other:?}"),
        }
    }

    #[test]
    fn downgrades_and_same_version_are_refused() {
        let releases = vec![release("v0.2.0", false, true)];
        assert!(matches!(
            decide("0.2.0", &releases, Channel::Stable),
            Decision::UpToDate { .. }
        ));
        assert!(matches!(
            decide("0.3.0", &releases, Channel::Stable),
            Decision::UpToDate { .. }
        ));
        // Running a prerelease newer than the latest stable: the
        // stable channel must not offer to go backwards.
        assert!(matches!(
            decide("0.3.0-beta.1", &releases, Channel::Stable),
            Decision::UpToDate { .. }
        ));
    }

    #[test]
    fn drafts_are_invisible_and_missing_manifest_is_manual() {
        let mut draft = release("v9.9.9", false, true);
        draft.draft = true;
        let releases = vec![draft, release("v0.2.0", false, false)];
        match decide("0.1.0", &releases, Channel::Prerelease) {
            Decision::ManualOnly { version, .. } => assert_eq!(version, "0.2.0"),
            other => panic!("expected manual-only, got {other:?}"),
        }
    }

    #[test]
    fn parses_github_releases_json() {
        let json = r#"[{
            "tag_name": "v0.2.0", "name": "OmniPlay v0.2.0",
            "prerelease": false, "draft": false,
            "html_url": "https://github.com/Nathplay15/OmniPlay/releases/tag/v0.2.0",
            "published_at": "2026-12-21T00:00:00Z", "body": "notes",
            "assets": [{"name": "latest.json",
                        "browser_download_url": "https://example.invalid/latest.json"},
                       {"name": "OmniPlay_0.2.0_amd64.AppImage",
                        "browser_download_url": "https://example.invalid/app.AppImage"}]
        }]"#;
        let releases = parse_releases(json).unwrap();
        assert_eq!(releases.len(), 1);
        assert_eq!(
            releases[0].updater_manifest_url(),
            Some("https://example.invalid/latest.json")
        );
        assert!(parse_releases("nope").is_err());
    }

    #[test]
    fn channel_parsing_defaults_to_stable() {
        assert_eq!(Channel::parse("prerelease"), Channel::Prerelease);
        assert_eq!(Channel::parse("stable"), Channel::Stable);
        assert_eq!(Channel::parse("whatever"), Channel::Stable);
    }
}
