//! Persisted rate limiting for admin PIN checks.
//!
//! The failed-attempt counter and lockout deadline live in
//! `pin_guard.json` next to `profiles.json`, so restarting OmniPlay
//! does not reset the backoff. After [`FREE_ATTEMPTS`] consecutive
//! failures the PIN is locked for 30 seconds, and every further
//! failure doubles the lockout, up to 15 minutes. A correct PIN
//! clears the state.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Consecutive failures allowed before the first lockout.
pub const FREE_ATTEMPTS: u32 = 5;
/// First lockout duration, in seconds.
pub const BASE_LOCKOUT_SECS: u64 = 30;
/// Longest lockout duration, in seconds.
pub const MAX_LOCKOUT_SECS: u64 = 15 * 60;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PinGuardState {
    /// Consecutive failed attempts since the last success or lockout.
    pub failed: u32,
    /// Number of lockouts since the last successful check.
    pub lockouts: u32,
    /// Unix time (seconds) until which checks are refused.
    pub locked_until: u64,
}

impl PinGuardState {
    /// Seconds still to wait at `now`, or 0 when checks are allowed.
    ///
    /// A deadline further away than [`MAX_LOCKOUT_SECS`] can only come
    /// from a clock that moved backwards or a tampered file; it is
    /// capped so the admin is never locked out indefinitely.
    pub fn remaining_lock(&self, now: u64) -> u64 {
        self.locked_until.saturating_sub(now).min(MAX_LOCKOUT_SECS)
    }

    /// Record a failed attempt at `now`. Returns the lockout in
    /// seconds if this failure triggered one.
    pub fn record_failure(&mut self, now: u64) -> Option<u64> {
        self.failed = self.failed.saturating_add(1);
        if self.failed < FREE_ATTEMPTS {
            return None;
        }
        self.failed = 0;
        self.lockouts = self.lockouts.saturating_add(1);
        let shift = (self.lockouts - 1).min(16);
        let secs = BASE_LOCKOUT_SECS
            .saturating_mul(1u64 << shift)
            .min(MAX_LOCKOUT_SECS);
        self.locked_until = now.saturating_add(secs);
        Some(secs)
    }
}

/// Path of the persisted guard state.
pub fn state_path() -> PathBuf {
    crate::config_dir().join("pin_guard.json")
}

pub fn load(path: &Path) -> PinGuardState {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        // A missing file is a fresh state. A corrupt file cannot be
        // distinguished from tampering, so start it at the lockout
        // threshold's last free attempt rather than fully clean.
        .unwrap_or_else(|| {
            if path.exists() {
                PinGuardState {
                    failed: FREE_ATTEMPTS - 1,
                    ..Default::default()
                }
            } else {
                PinGuardState::default()
            }
        })
}

pub fn save(path: &Path, state: &PinGuardState) -> std::io::Result<()> {
    if *state == PinGuardState::default() {
        return match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let payload = serde_json::to_string(state).map_err(std::io::Error::other)?;
    let tmp = path.with_extension("json.tmp");
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&tmp)?;
        file.write_all(payload.as_bytes())?;
    }
    #[cfg(not(unix))]
    {
        std::fs::write(&tmp, payload)?;
    }
    std::fs::rename(&tmp, path)
}

/// Current Unix time in seconds.
pub fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locks_after_free_attempts_and_backs_off() {
        let mut s = PinGuardState::default();
        for _ in 0..FREE_ATTEMPTS - 1 {
            assert_eq!(s.record_failure(1000), None);
        }
        assert_eq!(s.record_failure(1000), Some(30));
        assert_eq!(s.remaining_lock(1010), 20);
        assert_eq!(s.remaining_lock(1030), 0);
        // Next failure after the lockout expired doubles the wait.
        for _ in 0..FREE_ATTEMPTS - 1 {
            assert_eq!(s.record_failure(1031), None);
        }
        assert_eq!(s.record_failure(1031), Some(60));
        for expected in [120, 240, 480, 900, 900] {
            for _ in 0..FREE_ATTEMPTS - 1 {
                s.record_failure(2000);
            }
            assert_eq!(s.record_failure(2000), Some(expected));
        }
    }

    #[test]
    fn state_survives_reload() {
        let dir = std::env::temp_dir().join(format!("omniplay-pin-guard-{}", std::process::id()));
        let path = dir.join("pin_guard.json");
        let mut s = PinGuardState::default();
        for _ in 0..FREE_ATTEMPTS {
            s.record_failure(5000);
        }
        save(&path, &s).unwrap();
        let loaded = load(&path);
        assert_eq!(loaded, s);
        assert_eq!(loaded.remaining_lock(5010), 20);
        save(&path, &PinGuardState::default()).unwrap();
        assert!(!path.exists());
        assert_eq!(load(&path), PinGuardState::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn absurd_deadline_is_capped() {
        let s = PinGuardState {
            locked_until: u64::MAX,
            ..Default::default()
        };
        assert_eq!(s.remaining_lock(0), MAX_LOCKOUT_SECS);
    }
}
