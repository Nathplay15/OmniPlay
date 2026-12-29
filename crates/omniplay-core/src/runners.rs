//! Compatibility tool (runner) manager for Linux.
//!
//! Detects every Proton and Wine build installed on the machine
//! (Steam, custom compatibility tools such as GE-Proton, Heroic and
//! Lutris wine/proton builds, system Wine), lists and installs
//! GE-Proton releases from the upstream GitHub project with SHA-512
//! verification and progress reporting, removes installed GE-Proton
//! builds safely, resolves the runner chosen globally or per game,
//! and reports / clears per-game shader caches.
//!
//! Everything here is Linux-only in practice; on other platforms the
//! detection simply returns nothing and the UI hides the feature.

use crate::connector::{ConnectorError, ConnectorResult};
use crate::proton::{detect_proton_builds, ProtonSource};
use crate::steam::home_dir;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

/// Prefix used in runner ids for Wine builds, so a Wine runner can
/// never be confused with a Proton build name stored by older versions.
pub const WINE_ID_PREFIX: &str = "wine:";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RunnerKind {
    Proton,
    Wine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RunnerSource {
    /// Installed by Steam (steamapps/common/Proton *).
    Steam,
    /// Custom compatibility tool (GE-Proton, Proton-CachyOS, ...).
    Custom,
    Heroic,
    Lutris,
    System,
}

/// One Proton or Wine build that can run Windows games.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Runner {
    /// Stable identifier stored in settings. Proton builds installed by
    /// Steam or dropped in compatibilitytools.d keep their display name
    /// (compatible with the existing per-game proton setting); other
    /// builds use a prefixed id.
    pub id: String,
    pub name: String,
    pub kind: RunnerKind,
    pub source: RunnerSource,
    /// Proton directory, or the Wine executable.
    pub path: PathBuf,
    /// True for GE-Proton builds OmniPlay may delete.
    pub removable: bool,
}

/// What the host offers besides individual builds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunnerInventory {
    pub supported: bool,
    pub runners: Vec<Runner>,
    pub umu_available: bool,
    pub umu_path: Option<PathBuf>,
    pub install_dir: PathBuf,
}

fn is_linux() -> bool {
    cfg!(target_os = "linux")
}

fn subdirs(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

fn dir_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// Find the wine executable inside a Heroic/Lutris wine build dir.
fn wine_binary_in(dir: &Path) -> Option<PathBuf> {
    [
        "bin/wine",
        "bin/wine64",
        "files/bin/wine",
        "files/bin/wine64",
    ]
    .iter()
    .map(|rel| dir.join(rel))
    .find(|p| p.is_file())
}

fn wine_id(source: &str, name: &str) -> String {
    format!("{WINE_ID_PREFIX}{source}:{name}")
}

/// Heroic and Lutris roots (native and Flatpak): (source, proton dir, wine dir).
fn third_party_roots(home: &Path) -> Vec<(RunnerSource, PathBuf, PathBuf)> {
    vec![
        (
            RunnerSource::Heroic,
            home.join(".config/heroic/tools/proton"),
            home.join(".config/heroic/tools/wine"),
        ),
        (
            RunnerSource::Heroic,
            home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic/tools/proton"),
            home.join(".var/app/com.heroicgameslauncher.hgl/config/heroic/tools/wine"),
        ),
        (
            RunnerSource::Lutris,
            home.join(".local/share/lutris/runners/proton"),
            home.join(".local/share/lutris/runners/wine"),
        ),
        (
            RunnerSource::Lutris,
            home.join(".var/app/net.lutris.Lutris/data/lutris/runners/proton"),
            home.join(".var/app/net.lutris.Lutris/data/lutris/runners/wine"),
        ),
    ]
}

fn find_in_path(tool: &str, path_var: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    let paths = path_var?;
    std::env::split_paths(paths)
        .map(|dir| dir.join(tool))
        .find(|p| p.is_file())
}

/// Detect every runner for an explicit home, Steam roots and PATH.
/// Split out from the public detector so tests can use fake trees.
pub fn detect_runners_in(
    home: Option<&Path>,
    steam_roots: &[PathBuf],
    path_var: Option<&std::ffi::OsStr>,
    system_wine: &[PathBuf],
    extra_compat_dirs: &[PathBuf],
) -> Vec<Runner> {
    let mut runners = Vec::new();
    for build in detect_proton_builds(steam_roots) {
        let custom = build.source == ProtonSource::Custom;
        runners.push(Runner {
            removable: custom && is_ge_proton_name(&build.name),
            id: build.name.clone(),
            name: build.name,
            kind: RunnerKind::Proton,
            source: if custom {
                RunnerSource::Custom
            } else {
                RunnerSource::Steam
            },
            path: build.path,
        });
    }
    // Custom tools in the OmniPlay fallback dir (used when Steam is absent).
    for compat in extra_compat_dirs {
        for dir in subdirs(compat) {
            if dir.join("proton").is_file() {
                let name = dir_name(&dir);
                runners.push(Runner {
                    removable: is_ge_proton_name(&name),
                    id: name.clone(),
                    name,
                    kind: RunnerKind::Proton,
                    source: RunnerSource::Custom,
                    path: dir,
                });
            }
        }
    }
    if let Some(home) = home {
        for (source, proton_dir, wine_dir) in third_party_roots(home) {
            let label = match source {
                RunnerSource::Heroic => "Heroic",
                _ => "Lutris",
            };
            let key = label.to_ascii_lowercase();
            for dir in subdirs(&proton_dir) {
                if dir.join("proton").is_file() {
                    let base = dir_name(&dir);
                    runners.push(Runner {
                        id: format!("proton:{key}:{base}"),
                        name: format!("{base} ({label})"),
                        kind: RunnerKind::Proton,
                        source,
                        path: dir,
                        removable: false,
                    });
                }
            }
            for dir in subdirs(&wine_dir) {
                if let Some(bin) = wine_binary_in(&dir) {
                    let base = dir_name(&dir);
                    runners.push(Runner {
                        id: wine_id(&key, &base),
                        name: format!("{base} ({label} Wine)"),
                        kind: RunnerKind::Wine,
                        source,
                        path: bin,
                        removable: false,
                    });
                }
            }
        }
    }
    let system = find_in_path("wine", path_var).or_else(|| {
        system_wine
            .iter()
            .find(|p| p.is_file())
            .cloned()
            .or_else(|| find_in_path("wine64", path_var))
    });
    if let Some(bin) = system {
        runners.push(Runner {
            id: wine_id("system", "wine"),
            name: "System Wine".to_string(),
            kind: RunnerKind::Wine,
            source: RunnerSource::System,
            path: bin,
            removable: false,
        });
    }
    let mut seen = Vec::new();
    runners.retain(|r| {
        let real = std::fs::canonicalize(&r.path).unwrap_or_else(|_| r.path.clone());
        if seen.contains(&real) {
            false
        } else {
            seen.push(real);
            true
        }
    });
    runners
}

/// Detect runners on this machine (empty outside Linux).
pub fn detect_runners(steam_roots: &[PathBuf]) -> Vec<Runner> {
    if !is_linux() {
        return Vec::new();
    }
    let home = home_dir();
    detect_runners_in(
        home.as_deref(),
        steam_roots,
        std::env::var_os("PATH").as_deref(),
        &[
            PathBuf::from("/usr/bin/wine"),
            PathBuf::from("/usr/bin/wine64"),
        ],
        &[fallback_compat_dir(), legacy_fallback_compat_dir()],
    )
}

pub fn inventory(steam_roots: &[PathBuf]) -> RunnerInventory {
    let umu_path = if is_linux() {
        find_in_path("umu-run", std::env::var_os("PATH").as_deref())
    } else {
        None
    };
    RunnerInventory {
        supported: is_linux(),
        runners: detect_runners(steam_roots),
        umu_available: umu_path.is_some(),
        umu_path,
        install_dir: ge_install_dir(steam_roots),
    }
}

/// Find a runner by stored id. Also accepts a bare display name.
pub fn find_runner<'a>(runners: &'a [Runner], id: &str) -> Option<&'a Runner> {
    let id = id.trim();
    if id.is_empty() {
        return None;
    }
    runners
        .iter()
        .find(|r| r.id == id)
        .or_else(|| runners.iter().find(|r| r.name == id))
}

/// Runner chosen for a game: per-game override first, then the global
/// default. None means automatic selection.
pub fn effective_runner<'a>(
    runners: &'a [Runner],
    per_game: Option<&str>,
    global: Option<&str>,
) -> Option<&'a Runner> {
    per_game
        .filter(|s| !s.trim().is_empty())
        .and_then(|id| find_runner(runners, id))
        .or_else(|| {
            global
                .filter(|s| !s.trim().is_empty())
                .and_then(|id| find_runner(runners, id))
        })
}

// ---- GE-Proton releases -------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeRelease {
    pub tag: String,
    pub tarball_url: String,
    pub checksum_url: Option<String>,
    pub size: u64,
    pub published_at: String,
    pub prerelease: bool,
    pub installed: bool,
}

/// Only allow simple release names as directory names.
pub fn is_safe_release_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 100
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
        && matches!(
            Path::new(name).components().next(),
            Some(Component::Normal(_))
        )
        && Path::new(name).components().count() == 1
}

pub fn is_ge_proton_name(name: &str) -> bool {
    name.starts_with("GE-Proton") && is_safe_release_name(name)
}

fn allowed_download_url(url: &str) -> bool {
    url.starts_with("https://github.com/")
        || url.starts_with("https://objects.githubusercontent.com/")
        || url.starts_with("https://release-assets.githubusercontent.com/")
}

/// Parse the GitHub releases list (array) into GE-Proton releases.
/// Releases without a tarball, drafts, and unsafe tags are skipped.
pub fn parse_ge_releases(text: &str) -> ConnectorResult<Vec<GeRelease>> {
    let value: serde_json::Value = serde_json::from_str(text)
        .map_err(|e| ConnectorError::Parse(format!("GE-Proton releases: {e}")))?;
    let list = match &value {
        serde_json::Value::Array(items) => items.clone(),
        serde_json::Value::Object(_) => vec![value.clone()],
        _ => {
            return Err(ConnectorError::Parse(
                "Unexpected GE-Proton response".into(),
            ))
        }
    };
    let mut out = Vec::new();
    for item in list {
        if item.get("draft").and_then(|v| v.as_bool()).unwrap_or(false) {
            continue;
        }
        let Some(tag) = item.get("tag_name").and_then(|v| v.as_str()) else {
            continue;
        };
        if !is_safe_release_name(tag) {
            continue;
        }
        let selected = item
            .get("assets")
            .and_then(|v| v.as_array())
            .and_then(|assets| {
                crate::geproton::select_ge_assets(
                    tag,
                    assets,
                    std::env::consts::ARCH,
                    allowed_download_url,
                )
            });
        let tarball = selected.as_ref().and_then(|(asset, _)| {
            asset
                .get("browser_download_url")
                .and_then(serde_json::Value::as_str)
                .map(str::to_string)
        });
        let size = selected
            .as_ref()
            .and_then(|(asset, _)| asset.get("size").and_then(serde_json::Value::as_u64))
            .unwrap_or(0);
        let checksum = selected.and_then(|(_, checksum)| checksum);
        let Some(tarball_url) = tarball else {
            continue;
        };
        out.push(GeRelease {
            tag: tag.to_string(),
            tarball_url,
            checksum_url: checksum,
            size,
            published_at: item
                .get("published_at")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            prerelease: item
                .get("prerelease")
                .and_then(|v| v.as_bool())
                .unwrap_or(false),
            installed: false,
        });
    }
    Ok(out)
}

/// List recent GE-Proton releases (newest first).
pub fn fetch_ge_releases(limit: u8) -> ConnectorResult<Vec<GeRelease>> {
    let limit = limit.clamp(1, 100);
    let url = format!(
        "https://api.github.com/repos/GloriousEggroll/proton-ge-custom/releases?per_page={limit}"
    );
    let mut response = ureq::get(&url)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "OmniPlay")
        .call()
        .map_err(|e| ConnectorError::Parse(format!("GE-Proton release list failed: {e}")))?;
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| ConnectorError::Parse(format!("GE-Proton read failed: {e}")))?;
    parse_ge_releases(&text)
}

/// Parse a .sha512sum body; returns the lowercase hash.
pub fn parse_sha512sum(text: &str) -> Option<String> {
    crate::geproton::parse_sha512sum(text)
}

fn sha512_of(path: &Path) -> ConnectorResult<String> {
    let out = std::process::Command::new("sha512sum")
        .arg(path)
        .output()
        .map_err(|_| {
            ConnectorError::NotFound("sha512sum not available to verify GE-Proton download".into())
        })?;
    if !out.status.success() {
        return Err(ConnectorError::Parse("sha512sum failed".into()));
    }
    parse_sha512sum(&String::from_utf8_lossy(&out.stdout))
        .ok_or_else(|| ConnectorError::Parse("Unreadable sha512sum output".into()))
}

/// Fallback compatibility tools dir when Steam is not installed.
pub fn fallback_compat_dir() -> PathBuf {
    crate::config_dir().join("compatibilitytools.d")
}

/// Directory used by earlier versions of the one-click installer when
/// Steam was not installed. Still scanned so those builds are used.
pub fn legacy_fallback_compat_dir() -> PathBuf {
    crate::config_dir()
        .join("steam")
        .join("compatibilitytools.d")
}

/// Root passed to the one-click installer, which appends
/// `compatibilitytools.d`.
pub fn legacy_installer_root(steam_roots: &[PathBuf]) -> PathBuf {
    steam_roots
        .first()
        .cloned()
        .unwrap_or_else(crate::config_dir)
}

/// Where GE-Proton is installed: first Steam root's
/// compatibilitytools.d (so Steam sees it too), else the OmniPlay dir.
pub fn ge_install_dir(steam_roots: &[PathBuf]) -> PathBuf {
    steam_roots
        .first()
        .map(|root| root.join("compatibilitytools.d"))
        .unwrap_or_else(fallback_compat_dir)
}

#[derive(Debug, Clone, Serialize)]
pub struct InstallProgress {
    pub tag: String,
    pub downloaded: u64,
    pub total: u64,
    /// "downloading", "verifying", "extracting", "done".
    pub stage: &'static str,
}

/// Download, verify and extract one GE-Proton release.
pub fn install_ge_release(
    release: &GeRelease,
    dest: &Path,
    mut progress: impl FnMut(InstallProgress),
) -> ConnectorResult<PathBuf> {
    if !is_safe_release_name(&release.tag) {
        return Err(ConnectorError::Parse(
            "Unsafe GE-Proton release name".into(),
        ));
    }
    if !allowed_download_url(&release.tarball_url) {
        return Err(ConnectorError::Parse(
            "Unexpected GE-Proton download host".into(),
        ));
    }
    let Some(checksum_url) = release.checksum_url.as_deref() else {
        return Err(ConnectorError::Parse(format!(
            "{} has no .sha512sum asset, refusing to install unverified builds",
            release.tag
        )));
    };
    if !allowed_download_url(checksum_url) {
        return Err(ConnectorError::Parse(
            "Unexpected GE-Proton checksum host".into(),
        ));
    }
    std::fs::create_dir_all(dest)?;
    let target = dest.join(&release.tag);
    if target.join("proton").is_file() {
        return Ok(target);
    }
    let archive = dest.join(format!(".{}.tar.gz.part", release.tag));
    let result = (|| {
        let mut response = ureq::get(&release.tarball_url)
            .header("User-Agent", "OmniPlay")
            .call()
            .map_err(|e| ConnectorError::Parse(format!("GE-Proton download failed: {e}")))?;
        let total = response
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(release.size);
        let mut reader = response.body_mut().as_reader();
        let mut file = std::fs::File::create(&archive)?;
        let mut buf = vec![0u8; 256 * 1024];
        let mut downloaded = 0u64;
        let mut last_report = std::time::Instant::now();
        loop {
            let n = reader.read(&mut buf)?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n])?;
            downloaded += n as u64;
            if last_report.elapsed().as_millis() >= 200 {
                last_report = std::time::Instant::now();
                progress(InstallProgress {
                    tag: release.tag.clone(),
                    downloaded,
                    total,
                    stage: "downloading",
                });
            }
        }
        file.flush()?;
        drop(file);
        progress(InstallProgress {
            tag: release.tag.clone(),
            downloaded,
            total: total.max(downloaded),
            stage: "verifying",
        });

        let mut sum = ureq::get(checksum_url)
            .header("User-Agent", "OmniPlay")
            .call()
            .map_err(|e| ConnectorError::Parse(format!("GE-Proton checksum failed: {e}")))?;
        let sum_text = sum
            .body_mut()
            .read_to_string()
            .map_err(|e| ConnectorError::Parse(format!("GE-Proton checksum read failed: {e}")))?;
        let expected = parse_sha512sum(&sum_text)
            .ok_or_else(|| ConnectorError::Parse("Invalid .sha512sum file".into()))?;
        if sha512_of(&archive)? != expected {
            return Err(ConnectorError::Parse(
                "GE-Proton checksum mismatch, refusing to extract".into(),
            ));
        }

        progress(InstallProgress {
            tag: release.tag.clone(),
            downloaded,
            total: total.max(downloaded),
            stage: "extracting",
        });
        // Extract into a staging dir so a failed extraction never
        // leaves a half-installed tool that Steam would try to load.
        let staging = dest.join(format!(".{}.extracting", release.tag));
        let _ = std::fs::remove_dir_all(&staging);
        std::fs::create_dir_all(&staging)?;
        let status = std::process::Command::new("tar")
            .arg("-xzf")
            .arg(&archive)
            .arg("--no-same-owner")
            .arg("-C")
            .arg(&staging)
            .status()?;
        if !status.success() {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(ConnectorError::Parse("GE-Proton extraction failed".into()));
        }
        let extracted = if staging.join(&release.tag).join("proton").is_file() {
            staging.join(&release.tag)
        } else {
            // Some builds may use a different top-level folder name.
            match subdirs(&staging)
                .into_iter()
                .find(|d| d.join("proton").is_file())
            {
                Some(d) => d,
                None => {
                    let _ = std::fs::remove_dir_all(&staging);
                    return Err(ConnectorError::Parse(
                        "GE-Proton archive has no proton entry point".into(),
                    ));
                }
            }
        };
        if target.exists() {
            let _ = std::fs::remove_dir_all(&target);
        }
        std::fs::rename(&extracted, &target)?;
        let _ = std::fs::remove_dir_all(&staging);
        progress(InstallProgress {
            tag: release.tag.clone(),
            downloaded,
            total: total.max(downloaded),
            stage: "done",
        });
        Ok(target.clone())
    })();
    let _ = std::fs::remove_file(&archive);
    result
}

/// All compatibilitytools.d directories OmniPlay manages.
pub fn compat_dirs(steam_roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = steam_roots
        .iter()
        .map(|r| r.join("compatibilitytools.d"))
        .collect();
    if let Some(home) = home_dir() {
        dirs.push(home.join(".var/app/com.valvesoftware.Steam/data/Steam/compatibilitytools.d"));
        dirs.push(home.join(".steam/root/compatibilitytools.d"));
    }
    dirs.push(fallback_compat_dir());
    dirs.push(legacy_fallback_compat_dir());
    dirs
}

/// Delete an installed GE-Proton build. Only direct children of a
/// known compatibilitytools.d directory whose name is a GE-Proton
/// release can be removed; symlinks are refused.
pub fn remove_ge_proton_in(name: &str, dirs: &[PathBuf]) -> Result<PathBuf, String> {
    if !is_ge_proton_name(name) {
        return Err(format!(
            "Refusing to remove '{name}': not a GE-Proton build name."
        ));
    }
    for dir in dirs {
        let candidate = dir.join(name);
        let Ok(meta) = std::fs::symlink_metadata(&candidate) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(format!(
                "Refusing to remove {}: not a regular directory.",
                candidate.display()
            ));
        }
        let real = std::fs::canonicalize(&candidate).map_err(|e| e.to_string())?;
        let real_dir = std::fs::canonicalize(dir).map_err(|e| e.to_string())?;
        if real.parent() != Some(real_dir.as_path()) {
            return Err("Refusing to remove a directory outside compatibilitytools.d.".into());
        }
        std::fs::remove_dir_all(&candidate).map_err(|e| e.to_string())?;
        return Ok(candidate);
    }
    Err(format!("{name} is not installed."))
}

pub fn remove_ge_proton(name: &str, steam_roots: &[PathBuf]) -> Result<PathBuf, String> {
    remove_ge_proton_in(name, &compat_dirs(steam_roots))
}

// ---- Shader caches --------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaderCacheEntry {
    /// Human label, e.g. "DXVK state cache", "Steam shader cache".
    pub label: String,
    pub path: PathBuf,
    pub bytes: u64,
    /// Shared caches (Mesa, NVIDIA) are not per game.
    pub shared: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShaderCacheReport {
    pub supported: bool,
    pub entries: Vec<ShaderCacheEntry>,
    pub total_bytes: u64,
}

/// Size of a file or directory without following symlinks.
pub fn path_size(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.file_type().is_symlink() {
        return 0;
    }
    if meta.is_file() {
        return meta.len();
    }
    let mut total = 0;
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            total += path_size(&entry.path());
        }
    }
    total
}

fn push_if_present(entries: &mut Vec<ShaderCacheEntry>, label: &str, path: PathBuf, shared: bool) {
    if std::fs::symlink_metadata(&path).is_ok_and(|m| !m.file_type().is_symlink())
        && !entries.iter().any(|e| e.path == path)
    {
        let bytes = path_size(&path);
        entries.push(ShaderCacheEntry {
            label: label.to_string(),
            path,
            bytes,
            shared,
        });
    }
}

/// Collect DXVK / VKD3D cache files up to a depth.
fn collect_cache_files(dir: &Path, depth: usize, out: &mut Vec<(String, PathBuf)>) {
    if depth == 0 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            collect_cache_files(&path, depth - 1, out);
        } else if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            if name.ends_with(".dxvk-cache") {
                out.push(("DXVK state cache".into(), path));
            } else if name.ends_with(".vkd3d-cache") {
                out.push(("VKD3D-Proton pipeline cache".into(), path));
            }
        }
    }
}

/// Per-game shader caches: Proton shadercache in the prefix, DXVK
/// and VKD3D cache files in the prefix and install dir, and the Steam
/// shader cache for Steam games.
pub fn game_shader_caches(
    prefix: &Path,
    install_dir: Option<&Path>,
    steam_appid: Option<&str>,
    steam_roots: &[PathBuf],
) -> ShaderCacheReport {
    let mut entries = Vec::new();
    if !is_linux() {
        return ShaderCacheReport::default();
    }
    push_if_present(
        &mut entries,
        "Proton shader cache",
        prefix.join("shadercache"),
        false,
    );
    let mut files = Vec::new();
    collect_cache_files(prefix, 4, &mut files);
    if let Some(dir) = install_dir {
        collect_cache_files(dir, 3, &mut files);
    }
    for (label, path) in files {
        push_if_present(&mut entries, &label, path, false);
    }
    if let Some(appid) =
        steam_appid.filter(|a| !a.is_empty() && a.chars().all(|c| c.is_ascii_digit()))
    {
        for root in steam_roots {
            for library in crate::steam::SteamConnector::library_folders(root) {
                push_if_present(
                    &mut entries,
                    "Steam shader cache",
                    library.join("steamapps/shadercache").join(appid),
                    false,
                );
            }
        }
    }
    let total_bytes = entries.iter().map(|e| e.bytes).sum();
    ShaderCacheReport {
        supported: true,
        entries,
        total_bytes,
    }
}

/// Driver-level caches shared by all games (Mesa, NVIDIA).
pub fn shared_shader_caches(home: &Path) -> Vec<ShaderCacheEntry> {
    let mut entries = Vec::new();
    if !is_linux() {
        return entries;
    }
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".cache"));
    for (label, rel) in [
        ("Mesa shader cache", "mesa_shader_cache"),
        ("Mesa shader cache (db)", "mesa_shader_cache_db"),
        ("NVIDIA GL/Vulkan cache", "nvidia/GLCache"),
        ("NVIDIA compute cache", "nvidia/ComputeCache"),
    ] {
        push_if_present(&mut entries, label, cache.join(rel), true);
    }
    push_if_present(
        &mut entries,
        "NVIDIA GL/Vulkan cache",
        home.join(".nv/GLCache"),
        true,
    );
    entries
}

/// True when path is a cache OmniPlay is allowed to delete: its
/// name matches a known cache and it lives under one of roots.
pub fn is_safe_cache_path(path: &Path, roots: &[PathBuf]) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    if meta.file_type().is_symlink() {
        return false;
    }
    let name = dir_name(path);
    let parent_is_shadercache = path
        .parent()
        .map(|p| dir_name(p) == "shadercache")
        .unwrap_or(false);
    let known = name == "shadercache"
        || name.ends_with(".dxvk-cache")
        || name.ends_with(".vkd3d-cache")
        || matches!(
            name.as_str(),
            "mesa_shader_cache" | "mesa_shader_cache_db" | "GLCache" | "ComputeCache"
        )
        || (parent_is_shadercache && name.chars().all(|c| c.is_ascii_digit()));
    if !known {
        return false;
    }
    let Ok(real) = std::fs::canonicalize(path) else {
        return false;
    };
    roots.iter().any(|root| {
        std::fs::canonicalize(root)
            .map(|r| real.starts_with(&r) && real != r)
            .unwrap_or(false)
    })
}

/// Delete the given cache entries after checking each one.
/// Returns the number of bytes freed.
pub fn clear_caches(paths: &[PathBuf], roots: &[PathBuf]) -> Result<u64, String> {
    let mut freed = 0;
    for path in paths {
        if std::fs::symlink_metadata(path).is_err() {
            continue;
        }
        if !is_safe_cache_path(path, roots) {
            return Err(format!(
                "Refusing to delete {}: not a known shader cache.",
                path.display()
            ));
        }
        let size = path_size(path);
        let res = if path.is_dir() {
            std::fs::remove_dir_all(path)
        } else {
            std::fs::remove_file(path)
        };
        res.map_err(|e| format!("Could not delete {}: {e}", path.display()))?;
        freed += size;
    }
    Ok(freed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "omniplay-runners-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn touch(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"x").unwrap();
    }

    #[test]
    fn detects_steam_custom_heroic_lutris_and_system_wine() {
        let base = temp("detect");
        let steam = base.join("steam");
        touch(&steam.join("steamapps/common/Proton 9.0/proton"));
        touch(&steam.join("compatibilitytools.d/GE-Proton9-20/proton"));
        touch(&steam.join("compatibilitytools.d/MyTool/proton"));
        let home = base.join("home");
        touch(&home.join(".config/heroic/tools/wine/Wine-GE-8-26/bin/wine"));
        touch(&home.join(".config/heroic/tools/proton/GE-Proton9-5/proton"));
        touch(&home.join(".local/share/lutris/runners/wine/lutris-7.2/bin/wine64"));
        let bin = base.join("bin");
        touch(&bin.join("wine"));
        let path = std::env::join_paths([bin.clone()]).unwrap();
        let runners = detect_runners_in(
            Some(&home),
            std::slice::from_ref(&steam),
            Some(path.as_os_str()),
            &[],
            &[],
        );
        let ids: Vec<&str> = runners.iter().map(|r| r.id.as_str()).collect();
        assert!(ids.contains(&"Proton 9.0"), "{ids:?}");
        assert!(ids.contains(&"GE-Proton9-20"));
        assert!(ids.contains(&"proton:heroic:GE-Proton9-5"));
        assert!(ids.contains(&"wine:heroic:Wine-GE-8-26"));
        assert!(ids.contains(&"wine:lutris:lutris-7.2"));
        assert!(ids.contains(&"wine:system:wine"));
        assert!(find_runner(&runners, "GE-Proton9-20").unwrap().removable);
        assert!(!find_runner(&runners, "MyTool").unwrap().removable);
        assert!(!find_runner(&runners, "Proton 9.0").unwrap().removable);
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn one_click_install_without_steam_lands_in_a_detected_directory() {
        assert_eq!(
            ge_root_compat(&legacy_installer_root(&[])),
            fallback_compat_dir()
        );
        let steam = PathBuf::from("/steam");
        assert_eq!(
            ge_root_compat(&legacy_installer_root(std::slice::from_ref(&steam))),
            steam.join("compatibilitytools.d")
        );

        let home = temp("legacy-ge");
        let legacy = home.join("steam/compatibilitytools.d");
        touch(&legacy.join("GE-Proton11-20-x86_64/proton"));
        touch(&home.join("bin/wine"));
        let path = std::env::join_paths([home.join("bin")]).unwrap();
        let detected = detect_runners_in(
            Some(&home),
            &[],
            Some(path.as_os_str()),
            &[],
            &[home.join("compatibilitytools.d"), legacy],
        );
        let builds: Vec<crate::proton::ProtonBuild> = detected
            .iter()
            .filter(|r| r.kind == RunnerKind::Proton)
            .map(|r| crate::proton::ProtonBuild {
                name: r.id.clone(),
                path: r.path.clone(),
                source: ProtonSource::Custom,
            })
            .collect();
        assert_eq!(
            crate::proton::pick_proton(&builds, None).unwrap().name,
            "GE-Proton11-20-x86_64"
        );
        assert!(effective_runner(&detected, None, None).is_none());
        assert_eq!(
            effective_runner(&detected, Some("wine:system:wine"), None)
                .unwrap()
                .kind,
            RunnerKind::Wine
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    fn ge_root_compat(root: &Path) -> PathBuf {
        crate::geproton::compatibility_dir(root)
    }

    #[test]
    fn per_game_runner_overrides_global_default() {
        let runners = vec![
            Runner {
                id: "Proton 9.0".into(),
                name: "Proton 9.0".into(),
                kind: RunnerKind::Proton,
                source: RunnerSource::Steam,
                path: "/p".into(),
                removable: false,
            },
            Runner {
                id: "wine:system:wine".into(),
                name: "System Wine".into(),
                kind: RunnerKind::Wine,
                source: RunnerSource::System,
                path: "/usr/bin/wine".into(),
                removable: false,
            },
        ];
        assert_eq!(
            effective_runner(&runners, Some("wine:system:wine"), Some("Proton 9.0"))
                .unwrap()
                .kind,
            RunnerKind::Wine
        );
        assert_eq!(
            effective_runner(&runners, Some(""), Some("Proton 9.0"))
                .unwrap()
                .id,
            "Proton 9.0"
        );
        // Removed runner falls back to automatic.
        assert!(effective_runner(&runners, Some("GE-Proton1-1"), None).is_none());
        assert!(effective_runner(&runners, None, None).is_none());
    }

    #[test]
    fn parses_release_list_and_skips_unsafe_entries() {
        let text = r#"[
          {"tag_name":"GE-Proton9-20","published_at":"2024-01-01T00:00:00Z","assets":[
            {"name":"GE-Proton9-20.tar.gz","size":123,"browser_download_url":"https://github.com/x/GE-Proton9-20.tar.gz"},
            {"name":"GE-Proton9-20.sha512sum","browser_download_url":"https://github.com/x/GE-Proton9-20.sha512sum"}]},
          {"tag_name":"../../etc","assets":[{"name":"a.tar.gz","browser_download_url":"https://github.com/x/a.tar.gz"}]},
          {"tag_name":"GE-Proton9-19","draft":true,"assets":[{"name":"a.tar.gz","browser_download_url":"https://github.com/x/a.tar.gz"}]},
          {"tag_name":"GE-Proton9-18","assets":[{"name":"a.tar.gz","browser_download_url":"https://evil.example/a.tar.gz"}]},
          {"tag_name":"GE-Proton9-17","assets":[{"name":"notes.txt","browser_download_url":"https://github.com/x/n"}]}]"#;
        let releases = parse_ge_releases(text).unwrap();
        assert_eq!(releases.len(), 1);
        assert_eq!(releases[0].tag, "GE-Proton9-20");
        assert_eq!(releases[0].size, 123);
        assert!(releases[0].checksum_url.is_some());
    }

    #[test]
    fn release_names_are_path_safe() {
        assert!(is_safe_release_name("GE-Proton9-20"));
        assert!(is_safe_release_name("GE-Proton10-34"));
        for bad in [
            "", "..", ".", ".hidden", "../x", "a/b", "a\\b", "a b", "/abs",
        ] {
            assert!(!is_safe_release_name(bad), "{bad} should be rejected");
        }
        assert!(is_ge_proton_name("GE-Proton9-20"));
        assert!(!is_ge_proton_name("Proton 9.0"));
    }

    #[test]
    fn removal_only_deletes_ge_builds_inside_compat_dirs() {
        let base = temp("remove");
        let compat = base.join("compatibilitytools.d");
        touch(&compat.join("GE-Proton9-20/proton"));
        touch(&compat.join("Other/proton"));
        touch(&base.join("GE-Proton9-1/proton"));
        assert!(remove_ge_proton_in("../../home", std::slice::from_ref(&compat)).is_err());
        assert!(remove_ge_proton_in("Other", std::slice::from_ref(&compat)).is_err());
        assert!(remove_ge_proton_in("GE-Proton9-1", std::slice::from_ref(&compat)).is_err());
        assert!(compat.join("Other").exists());
        remove_ge_proton_in("GE-Proton9-20", std::slice::from_ref(&compat)).unwrap();
        assert!(!compat.join("GE-Proton9-20").exists());
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn finds_and_measures_game_shader_caches() {
        if !is_linux() {
            return;
        }
        let base = temp("shaders");
        let prefix = base.join("prefix");
        touch(&prefix.join("shadercache/dxvk/a.bin"));
        std::fs::write(prefix.join("shadercache/dxvk/a.bin"), vec![0u8; 100]).unwrap();
        std::fs::write(prefix.join("game.dxvk-cache"), vec![0u8; 50]).unwrap();
        let install = base.join("game");
        touch(&install.join("game.vkd3d-cache"));
        let steam = base.join("steam");
        touch(&steam.join("steamapps/shadercache/570/a"));
        let report = game_shader_caches(
            &prefix,
            Some(&install),
            Some("570"),
            std::slice::from_ref(&steam),
        );
        assert_eq!(report.entries.len(), 4, "{:?}", report.entries);
        assert!(report.total_bytes >= 150);
        let outside = base.join("elsewhere/shadercache");
        std::fs::create_dir_all(&outside).unwrap();
        assert!(clear_caches(
            std::slice::from_ref(&outside),
            std::slice::from_ref(&prefix)
        )
        .is_err());
        assert!(outside.exists());
        assert!(!is_safe_cache_path(&install, std::slice::from_ref(&base)));
        let paths: Vec<PathBuf> = report.entries.iter().map(|e| e.path.clone()).collect();
        let freed =
            clear_caches(&paths, &[prefix.clone(), install.clone(), steam.clone()]).unwrap();
        assert!(freed >= 150);
        assert!(!prefix.join("shadercache").exists());
        assert!(!prefix.join("game.dxvk-cache").exists());
        std::fs::remove_dir_all(&base).ok();
    }

    #[cfg(unix)]
    #[test]
    fn cache_symlinks_are_never_followed_or_deleted() {
        let base = temp("symlink");
        let real = base.join("real");
        std::fs::create_dir_all(&real).unwrap();
        let link = base.join("shadercache");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert_eq!(path_size(&link), 0);
        assert!(!is_safe_cache_path(&link, std::slice::from_ref(&base)));
        std::fs::remove_dir_all(&base).ok();
    }
}
