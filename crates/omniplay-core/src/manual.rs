//! Manual entries: any executable the user adds by hand.
//!
//! DRM-free games, recompiled titles, emulators, tools — if it runs,
//! it can live in the library with a cover and a launch profile.
//! Entries persist as JSON in the OmniPlay config directory.
//!
//! OmniPlay deliberately ships no download sources for pirated games;
//! the generic manual entry covers every legitimate local executable.

use crate::connector::{Connector, ConnectorResult};
use crate::model::{Game, LaunchKind, Store};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManualEntry {
    pub title: String,
    pub executable: PathBuf,
    #[serde(default)]
    pub arguments: Vec<String>,
    #[serde(default)]
    pub working_dir: Option<PathBuf>,
    #[serde(default)]
    pub cover: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    /// Launch profile name: "native", "proton", "umu", "wine",
    /// "mac-compat". Resolved by launch.rs at start time.
    #[serde(default = "default_profile")]
    pub profile: String,
    /// Named Proton build for the proton/umu profiles (Linux).
    #[serde(default)]
    pub proton: Option<String>,
}

fn default_profile() -> String {
    "native".to_string()
}

impl ManualEntry {
    pub fn to_game(&self) -> Game {
        // Stable id from the executable path, so rescans de-duplicate.
        let slug = self
            .executable
            .to_string_lossy()
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .to_lowercase();
        let mut game = Game::new(Store::Manual, &slug, &self.title);
        game.installed = self.executable.exists();
        game.executable = Some(self.executable.clone());
        game.install_dir = self
            .working_dir
            .clone()
            .or_else(|| self.executable.parent().map(Path::to_path_buf));
        game.cover = self.cover.clone();
        game.description = self.description.clone();
        game.categories = self.categories.clone();
        game.launch = match self.profile.as_str() {
            "proton" => LaunchKind::Proton {
                proton: self.proton.clone(),
            },
            "umu" => LaunchKind::Umu {
                proton: self.proton.clone(),
            },
            "wine" => LaunchKind::Wine { prefix: None },
            "mac-compat" => LaunchKind::MacCompat { wrapper: None },
            _ => LaunchKind::Native,
        };
        game
    }
}

/// JSON-backed store of manual entries.
pub struct ManualStore {
    pub path: PathBuf,
}

impl ManualStore {
    pub fn new(path: PathBuf) -> Self {
        ManualStore { path }
    }

    pub fn load(&self) -> ConnectorResult<Vec<ManualEntry>> {
        match std::fs::read_to_string(&self.path) {
            Ok(text) => serde_json::from_str(&text).map_err(|e| {
                crate::connector::ConnectorError::Parse(format!("manual entries: {e}"))
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(e) => Err(e.into()),
        }
    }

    pub fn save(&self, entries: &[ManualEntry]) -> ConnectorResult<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(entries).expect("serializable entries");
        std::fs::write(&self.path, text)?;
        Ok(())
    }

    pub fn add(&self, entry: ManualEntry) -> ConnectorResult<()> {
        let mut entries = self.load()?;
        entries.retain(|e| e.executable != entry.executable);
        entries.push(entry);
        self.save(&entries)
    }
}

impl Connector for ManualStore {
    fn store(&self) -> Store {
        Store::Manual
    }

    fn scan(&self) -> ConnectorResult<Vec<Game>> {
        Ok(self.load()?.iter().map(|e| e.to_game()).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_entry_roundtrip() {
        let dir = std::env::temp_dir().join(format!("omniplay-manual-{}", std::process::id()));
        let store = ManualStore::new(dir.join("manual.json"));
        store
            .add(ManualEntry {
                title: "My DRM-free game".to_string(),
                executable: PathBuf::from("/games/my-game/run.sh"),
                arguments: vec![],
                working_dir: None,
                cover: None,
                description: None,
                categories: vec!["Favorites".to_string()],
                profile: "native".to_string(),
                proton: None,
            })
            .unwrap();
        let games = store.scan().unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].store, Store::Manual);
        assert_eq!(games[0].categories, vec!["Favorites".to_string()]);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn proton_profile_is_preserved() {
        let entry = ManualEntry {
            title: "Windows game".to_string(),
            executable: PathBuf::from("/games/win/game.exe"),
            arguments: vec![],
            working_dir: None,
            cover: None,
            description: None,
            categories: vec![],
            profile: "umu".to_string(),
            proton: Some("GE-Proton9-20".to_string()),
        };
        assert_eq!(
            entry.to_game().launch,
            LaunchKind::Umu {
                proton: Some("GE-Proton9-20".to_string())
            }
        );
    }
}
