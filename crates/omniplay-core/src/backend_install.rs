//! Automatic installation of the Epic/GOG/Amazon backend engines
//! (Legendary, gogdl, Nile). OmniPlay downloads the official
//! upstream release binary for this OS/architecture into its own
//! data folder (`<config>/tools/`), verifies the SHA-256 digest
//! GitHub publishes for the asset when present, and then runs it
//! as a separate process — the same engines Heroic uses, never
//! copied code. All three are free software (Legendary GPL-3.0,
//! gogdl GPL-3.0, Nile GPL-3.0); see README "Licensing".
//!
//! Users never install these by hand: the Stores screen offers
//! one-click "Install & connect".

use crate::connector::{ConnectorError, ConnectorResult};
use crate::model::Store;
use std::io::Read;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackendSpec {
    pub store: Store,
    pub tool: &'static str,
    /// GitHub "owner/repo" publishing the official binaries.
    pub repo: &'static str,
    pub upstream: &'static str,
}

pub fn spec_for(store: Store) -> Option<BackendSpec> {
    match store {
        Store::Epic => Some(BackendSpec {
            store,
            tool: "legendary",
            repo: "legendary-gl/legendary",
            upstream: "https://github.com/legendary-gl/legendary",
        }),
        Store::Gog => Some(BackendSpec {
            store,
            tool: "gogdl",
            repo: "Heroic-Games-Launcher/heroic-gogdl",
            upstream: "https://github.com/Heroic-Games-Launcher/heroic-gogdl",
        }),
        Store::Amazon => Some(BackendSpec {
            store,
            tool: "nile",
            repo: "imLinguin/nile",
            upstream: "https://github.com/imLinguin/nile",
        }),
        _ => None,
    }
}

pub fn spec_for_id(id: &str) -> Option<BackendSpec> {
    match id {
        "epic" => spec_for(Store::Epic),
        "gog" => spec_for(Store::Gog),
        "amazon" => spec_for(Store::Amazon),
        _ => None,
    }
}

/// Where OmniPlay keeps downloaded backend engines.
pub fn tools_dir() -> PathBuf {
    crate::config_dir().join("tools")
}

/// File name of the managed binary inside `tools_dir()`.
pub fn managed_file_name(tool: &str, os: &str) -> String {
    if os == "windows" {
        format!("{tool}.exe")
    } else {
        tool.to_string()
    }
}

pub fn managed_path(tool: &str) -> PathBuf {
    tools_dir().join(managed_file_name(tool, std::env::consts::OS))
}

/// Official release asset name for this tool/OS/arch, following
/// each upstream's published naming (verified against their
/// latest releases):
/// - legendary: `legendary_{linux|windows|macOS}_{x64|arm64}[.exe]`
/// - gogdl:     `gogdl_{linux|windows|macos}_{x86_64|arm64}[.exe]`
/// - nile:      `nile_{linux|windows|macOS}_{x86_64|arm64}[.exe]`
///   (no Windows arm64 build upstream)
pub fn asset_name(tool: &str, os: &str, arch: &str) -> Option<String> {
    let exe = if os == "windows" { ".exe" } else { "" };
    let name = match tool {
        "legendary" => {
            let os_part = match os {
                "linux" => "linux",
                "windows" => "windows",
                "macos" => "macOS",
                _ => return None,
            };
            let arch_part = match arch {
                "x86_64" => "x64",
                "aarch64" => "arm64",
                _ => return None,
            };
            format!("legendary_{os_part}_{arch_part}{exe}")
        }
        "gogdl" => {
            let os_part = match os {
                "linux" => "linux",
                "windows" => "windows",
                "macos" => "macos",
                _ => return None,
            };
            let arch_part = match arch {
                "x86_64" => "x86_64",
                "aarch64" => "arm64",
                _ => return None,
            };
            format!("gogdl_{os_part}_{arch_part}{exe}")
        }
        "nile" => {
            if os == "windows" && arch == "aarch64" {
                return None; // upstream ships no Windows arm64 build
            }
            let os_part = match os {
                "linux" => "linux",
                "windows" => "windows",
                "macos" => "macOS",
                _ => return None,
            };
            let arch_part = match arch {
                "x86_64" => "x86_64",
                "aarch64" => "arm64",
                _ => return None,
            };
            format!("nile_{os_part}_{arch_part}{exe}")
        }
        _ => return None,
    };
    Some(name)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub name: String,
    pub url: String,
    pub size: u64,
    /// Lowercase hex SHA-256 from GitHub's `digest` field, when
    /// the release publishes one.
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendRelease {
    pub tag: String,
    pub asset: ReleaseAsset,
}

/// Pick the right asset out of a GitHub "latest release" JSON body.
pub fn parse_release(
    json: &str,
    tool: &str,
    os: &str,
    arch: &str,
) -> ConnectorResult<BackendRelease> {
    let wanted = asset_name(tool, os, arch).ok_or_else(|| {
        ConnectorError::NotFound(format!("{tool} has no official build for {os}/{arch} yet"))
    })?;
    let value: serde_json::Value = serde_json::from_str(json)
        .map_err(|e| ConnectorError::Parse(format!("{tool} release list unreadable: {e}")))?;
    if let Some(message) = value.get("message").and_then(|m| m.as_str()) {
        return Err(ConnectorError::Parse(format!(
            "GitHub refused the {tool} release lookup: {message}"
        )));
    }
    let tag = value
        .get("tag_name")
        .and_then(|t| t.as_str())
        .unwrap_or("latest")
        .to_string();
    let assets = value
        .get("assets")
        .and_then(|a| a.as_array())
        .cloned()
        .unwrap_or_default();
    for asset in &assets {
        let name = asset.get("name").and_then(|n| n.as_str()).unwrap_or("");
        if name == wanted {
            let url = asset
                .get("browser_download_url")
                .and_then(|u| u.as_str())
                .ok_or_else(|| {
                    ConnectorError::Parse(format!("{tool} asset {name} has no download URL"))
                })?
                .to_string();
            let sha256 = asset
                .get("digest")
                .and_then(|d| d.as_str())
                .and_then(|d| d.strip_prefix("sha256:"))
                .map(|d| d.to_lowercase());
            return Ok(BackendRelease {
                tag,
                asset: ReleaseAsset {
                    name: name.to_string(),
                    url,
                    size: asset.get("size").and_then(|s| s.as_u64()).unwrap_or(0),
                    sha256,
                },
            });
        }
    }
    Err(ConnectorError::NotFound(format!(
        "{tool} release {tag} does not contain {wanted} for {os}/{arch}"
    )))
}

fn fetch_latest(spec: &BackendSpec) -> ConnectorResult<BackendRelease> {
    let url = format!("https://api.github.com/repos/{}/releases/latest", spec.repo);
    let mut response = ureq::get(&url)
        .header("User-Agent", "OmniPlay")
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| {
            ConnectorError::Parse(format!(
                "Could not reach GitHub to download {}: {e}",
                spec.tool
            ))
        })?;
    let body = response.body_mut().read_to_string().map_err(|e| {
        ConnectorError::Parse(format!("{} release list unreadable: {e}", spec.tool))
    })?;
    parse_release(
        &body,
        spec.tool,
        std::env::consts::OS,
        std::env::consts::ARCH,
    )
}

/// Download and install the backend engine into OmniPlay's tools
/// folder. `progress` receives (downloaded, total) bytes; total
/// is 0 when upstream did not declare a size. The download is
/// written to a `.part` file, checksum-verified when GitHub
/// publishes a digest, then atomically renamed into place, so a
/// failed download never leaves a broken engine behind.
pub fn install_backend(
    store: Store,
    progress: &mut dyn FnMut(u64, u64),
) -> ConnectorResult<PathBuf> {
    let spec = spec_for(store).ok_or_else(|| {
        ConnectorError::NotFound(format!("{} has no downloadable backend", store.label()))
    })?;
    let release = fetch_latest(&spec)?;
    let dir = tools_dir();
    std::fs::create_dir_all(&dir).map_err(ConnectorError::Io)?;
    let target = managed_path(spec.tool);
    let part = dir.join(format!(
        "{}.part",
        managed_file_name(spec.tool, std::env::consts::OS)
    ));

    let mut response = ureq::get(&release.asset.url)
        .header("User-Agent", "OmniPlay")
        .call()
        .map_err(|e| {
            ConnectorError::Parse(format!(
                "Download of {} {} failed: {e}",
                spec.tool, release.tag
            ))
        })?;
    let total = if release.asset.size > 0 {
        release.asset.size
    } else {
        response
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    };
    let mut reader = response.body_mut().as_reader();
    let mut file = std::fs::File::create(&part).map_err(ConnectorError::Io)?;
    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = reader.read(&mut buffer).map_err(ConnectorError::Io)?;
        if read == 0 {
            break;
        }
        use std::io::Write;
        file.write_all(&buffer[..read])
            .map_err(ConnectorError::Io)?;
        hasher.update(&buffer[..read]);
        downloaded += read as u64;
        progress(downloaded, total);
    }
    drop(file);
    if downloaded == 0 {
        let _ = std::fs::remove_file(&part);
        return Err(ConnectorError::Parse(format!(
            "Download of {} produced an empty file",
            spec.tool
        )));
    }
    if let Some(expected) = &release.asset.sha256 {
        let actual = hasher.hex_digest();
        if &actual != expected {
            let _ = std::fs::remove_file(&part);
            return Err(ConnectorError::Parse(format!(
                "Checksum mismatch for {} {} (expected {expected}, got {actual}); download discarded",
                spec.tool, release.tag
            )));
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o755))
            .map_err(ConnectorError::Io)?;
    }
    std::fs::rename(&part, &target).map_err(ConnectorError::Io)?;
    // Record what was installed, for support and update checks.
    let _ = std::fs::write(
        dir.join(format!("{}.version", spec.tool)),
        format!("{} {}\n", spec.tool, release.tag),
    );
    Ok(target)
}

/// Minimal SHA-256 (FIPS 180-4), so checksum verification needs
/// no extra dependency. Verified against published test vectors.
pub struct Sha256 {
    state: [u32; 8],
    buffer: [u8; 64],
    buffer_len: usize,
    total_len: u64,
}

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

impl Sha256 {
    pub fn new() -> Self {
        Sha256 {
            state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
                0x5be0cd19,
            ],
            buffer: [0; 64],
            buffer_len: 0,
            total_len: 0,
        }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.total_len += data.len() as u64;
        if self.buffer_len > 0 {
            let take = (64 - self.buffer_len).min(data.len());
            self.buffer[self.buffer_len..self.buffer_len + take].copy_from_slice(&data[..take]);
            self.buffer_len += take;
            data = &data[take..];
            if self.buffer_len == 64 {
                let block = self.buffer;
                self.compress(&block);
                self.buffer_len = 0;
            }
        }
        while data.len() >= 64 {
            let mut block = [0u8; 64];
            block.copy_from_slice(&data[..64]);
            self.compress(&block);
            data = &data[64..];
        }
        if !data.is_empty() {
            self.buffer[..data.len()].copy_from_slice(data);
            self.buffer_len = data.len();
        }
    }

    fn compress(&mut self, block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = self.state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        for (slot, value) in self.state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
            *slot = slot.wrapping_add(value);
        }
    }

    pub fn hex_digest(mut self) -> String {
        let bit_len = self.total_len * 8;
        self.update(&[0x80]);
        while self.buffer_len != 56 {
            self.update(&[0]);
        }
        // Append length without counting it in total_len again:
        // update() already ran, so feed the 8 length bytes through
        // the buffer manually via a final block.
        let len_bytes = bit_len.to_be_bytes();
        self.buffer[56..64].copy_from_slice(&len_bytes);
        let block = self.buffer;
        self.compress(&block);
        self.state
            .iter()
            .map(|word| format!("{word:08x}"))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_names_match_upstream() {
        assert_eq!(
            asset_name("legendary", "windows", "x86_64").unwrap(),
            "legendary_windows_x64.exe"
        );
        assert_eq!(
            asset_name("legendary", "linux", "aarch64").unwrap(),
            "legendary_linux_arm64"
        );
        assert_eq!(
            asset_name("legendary", "macos", "aarch64").unwrap(),
            "legendary_macOS_arm64"
        );
        assert_eq!(
            asset_name("gogdl", "windows", "x86_64").unwrap(),
            "gogdl_windows_x86_64.exe"
        );
        assert_eq!(
            asset_name("gogdl", "macos", "aarch64").unwrap(),
            "gogdl_macos_arm64"
        );
        assert_eq!(
            asset_name("nile", "linux", "x86_64").unwrap(),
            "nile_linux_x86_64"
        );
        assert_eq!(
            asset_name("nile", "macos", "aarch64").unwrap(),
            "nile_macOS_arm64"
        );
        assert!(asset_name("nile", "windows", "aarch64").is_none());
        assert!(asset_name("legendary", "freebsd", "x86_64").is_none());
    }

    #[test]
    fn release_parsing_picks_asset_and_digest() {
        let json = r#"{"tag_name":"v1.4.1","assets":[
          {"name":"gogdl_linux_arm64","size":978508,"digest":"sha256:3c7cb0ebda58b1cd13797f422cfe5dcc058df72f5a0d5160ed6c9f9862758428","browser_download_url":"https://github.com/Heroic-Games-Launcher/heroic-gogdl/releases/download/v1.4.1/gogdl_linux_arm64"},
          {"name":"gogdl_windows_x86_64.exe","size":12474370,"digest":"sha256:ae91ff7fd5dab8d1231b374cfe6f4c8802cee26a20016f2f34b527df033f1861","browser_download_url":"https://github.com/Heroic-Games-Launcher/heroic-gogdl/releases/download/v1.4.1/gogdl_windows_x86_64.exe"}
        ]}"#;
        let release = parse_release(json, "gogdl", "windows", "x86_64").unwrap();
        assert_eq!(release.tag, "v1.4.1");
        assert_eq!(release.asset.name, "gogdl_windows_x86_64.exe");
        assert_eq!(release.asset.size, 12474370);
        assert_eq!(
            release.asset.sha256.as_deref(),
            Some("ae91ff7fd5dab8d1231b374cfe6f4c8802cee26a20016f2f34b527df033f1861")
        );
        assert!(parse_release(json, "gogdl", "linux", "x86_64").is_err());
        let limited = r#"{"message":"API rate limit exceeded"}"#;
        assert!(parse_release(limited, "gogdl", "linux", "x86_64")
            .unwrap_err()
            .to_string()
            .contains("rate limit"));
    }

    #[test]
    fn sha256_matches_published_vectors() {
        let mut empty = Sha256::new();
        empty.update(b"");
        assert_eq!(
            empty.hex_digest(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        let mut abc = Sha256::new();
        abc.update(b"a");
        abc.update(b"bc");
        assert_eq!(
            abc.hex_digest(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        // 1,000,000 x 'a' (FIPS example), fed in odd chunks.
        let mut big = Sha256::new();
        let chunk = [b'a'; 999];
        let mut fed = 0;
        while fed + chunk.len() <= 1_000_000 {
            big.update(&chunk);
            fed += chunk.len();
        }
        big.update(&vec![b'a'; 1_000_000 - fed]);
        assert_eq!(
            big.hex_digest(),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }
}
