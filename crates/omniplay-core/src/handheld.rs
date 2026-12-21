//! Handheld awareness: battery, thermals, per-game performance
//! profiles and travel mode (ROG Xbox Ally X / Steam Deck class).
//!
//! Sensors are read by the shell per platform; this module turns
//! readings into decisions: warn before thermal throttling, pick a
//! TDP/FPS profile per game, stretch battery in travel mode.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HandheldReadings {
    pub battery_percent: u8,
    pub charging: bool,
    pub cpu_temp_c: f32,
    pub gpu_temp_c: f32,
    /// Estimated minutes left at current draw, when known.
    pub minutes_left: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PerfProfile {
    /// Lowest TDP, fps cap, for light games and long trips.
    Eco,
    Balanced,
    /// Plugged-in performance.
    Turbo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PerfSettings {
    pub profile: PerfProfile,
    pub fps_cap: u32,
    /// Suggested TDP ceiling in watts, when the platform allows it.
    pub tdp_watts: Option<u32>,
}

pub fn recommend_perf(
    readings: &HandheldReadings,
    travel_mode: bool,
    game_is_heavy: bool,
) -> PerfSettings {
    if travel_mode || (!readings.charging && readings.battery_percent <= 30) {
        return PerfSettings {
            profile: PerfProfile::Eco,
            fps_cap: 30,
            tdp_watts: Some(10),
        };
    }
    if readings.charging && game_is_heavy && readings.cpu_temp_c < 85.0 {
        return PerfSettings {
            profile: PerfProfile::Turbo,
            fps_cap: 120,
            tdp_watts: Some(30),
        };
    }
    PerfSettings {
        profile: PerfProfile::Balanced,
        fps_cap: 60,
        tdp_watts: Some(17),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThermalState {
    Ok,
    /// Approaching throttling: suggest Eco or more fan.
    Warm,
    /// Throttling likely: warn now.
    Hot,
}

pub fn thermal_state(readings: &HandheldReadings) -> ThermalState {
    let hottest = readings.cpu_temp_c.max(readings.gpu_temp_c);
    if hottest >= 95.0 {
        ThermalState::Hot
    } else if hottest >= 85.0 {
        ThermalState::Warm
    } else {
        ThermalState::Ok
    }
}

/// Travel mode checklist: what to prepare before a trip (offline
/// games verified, updates done, saves synced, eco profile on).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TravelCheck {
    pub offline_games_ready: usize,
    pub pending_updates: usize,
    pub saves_synced: bool,
    pub battery_percent: u8,
}

impl TravelCheck {
    pub fn ready(&self) -> bool {
        self.offline_games_ready > 0
            && self.pending_updates == 0
            && self.saves_synced
            && self.battery_percent >= 80
    }

    pub fn warnings(&self) -> Vec<String> {
        let mut warnings = Vec::new();
        if self.offline_games_ready == 0 {
            warnings.push("no offline-ready game installed".to_string());
        }
        if self.pending_updates > 0 {
            warnings.push(format!("{} update(s) pending", self.pending_updates));
        }
        if !self.saves_synced {
            warnings.push("saves not synced yet".to_string());
        }
        if self.battery_percent < 80 {
            warnings.push("battery below 80%".to_string());
        }
        warnings
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn readings(battery: u8, charging: bool, temp: f32) -> HandheldReadings {
        HandheldReadings {
            battery_percent: battery,
            charging,
            cpu_temp_c: temp,
            gpu_temp_c: temp - 5.0,
            minutes_left: None,
        }
    }

    #[test]
    fn perf_profiles_follow_context() {
        assert_eq!(
            recommend_perf(&readings(20, false, 70.0), false, true).profile,
            PerfProfile::Eco
        );
        assert_eq!(
            recommend_perf(&readings(90, true, 70.0), false, true).profile,
            PerfProfile::Turbo
        );
        assert_eq!(
            recommend_perf(&readings(90, true, 70.0), true, true).profile,
            PerfProfile::Eco
        );
        assert_eq!(thermal_state(&readings(90, true, 97.0)), ThermalState::Hot);
    }

    #[test]
    fn travel_checklist() {
        let check = TravelCheck {
            offline_games_ready: 3,
            pending_updates: 1,
            saves_synced: true,
            battery_percent: 95,
        };
        assert!(!check.ready());
        assert_eq!(check.warnings().len(), 1);
    }
}
