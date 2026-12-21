//! Integrated Recomp Launcher: manage and launch static
//! recompilations and native decomp/recomp PC ports (N64Recomp,
//! UnleashedRecomp, Ship of Harkinian, OpenGOAL, SM64, etc.) right
//! inside OmniPlay and its unified Big Screen library.
//!
//! OmniPlay never ships game assets, ROMs, or copyrighted data: users
//! supply their own legally dumped game data to the recomp project
//! and point OmniPlay at the built executable.

use crate::connector::ConnectorResult;
use crate::model::{Game, LaunchKind, Store};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Known open-source static recompilation / native port project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RecompProject {
    pub id: &'static str,
    pub name: &'static str,
    pub platform: &'static str,
    pub project_url: &'static str,
    /// Lowercase substrings used to recognize the executable/folder.
    pub patterns: &'static [&'static str],
}

pub const KNOWN_RECOMP_PROJECTS: &[RecompProject] = &[
    RecompProject {
        id: "zelda64recomp",
        name: "Majora's Mask: Recompiled",
        platform: "N64 Recomp",
        project_url: "https://github.com/Zelda64Recomp/Zelda64Recomp",
        patterns: &["zelda64recomp", "majorasmaskrecomp"],
    },
    RecompProject {
        id: "starfox64recomp",
        name: "Star Fox 64: Recompiled",
        platform: "N64 Recomp",
        project_url: "https://github.com/Starfox64Recomp/Starfox64Recomp",
        patterns: &["starfox64recomp", "sf64recomp"],
    },
    RecompProject {
        id: "mariokart64recomp",
        name: "Mario Kart 64: Recompiled",
        platform: "N64 Recomp",
        project_url: "https://github.com/Sonicdcer/MarioKart64Recomp",
        patterns: &["mariokart64recomp", "mk64recomp"],
    },
    RecompProject {
        id: "goemon64recomp",
        name: "Mystical Ninja: Recompiled",
        platform: "N64 Recomp",
        project_url: "https://github.com/klorfmorf/Goemon64Recomp",
        patterns: &["goemon64recomp"],
    },
    RecompProject {
        id: "unleashedrecomp",
        name: "Sonic Unleashed: Recompiled",
        platform: "Xbox 360 Recomp",
        project_url: "https://github.com/hedge-dev/UnleashedRecomp",
        patterns: &["unleashedrecomp"],
    },
    RecompProject {
        id: "soh",
        name: "Ship of Harkinian (Ocarina of Time)",
        platform: "N64 Native",
        project_url: "https://github.com/HarbourMasters/Shipwright",
        patterns: &["soh.exe", "soh.appimage", "shipofharkinian"],
    },
    RecompProject {
        id: "2ship",
        name: "2Ship2Harkinian (Majora's Mask)",
        platform: "N64 Native",
        project_url: "https://github.com/HarbourMasters/2ship2harkinian",
        patterns: &["2s2h", "2ship2harkinian"],
    },
    RecompProject {
        id: "opengoal",
        name: "OpenGOAL (Jak & Daxter)",
        platform: "PS2 Recomp",
        project_url: "https://github.com/open-goal/jak-project",
        patterns: &["opengoal", "gk.exe"],
    },
    RecompProject {
        id: "perfectdark",
        name: "Perfect Dark PC",
        platform: "N64 Native",
        project_url: "https://github.com/fgsfdsfgs/perfect_dark",
        patterns: &["pd.x86_64", "perfect_dark", "pd.exe"],
    },
    RecompProject {
        id: "sm64",
        name: "Super Mario 64 PC",
        platform: "N64 Native",
        project_url: "https://github.com/sm64pc/sm64ex",
        patterns: &["sm64ex", "sm64coopdx", "sm64.us"],
    },
    RecompProject {
        id: "openmw",
        name: "OpenMW (Morrowind)",
        platform: "PC Native Engine",
        project_url: "https://github.com/OpenMW/openmw",
        patterns: &["openmw"],
    },
    RecompProject {
        id: "devilutionx",
        name: "DevilutionX (Diablo)",
        platform: "PC Native Engine",
        project_url: "https://github.com/diasurgical/devilutionX",
        patterns: &["devilutionx"],
    },
];

/// Identify a known recomp project from an executable path.
pub fn identify_recomp(path: &Path) -> Option<&'static RecompProject> {
    let lower = path.to_string_lossy().to_lowercase();
    KNOWN_RECOMP_PROJECTS
        .iter()
        .find(|p| p.patterns.iter().any(|pat| lower.contains(pat)))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecompEntry {
    pub id: String,
    pub title: String,
    pub platform: String,
    pub executable: PathBuf,
    #[serde(default)]
    pub arguments: Vec<String>,
    #[serde(default)]
    pub cover: Option<String>,
}

impl RecompEntry {
    pub fn to_game(&self) -> Game {
        let mut game = Game::new(Store::Manual, &format!("recomp:{}", self.id), &self.title);
        game.installed = true;
        game.executable = Some(self.executable.clone());
        game.install_dir = self.executable.parent().map(Path::to_path_buf);
        game.developer = Some(self.platform.clone());
        game.cover = self.cover.clone();
        game.categories = vec!["Recomp".to_string(), self.platform.clone()];
        game.launch = LaunchKind::Native;
        game
    }
}

/// Persisted list of user-added recomp builds (`<config>/recomp.json`).
pub struct RecompStore {
    pub path: PathBuf,
}

impl RecompStore {
    pub fn default_store() -> Self {
        RecompStore {
            path: crate::config_dir().join("recomp.json"),
        }
    }

    pub fn new(path: PathBuf) -> Self {
        RecompStore { path }
    }

    pub fn load(&self) -> ConnectorResult<Vec<RecompEntry>> {
        if !self.path.exists() {
            return Ok(vec![]);
        }
        let text = std::fs::read_to_string(&self.path)?;
        Ok(serde_json::from_str(&text).unwrap_or_default())
    }

    pub fn save(&self, entries: &[RecompEntry]) -> ConnectorResult<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&self.path, serde_json::to_string_pretty(entries).unwrap())?;
        Ok(())
    }

    pub fn add(&self, entry: RecompEntry) -> ConnectorResult<()> {
        let mut entries = self.load()?;
        if let Some(existing) = entries.iter_mut().find(|e| e.id == entry.id) {
            *existing = entry;
        } else {
            entries.push(entry);
        }
        self.save(&entries)
    }

    pub fn remove(&self, id: &str) -> ConnectorResult<bool> {
        let mut entries = self.load()?;
        let before = entries.len();
        entries.retain(|e| e.id != id);
        if entries.len() != before {
            self.save(&entries)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

/// Scan a folder (up to 2 levels deep) for known recomp executables.
pub fn scan_recomp_folder(folder: &Path) -> Vec<RecompEntry> {
    let mut found = Vec::new();
    scan_recomp_dir(folder, 2, &mut found);
    found
}

fn scan_recomp_dir(dir: &Path, depth: u8, out: &mut Vec<RecompEntry>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() && depth > 0 {
            scan_recomp_dir(&path, depth - 1, out);
            continue;
        }
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let looks_exec = matches!(ext.as_str(), "exe" | "appimage" | "sh" | "")
            && !matches!(
                path.file_name().and_then(|n| n.to_str()).unwrap_or(""),
                "README" | "LICENSE"
            );
        if !looks_exec {
            continue;
        }
        if let Some(proj) = identify_recomp(&path) {
            if !out.iter().any(|e| e.id == proj.id) {
                out.push(RecompEntry {
                    id: proj.id.to_string(),
                    title: proj.name.to_string(),
                    platform: proj.platform.to_string(),
                    executable: path,
                    arguments: vec![],
                    cover: None,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifies_known_recomp_executables() {
        let mm = identify_recomp(Path::new("/games/Zelda64Recomp/Zelda64Recomp")).unwrap();
        assert_eq!(mm.id, "zelda64recomp");
        assert_eq!(mm.platform, "N64 Recomp");

        let sonic =
            identify_recomp(Path::new(r"C:\Games\UnleashedRecomp\UnleashedRecomp.exe")).unwrap();
        assert_eq!(sonic.id, "unleashedrecomp");
        assert_eq!(sonic.platform, "Xbox 360 Recomp");
    }

    #[test]
    fn recomp_store_roundtrips_and_converts_to_game() {
        let dir = std::env::temp_dir().join(format!("omniplay-recomp-{}", std::process::id()));
        let store = RecompStore::new(dir.join("recomp.json"));
        store
            .add(RecompEntry {
                id: "zelda64recomp".into(),
                title: "Majora's Mask: Recompiled".into(),
                platform: "N64 Recomp".into(),
                executable: PathBuf::from("/games/Zelda64Recomp"),
                arguments: vec![],
                cover: None,
            })
            .unwrap();
        let loaded = store.load().unwrap();
        assert_eq!(loaded.len(), 1);
        let game = loaded[0].to_game();
        assert_eq!(game.id, "manual:recomp:zelda64recomp");
        assert!(game.installed);
        assert!(store.remove("zelda64recomp").unwrap());
        assert!(store.load().unwrap().is_empty());
        std::fs::remove_dir_all(dir).ok();
    }
}
