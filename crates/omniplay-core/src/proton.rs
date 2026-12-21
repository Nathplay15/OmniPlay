//! Proton management on Linux.
//!
//! OmniPlay detects the Proton builds Steam already installed, plus
//! custom builds (GE-Proton and friends) dropped in
//! `compatibilitytools.d`, and can fetch GE-Proton releases from the
//! upstream GitHub project. Each game can pick its own Proton build;
//! launching goes through umu-launcher when available so non-Steam
//! games get the Steam Runtime and per-game fixes, with a direct
//! Proton invocation as fallback. See docs/proton.md.

use crate::steam::{home_dir, SteamConnector};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// One usable Proton build found on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtonBuild {
    /// Display name, e.g. "Proton 9.0", "Proton Experimental",
    /// "GE-Proton9-20". This is what per-game settings store.
    pub name: String,
    /// Directory containing the `proton` entry point.
    pub path: PathBuf,
    pub source: ProtonSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProtonSource {
    /// Installed by Steam itself (steamapps/common/Proton *).
    Steam,
    /// Custom build in compatibilitytools.d (GE-Proton, etc.).
    Custom,
}

impl ProtonBuild {
    pub fn entry_point(&self) -> PathBuf {
        self.path.join("proton")
    }
}

/// Scan Steam libraries and compatibilitytools.d for Proton builds.
pub fn detect_proton_builds(steam_roots: &[PathBuf]) -> Vec<ProtonBuild> {
    let mut builds = Vec::new();
    for root in steam_roots {
        for library in SteamConnector::library_folders(root) {
            let common = library.join("steamapps/common");
            if let Ok(entries) = std::fs::read_dir(&common) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with("Proton") && entry.path().join("proton").exists() {
                        builds.push(ProtonBuild {
                            name,
                            path: entry.path(),
                            source: ProtonSource::Steam,
                        });
                    }
                }
            }
        }
        // Custom builds live next to the Steam root.
        let compat = root.join("compatibilitytools.d");
        if let Ok(entries) = std::fs::read_dir(&compat) {
            for entry in entries.flatten() {
                if entry.path().join("proton").exists() {
                    builds.push(ProtonBuild {
                        name: entry.file_name().to_string_lossy().to_string(),
                        path: entry.path(),
                        source: ProtonSource::Custom,
                    });
                }
            }
        }
    }
    // Flatpak Steam keeps compatibility tools under ~/.var/app.
    if let Some(home) = home_dir() {
        let compat = home.join(".var/app/com.valvesoftware.Steam/data/Steam/compatibilitytools.d");
        if let Ok(entries) = std::fs::read_dir(&compat) {
            for entry in entries.flatten() {
                if entry.path().join("proton").exists() {
                    builds.push(ProtonBuild {
                        name: entry.file_name().to_string_lossy().to_string(),
                        path: entry.path(),
                        source: ProtonSource::Custom,
                    });
                }
            }
        }
    }
    builds.sort_by(|a, b| a.name.cmp(&b.name));
    builds.dedup_by(|a, b| a.name == b.name && a.path == b.path);
    builds
}

/// Pick a build by name, falling back to the newest-looking default:
/// GE-Proton first (best game fixes), then Proton Experimental, then
/// the highest versioned Proton.
pub fn pick_proton<'a>(builds: &'a [ProtonBuild], wanted: Option<&str>) -> Option<&'a ProtonBuild> {
    if let Some(name) = wanted {
        if let Some(found) = builds.iter().find(|b| b.name == name) {
            return Some(found);
        }
    }
    builds
        .iter()
        .filter(|b| b.name.starts_with("GE-Proton"))
        .max_by(|a, b| a.name.cmp(&b.name))
        .or_else(|| builds.iter().find(|b| b.name.contains("Experimental")))
        .or_else(|| builds.iter().max_by(|a, b| a.name.cmp(&b.name)))
}

/// Is umu-launcher available on PATH? umu runs Proton games outside
/// Steam with the Steam Runtime container and protonfixes applied.
pub fn umu_available() -> bool {
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| dir.join("umu-run").exists()))
        .unwrap_or(false)
}

/// Where downloaded GE-Proton builds are installed: the first Steam
/// root's compatibilitytools.d, so Steam itself can use them too.
pub fn ge_proton_install_dir(steam_roots: &[PathBuf]) -> Option<PathBuf> {
    steam_roots
        .first()
        .map(|root| root.join("compatibilitytools.d"))
}

/// Upstream GE-Proton release feed (GitHub API). The download itself is
/// performed by the shell/CLI layer; the core only describes it so the
/// logic stays testable and dependency-light.
pub const GE_PROTON_RELEASES_API: &str =
    "https://api.github.com/repos/GloriousEggroll/proton-ge-custom/releases/latest";

#[cfg(test)]
mod tests {
    use super::*;

    fn build(name: &str) -> ProtonBuild {
        ProtonBuild {
            name: name.to_string(),
            path: PathBuf::from(format!("/proton/{name}")),
            source: ProtonSource::Custom,
        }
    }

    #[test]
    fn pick_prefers_named_then_ge() {
        let builds = vec![
            build("Proton 8.0"),
            build("Proton 9.0"),
            build("GE-Proton9-20"),
            build("Proton Experimental"),
        ];
        assert_eq!(
            pick_proton(&builds, Some("Proton 8.0")).unwrap().name,
            "Proton 8.0"
        );
        assert_eq!(pick_proton(&builds, None).unwrap().name, "GE-Proton9-20");
        // Unknown name falls back instead of failing the launch.
        assert_eq!(
            pick_proton(&builds, Some("GE-Proton1-1")).unwrap().name,
            "GE-Proton9-20"
        );
    }

    #[test]
    fn detects_builds_in_a_fake_steam_root() {
        let base = std::env::temp_dir().join(format!("omniplay-proton-{}", std::process::id()));
        let proton_dir = base.join("steamapps/common/Proton 9.0");
        let ge_dir = base.join("compatibilitytools.d/GE-Proton9-20");
        std::fs::create_dir_all(&proton_dir).unwrap();
        std::fs::create_dir_all(&ge_dir).unwrap();
        std::fs::write(proton_dir.join("proton"), "#!/bin/sh\n").unwrap();
        std::fs::write(ge_dir.join("proton"), "#!/bin/sh\n").unwrap();
        let builds = detect_proton_builds(std::slice::from_ref(&base));
        assert_eq!(builds.len(), 2);
        assert!(builds.iter().any(|b| b.source == ProtonSource::Steam));
        assert!(builds.iter().any(|b| b.source == ProtonSource::Custom));
        std::fs::remove_dir_all(&base).ok();
    }
}
