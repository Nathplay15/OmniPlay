//! Smart disk cleanup: find what can go, never delete silently.
//!
//! Candidates are ranked by size and staleness; shader caches and
//! old Proton prefixes are safe, uninstalling a game is always an
//! explicit user choice. Saves are never cleanup candidates.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CleanupKind {
    ShaderCache,
    OldProtonPrefix,
    StaleDownload,
    /// A game not played in a long time: suggestion only.
    UnplayedGame,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanupCandidate {
    pub label: String,
    pub kind: CleanupKind,
    pub size_bytes: u64,
    pub last_used_unix: i64,
}

impl CleanupCandidate {
    /// Safe to remove without asking twice (regenerable data).
    pub fn is_safe(&self) -> bool {
        matches!(
            self.kind,
            CleanupKind::ShaderCache | CleanupKind::StaleDownload
        )
    }
}

/// Ranked suggestions: safe wins first, then biggest stale items.
/// Games unplayed for under 90 days are not suggested at all.
pub fn suggestions(candidates: &[CleanupCandidate], now_unix: i64) -> Vec<CleanupCandidate> {
    let ninety_days = 90 * 24 * 3600;
    let mut list: Vec<CleanupCandidate> = candidates
        .iter()
        .filter(|c| {
            c.kind != CleanupKind::UnplayedGame || now_unix - c.last_used_unix > ninety_days
        })
        .cloned()
        .collect();
    list.sort_by_key(|c| {
        (
            std::cmp::Reverse(c.is_safe()),
            std::cmp::Reverse(c.size_bytes),
        )
    });
    list
}

pub fn reclaimable_bytes(candidates: &[CleanupCandidate]) -> u64 {
    candidates.iter().map(|c| c.size_bytes).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_first_and_recent_games_kept() {
        let now = 200 * 24 * 3600;
        let candidates = vec![
            CleanupCandidate {
                label: "Big game".into(),
                kind: CleanupKind::UnplayedGame,
                size_bytes: 100,
                last_used_unix: 0,
            },
            CleanupCandidate {
                label: "Recent game".into(),
                kind: CleanupKind::UnplayedGame,
                size_bytes: 100,
                last_used_unix: now - 1000,
            },
            CleanupCandidate {
                label: "Shader cache".into(),
                kind: CleanupKind::ShaderCache,
                size_bytes: 10,
                last_used_unix: 0,
            },
        ];
        let list = suggestions(&candidates, now);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].label, "Shader cache");
        assert_eq!(reclaimable_bytes(&list), 110);
    }
}
