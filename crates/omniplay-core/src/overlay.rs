//! Optional FPS/resource overlay, per game.
//!
//! OmniPlay does not draw its own overlay: on Linux it configures
//! MangoHud, on Windows the RTSS/PresentMon route, both run as
//! external tools. This module owns the per-game settings, generates
//! the MangoHud config, and summarizes session history (average and
//! 1%-low FPS) so a Proton or driver change shows its effect.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OverlayLevel {
    Off,
    /// FPS + frametime only.
    Simple,
    /// FPS, frametime, CPU/GPU load and temps, RAM/VRAM, battery.
    Detailed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OverlaySettings {
    pub game_id: String,
    pub level: OverlayLevel,
    pub show_battery: bool,
}

impl OverlaySettings {
    pub fn new(game_id: &str) -> Self {
        OverlaySettings {
            game_id: game_id.to_string(),
            level: OverlayLevel::Off,
            show_battery: true,
        }
    }

    /// MangoHud configuration for this game (Linux).
    pub fn mangohud_config(&self) -> String {
        match self.level {
            OverlayLevel::Off => "no_display\n".to_string(),
            OverlayLevel::Simple => "fps\nframetime=1\n".to_string(),
            OverlayLevel::Detailed => {
                let mut config = String::from(
                    "fps\nframetime=1\ncpu_stats\ncpu_temp\ngpu_stats\ngpu_temp\nram\nvram\n",
                );
                if self.show_battery {
                    config.push_str("battery\n");
                }
                config
            }
        }
    }
}

/// One recorded play session's frame times (milliseconds).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionPerf {
    pub game_id: String,
    pub started_unix: i64,
    pub frametimes_ms: Vec<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerfSummary {
    pub average_fps: f32,
    /// 1% low: average FPS of the slowest 1% of frames.
    pub one_percent_low_fps: f32,
    pub worst_frametime_ms: f32,
}

pub fn summarize(session: &SessionPerf) -> Option<PerfSummary> {
    if session.frametimes_ms.is_empty() {
        return None;
    }
    let mut sorted = session.frametimes_ms.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let total: f32 = sorted.iter().sum();
    let average_fps = 1000.0 / (total / sorted.len() as f32);
    let slow_count = (sorted.len() / 100).max(1);
    let slow_avg: f32 = sorted[sorted.len() - slow_count..].iter().sum::<f32>() / slow_count as f32;
    Some(PerfSummary {
        average_fps,
        one_percent_low_fps: 1000.0 / slow_avg,
        worst_frametime_ms: *sorted.last().unwrap(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mangohud_config_levels() {
        let mut settings = OverlaySettings::new("steam:1");
        assert_eq!(settings.mangohud_config(), "no_display\n");
        settings.level = OverlayLevel::Detailed;
        let config = settings.mangohud_config();
        assert!(config.contains("gpu_temp"));
        assert!(config.contains("battery"));
        settings.show_battery = false;
        assert!(!settings.mangohud_config().contains("battery"));
    }

    #[test]
    fn perf_summary_math() {
        let session = SessionPerf {
            game_id: "steam:1".into(),
            started_unix: 0,
            frametimes_ms: vec![10.0; 99].into_iter().chain([100.0]).collect(),
        };
        let summary = summarize(&session).unwrap();
        assert!((summary.average_fps - 91.7).abs() < 1.0);
        assert!((summary.one_percent_low_fps - 10.0).abs() < 0.1);
        assert_eq!(summary.worst_frametime_ms, 100.0);
    }
}
