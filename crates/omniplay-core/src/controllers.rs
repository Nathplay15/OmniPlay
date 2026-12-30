//! Virtual controllers and per-game remapping.
//!
//! A mapping profile translates physical inputs to the virtual pad
//! the game sees, per game: swap A/B for Nintendo-style layouts,
//! put jump on a back button, invert an axis, add turbo. Profiles,
//! built-in presets, translation logic, and SDL2/SDL3 launch
//! environment generation (`SDL_GAMECONTROLLERCONFIG`) live here so
//! both the Tauri shell and CLI can apply them consistently.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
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

impl Button {
    pub const ALL: &'static [Button] = &[
        Button::A,
        Button::B,
        Button::X,
        Button::Y,
        Button::Lb,
        Button::Rb,
        Button::Lt,
        Button::Rt,
        Button::Back1,
        Button::Back2,
        Button::DpadUp,
        Button::DpadDown,
        Button::DpadLeft,
        Button::DpadRight,
        Button::Start,
        Button::Select,
        Button::LeftStickClick,
        Button::RightStickClick,
    ];

    pub fn all() -> &'static [Button] {
        Self::ALL
    }

    /// Kebab-case identifier matching serde serialization.
    pub fn id(&self) -> &'static str {
        match self {
            Button::A => "a",
            Button::B => "b",
            Button::X => "x",
            Button::Y => "y",
            Button::Lb => "lb",
            Button::Rb => "rb",
            Button::Lt => "lt",
            Button::Rt => "rt",
            Button::Back1 => "back1",
            Button::Back2 => "back2",
            Button::DpadUp => "dpad-up",
            Button::DpadDown => "dpad-down",
            Button::DpadLeft => "dpad-left",
            Button::DpadRight => "dpad-right",
            Button::Start => "start",
            Button::Select => "select",
            Button::LeftStickClick => "left-stick-click",
            Button::RightStickClick => "right-stick-click",
        }
    }

    /// Human-readable label for UI display.
    pub fn label(&self) -> &'static str {
        match self {
            Button::A => "A",
            Button::B => "B",
            Button::X => "X",
            Button::Y => "Y",
            Button::Lb => "LB",
            Button::Rb => "RB",
            Button::Lt => "LT",
            Button::Rt => "RT",
            Button::Back1 => "Back 1 (M1 / L4)",
            Button::Back2 => "Back 2 (M2 / R4)",
            Button::DpadUp => "D-Pad Up",
            Button::DpadDown => "D-Pad Down",
            Button::DpadLeft => "D-Pad Left",
            Button::DpadRight => "D-Pad Right",
            Button::Start => "Start / Menu",
            Button::Select => "Select / View",
            Button::LeftStickClick => "Left Stick Click (L3)",
            Button::RightStickClick => "Right Stick Click (R3)",
        }
    }

    /// SDL2/SDL3 GameControllerDB field name for this button.
    pub fn sdl_name(&self) -> &'static str {
        match self {
            Button::A => "a",
            Button::B => "b",
            Button::X => "x",
            Button::Y => "y",
            Button::Lb => "leftshoulder",
            Button::Rb => "rightshoulder",
            Button::Lt => "lefttrigger",
            Button::Rt => "righttrigger",
            Button::Back1 => "paddle1",
            Button::Back2 => "paddle2",
            Button::DpadUp => "dpup",
            Button::DpadDown => "dpdown",
            Button::DpadLeft => "dpleft",
            Button::DpadRight => "dpright",
            Button::Start => "start",
            Button::Select => "back",
            Button::LeftStickClick => "leftstick",
            Button::RightStickClick => "rightstick",
        }
    }
}

/// Metadata for a built-in controller remapping preset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControllerPreset {
    pub id: String,
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ControllerProfile {
    pub game_id: String,
    pub name: String,
    /// Physical button -> virtual button. Unmapped = identity.
    pub remap: HashMap<Button, Button>,
    pub invert_left_y: bool,
    pub invert_right_y: bool,
    /// Stick deadzone, 0.0..=0.5.
    pub deadzone: f32,
    /// Buttons that auto-repeat while held.
    pub turbo: Vec<Button>,
    /// Optional gyro-to-mouse / gyro-to-stick configuration (opt-in).
    pub gyro: crate::handheld_hw::GyroConfig,
}

impl Default for ControllerProfile {
    fn default() -> Self {
        Self::identity("")
    }
}

impl ControllerProfile {
    pub const DEFAULT_DEADZONE: f32 = 0.1;

    pub fn identity(game_id: &str) -> Self {
        ControllerProfile {
            game_id: game_id.to_string(),
            name: "Default".to_string(),
            remap: HashMap::new(),
            invert_left_y: false,
            invert_right_y: false,
            deadzone: Self::DEFAULT_DEADZONE,
            turbo: Vec::new(),
            gyro: crate::handheld_hw::GyroConfig::default(),
        }
    }

    /// Built-in presets exposed in the UI for one-click controller setup.
    pub fn presets() -> Vec<ControllerPreset> {
        vec![
            ControllerPreset {
                id: "default".into(),
                name: "Default (Standard)".into(),
                description: "Standard layout with no button remaps.".into(),
            },
            ControllerPreset {
                id: "nintendo".into(),
                name: "Nintendo Swap (A/B & X/Y)".into(),
                description: "Swaps A with B and X with Y for Nintendo-style layouts.".into(),
            },
            ControllerPreset {
                id: "bumper-jumper".into(),
                name: "Bumper Jumper".into(),
                description: "Swaps A and LB, and maps Back 1 to A and Back 2 to B.".into(),
            },
            ControllerPreset {
                id: "tactical".into(),
                name: "Tactical (Crouch on R3)".into(),
                description: "Swaps Right Stick Click (R3) with B for aim-friendly crouching."
                    .into(),
            },
            ControllerPreset {
                id: "back-paddles".into(),
                name: "Handheld Back Paddles".into(),
                description: "Maps Back 1 to A and Back 2 to B for ROG Ally / Steam Deck paddles."
                    .into(),
            },
            ControllerPreset {
                id: "ally-x-fps".into(),
                name: "ROG Ally X FPS (M1/M2 + Gyro Aim)".into(),
                description: "Maps M1 to A, M2 to B, and enables gyro-to-mouse while holding LT."
                    .into(),
            },
            ControllerPreset {
                id: "inverted-camera".into(),
                name: "Inverted Camera (Right Y)".into(),
                description: "Standard buttons with inverted Right Stick vertical axis.".into(),
            },
        ]
    }

    /// Construct a profile from a built-in preset identifier.
    pub fn from_preset(game_id: &str, preset_id: &str) -> Option<Self> {
        let mut p = Self::identity(game_id);
        match preset_id {
            "default" => {}
            "nintendo" => {
                p.name = "Nintendo Swap (A/B & X/Y)".into();
                p.remap.insert(Button::A, Button::B);
                p.remap.insert(Button::B, Button::A);
                p.remap.insert(Button::X, Button::Y);
                p.remap.insert(Button::Y, Button::X);
            }
            "bumper-jumper" => {
                p.name = "Bumper Jumper".into();
                p.remap.insert(Button::Lb, Button::A);
                p.remap.insert(Button::A, Button::Lb);
                p.remap.insert(Button::Back1, Button::A);
                p.remap.insert(Button::Back2, Button::B);
            }
            "tactical" => {
                p.name = "Tactical (Crouch on R3)".into();
                p.remap.insert(Button::RightStickClick, Button::B);
                p.remap.insert(Button::B, Button::RightStickClick);
            }
            "back-paddles" => {
                p.name = "Handheld Back Paddles".into();
                p.remap.insert(Button::Back1, Button::A);
                p.remap.insert(Button::Back2, Button::B);
            }
            "ally-x-fps" => {
                p.name = "ROG Ally X FPS (M1/M2 + Gyro Aim)".into();
                p.remap.insert(Button::Back1, Button::A);
                p.remap.insert(Button::Back2, Button::B);
                p.gyro = crate::handheld_hw::GyroConfig {
                    enabled: true,
                    mode: crate::handheld_hw::GyroMode::Mouse,
                    activation: crate::handheld_hw::GyroActivation::LeftTrigger,
                    sensitivity: 1.25,
                    ..Default::default()
                };
            }
            "inverted-camera" => {
                p.name = "Inverted Camera (Right Y)".into();
                p.invert_right_y = true;
            }
            _ => return None,
        }
        Some(p)
    }

    /// Normalize a profile: drop identity remaps, clamp deadzone, deduplicate turbo.
    pub fn sanitized(&self) -> Self {
        let mut remap = HashMap::new();
        for (&phys, &virt) in &self.remap {
            if phys != virt {
                remap.insert(phys, virt);
            }
        }
        let mut turbo = Vec::new();
        for &btn in &self.turbo {
            if !turbo.contains(&btn) {
                turbo.push(btn);
            }
        }
        let deadzone = if self.deadzone.is_finite() {
            self.deadzone.clamp(0.0, 0.5)
        } else {
            Self::DEFAULT_DEADZONE
        };
        let gyro = self.gyro.sanitized();
        let is_default_state = remap.is_empty()
            && !self.invert_left_y
            && !self.invert_right_y
            && turbo.is_empty()
            && gyro.is_default()
            && (deadzone - Self::DEFAULT_DEADZONE).abs() < 0.001;
        let trimmed_name = self.name.trim();
        let name = if trimmed_name.is_empty() {
            if is_default_state {
                "Default".to_string()
            } else {
                "Custom".to_string()
            }
        } else {
            trimmed_name.to_string()
        };
        ControllerProfile {
            game_id: self.game_id.clone(),
            name,
            remap,
            invert_left_y: self.invert_left_y,
            invert_right_y: self.invert_right_y,
            deadzone,
            turbo,
            gyro,
        }
    }

    /// Returns true if this profile performs no remapping, inversion, turbo, gyro, or deadzone override.
    pub fn is_identity(&self) -> bool {
        let clean = self.sanitized();
        clean.remap.is_empty()
            && !clean.invert_left_y
            && !clean.invert_right_y
            && clean.turbo.is_empty()
            && clean.gyro.is_default()
            && (clean.deadzone - Self::DEFAULT_DEADZONE).abs() < 0.001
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

    /// Build SDL2/SDL3 `SDL_GAMECONTROLLERCONFIG` mapping lines for the current OS.
    ///
    /// Returns `None` when neither button remaps nor stick Y inversions are configured.
    pub fn sdl_gamecontrollerconfig(&self) -> Option<String> {
        self.sdl_gamecontrollerconfig_for_os(std::env::consts::OS)
    }

    /// Build `SDL_GAMECONTROLLERCONFIG` lines for a given `std::env::consts::OS` value.
    pub fn sdl_gamecontrollerconfig_for_os(&self, os: &str) -> Option<String> {
        let clean = self.sanitized();
        if clean.remap.is_empty() && !clean.invert_left_y && !clean.invert_right_y {
            return None;
        }

        let (platform, templates): (&str, &[SdlTemplate]) = match os {
            "linux" => ("Linux", LINUX_SDL_TEMPLATES),
            "windows" => ("Windows", WINDOWS_SDL_TEMPLATES),
            "macos" => ("Mac OS X", MACOS_SDL_TEMPLATES),
            _ => return None,
        };

        let mut lines = Vec::with_capacity(templates.len());
        for tpl in templates {
            let mut fields: BTreeMap<&str, String> = BTreeMap::new();

            // 1. Place identity (unremapped) physical buttons first.
            for &(phys, binding) in tpl.buttons {
                if !clean.remap.contains_key(&phys) {
                    fields.insert(phys.sdl_name(), binding.to_string());
                }
            }

            // 2. Apply explicit remaps (physical -> virtual), overriding identity defaults.
            for &(phys, binding) in tpl.buttons {
                if let Some(&virt) = clean.remap.get(&phys) {
                    fields.insert(virt.sdl_name(), binding.to_string());
                }
            }

            // 3. Always keep guide button and stick axes (applying '~' suffix when inverted).
            if let Some(guide) = tpl.guide {
                fields.insert("guide", guide.to_string());
            }
            fields.insert("leftx", tpl.left_x.to_string());
            fields.insert(
                "lefty",
                if clean.invert_left_y {
                    format!("{}~", tpl.left_y)
                } else {
                    tpl.left_y.to_string()
                },
            );
            fields.insert("rightx", tpl.right_x.to_string());
            fields.insert(
                "righty",
                if clean.invert_right_y {
                    format!("{}~", tpl.right_y)
                } else {
                    tpl.right_y.to_string()
                },
            );

            let mut line = format!("{},{},platform:{},", tpl.guid, tpl.name, platform);
            for (k, v) in fields {
                line.push_str(k);
                line.push(':');
                line.push_str(&v);
                line.push(',');
            }
            lines.push(line);
        }

        Some(lines.join("\n"))
    }

    /// Environment variables to inject into a launched game process so
    /// SDL2/SDL3 games, Proton/Wine hidraw bridges, and OmniPlay companions
    /// honor this controller profile.
    pub fn launch_env_pairs(&self) -> Vec<(String, String)> {
        self.launch_env_pairs_for_os(std::env::consts::OS)
    }

    pub fn launch_env_pairs_for_os(&self, os: &str) -> Vec<(String, String)> {
        let clean = self.sanitized();
        if clean.is_identity() {
            return Vec::new();
        }
        let mut pairs = Vec::new();
        if let Some(sdl) = clean.sdl_gamecontrollerconfig_for_os(os) {
            pairs.push(("SDL_GAMECONTROLLERCONFIG".to_string(), sdl));
        }
        // Prevent SDL from undoing an explicit Nintendo A/B swap via positional labels.
        if clean.translate(Button::A) == Button::B && clean.translate(Button::B) == Button::A {
            pairs.push((
                "SDL_GAMECONTROLLER_USE_BUTTON_LABELS".to_string(),
                "0".to_string(),
            ));
        }
        pairs.push(("OMNIPLAY_CONTROLLER_PROFILE".to_string(), clean.name));
        pairs.push((
            "OMNIPLAY_CONTROLLER_DEADZONE".to_string(),
            format!("{:.2}", clean.deadzone),
        ));
        if !clean.turbo.is_empty() {
            let turbo_list = clean
                .turbo
                .iter()
                .map(Button::id)
                .collect::<Vec<_>>()
                .join(",");
            pairs.push(("OMNIPLAY_CONTROLLER_TURBO".to_string(), turbo_list));
        }
        if let Some(m1) = clean.remap.get(&Button::Back1) {
            pairs.push(("OMNIPLAY_PADDLE_M1".to_string(), m1.id().to_string()));
        }
        if let Some(m2) = clean.remap.get(&Button::Back2) {
            pairs.push(("OMNIPLAY_PADDLE_M2".to_string(), m2.id().to_string()));
        }
        pairs.extend(clean.gyro.env_pairs());
        pairs
    }
}

struct SdlTemplate {
    guid: &'static str,
    name: &'static str,
    guide: Option<&'static str>,
    left_x: &'static str,
    left_y: &'static str,
    right_x: &'static str,
    right_y: &'static str,
    buttons: &'static [(Button, &'static str)],
}

const XPAD_LINUX_BUTTONS: &[(Button, &str)] = &[
    (Button::A, "b0"),
    (Button::B, "b1"),
    (Button::X, "b2"),
    (Button::Y, "b3"),
    (Button::Lb, "b4"),
    (Button::Rb, "b5"),
    (Button::Select, "b6"),
    (Button::Start, "b7"),
    (Button::LeftStickClick, "b9"),
    (Button::RightStickClick, "b10"),
    (Button::Lt, "a2"),
    (Button::Rt, "a5"),
    (Button::DpadUp, "h0.1"),
    (Button::DpadRight, "h0.2"),
    (Button::DpadDown, "h0.4"),
    (Button::DpadLeft, "h0.8"),
    (Button::Back1, "b11"),
    (Button::Back2, "b12"),
];

const XINPUT_WIN_BUTTONS: &[(Button, &str)] = &[
    (Button::A, "b0"),
    (Button::B, "b1"),
    (Button::X, "b2"),
    (Button::Y, "b3"),
    (Button::Lb, "b4"),
    (Button::Rb, "b5"),
    (Button::Select, "b6"),
    (Button::Start, "b7"),
    (Button::LeftStickClick, "b8"),
    (Button::RightStickClick, "b9"),
    (Button::Lt, "a4"),
    (Button::Rt, "a5"),
    (Button::DpadUp, "h0.1"),
    (Button::DpadRight, "h0.2"),
    (Button::DpadDown, "h0.4"),
    (Button::DpadLeft, "h0.8"),
    (Button::Back1, "b10"),
    (Button::Back2, "b11"),
];

const LINUX_SDL_TEMPLATES: &[SdlTemplate] = &[
    // Standard Microsoft Xbox 360 / XInput USB controller (xpad)
    SdlTemplate {
        guid: "030000005e0400008e02000014010000",
        name: "Xbox 360 Controller",
        guide: Some("b8"),
        left_x: "a0",
        left_y: "a1",
        right_x: "a3",
        right_y: "a4",
        buttons: XPAD_LINUX_BUTTONS,
    },
    // Xbox Series / One S controller (xpad / xone)
    SdlTemplate {
        guid: "030000005e040000120b000009050000",
        name: "Xbox Series X Controller",
        guide: Some("b8"),
        left_x: "a0",
        left_y: "a1",
        right_x: "a3",
        right_y: "a4",
        buttons: XPAD_LINUX_BUTTONS,
    },
    // Valve Steam Virtual Gamepad (Steam Deck / Proton)
    SdlTemplate {
        guid: "03000000de280000ff11000001000000",
        name: "Steam Virtual Gamepad",
        guide: Some("b8"),
        left_x: "a0",
        left_y: "a1",
        right_x: "a3",
        right_y: "a4",
        buttons: XPAD_LINUX_BUTTONS,
    },
    // ASUS ROG Ally X embedded controller (hid-asus / xpad, VID 0x0b05 PID 0x1b4c)
    SdlTemplate {
        guid: "03000000050b00004c1b000011010000",
        name: "ASUS ROG Ally X Controller",
        guide: Some("b8"),
        left_x: "a0",
        left_y: "a1",
        right_x: "a3",
        right_y: "a4",
        buttons: XPAD_LINUX_BUTTONS,
    },
    // ASUS ROG Ally embedded controller (hid-asus / xpad, VID 0x0b05 PID 0x1abe)
    SdlTemplate {
        guid: "03000000050b0000be1a000011010000",
        name: "ASUS ROG Ally Controller",
        guide: Some("b8"),
        left_x: "a0",
        left_y: "a1",
        right_x: "a3",
        right_y: "a4",
        buttons: XPAD_LINUX_BUTTONS,
    },
];

const WINDOWS_SDL_TEMPLATES: &[SdlTemplate] = &[
    // Generic Windows XInput controller GUID used by SDL2/SDL3
    SdlTemplate {
        guid: "78696e70757401000000000000000000",
        name: "XInput Controller",
        guide: Some("b10"),
        left_x: "a0",
        left_y: "a1",
        right_x: "a2",
        right_y: "a3",
        buttons: XINPUT_WIN_BUTTONS,
    },
    // Xbox 360 / ROG Ally built-in XInput controller on Windows
    SdlTemplate {
        guid: "030000005e0400008e02000000007200",
        name: "Xbox 360 Controller",
        guide: Some("b10"),
        left_x: "a0",
        left_y: "a1",
        right_x: "a2",
        right_y: "a3",
        buttons: XINPUT_WIN_BUTTONS,
    },
];

const MACOS_SDL_TEMPLATES: &[SdlTemplate] = &[
    // Standard Xbox Wireless Controller on macOS (GCController / HID)
    SdlTemplate {
        guid: "030000005e040000130b000009050000",
        name: "Xbox Wireless Controller",
        guide: Some("b8"),
        left_x: "a0",
        left_y: "a1",
        right_x: "a2",
        right_y: "a3",
        buttons: XINPUT_WIN_BUTTONS,
    },
];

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

    #[test]
    fn presets_and_sanitization() {
        let presets = ControllerProfile::presets();
        assert!(presets.len() >= 5);
        for preset in &presets {
            let prof = ControllerProfile::from_preset("epic:hades", &preset.id).unwrap();
            assert_eq!(prof.game_id, "epic:hades");
        }
        assert!(ControllerProfile::from_preset("epic:hades", "unknown").is_none());

        let mut noisy = ControllerProfile::identity("g1");
        noisy.remap.insert(Button::A, Button::A); // identity remap should be dropped
        noisy.deadzone = 0.9; // should clamp to 0.5
        noisy.turbo = vec![Button::X, Button::X, Button::Y];
        let clean = noisy.sanitized();
        assert!(clean.remap.is_empty());
        assert!((clean.deadzone - 0.5).abs() < f32::EPSILON);
        assert_eq!(clean.turbo, vec![Button::X, Button::Y]);
        assert!(!clean.is_identity());
        assert!(ControllerProfile::identity("g1").is_identity());
    }

    #[test]
    fn sdl_mapping_applies_swaps_and_axis_inversion() {
        let mut nintendo = ControllerProfile::from_preset("g1", "nintendo").unwrap();
        nintendo.invert_right_y = true;

        let linux_sdl = nintendo.sdl_gamecontrollerconfig_for_os("linux").unwrap();
        assert!(linux_sdl.contains("platform:Linux,"));
        // Physical A (b0) now outputs virtual b, and physical B (b1) outputs virtual a.
        assert!(linux_sdl.contains("a:b1,"));
        assert!(linux_sdl.contains("b:b0,"));
        assert!(linux_sdl.contains("x:b3,"));
        assert!(linux_sdl.contains("y:b2,"));
        assert!(linux_sdl.contains("righty:a4~,"));
        assert!(linux_sdl.contains("lefty:a1,"));

        let win_sdl = nintendo.sdl_gamecontrollerconfig_for_os("windows").unwrap();
        assert!(win_sdl.contains("platform:Windows,"));
        assert!(win_sdl.contains("a:b1,"));
        assert!(win_sdl.contains("righty:a3~,"));

        let mac_sdl = nintendo.sdl_gamecontrollerconfig_for_os("macos").unwrap();
        assert!(mac_sdl.contains("platform:Mac OS X,"));
        assert!(mac_sdl.contains("a:b1,"));

        // Identity profile produces no SDL override.
        assert!(ControllerProfile::identity("g1")
            .sdl_gamecontrollerconfig_for_os("linux")
            .is_none());
    }

    #[test]
    fn launch_env_pairs_includes_sdl_and_metadata() {
        let mut prof = ControllerProfile::from_preset("g1", "nintendo").unwrap();
        prof.deadzone = 0.2;
        prof.turbo = vec![Button::A, Button::Rt];
        let env = prof.launch_env_pairs_for_os("linux");
        assert!(env.iter().any(|(k, _)| k == "SDL_GAMECONTROLLERCONFIG"));
        assert!(env
            .iter()
            .any(|(k, v)| k == "SDL_GAMECONTROLLER_USE_BUTTON_LABELS" && v == "0"));
        assert!(env
            .iter()
            .any(|(k, v)| k == "OMNIPLAY_CONTROLLER_DEADZONE" && v == "0.20"));
        assert!(env
            .iter()
            .any(|(k, v)| k == "OMNIPLAY_CONTROLLER_TURBO" && v == "a,rt"));

        assert!(ControllerProfile::identity("g1")
            .launch_env_pairs_for_os("linux")
            .is_empty());
    }
}
