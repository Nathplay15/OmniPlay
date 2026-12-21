//! Gaming journal: sessions, notes and milestones over time.
//!
//! A private, local diary built from play sessions the shell
//! records plus the user's own notes ("beat the boss", screenshots
//! attached). Exportable as Markdown; nothing leaves the machine.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub game_id: String,
    pub game_title: String,
    pub at_unix: i64,
    pub minutes_played: u32,
    pub note: Option<String>,
    pub milestone: bool,
}

/// Total minutes and session count for one game.
pub fn game_totals(entries: &[JournalEntry], game_id: &str) -> (u64, usize) {
    let mine: Vec<&JournalEntry> = entries.iter().filter(|e| e.game_id == game_id).collect();
    (
        mine.iter().map(|e| u64::from(e.minutes_played)).sum(),
        mine.len(),
    )
}

/// Longest daily streak (consecutive UTC days with any session).
pub fn longest_streak_days(entries: &[JournalEntry]) -> u32 {
    let mut days: Vec<i64> = entries.iter().map(|e| e.at_unix / 86_400).collect();
    days.sort_unstable();
    days.dedup();
    let mut best = 0;
    let mut current = 0;
    let mut previous: Option<i64> = None;
    for day in days {
        current = match previous {
            Some(prev) if day == prev + 1 => current + 1,
            _ => 1,
        };
        best = best.max(current);
        previous = Some(day);
    }
    best
}

/// Markdown export of the whole journal, newest first.
pub fn export_markdown(entries: &[JournalEntry]) -> String {
    let mut sorted: Vec<&JournalEntry> = entries.iter().collect();
    sorted.sort_by_key(|e| std::cmp::Reverse(e.at_unix));
    let mut out = String::from("# Gaming journal\n\n");
    for entry in sorted {
        let star = if entry.milestone { " ⭐" } else { "" };
        out.push_str(&format!(
            "- **{}**{star} — {} min",
            entry.game_title, entry.minutes_played
        ));
        if let Some(note) = &entry.note {
            out.push_str(&format!(" — {note}"));
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(day: i64, minutes: u32) -> JournalEntry {
        JournalEntry {
            game_id: "steam:1".into(),
            game_title: "Hades".into(),
            at_unix: day * 86_400 + 3600,
            minutes_played: minutes,
            note: None,
            milestone: false,
        }
    }

    #[test]
    fn totals_streak_and_export() {
        let entries = vec![entry(1, 30), entry(2, 45), entry(3, 15), entry(5, 60)];
        assert_eq!(game_totals(&entries, "steam:1"), (150, 4));
        assert_eq!(longest_streak_days(&entries), 3);
        let md = export_markdown(&entries);
        assert!(md.contains("**Hades** — 60 min"));
    }
}
