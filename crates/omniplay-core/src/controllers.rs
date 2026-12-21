//! Virtual controllers and per-game remapping.
//!
//! A mapping profile translates physical inputs to the virtual pad
//! the game sees, per game: swap A/B for Nintendo-style layouts,
//! put jump on a back button, invert an axis, add turbo. Applying
//! the mapping (Steam Input style, via evdev/uinput on Linux and
//! XInput hooks on Windows) is the shell's job; profiles and
//! translation logic live here.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Button {
    A,
    B,
    X,
    Y,
    Lb,
    Rb,
    Lt,
    Rt,
    Back1,
    Back2,
    DpadUp,
    DpadDown,
    DpadLeft,
    DpadRight,
    Start,
    Select,
    LeftStickClick,
    RightStickClick,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControllerProfile {
    pub game_id: String,
    pub name: String,
    /// Physical button -> virtual button. Unmapped = identity.
    pub remap: HashMap<Button, Button>,
    pub invert_left_y: bool,
    pub invert_right_y: bool,
    /// Stick deadzone, 0.0..0.5.
    pub deadzone: f32,
    /// Buttons that auto-repeat while held.
    pub turbo: Vec<Button>,
}

impl ControllerProfile {
    pub fn identity(game_id: &str) -> Self {
        ControllerProfile {
            game_id: game_id.to_string(),
            name: "Default".to_string(),
            remap: HashMap::new(),
            invert_left_y: false,
            invert_right_y: false,
            deadzone: 0.1,
            turbo: Vec::new(),
        }
    }

    pub fn translate(&self, physical: Button) -> Button {
        self.remap.get(&physical).copied().unwrap_or(physical)
    }

    /// Apply deadzone (and optional inversion) to one stick axis.
    pub fn axis(&self, value: f32, invert: bool) -> f32 {
        let deadzone = self.deadzone.clamp(0.0, 0.5);
        let magnitude = value.abs();
        if magnitude <= deadzone {
            return 0.0;
        }
        let scaled = (magnitude - deadzone) / (1.0 - deadzone);
        let out = scaled.min(1.0) * value.signum();
        if invert {
            -out
        } else {
            out
        }
    }
}

/// A virtual pad presented to the game; `connected` pads are what
/// remote co-op guests and phone-as-controller sessions attach to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VirtualPad {
    pub slot: usize,
    pub source: String,
    pub connected: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remap_and_deadzone() {
        let mut profile = ControllerProfile::identity("steam:1");
        profile.remap.insert(Button::A, Button::B);
        profile.remap.insert(Button::B, Button::A);
        profile.remap.insert(Button::Back1, Button::A);
        assert_eq!(profile.translate(Button::A), Button::B);
        assert_eq!(profile.translate(Button::Back1), Button::A);
        assert_eq!(profile.translate(Button::X), Button::X);
        assert_eq!(profile.axis(0.05, false), 0.0);
        assert!((profile.axis(1.0, false) - 1.0).abs() < f32::EPSILON);
        assert!(profile.axis(0.5, true) < 0.0);
    }
}
