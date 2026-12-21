//! Proton regression watch: remember which build worked per game,
//! warn when an update breaks it, roll back automatically.
//!
//! Evidence comes from session outcomes the shell records (clean
//! exit vs crash shortly after launch) and the overlay perf history.
//! OmniPlay never silently switches a working setup: a regression
//! needs repeated failures on the new build after success on the old.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionOutcome {
    pub game_id: String,
    pub proton_build: String,
    pub started_unix: i64,
    /// Seconds before exit; a crash in the first minute is a failure.
    pub ran_seconds: u64,
    pub clean_exit: bool,
}

impl SessionOutcome {
    pub fn is_failure(&self) -> bool {
        !self.clean_exit && self.ran_seconds < 60
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegressionVerdict {
    Ok,
    /// New build keeps failing where the old one worked: roll back.
    RollBack {
        from: String,
        to: String,
    },
}

/// Decide for one game from its session history (any order).
pub fn evaluate(history: &[SessionOutcome]) -> RegressionVerdict {
    let mut sorted: Vec<&SessionOutcome> = history.iter().collect();
    sorted.sort_by_key(|s| s.started_unix);
    let Some(latest) = sorted.last() else {
        return RegressionVerdict::Ok;
    };
    let current = &latest.proton_build;
    let current_sessions: Vec<&&SessionOutcome> = sorted
        .iter()
        .filter(|s| &s.proton_build == current)
        .collect();
    let current_failures = current_sessions.iter().filter(|s| s.is_failure()).count();
    let current_successes = current_sessions.len() - current_failures;
    if current_failures < 2 || current_successes > 0 {
        return RegressionVerdict::Ok;
    }
    // Find the most recent other build with a clean session.
    for session in sorted.iter().rev() {
        if &session.proton_build != current && !session.is_failure() {
            return RegressionVerdict::RollBack {
                from: current.clone(),
                to: session.proton_build.clone(),
            };
        }
    }
    RegressionVerdict::Ok
}

#[cfg(test)]
mod tests {
    use super::*;

    fn outcome(build: &str, at: i64, ran: u64, clean: bool) -> SessionOutcome {
        SessionOutcome {
            game_id: "steam:1".into(),
            proton_build: build.into(),
            started_unix: at,
            ran_seconds: ran,
            clean_exit: clean,
        }
    }

    #[test]
    fn regression_rolls_back() {
        let history = vec![
            outcome("GE-Proton9-20", 100, 3600, true),
            outcome("GE-Proton10-1", 200, 5, false),
            outcome("GE-Proton10-1", 300, 8, false),
        ];
        assert_eq!(
            evaluate(&history),
            RegressionVerdict::RollBack {
                from: "GE-Proton10-1".into(),
                to: "GE-Proton9-20".into()
            }
        );
    }

    #[test]
    fn one_crash_is_not_a_regression() {
        let history = vec![
            outcome("GE-Proton9-20", 100, 3600, true),
            outcome("GE-Proton10-1", 200, 5, false),
            outcome("GE-Proton10-1", 300, 3600, true),
        ];
        assert_eq!(evaluate(&history), RegressionVerdict::Ok);
    }
}
