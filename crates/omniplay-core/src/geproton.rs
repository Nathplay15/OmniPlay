//! GE-Proton download/update from the upstream GitHub releases
//! (GloriousEggroll/proton-ge-custom). OmniPlay picks the
//! `.tar.gz` asset plus its `.sha512sum`, downloads into Steam's
//! compatibilitytools.d, verifies the checksum file format and
//! extracts. The download itself is a plain HTTPS GET; extraction
//! shells out to `tar`, present on every Linux install.

use crate::connector::{ConnectorError, ConnectorResult};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct GeProtonRelease {
    pub tag: String,
    pub tarball_url: String,
    pub checksum_url: Option<String>,
}

/// Pick the GE-Proton archive for this CPU and its matching checksum.
/// Returns the tarball asset and the checksum URL. Older releases only
/// publish an unsuffixed archive; newer ones publish x86_64 and aarch64
/// archives, each with its own checksum.
pub(crate) fn select_ge_assets<'a>(
    tag: &str,
    assets: &'a [serde_json::Value],
    arch: &str,
    allowed: impl Fn(&str) -> bool,
) -> Option<(&'a serde_json::Value, Option<String>)> {
    let url = |a: &serde_json::Value| -> String {
        a.get("browser_download_url")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    };
    let name = |a: &serde_json::Value| -> String {
        a.get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    };
    let usable: Vec<&serde_json::Value> = assets
        .iter()
        .filter(|a| !url(a).is_empty() && allowed(&url(a)))
        .collect();
    let host_arch = if arch == "aarch64" {
        "aarch64"
    } else {
        "x86_64"
    };
    let specific = format!("{tag}-{host_arch}.tar.gz");
    let generic = format!("{tag}.tar.gz");
    let tarball = usable
        .iter()
        .copied()
        .find(|a| name(a) == specific)
        .or_else(|| usable.iter().copied().find(|a| name(a) == generic))
        .or_else(|| {
            usable.iter().copied().find(|a| {
                let n = name(a);
                n.ends_with(".tar.gz")
                    && ["x86_64", "aarch64", "arm64"]
                        .iter()
                        .all(|other| !n.contains(other) || *other == host_arch)
            })
        })?;
    let selected = name(tarball);
    let matching = format!("{}.sha512sum", selected.trim_end_matches(".tar.gz"));
    let sums: Vec<&serde_json::Value> = usable
        .iter()
        .copied()
        .filter(|a| name(a).ends_with(".sha512sum"))
        .collect();
    let checksum = sums
        .iter()
        .copied()
        .find(|a| name(a) == matching)
        .or_else(|| (sums.len() == 1).then(|| sums[0]))
        .map(url);
    Some((tarball, checksum))
}

pub fn parse_ge_release(text: &str) -> ConnectorResult<GeProtonRelease> {
    let value: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| ConnectorError::Parse(format!("GE-Proton release: {e}")))?;
    let tag = value
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| ConnectorError::Parse("GE-Proton release has no tag".into()))?
        .to_string();
    let assets = value
        .get("assets")
        .and_then(|v| v.as_array())
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let (asset, checksum_url) = select_ge_assets(&tag, assets, std::env::consts::ARCH, |_| true)
        .ok_or_else(|| {
            ConnectorError::Parse(
                "GE-Proton release has no .tar.gz asset for this architecture".into(),
            )
        })?;
    let tarball_url = asset["browser_download_url"]
        .as_str()
        .unwrap_or("")
        .to_string();
    Ok(GeProtonRelease {
        tag,
        tarball_url,
        checksum_url,
    })
}

pub fn fetch_latest_ge() -> ConnectorResult<GeProtonRelease> {
    let mut response =
        ureq::get("https://api.github.com/repos/GloriousEggroll/proton-ge-custom/releases/latest")
            .header("Accept", "application/vnd.github+json")
            .header("User-Agent", "OmniPlay")
            .call()
            .map_err(|e| ConnectorError::Parse(format!("GE-Proton check failed: {e}")))?;
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| ConnectorError::Parse(format!("GE-Proton read failed: {e}")))?;
    parse_ge_release(&text)
}

/// Where GE-Proton builds belong for a Steam root.
pub fn compatibility_dir(steam_root: &Path) -> PathBuf {
    steam_root.join("compatibilitytools.d")
}

/// Parse a `.sha512sum` file body: `<hex>  <filename>`.
pub fn parse_sha512sum(text: &str) -> Option<String> {
    let hash = text.split_whitespace().next()?;
    (hash.len() == 128 && hash.chars().all(|c| c.is_ascii_hexdigit())).then(|| hash.to_lowercase())
}

/// Download + extract a GE-Proton release into compatibilitytools.d.
/// Returns the extracted directory. Checksum is verified with the
/// system `sha512sum` when available; a mismatch aborts before
/// extraction. Never deletes an existing build.
pub fn install_ge(release: &GeProtonRelease, steam_root: &Path) -> ConnectorResult<PathBuf> {
    let dest = compatibility_dir(steam_root);
    std::fs::create_dir_all(&dest)?;
    let target = dest.join(&release.tag);
    if target.exists() {
        return Ok(target);
    }
    let archive = dest.join(format!("{}.tar.gz", release.tag));
    let mut response = ureq::get(&release.tarball_url)
        .header("User-Agent", "OmniPlay")
        .call()
        .map_err(|e| ConnectorError::Parse(format!("GE-Proton download failed: {e}")))?;
    let mut file = std::fs::File::create(&archive)?;
    std::io::copy(&mut response.body_mut().as_reader(), &mut file)?;
    drop(file);
    if let Some(checksum_url) = &release.checksum_url {
        let mut response = ureq::get(checksum_url)
            .header("User-Agent", "OmniPlay")
            .call()
            .map_err(|e| ConnectorError::Parse(format!("GE-Proton checksum failed: {e}")))?;
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| ConnectorError::Parse(format!("GE-Proton checksum read: {e}")))?;
        let expected = parse_sha512sum(&text)
            .ok_or_else(|| ConnectorError::Parse("GE-Proton checksum file is malformed".into()))?;
        verify_sha512(&archive, &expected)?;
    }
    let status = std::process::Command::new("tar")
        .args(["-xzf"])
        .arg(&archive)
        .arg("-C")
        .arg(&dest)
        .status()?;
    if !status.success() {
        return Err(ConnectorError::Parse("GE-Proton extraction failed".into()));
    }
    std::fs::remove_file(&archive).ok();
    if target.join("proton").is_file() {
        return Ok(target);
    }
    // Architecture-specific archives extract to <tag>-<arch>/.
    for arch in ["x86_64", "aarch64"] {
        let extracted = dest.join(format!("{}-{arch}", release.tag));
        if extracted.join("proton").is_file() {
            if target.exists() {
                return Ok(extracted);
            }
            std::fs::rename(&extracted, &target)?;
            break;
        }
    }
    Ok(target)
}

fn verify_sha512(path: &Path, expected: &str) -> ConnectorResult<()> {
    let out = std::process::Command::new("sha512sum").arg(path).output();
    match out {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            let actual = text.split_whitespace().next().unwrap_or("").to_lowercase();
            if actual == expected {
                Ok(())
            } else {
                Err(ConnectorError::Parse(
                    "GE-Proton checksum mismatch, refusing to extract".into(),
                ))
            }
        }
        // No sha512sum on this system: say so instead of skipping
        // verification silently.
        _ => Err(ConnectorError::NotFound(
            "sha512sum not available to verify GE-Proton download".into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_release_assets() {
        let text = r#"{"tag_name":"GE-Proton9-20","assets":[
          {"name":"GE-Proton9-20.tar.gz","browser_download_url":"https://x/ge.tar.gz"},
          {"name":"GE-Proton9-20.sha512sum","browser_download_url":"https://x/ge.sha512sum"}]}"#;
        let release = parse_ge_release(text).unwrap();
        assert_eq!(release.tag, "GE-Proton9-20");
        assert!(release.checksum_url.is_some());
    }
    #[test]
    fn selects_the_archive_and_checksum_for_each_architecture() {
        let base = "https://github.com/x/releases/download/GE-Proton11-20/";
        let assets: Vec<serde_json::Value> = [
            "GE-Proton11-20-aarch64.sha512sum",
            "GE-Proton11-20-aarch64.tar.gz",
            "GE-Proton11-20-x86_64.sha512sum",
            "GE-Proton11-20-x86_64.tar.gz",
        ]
        .iter()
        .map(|n| serde_json::json!({"name": n, "browser_download_url": format!("{base}{n}")}))
        .collect();
        for arch in ["x86_64", "aarch64"] {
            let (tar, sum) = select_ge_assets("GE-Proton11-20", &assets, arch, |_| true).unwrap();
            assert_eq!(
                tar["name"].as_str().unwrap(),
                format!("GE-Proton11-20-{arch}.tar.gz")
            );
            assert_eq!(
                sum.unwrap(),
                format!("{base}GE-Proton11-20-{arch}.sha512sum")
            );
        }
        // Never fall back to a build for another CPU.
        assert!(select_ge_assets("GE-Proton11-20", &assets[..2], "x86_64", |_| true).is_none());

        let release = serde_json::json!({"tag_name": "GE-Proton11-20", "assets": assets});
        let parsed = parse_ge_release(&release.to_string()).unwrap();
        let listed = crate::runners::parse_ge_releases(&release.to_string()).unwrap();
        assert_eq!(parsed.tarball_url, listed[0].tarball_url);
        assert_eq!(parsed.checksum_url, listed[0].checksum_url);
        let expected = if cfg!(target_arch = "aarch64") {
            "aarch64"
        } else {
            "x86_64"
        };
        assert!(parsed.tarball_url.ends_with(&format!("-{expected}.tar.gz")));
    }

    #[test]
    fn sha512sum_format() {
        let hash = "a".repeat(128);
        assert_eq!(parse_sha512sum(&format!("{hash}  GE.tar.gz")), Some(hash));
        assert_eq!(parse_sha512sum("nope"), None);
    }
}
