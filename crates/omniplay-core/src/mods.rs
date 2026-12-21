//! Mods: Steam Workshop, Nexus Mods and manual mod folders.
//!
//! OmniPlay tracks mods and load order and detects file conflicts;
//! downloading stays with each source (Workshop through Steam,
//! Nexus through its API with the user's own key or manual download
//! for free accounts). No mod content is redistributed by OmniPlay.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ModSource {
    SteamWorkshop,
    Nexus,
    Manual,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModEntry {
    pub id: String,
    pub game_id: String,
    pub name: String,
    pub source: ModSource,
    pub enabled: bool,
    /// Files the mod provides, relative to the game folder.
    pub files: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModConflict {
    pub file: String,
    /// Mod ids providing this file, in load order; the last wins.
    pub providers: Vec<String>,
    pub winner: String,
}

/// Conflicts among enabled mods, following load order (later wins,
/// the convention most mod managers use).
pub fn conflicts(load_order: &[ModEntry]) -> Vec<ModConflict> {
    let mut by_file: Vec<(String, Vec<String>)> = Vec::new();
    for entry in load_order.iter().filter(|m| m.enabled) {
        for file in &entry.files {
            match by_file.iter_mut().find(|(f, _)| f == file) {
                Some((_, providers)) => providers.push(entry.id.clone()),
                None => by_file.push((file.clone(), vec![entry.id.clone()])),
            }
        }
    }
    by_file
        .into_iter()
        .filter(|(_, providers)| providers.len() > 1)
        .map(|(file, providers)| ModConflict {
            winner: providers.last().unwrap().clone(),
            file,
            providers,
        })
        .collect()
}

/// Move a mod in the load order; returns false if id is unknown.
pub fn move_mod(load_order: &mut Vec<ModEntry>, id: &str, new_index: usize) -> bool {
    let Some(pos) = load_order.iter().position(|m| m.id == id) else {
        return false;
    };
    let entry = load_order.remove(pos);
    let target = new_index.min(load_order.len());
    load_order.insert(target, entry);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, files: &[&str]) -> ModEntry {
        ModEntry {
            id: id.into(),
            game_id: "steam:1".into(),
            name: id.into(),
            source: ModSource::Nexus,
            enabled: true,
            files: files.iter().map(|f| f.to_string()).collect(),
        }
    }

    #[test]
    fn conflict_winner_is_last_in_load_order() {
        let mut order = vec![
            entry("a", &["textures/sky.dds", "a.esp"]),
            entry("b", &["textures/sky.dds"]),
        ];
        let found = conflicts(&order);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].winner, "b");
        assert!(move_mod(&mut order, "b", 0));
        assert_eq!(conflicts(&order)[0].winner, "a");
        order[0].enabled = false;
        assert!(conflicts(&order).is_empty());
    }
}
