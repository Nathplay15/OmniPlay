//! Per-game upscaling profiles chosen before launch:
//! - Linux: gamescope FSR upscaling, vkBasalt post-processing.
//! - OptiScaler: DLSS inputs rerouted to FSR/XeSS output.
//!   WARNING: OptiScaler injects into the game process; online
//!   anti-cheat may flag it. OmniPlay never enables it silently
//!   and the UI shows this warning before it can be turned on.
//! - Windows: Lossless Scaling detection (external app, user runs
//!   it; OmniPlay only reports whether it is installed).
//!
//! Pure tested logic: profile -> launch command fragments.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Upscaler {
    None,
    /// gamescope --fsr-upscaling (Linux).
    GamescopeFsr,
    /// vkBasalt CAS sharpening layer (Linux).
    VkBasalt,
    /// OptiScaler DLSS->FSR/XeSS. Anti-cheat warning applies.
    OptiScaler,
    /// Windows Lossless Scaling (external, detection only).
    LosslessScaling,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UpscaleProfile {
    pub upscaler: Upscaler,
    /// Render resolution the game runs at, e.g. (1920, 1080).
    pub render: (u32, u32),
    /// Output resolution shown on screen, e.g. (3840, 2160).
    pub output: (u32, u32),
    /// 0 = performance .. 4 = ultra quality (FSR-style steps).
    pub quality: u8,
    /// User explicitly accepted the OptiScaler anti-cheat warning.
    pub optiscaler_acknowledged: bool,
}

impl Default for UpscaleProfile {
    fn default() -> Self {
        UpscaleProfile {
            upscaler: Upscaler::None,
            render: (1920, 1080),
            output: (1920, 1080),
            quality: 2,
            optiscaler_acknowledged: false,
        }
    }
}

pub const OPTISCALER_WARNING: &str =
    "OptiScaler injects into the game to reroute DLSS to FSR/XeSS. \
     Online anti-cheat may flag or ban for injected code. Only use \
     it in single-player games, at your own risk.";

impl UpscaleProfile {
    pub fn validate(&self) -> Result<(), String> {
        if self.quality > 4 {
            return Err("quality must be between 0 and 4".into());
        }
        if self.render.0 == 0 || self.render.1 == 0 || self.output.0 == 0 || self.output.1 == 0 {
            return Err("resolutions must be non-zero".into());
        }
        if self.upscaler == Upscaler::OptiScaler && !self.optiscaler_acknowledged {
            return Err(OPTISCALER_WARNING.to_string());
        }
        Ok(())
    }

    /// Environment variables for the launch.
    pub fn env(&self) -> Vec<(String, String)> {
        match self.upscaler {
            Upscaler::VkBasalt => vec![("ENABLE_VKBASALT".into(), "1".into())],
            Upscaler::OptiScaler => vec![
                ("OMNIPLAY_OPTISCALER".into(), "1".into()),
                ("OMNIPLAY_UPSCALE_QUALITY".into(), self.quality.to_string()),
            ],
            _ => Vec::new(),
        }
    }

    /// Command prefix wrapping the game command (gamescope), or
    /// empty when the upscaler works in-process / externally.
    pub fn command_prefix(&self) -> Vec<String> {
        match self.upscaler {
            Upscaler::GamescopeFsr => vec![
                "gamescope".into(),
                "-w".into(),
                self.render.0.to_string(),
                "-h".into(),
                self.render.1.to_string(),
                "-W".into(),
                self.output.0.to_string(),
                "-H".into(),
                self.output.1.to_string(),
                "--fsr-upscaling".into(),
                "--".into(),
            ],
            _ => Vec::new(),
        }
    }

    /// FSR sharpness from quality step: higher quality, less
    /// sharpening. gamescope takes 0 (max) .. 20 (min).
    pub fn fsr_sharpness(&self) -> u8 {
        20 - self.quality.min(4) * 4
    }
}

/// Detect Lossless Scaling on Windows (Steam app 993090 folder or
/// the standalone install). Detection only: the user starts it.
pub fn detect_lossless_scaling(steam_roots: &[PathBuf]) -> Option<PathBuf> {
    for root in steam_roots {
        let candidate = root.join("steamapps/common/Lossless Scaling/LosslessScaling.exe");
        if candidate.exists() {
            return Some(candidate);
        }
    }
    let standalone = PathBuf::from(r"C:\Program Files\Lossless Scaling\LosslessScaling.exe");
    standalone.exists().then_some(standalone)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gamescope_prefix() {
        let profile = UpscaleProfile {
            upscaler: Upscaler::GamescopeFsr,
            render: (1280, 720),
            output: (1920, 1080),
            ..Default::default()
        };
        let prefix = profile.command_prefix();
        assert_eq!(prefix[0], "gamescope");
        assert!(prefix.iter().any(|a| a == "--fsr-upscaling"));
        assert!(prefix.iter().any(|a| a == "1280"));
    }

    #[test]
    fn optiscaler_needs_acknowledgement() {
        let mut profile = UpscaleProfile {
            upscaler: Upscaler::OptiScaler,
            ..Default::default()
        };
        assert!(profile.validate().is_err());
        profile.optiscaler_acknowledged = true;
        assert!(profile.validate().is_ok());
        assert!(profile
            .env()
            .iter()
            .any(|(k, _)| k == "OMNIPLAY_OPTISCALER"));
    }

    #[test]
    fn vkbasalt_env_and_sharpness() {
        let profile = UpscaleProfile {
            upscaler: Upscaler::VkBasalt,
            quality: 4,
            ..Default::default()
        };
        assert_eq!(profile.env()[0].0, "ENABLE_VKBASALT");
        assert_eq!(profile.fsr_sharpness(), 4);
    }
}
