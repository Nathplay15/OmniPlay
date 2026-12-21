//! Community fixes per game: FPS unlocks, ultrawide patches,
//! widescreen/FOV fixes, known Proton tweaks.
//!
//! A fix is a described, reversible change with a source the user
//! can inspect. OmniPlay applies only fixes it can undo, backs up
//! every file it touches, and never downloads executables silently:
//! binary patches are linked, not bundled.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FixKind {
    FpsUnlock,
    Ultrawide,
    Fov,
    ProtonTweak,
    ConfigEdit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommunityFix {
    pub game_id: String,
    pub title: String,
    pub kind: FixKind,
    /// Where the fix comes from (PCGamingWiki, GitHub, ...).
    pub source_url: String,
    /// Launch-option string to add, when the fix is one.
    pub launch_options: Option<String>,
    /// Config file edits: (relative path, key, value).
    pub config_edits: Vec<(String, String, String)>,
    pub reversible: bool,
}

impl CommunityFix {
    /// Fixes OmniPlay may apply itself: reversible, no binary patch.
    pub fn auto_applicable(&self) -> bool {
        self.reversible && (self.launch_options.is_some() || !self.config_edits.is_empty())
    }
}

/// Merge fix launch options into the user's existing ones without
/// duplicating flags.
pub fn merge_launch_options(existing: &str, fix_options: &str) -> String {
    let mut parts: Vec<&str> = existing.split_whitespace().collect();
    for flag in fix_options.split_whitespace() {
        if !parts.contains(&flag) {
            parts.push(flag);
        }
    }
    parts.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_reversible_fixes_auto_apply() {
        let tweak = CommunityFix {
            game_id: "steam:1".into(),
            title: "Skip launcher".into(),
            kind: FixKind::ProtonTweak,
            source_url: "https://www.pcgamingwiki.com".into(),
            launch_options: Some("-nolauncher".into()),
            config_edits: vec![],
            reversible: true,
        };
        assert!(tweak.auto_applicable());
        let binary_patch = CommunityFix {
            launch_options: None,
            reversible: false,
            ..tweak
        };
        assert!(!binary_patch.auto_applicable());
    }

    #[test]
    fn launch_options_merge_without_duplicates() {
        assert_eq!(
            merge_launch_options("-windowed", "-nolauncher -windowed"),
            "-windowed -nolauncher"
        );
    }
}
