//! Fullscreen game mode (notification silencing) and captures.
//!
//! Game mode is a policy the shell applies per platform (Windows
//! Focus Assist / Game Bar, Linux DND via the desktop, macOS Focus):
//! this module decides what is silenced and when. Captures and clips
//! from every store land in one gallery model, shareable as files.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameModePolicy {
    pub silence_notifications: bool,
    pub pause_background_downloads: bool,
    /// Keep system-critical alerts (battery critical) visible.
    pub allow_critical_alerts: bool,
}

impl Default for GameModePolicy {
    fn default() -> Self {
        GameModePolicy {
            silence_notifications: true,
            pause_background_downloads: true,
            allow_critical_alerts: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationKind {
    Normal,
    Critical,
}

pub fn should_show_notification(
    policy: &GameModePolicy,
    game_running_fullscreen: bool,
    kind: NotificationKind,
) -> bool {
    if !game_running_fullscreen || !policy.silence_notifications {
        return true;
    }
    kind == NotificationKind::Critical && policy.allow_critical_alerts
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CaptureKind {
    Screenshot,
    Clip,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capture {
    pub game_id: String,
    pub game_title: String,
    pub kind: CaptureKind,
    pub path: String,
    pub taken_unix: i64,
    pub favorite: bool,
}

/// Gallery grouped by game, newest first inside each group; groups
/// ordered by their newest capture.
pub fn gallery(captures: &[Capture]) -> Vec<(String, Vec<Capture>)> {
    let mut groups: Vec<(String, Vec<Capture>)> = Vec::new();
    let mut sorted: Vec<Capture> = captures.to_vec();
    sorted.sort_by_key(|c| std::cmp::Reverse(c.taken_unix));
    for capture in sorted {
        match groups
            .iter_mut()
            .find(|(title, _)| *title == capture.game_title)
        {
            Some((_, items)) => items.push(capture),
            None => groups.push((capture.game_title.clone(), vec![capture])),
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullscreen_silences_except_critical() {
        let policy = GameModePolicy::default();
        assert!(!should_show_notification(
            &policy,
            true,
            NotificationKind::Normal
        ));
        assert!(should_show_notification(
            &policy,
            true,
            NotificationKind::Critical
        ));
        assert!(should_show_notification(
            &policy,
            false,
            NotificationKind::Normal
        ));
    }

    #[test]
    fn gallery_groups_newest_first() {
        let captures = vec![
            Capture {
                game_id: "steam:1".into(),
                game_title: "Hades".into(),
                kind: CaptureKind::Screenshot,
                path: "a.png".into(),
                taken_unix: 100,
                favorite: false,
            },
            Capture {
                game_id: "steam:2".into(),
                game_title: "Celeste".into(),
                kind: CaptureKind::Clip,
                path: "b.mp4".into(),
                taken_unix: 300,
                favorite: true,
            },
            Capture {
                game_id: "steam:1".into(),
                game_title: "Hades".into(),
                kind: CaptureKind::Clip,
                path: "c.mp4".into(),
                taken_unix: 200,
                favorite: false,
            },
        ];
        let groups = gallery(&captures);
        assert_eq!(groups[0].0, "Celeste");
        assert_eq!(groups[1].1[0].path, "c.mp4");
    }
}
