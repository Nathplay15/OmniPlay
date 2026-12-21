//! Playtime and achievements merged across stores.
//!
//! The same game owned on Steam and GOG is one entry here: playtime
//! sums, achievements union (unlocked anywhere counts), and the
//! per-store breakdown stays available for honesty.

use crate::model::Store;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Achievement {
    pub id: String,
    pub title: String,
    pub unlocked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoreStats {
    pub store: Store,
    pub title: String,
    pub playtime_minutes: u64,
    pub achievements: Vec<Achievement>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergedStats {
    pub title: String,
    pub total_playtime_minutes: u64,
    pub achievements_unlocked: usize,
    pub achievements_total: usize,
    pub per_store: Vec<StoreStats>,
}

/// Title key for cross-store matching: lowercase alphanumerics only,
/// edition suffixes dropped ("Game: Definitive Edition" == "Game").
pub fn title_key(title: &str) -> String {
    let lower = title.to_lowercase();
    let base = lower
        .split(':')
        .next()
        .unwrap_or(&lower)
        .replace(" definitive edition", "")
        .replace(" game of the year edition", "")
        .replace(" goty", "")
        .replace(" remastered", "");
    base.chars().filter(|c| c.is_alphanumeric()).collect()
}

pub fn merge_stats(entries: Vec<StoreStats>) -> Vec<MergedStats> {
    let mut groups: HashMap<String, Vec<StoreStats>> = HashMap::new();
    for entry in entries {
        groups
            .entry(title_key(&entry.title))
            .or_default()
            .push(entry);
    }
    let mut merged: Vec<MergedStats> = groups
        .into_values()
        .map(|per_store| {
            let mut achievements: HashMap<String, bool> = HashMap::new();
            for entry in &per_store {
                for ach in &entry.achievements {
                    let slot = achievements.entry(ach.id.clone()).or_insert(false);
                    *slot = *slot || ach.unlocked;
                }
            }
            MergedStats {
                title: per_store[0].title.clone(),
                total_playtime_minutes: per_store.iter().map(|e| e.playtime_minutes).sum(),
                achievements_unlocked: achievements.values().filter(|u| **u).count(),
                achievements_total: achievements.len(),
                per_store,
            }
        })
        .collect();
    merged.sort_by_key(|m| std::cmp::Reverse(m.total_playtime_minutes));
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_game_two_stores_merges() {
        let merged = merge_stats(vec![
            StoreStats {
                store: Store::Steam,
                title: "Hades".into(),
                playtime_minutes: 600,
                achievements: vec![
                    Achievement {
                        id: "a".into(),
                        title: "A".into(),
                        unlocked: true,
                    },
                    Achievement {
                        id: "b".into(),
                        title: "B".into(),
                        unlocked: false,
                    },
                ],
            },
            StoreStats {
                store: Store::Gog,
                title: "Hades".into(),
                playtime_minutes: 120,
                achievements: vec![Achievement {
                    id: "b".into(),
                    title: "B".into(),
                    unlocked: true,
                }],
            },
        ]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].total_playtime_minutes, 720);
        assert_eq!(merged[0].achievements_unlocked, 2);
        assert_eq!(merged[0].achievements_total, 2);
    }

    #[test]
    fn edition_suffixes_match() {
        assert_eq!(title_key("Game: Definitive Edition"), title_key("Game"));
    }
}
