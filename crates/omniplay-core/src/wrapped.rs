//! Community translations and the annual "Wrapped" recap.
//!
//! Translations are data files keyed by string id, contributed by
//! the community and validated for coverage: a locale ships when it
//! covers the core strings, missing ones fall back to English.
//! Wrapped turns a year of journal entries into a shareable recap.

use crate::journal::JournalEntry;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranslationPack {
    pub locale: String,
    pub author: String,
    pub strings: HashMap<String, String>,
}

impl TranslationPack {
    /// Coverage of the required string ids, 0..100 percent.
    pub fn coverage_percent(&self, required: &[&str]) -> u32 {
        if required.is_empty() {
            return 100;
        }
        let present = required
            .iter()
            .filter(|id| self.strings.get(**id).is_some_and(|s| !s.is_empty()))
            .count();
        (present * 100 / required.len()) as u32
    }

    pub fn translate<'a>(&'a self, id: &'a str, fallback: &'a str) -> &'a str {
        self.strings.get(id).map(String::as_str).unwrap_or(fallback)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wrapped {
    pub year: i64,
    pub total_minutes: u64,
    pub sessions: usize,
    pub distinct_games: usize,
    pub top_game: Option<(String, u64)>,
    pub longest_streak_days: u32,
    pub milestones: usize,
}

pub fn wrapped(entries: &[JournalEntry], year_start_unix: i64, year_end_unix: i64) -> Wrapped {
    let mine: Vec<&JournalEntry> = entries
        .iter()
        .filter(|e| e.at_unix >= year_start_unix && e.at_unix < year_end_unix)
        .collect();
    let mut per_game: HashMap<&str, u64> = HashMap::new();
    for entry in &mine {
        *per_game.entry(&entry.game_title).or_insert(0) += u64::from(entry.minutes_played);
    }
    let top_game = per_game
        .iter()
        .max_by_key(|(_, minutes)| *minutes)
        .map(|(title, minutes)| (title.to_string(), *minutes));
    let year_entries: Vec<JournalEntry> = mine.iter().map(|e| (*e).clone()).collect();
    Wrapped {
        year: year_start_unix,
        total_minutes: mine.iter().map(|e| u64::from(e.minutes_played)).sum(),
        sessions: mine.len(),
        distinct_games: per_game.len(),
        top_game,
        longest_streak_days: crate::journal::longest_streak_days(&year_entries),
        milestones: mine.iter().filter(|e| e.milestone).count(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translation_coverage_and_fallback() {
        let pack = TranslationPack {
            locale: "fr".into(),
            author: "community".into(),
            strings: HashMap::from([("play".to_string(), "Jouer".to_string())]),
        };
        assert_eq!(pack.coverage_percent(&["play", "settings"]), 50);
        assert_eq!(pack.translate("play", "Play"), "Jouer");
        assert_eq!(pack.translate("settings", "Settings"), "Settings");
    }

    #[test]
    fn wrapped_recap() {
        let entry = |title: &str, day: i64, minutes: u32| JournalEntry {
            game_id: title.into(),
            game_title: title.into(),
            at_unix: day * 86_400,
            minutes_played: minutes,
            note: None,
            milestone: day == 2,
        };
        let entries = vec![
            entry("Hades", 1, 120),
            entry("Hades", 2, 180),
            entry("Celeste", 2, 60),
            entry("Old", -10, 999),
        ];
        let recap = wrapped(&entries, 0, 365 * 86_400);
        assert_eq!(recap.total_minutes, 360);
        assert_eq!(recap.distinct_games, 2);
        assert_eq!(recap.top_game, Some(("Hades".to_string(), 300)));
        assert_eq!(recap.milestones, 2);
    }
}
