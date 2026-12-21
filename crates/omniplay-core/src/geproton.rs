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

pub fn parse_ge_release(text: &str) -> ConnectorResult<GeProtonRelease> {
    let value: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| ConnectorError::Parse(format!("GE-Proton release: {e}")))?;
    let tag = value
        .get("tag_name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| ConnectorError::Parse("GE-Proton release has no tag".into()))?
        .to_string();
    let mut tarball = None;
    let mut checksum = None;
    if let Some(assets) = value.get("assets").and_then(|a| a.as_array()) {
        for asset in assets {
            let name = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let url = asset
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if name.ends_with(".tar.gz") {
                tarball = Some(url.to_string());
            } else if name.ends_with(".sha512sum") {
                checksum = Some(url.to_string());
            }
        }
    }
    let tarball_url = tarball
        .ok_or_else(|| ConnectorError::Parse("GE-Proton release has no .tar.gz asset".into()))?;
    Ok(GeProtonRelease {
        tag,
        tarball_url,
        checksum_url: checksum,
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
    fn sha512sum_format() {
        let hash = "a".repeat(128);
        assert_eq!(parse_sha512sum(&format!("{hash}  GE.tar.gz")), Some(hash));
        assert_eq!(parse_sha512sum("nope"), None);
    }
}
