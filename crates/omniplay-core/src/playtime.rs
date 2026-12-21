//! Local playtime + last-played tracking and per-game settings.
//! Store-reported playtime (Steam API, itch) lives on the Game;
//! this module records sessions OmniPlay itself launched, so
//! manual/Epic/GOG games get honest local numbers too.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlayRecord {
    pub total_minutes: u64,
    /// Unix timestamp of the last launch, 0 = never.
    pub last_played: u64,
    pub launches: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct PlaytimeStore {
    pub records: HashMap<String, PlayRecord>,
    #[serde(skip)]
    pub path: PathBuf,
}

impl PlaytimeStore {
    pub fn load(path: PathBuf) -> Self {
        let records = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        PlaytimeStore { records, path }
    }
    pub fn save(&self) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(
            &self.path,
            serde_json::to_string_pretty(&self.records).unwrap(),
        )
    }
    pub fn record_launch(&mut self, game_id: &str, now_unix: u64) {
        let record = self.records.entry(game_id.to_string()).or_default();
        record.last_played = now_unix;
        record.launches += 1;
    }
    pub fn record_session(&mut self, game_id: &str, minutes: u64, now_unix: u64) {
        let record = self.records.entry(game_id.to_string()).or_default();
        record.total_minutes += minutes;
        record.last_played = now_unix;
    }
    /// Game ids, most recently played first.
    pub fn recent_ids(&self) -> Vec<String> {
        let mut ids: Vec<(&String, &PlayRecord)> = self.records.iter().collect();
        ids.sort_by_key(|(_, r)| std::cmp::Reverse(r.last_played));
        ids.into_iter().map(|(id, _)| id.clone()).collect()
    }
}

/// Per-game settings edited from the Big Screen UI.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GameSettings {
    pub proton: Option<String>,
    pub launch_options: String,
    pub prefix: Option<PathBuf>,
    pub favorite: bool,
    pub categories: Vec<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct SettingsStore {
    pub settings: HashMap<String, GameSettings>,
    #[serde(skip)]
    pub path: PathBuf,
}

impl SettingsStore {
    pub fn load(path: PathBuf) -> Self {
        let settings = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        SettingsStore { settings, path }
    }
    pub fn save(&self) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(
            &self.path,
            serde_json::to_string_pretty(&self.settings).unwrap(),
        )
    }
    pub fn get(&self, game_id: &str) -> GameSettings {
        self.settings.get(game_id).cloned().unwrap_or_default()
    }
    pub fn set(&mut self, game_id: &str, settings: GameSettings) {
        self.settings.insert(game_id.to_string(), settings);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recent_order_and_totals() {
        let mut store = PlaytimeStore::default();
        store.record_session("steam:1", 30, 100);
        store.record_session("epic:2", 45, 200);
        store.record_launch("steam:1", 300);
        assert_eq!(store.recent_ids(), ["steam:1", "epic:2"]);
        assert_eq!(store.records["steam:1"].total_minutes, 30);
        assert_eq!(store.records["steam:1"].launches, 1);
    }
    #[test]
    fn settings_roundtrip() {
        let mut store = SettingsStore::default();
        let mut settings = store.get("gog:1");
        settings.proton = Some("GE-Proton9-20".into());
        settings.launch_options = "-fullscreen".into();
        store.set("gog:1", settings);
        assert_eq!(store.get("gog:1").launch_options, "-fullscreen");
        assert_eq!(store.get("unknown").proton, None);
    }
}
