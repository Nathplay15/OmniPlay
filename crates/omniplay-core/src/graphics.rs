//! Recommended graphics settings per game and per machine.
//!
//! A transparent heuristic, not magic: machine class + display +
//! game weight in, preset + resolution scale + frame cap out. The
//! user can always override; OmniPlay only writes settings for games
//! whose config format it knows (roadmap), otherwise it shows the
//! recommendation to apply by hand.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MachineClass {
    /// ROG Xbox Ally X / Steam Deck class handheld.
    Handheld,
    Laptop,
    Desktop,
    HighEndDesktop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Machine {
    pub class: MachineClass,
    pub vram_gb: u32,
    pub display_width: u32,
    pub display_height: u32,
    pub refresh_hz: u32,
    /// On battery right now (handheld/laptop): favour efficiency.
    pub on_battery: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameWeight {
    Light2d,
    Indie3d,
    AaaOlder,
    AaaRecent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Preset {
    Low,
    Medium,
    High,
    Ultra,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphicsAdvice {
    pub preset: Preset,
    /// Render resolution as a percentage of the display.
    pub resolution_scale_percent: u32,
    pub fps_cap: u32,
    /// Suggest FSR/DLSS/XeSS quality mode when the game offers it.
    pub suggest_upscaling: bool,
    pub notes: Vec<String>,
}

pub fn recommend(machine: &Machine, weight: GameWeight) -> GraphicsAdvice {
    let mut notes = Vec::new();
    let (mut preset, mut scale) = match (machine.class, weight) {
        (_, GameWeight::Light2d) => (Preset::High, 100),
        (MachineClass::Handheld, GameWeight::Indie3d) => (Preset::Medium, 100),
        (MachineClass::Handheld, GameWeight::AaaOlder) => (Preset::Medium, 85),
        (MachineClass::Handheld, GameWeight::AaaRecent) => (Preset::Low, 67),
        (MachineClass::Laptop, GameWeight::AaaRecent) => (Preset::Medium, 85),
        (MachineClass::Desktop, GameWeight::AaaRecent) => (Preset::High, 100),
        (MachineClass::HighEndDesktop, _) => (Preset::Ultra, 100),
        _ => (Preset::High, 100),
    };
    if machine.vram_gb <= 6 && matches!(weight, GameWeight::AaaOlder | GameWeight::AaaRecent) {
        notes.push("6 GB VRAM or less: medium textures avoid stutter".to_string());
        if preset == Preset::Ultra {
            preset = Preset::High;
        }
    }
    let mut fps_cap = machine.refresh_hz.min(120);
    if machine.on_battery {
        fps_cap = fps_cap.min(60);
        if scale > 85 {
            scale = 85;
        }
        notes.push("on battery: 60 fps cap and lower render scale save power".to_string());
    }
    let suggest_upscaling = scale < 100;
    if suggest_upscaling {
        notes.push("enable FSR/DLSS/XeSS Quality if the game offers it".to_string());
    }
    GraphicsAdvice {
        preset,
        resolution_scale_percent: scale,
        fps_cap,
        suggest_upscaling,
        notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handheld_recent_aaa_is_conservative() {
        let ally = Machine {
            class: MachineClass::Handheld,
            vram_gb: 8,
            display_width: 1920,
            display_height: 1080,
            refresh_hz: 120,
            on_battery: true,
        };
        let advice = recommend(&ally, GameWeight::AaaRecent);
        assert_eq!(advice.preset, Preset::Low);
        assert_eq!(advice.fps_cap, 60);
        assert!(advice.suggest_upscaling);
    }

    #[test]
    fn desktop_light_game_is_full_quality() {
        let pc = Machine {
            class: MachineClass::Desktop,
            vram_gb: 12,
            display_width: 2560,
            display_height: 1440,
            refresh_hz: 165,
            on_battery: false,
        };
        let advice = recommend(&pc, GameWeight::Light2d);
        assert_eq!(advice.preset, Preset::High);
        assert_eq!(advice.resolution_scale_percent, 100);
        assert_eq!(advice.fps_cap, 120);
    }
}
