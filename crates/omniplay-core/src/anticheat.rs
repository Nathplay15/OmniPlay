//! Anti-cheat Linux compatibility, shown before launch.
//!
//! Some anti-cheat systems block Linux/Proton entirely, others work
//! when the developer enabled them. OmniPlay surfaces that status
//! (data modelled on the community AreWeAntiCheatYet list) instead
//! of letting the user discover a ban screen. OmniPlay never tries
//! to circumvent anti-cheat.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AntiCheatStatus {
    /// Works on Linux/Proton (developer enabled it).
    Supported,
    /// Anti-cheat present but Linux support not enabled.
    Blocked,
    /// No anti-cheat, or single-player.
    None,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AntiCheatInfo {
    pub game_id: String,
    pub system: String,
    pub status: AntiCheatStatus,
}

impl AntiCheatInfo {
    /// Warning to show before launching on Linux, if any.
    pub fn linux_warning(&self) -> Option<String> {
        match self.status {
            AntiCheatStatus::Blocked => Some(format!(
                "{} is not enabled for Linux: this game will not run under Proton. \
                 Play it on Windows instead of risking the account.",
                self.system
            )),
            AntiCheatStatus::Unknown => Some(format!(
                "{} Linux support is unknown: check before playing online.",
                self.system
            )),
            AntiCheatStatus::Supported | AntiCheatStatus::None => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocked_anticheat_warns() {
        let info = AntiCheatInfo {
            game_id: "steam:1".into(),
            system: "Easy Anti-Cheat".into(),
            status: AntiCheatStatus::Blocked,
        };
        assert!(info.linux_warning().unwrap().contains("will not run"));
        let ok = AntiCheatInfo {
            status: AntiCheatStatus::Supported,
            ..info
        };
        assert!(ok.linux_warning().is_none());
    }
}
