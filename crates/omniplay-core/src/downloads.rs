//! Background downloads and updates queue.
//!
//! Pure scheduling logic: priorities, a bandwidth cap, pausing while
//! a game runs, and an optional night window. The actual transfer is
//! done by each store backend (Legendary/gogdl/Nile/Steam); OmniPlay
//! decides *when* and *how fast*, never reimplements store protocols.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Priority {
    Low,
    Normal,
    High,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadJob {
    pub game_id: String,
    pub title: String,
    pub total_bytes: u64,
    pub done_bytes: u64,
    pub priority: Priority,
    pub is_update: bool,
}

impl DownloadJob {
    pub fn progress_percent(&self) -> u32 {
        if self.total_bytes == 0 {
            return 100;
        }
        ((self.done_bytes.min(self.total_bytes) * 100) / self.total_bytes) as u32
    }
    pub fn is_done(&self) -> bool {
        self.done_bytes >= self.total_bytes
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadPolicy {
    /// 0 = unlimited.
    pub bandwidth_cap_mbps: u32,
    pub pause_while_playing: bool,
    /// Allowed window in local hours [start, end), wraps midnight.
    /// None = any time.
    pub window: Option<(u8, u8)>,
}

impl Default for DownloadPolicy {
    fn default() -> Self {
        DownloadPolicy {
            bandwidth_cap_mbps: 0,
            pause_while_playing: true,
            window: None,
        }
    }
}

pub fn in_window(window: Option<(u8, u8)>, hour: u8) -> bool {
    match window {
        None => true,
        Some((start, end)) if start <= end => hour >= start && hour < end,
        Some((start, end)) => hour >= start || hour < end,
    }
}

/// The next job to run, or None when policy says wait. Updates to
/// installed games outrank fresh installs at equal priority.
pub fn next_job<'a>(
    queue: &'a [DownloadJob],
    policy: &DownloadPolicy,
    game_running: bool,
    local_hour: u8,
) -> Option<&'a DownloadJob> {
    if game_running && policy.pause_while_playing {
        return None;
    }
    if !in_window(policy.window, local_hour) {
        return None;
    }
    queue
        .iter()
        .filter(|j| !j.is_done())
        .max_by_key(|j| (j.priority, j.is_update))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job(id: &str, priority: Priority, is_update: bool) -> DownloadJob {
        DownloadJob {
            game_id: id.into(),
            title: id.into(),
            total_bytes: 100,
            done_bytes: 0,
            priority,
            is_update,
        }
    }

    #[test]
    fn policy_gates_and_priority() {
        let queue = vec![
            job("a", Priority::Normal, false),
            job("b", Priority::Normal, true),
            job("c", Priority::High, false),
        ];
        let policy = DownloadPolicy::default();
        assert_eq!(next_job(&queue, &policy, false, 12).unwrap().game_id, "c");
        assert!(next_job(&queue, &policy, true, 12).is_none());
        let night = DownloadPolicy {
            window: Some((2, 7)),
            ..Default::default()
        };
        assert!(next_job(&queue, &night, false, 12).is_none());
        assert!(next_job(&queue, &night, false, 3).is_some());
        assert!(in_window(Some((22, 6)), 23));
        assert!(!in_window(Some((22, 6)), 12));
    }
}
