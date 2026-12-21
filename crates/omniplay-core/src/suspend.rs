//! Console-style instant resume (suspend/resume), honest per platform.
//!
//! A true console suspend (freeze the game in RAM, resume in
//! seconds) is an OS feature. OmniPlay models what each platform
//! can really do and never promises more: SteamOS-style suspend on
//! Linux handhelds, process freeze where the OS allows it, and
//! "save state reminder + relaunch" elsewhere.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Platform {
    LinuxHandheld,
    LinuxDesktop,
    Windows,
    MacOs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SuspendSupport {
    /// OS suspend keeps the game in RAM (Steam Deck style).
    SystemSuspend,
    /// Freeze the process group; resume continues where it stopped.
    ProcessFreeze,
    /// No real suspend: relaunch + save reminder only.
    RelaunchOnly,
}

pub fn support_for(platform: Platform) -> SuspendSupport {
    match platform {
        Platform::LinuxHandheld => SuspendSupport::SystemSuspend,
        Platform::LinuxDesktop => SuspendSupport::ProcessFreeze,
        // Windows Modern Standby cannot freeze a running game
        // reliably; macOS App Nap is not a game suspend either.
        Platform::Windows | Platform::MacOs => SuspendSupport::RelaunchOnly,
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SuspendedGame {
    pub game_id: String,
    pub suspended_unix: i64,
    pub support: SuspendSupport,
    /// Battery at suspend time, to warn about long sleeps.
    pub battery_percent: Option<u8>,
}

impl SuspendedGame {
    /// Warn when a RAM suspend has drained (or will drain) the
    /// battery: roughly 1-2% per hour asleep on a handheld.
    pub fn battery_warning(&self, now_unix: i64) -> Option<String> {
        if self.support != SuspendSupport::SystemSuspend {
            return None;
        }
        let battery = self.battery_percent?;
        let hours = (now_unix - self.suspended_unix).max(0) / 3600;
        let projected = i64::from(battery) - hours * 2;
        if projected < 10 {
            Some(format!(
                "suspended for {hours} h: battery may be near empty on resume"
            ))
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn honest_platform_support() {
        assert_eq!(
            support_for(Platform::LinuxHandheld),
            SuspendSupport::SystemSuspend
        );
        assert_eq!(support_for(Platform::Windows), SuspendSupport::RelaunchOnly);
    }

    #[test]
    fn battery_drain_warning() {
        let game = SuspendedGame {
            game_id: "steam:1".into(),
            suspended_unix: 0,
            support: SuspendSupport::SystemSuspend,
            battery_percent: Some(30),
        };
        assert!(game.battery_warning(3600).is_none());
        assert!(game.battery_warning(20 * 3600).is_some());
    }
}
