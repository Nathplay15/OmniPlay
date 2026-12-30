//! Handheld hardware control: safe per-watt TDP clamping, PPT limit
//! calculation, crash-recovery state, and back-paddle (M1/M2) / gyro
//! configuration for the ASUS ROG Ally X and other PC gaming handhelds.
//!
//! All OS I/O (Linux sysfs, Windows ASUS ATKACPI / RyzenAdj, HID/IIO
//! detection) lives in the Tauri shell (`src-tauri/src/handheld_hw_sys.rs`);
//! this module keeps every policy, clamping rule, packet builder, and
//! profile transformation pure and unit-testable on every platform.
//!
//! Safety invariants:
//! - Never writes firmware or persistent EC settings; only volatile runtime
//!   PPT power limits and userspace input mappings.
//! - Everything is strictly opt-in (`HandheldHwConfig::custom_tdp_enabled`
//!   and `GyroConfig::enabled` default to `false`).
//! - Every wattage is clamped to conservative per-device safe bounds and
//!   further tightened by any hardware-reported sysfs min/max.
//! - Yields to Handheld Companion when detected (unless the user explicitly
//!   disables `yield_to_external_manager`) to prevent driver/WMI conflicts.

use crate::handheld::{HandheldModel, PowerMode};
use serde::{Deserialize, Serialize};
use std::path::Path;

// ---- ASUS ATKACPI constants (signed stock ASUS System Control Interface) ---

/// Win32 `DeviceIoControl` code for `\\.\ATKACPI`.
pub const ASUS_ATKACPI_IOCTL: u32 = 0x0022_240C;
/// ACPI method ID `"DEVS"` (little-endian ASCII).
pub const ASUS_ACPI_DEVS: u32 = 0x5356_4544;
/// ACPI method ID `"DSTS"` (little-endian ASCII).
pub const ASUS_ACPI_DSTS: u32 = 0x5354_5344;
/// Sustained PPT limit (SPL / PL1) in watts on ROG Ally / Ally X.
pub const ASUS_DEVS_PPT_SPL: u32 = 0x0012_00A3;
/// Slow boost PPT limit (sPPT / PL2) in watts on ROG Ally / Ally X.
pub const ASUS_DEVS_PPT_SPPT: u32 = 0x0012_00A0;
/// Fast boost PPT limit (fPPT) in watts on ROG Ally / Ally X.
pub const ASUS_DEVS_PPT_FPPT: u32 = 0x0012_00C1;

/// Build a 16-byte `DEVS` input buffer for `\\.\ATKACPI`:
/// `[method_id: u32][arg_len: u32 = 8][device_id: u32][value: u32]`.
pub fn build_atkacpi_devs_packet(device_id: u32, value: u32) -> [u8; 16] {
    let mut buf = [0u8; 16];
    buf[0..4].copy_from_slice(&ASUS_ACPI_DEVS.to_le_bytes());
    buf[4..8].copy_from_slice(&8u32.to_le_bytes());
    buf[8..12].copy_from_slice(&device_id.to_le_bytes());
    buf[12..16].copy_from_slice(&value.to_le_bytes());
    buf
}

/// Build a 12-byte `DSTS` query buffer for `\\.\ATKACPI`:
/// `[method_id: u32][arg_len: u32 = 4][device_id: u32]`.
pub fn build_atkacpi_dsts_packet(device_id: u32) -> [u8; 12] {
    let mut buf = [0u8; 12];
    buf[0..4].copy_from_slice(&ASUS_ACPI_DSTS.to_le_bytes());
    buf[4..8].copy_from_slice(&4u32.to_le_bytes());
    buf[8..12].copy_from_slice(&device_id.to_le_bytes());
    buf
}

// ---- Per-device safe TDP limits & clamping ---------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TdpLimits {
    /// Minimum safe sustained TDP (watts).
    pub min_watts: u32,
    /// Maximum safe sustained TDP on AC power (watts).
    pub max_watts: u32,
    /// Conservative sustained ceiling when running on battery (watts).
    pub battery_max_watts: u32,
    /// Default balanced sustained TDP restored on exit (watts).
    pub default_watts: u32,
    /// Quick-select presets shown in the Quick Menu (watts).
    pub presets: Vec<u32>,
}

impl TdpLimits {
    /// Tighten these limits with hardware-reported sysfs bounds (never widens
    /// beyond OmniPlay's conservative safe envelope).
    pub fn tighten_with_bounds(&self, hw_min: Option<u32>, hw_max: Option<u32>) -> Self {
        let min_watts = hw_min.map_or(self.min_watts, |m| self.min_watts.max(m));
        let max_watts = hw_max
            .map_or(self.max_watts, |m| self.max_watts.min(m))
            .max(min_watts);
        let battery_max_watts = self.battery_max_watts.clamp(min_watts, max_watts);
        let default_watts = self.default_watts.clamp(min_watts, max_watts);
        let presets = self
            .presets
            .iter()
            .copied()
            .filter(|&w| w >= min_watts && w <= max_watts)
            .collect();
        Self {
            min_watts,
            max_watts,
            battery_max_watts,
            default_watts,
            presets,
        }
    }

    /// Clamp a requested sustained TDP wattage to the safe range for the
    /// current power source.
    pub fn clamp_watts(
        &self,
        requested: u32,
        on_battery: bool,
        allow_turbo_on_battery: bool,
    ) -> u32 {
        let upper = if on_battery && !allow_turbo_on_battery {
            self.battery_max_watts.min(self.max_watts)
        } else {
            self.max_watts
        };
        requested.clamp(self.min_watts, upper.max(self.min_watts))
    }

    /// Map a high-level performance profile name ("eco", "balanced", "turbo")
    /// to a safe sustained wattage for this device.
    pub fn watts_for_perf_profile(&self, profile: &str, on_battery: bool) -> Option<u32> {
        match profile.trim().to_ascii_lowercase().as_str() {
            "eco" | "silent" | "power_saver" | "power-saver" => {
                Some((self.min_watts + 3).min(self.default_watts))
            }
            "balanced" | "normal" | "performance" => Some(self.default_watts),
            "turbo" | "max" | "high" => Some(if on_battery {
                self.battery_max_watts
            } else {
                self.max_watts
            }),
            _ => None,
        }
    }
}

/// Safe sustained TDP envelope for each known handheld model.
/// Returns `None` on desktops/laptops where handheld TDP control is not offered.
pub fn tdp_limits_for_model(model: HandheldModel) -> Option<TdpLimits> {
    match model {
        HandheldModel::RogAllyX | HandheldModel::RogXboxAllyX => Some(TdpLimits {
            min_watts: 7,
            max_watts: 30,
            battery_max_watts: 25,
            default_watts: 17,
            presets: vec![10, 13, 17, 25, 30],
        }),
        HandheldModel::RogAlly => Some(TdpLimits {
            min_watts: 7,
            max_watts: 30,
            battery_max_watts: 25,
            default_watts: 15,
            presets: vec![10, 15, 20, 25, 30],
        }),
        HandheldModel::RogXboxAlly => Some(TdpLimits {
            min_watts: 7,
            max_watts: 25,
            battery_max_watts: 20,
            default_watts: 15,
            presets: vec![10, 15, 20, 25],
        }),
        HandheldModel::LegionGo => Some(TdpLimits {
            min_watts: 5,
            max_watts: 30,
            battery_max_watts: 25,
            default_watts: 15,
            presets: vec![8, 15, 20, 25, 30],
        }),
        HandheldModel::SteamDeck => Some(TdpLimits {
            min_watts: 3,
            max_watts: 15,
            battery_max_watts: 15,
            default_watts: 12,
            presets: vec![5, 8, 12, 15],
        }),
        HandheldModel::MsiClaw => Some(TdpLimits {
            min_watts: 10,
            max_watts: 35,
            battery_max_watts: 25,
            default_watts: 20,
            presets: vec![15, 20, 25, 30, 35],
        }),
        HandheldModel::GpdWin | HandheldModel::Ayaneo => Some(TdpLimits {
            min_watts: 5,
            max_watts: 28,
            battery_max_watts: 22,
            default_watts: 15,
            presets: vec![8, 15, 20, 28],
        }),
        HandheldModel::GenericHandheld => Some(TdpLimits {
            min_watts: 7,
            max_watts: 25,
            battery_max_watts: 20,
            default_watts: 15,
            presets: vec![10, 15, 20, 25],
        }),
        HandheldModel::Desktop => None,
    }
}

/// Conservative SPL / sPPT / fPPT wattage split derived from a clamped
/// sustained TDP target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PptSplit {
    /// Sustained power limit (PL1 / STAPM) in watts.
    pub spl_watts: u32,
    /// Slow boost power limit (PL2 / sPPT) in watts.
    pub sppt_watts: u32,
    /// Fast boost power limit (fPPT) in watts.
    pub fppt_watts: u32,
}

impl PptSplit {
    pub fn spl_milliwatts(&self) -> u32 {
        self.spl_watts.saturating_mul(1000)
    }
    pub fn sppt_milliwatts(&self) -> u32 {
        self.sppt_watts.saturating_mul(1000)
    }
    pub fn fppt_milliwatts(&self) -> u32 {
        self.fppt_watts.saturating_mul(1000)
    }
}

/// Compute conservative PPT limits from a sustained wattage.
/// Keeps boost headroom modest (+3 W slow, +5 W fast, capped well below
/// stock firmware limits) so thermals stay predictable.
pub fn compute_ppt_split(sustained_watts: u32, limits: &TdpLimits) -> PptSplit {
    let spl = sustained_watts.clamp(limits.min_watts, limits.max_watts);
    let sppt = (spl.saturating_add(3)).min(limits.max_watts.saturating_add(2));
    let fppt = (spl.saturating_add(5)).min(limits.max_watts.saturating_add(5));
    PptSplit {
        spl_watts: spl,
        sppt_watts: sppt.max(spl),
        fppt_watts: fppt.max(sppt),
    }
}

/// Build safe CLI arguments for `ryzenadj` from a `PptSplit`.
pub fn ryzenadj_args(ppt: PptSplit) -> Vec<String> {
    vec![
        format!("--stapm-limit={}", ppt.spl_milliwatts()),
        format!("--slow-limit={}", ppt.sppt_milliwatts()),
        format!("--fast-limit={}", ppt.fppt_milliwatts()),
    ]
}

/// Map a sustained wattage to the closest OS `PowerMode` when per-watt PPT
/// writes are unavailable and OmniPlay falls back to platform profiles.
pub fn fallback_power_mode_for_watts(watts: u32, limits: &TdpLimits) -> PowerMode {
    let low_cut = limits.min_watts + (limits.default_watts.saturating_sub(limits.min_watts)) / 2;
    let high_cut =
        limits.default_watts + (limits.max_watts.saturating_sub(limits.default_watts)) / 2;
    if watts <= low_cut {
        PowerMode::Eco
    } else if watts >= high_cut {
        PowerMode::Turbo
    } else {
        PowerMode::Balanced
    }
}

/// Device-specific labels for the two grip/back paddles.
pub fn back_paddle_labels(model: HandheldModel) -> [String; 2] {
    match model {
        HandheldModel::RogAlly
        | HandheldModel::RogAllyX
        | HandheldModel::RogXboxAlly
        | HandheldModel::RogXboxAllyX => {
            ["M1 (Back Left)".to_string(), "M2 (Back Right)".to_string()]
        }
        HandheldModel::SteamDeck => ["L4 (Back Left)".to_string(), "R4 (Back Right)".to_string()],
        HandheldModel::LegionGo => ["Y1 (Back Left)".to_string(), "Y2 (Back Right)".to_string()],
        _ => [
            "Back 1 (M1 / L4)".to_string(),
            "Back 2 (M2 / R4)".to_string(),
        ],
    }
}

/// Whether the detected model is part of the ASUS ROG Ally family.
pub fn is_rog_ally_family(model: HandheldModel) -> bool {
    matches!(
        model,
        HandheldModel::RogAlly
            | HandheldModel::RogAllyX
            | HandheldModel::RogXboxAlly
            | HandheldModel::RogXboxAllyX
    )
}

// ---- Persisted opt-in hardware control config ------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HandheldHwConfig {
    /// Opt-in gate for custom per-watt TDP writes.
    pub custom_tdp_enabled: bool,
    /// User's preferred Quick Menu TDP override in watts (if any).
    pub manual_tdp_watts: Option<u32>,
    /// Allow exceeding the conservative battery TDP ceiling (e.g. 25 W -> 30 W on Ally X).
    pub allow_turbo_on_battery: bool,
    /// Yield TDP & gyro control when Handheld Companion is running.
    pub yield_to_external_manager: bool,
    /// Automatically restore default TDP on game exit and application exit.
    pub restore_default_on_exit: bool,
}

impl Default for HandheldHwConfig {
    fn default() -> Self {
        Self {
            custom_tdp_enabled: false,
            manual_tdp_watts: None,
            allow_turbo_on_battery: false,
            yield_to_external_manager: true,
            restore_default_on_exit: true,
        }
    }
}

/// Resolve the clamped TDP wattage to apply for a game launch, or `None` if
/// custom TDP should not be touched (disabled, desktop, no override, or
/// yielding to Handheld Companion).
pub fn resolve_game_launch_tdp(
    config: &HandheldHwConfig,
    limits: Option<&TdpLimits>,
    game_tdp_watts: Option<u32>,
    game_perf_profile: Option<&str>,
    on_battery: bool,
    external_manager: Option<&str>,
) -> Option<u32> {
    if !config.custom_tdp_enabled {
        return None;
    }
    if config.yield_to_external_manager && external_manager.is_some() {
        return None;
    }
    let limits = limits?;
    let requested = game_tdp_watts
        .or_else(|| game_perf_profile.and_then(|p| limits.watts_for_perf_profile(p, on_battery)))?;
    Some(limits.clamp_watts(requested, on_battery, config.allow_turbo_on_battery))
}

// ---- Gyro configuration (stored inside ControllerProfile) ------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GyroMode {
    #[default]
    Off,
    Mouse,
    RightStick,
    LeftStick,
}

impl GyroMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            GyroMode::Off => "off",
            GyroMode::Mouse => "mouse",
            GyroMode::RightStick => "right-stick",
            GyroMode::LeftStick => "left-stick",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GyroActivation {
    #[default]
    LeftTrigger,
    RightTrigger,
    Back1,
    Back2,
    AlwaysOn,
}

impl GyroActivation {
    pub fn as_str(&self) -> &'static str {
        match self {
            GyroActivation::LeftTrigger => "lt",
            GyroActivation::RightTrigger => "rt",
            GyroActivation::Back1 => "back1",
            GyroActivation::Back2 => "back2",
            GyroActivation::AlwaysOn => "always",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GyroConfig {
    pub enabled: bool,
    pub mode: GyroMode,
    pub activation: GyroActivation,
    /// Sensitivity multiplier (0.1..=5.0, default 1.0).
    pub sensitivity: f32,
    /// Angular velocity deadzone (0.0..=0.5, default 0.05).
    pub deadzone: f32,
    pub invert_x: bool,
    pub invert_y: bool,
    /// Low-pass smoothing factor (0.0..=0.9, default 0.2).
    pub smoothing: f32,
}

impl Default for GyroConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            mode: GyroMode::Off,
            activation: GyroActivation::LeftTrigger,
            sensitivity: 1.0,
            deadzone: 0.05,
            invert_x: false,
            invert_y: false,
            smoothing: 0.2,
        }
    }
}

impl GyroConfig {
    pub fn sanitized(&self) -> Self {
        let sensitivity = if self.sensitivity.is_finite() {
            self.sensitivity.clamp(0.1, 5.0)
        } else {
            1.0
        };
        let deadzone = if self.deadzone.is_finite() {
            self.deadzone.clamp(0.0, 0.5)
        } else {
            0.05
        };
        let smoothing = if self.smoothing.is_finite() {
            self.smoothing.clamp(0.0, 0.9)
        } else {
            0.2
        };
        let mode = if self.enabled && self.mode == GyroMode::Off {
            GyroMode::Mouse
        } else {
            self.mode
        };
        Self {
            enabled: self.enabled && mode != GyroMode::Off,
            mode,
            activation: self.activation,
            sensitivity: (sensitivity * 100.0).round() / 100.0,
            deadzone: (deadzone * 100.0).round() / 100.0,
            invert_x: self.invert_x,
            invert_y: self.invert_y,
            smoothing: (smoothing * 100.0).round() / 100.0,
        }
    }

    pub fn is_default(&self) -> bool {
        let clean = self.sanitized();
        !clean.enabled
            && clean.mode == GyroMode::Off
            && clean.activation == GyroActivation::LeftTrigger
            && (clean.sensitivity - 1.0).abs() < 0.001
            && (clean.deadzone - 0.05).abs() < 0.001
            && !clean.invert_x
            && !clean.invert_y
            && (clean.smoothing - 0.2).abs() < 0.001
    }

    /// Environment variables exported to launched games / bridges when gyro
    /// is enabled.
    pub fn env_pairs(&self) -> Vec<(String, String)> {
        let clean = self.sanitized();
        if !clean.enabled {
            return Vec::new();
        }
        vec![
            ("OMNIPLAY_GYRO_ENABLED".into(), "1".into()),
            ("OMNIPLAY_GYRO_MODE".into(), clean.mode.as_str().into()),
            (
                "OMNIPLAY_GYRO_ACTIVATION".into(),
                clean.activation.as_str().into(),
            ),
            (
                "OMNIPLAY_GYRO_SENSITIVITY".into(),
                format!("{:.2}", clean.sensitivity),
            ),
            (
                "OMNIPLAY_GYRO_DEADZONE".into(),
                format!("{:.2}", clean.deadzone),
            ),
            (
                "OMNIPLAY_GYRO_SMOOTHING".into(),
                format!("{:.2}", clean.smoothing),
            ),
            (
                "OMNIPLAY_GYRO_INVERT_X".into(),
                if clean.invert_x { "1" } else { "0" }.into(),
            ),
            (
                "OMNIPLAY_GYRO_INVERT_Y".into(),
                if clean.invert_y { "1" } else { "0" }.into(),
            ),
        ]
    }
}

// ---- Hardware status snapshot (IPC payload) --------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TdpBackendKind {
    AsusArmourySysfs,
    AsusWmiSysfs,
    AsusAtkAcpi,
    RyzenAdj,
    PlatformProfile,
    ExternalManager,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputBackendKind {
    InputPlumber,
    HidAsus,
    HandheldCompanion,
    SdlOnly,
    None,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HandheldHwStatus {
    pub model: HandheldModel,
    pub display_name: String,
    pub is_handheld: bool,
    pub on_battery: bool,
    pub tdp_limits: Option<TdpLimits>,
    pub current_tdp_watts: Option<u32>,
    pub active_ppt: Option<PptSplit>,
    pub tdp_backend: TdpBackendKind,
    pub tdp_writable: bool,
    pub needs_elevation: bool,
    pub elevation_hint: Option<String>,
    pub external_manager: Option<String>,
    pub back_paddles_detected: bool,
    pub back_paddle_labels: [String; 2],
    pub gyro_detected: bool,
    pub gyro_sensor_name: Option<String>,
    pub input_backend: InputBackendKind,
    pub input_hint: Option<String>,
    pub config: HandheldHwConfig,
    pub recovered_after_crash: bool,
}

// ---- Crash-recovery state file ---------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TdpRecoveryState {
    pub previous_tdp_watts: Option<u32>,
    pub previous_power_mode: Option<String>,
    pub applied_tdp_watts: u32,
    pub reason: String,
}

pub fn save_recovery_state(path: &Path, state: &TdpRecoveryState) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

pub fn load_recovery_state(path: &Path) -> Option<TdpRecoveryState> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn clear_recovery_state(path: &Path) {
    let _ = std::fs::remove_file(path);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ally_x_limits_and_battery_clamping() {
        let limits = tdp_limits_for_model(HandheldModel::RogAllyX).expect("Ally X limits");
        assert_eq!(limits.min_watts, 7);
        assert_eq!(limits.max_watts, 30);
        assert_eq!(limits.battery_max_watts, 25);
        assert_eq!(limits.default_watts, 17);

        // Below floor -> clamped to 7 W.
        assert_eq!(limits.clamp_watts(2, false, false), 7);
        // Above ceiling on AC -> clamped to 30 W.
        assert_eq!(limits.clamp_watts(45, false, false), 30);
        // On battery without turbo opt-in -> capped at 25 W.
        assert_eq!(limits.clamp_watts(30, true, false), 25);
        // On battery with turbo opt-in -> allowed up to 30 W.
        assert_eq!(limits.clamp_watts(30, true, true), 30);
    }

    #[test]
    fn desktop_has_no_tdp_limits() {
        assert!(tdp_limits_for_model(HandheldModel::Desktop).is_none());
    }

    #[test]
    fn sysfs_bounds_only_tighten_never_widen() {
        let ally = tdp_limits_for_model(HandheldModel::RogAllyX).unwrap();
        let tightened = ally.tighten_with_bounds(Some(10), Some(28));
        assert_eq!(tightened.min_watts, 10);
        assert_eq!(tightened.max_watts, 28);
        assert!(tightened.presets.iter().all(|&w| (10..=28).contains(&w)));

        // Firmware reporting wider bounds (e.g. 5..50) must NOT widen our safe cap.
        let capped = ally.tighten_with_bounds(Some(5), Some(50));
        assert_eq!(capped.min_watts, 7);
        assert_eq!(capped.max_watts, 30);
    }

    #[test]
    fn ppt_split_and_ryzenadj_args_are_conservative() {
        let ally = tdp_limits_for_model(HandheldModel::RogAllyX).unwrap();
        let ppt = compute_ppt_split(17, &ally);
        assert_eq!(ppt.spl_watts, 17);
        assert_eq!(ppt.sppt_watts, 20);
        assert_eq!(ppt.fppt_watts, 22);
        assert_eq!(
            ryzenadj_args(ppt),
            vec![
                "--stapm-limit=17000",
                "--slow-limit=20000",
                "--fast-limit=22000"
            ]
        );

        let max_ppt = compute_ppt_split(99, &ally);
        assert_eq!(max_ppt.spl_watts, 30);
        assert!(max_ppt.sppt_watts <= 32);
        assert!(max_ppt.fppt_watts <= 35);
    }

    #[test]
    fn atkacpi_packets_match_asus_layout() {
        let devs = build_atkacpi_devs_packet(ASUS_DEVS_PPT_SPL, 20);
        assert_eq!(&devs[0..4], b"DEVS");
        assert_eq!(u32::from_le_bytes(devs[4..8].try_into().unwrap()), 8);
        assert_eq!(
            u32::from_le_bytes(devs[8..12].try_into().unwrap()),
            0x0012_00A3
        );
        assert_eq!(u32::from_le_bytes(devs[12..16].try_into().unwrap()), 20);

        let dsts = build_atkacpi_dsts_packet(ASUS_DEVS_PPT_SPL);
        assert_eq!(&dsts[0..4], b"DSTS");
        assert_eq!(u32::from_le_bytes(dsts[4..8].try_into().unwrap()), 4);
    }

    #[test]
    fn game_launch_tdp_respects_opt_in_and_external_manager() {
        let ally = tdp_limits_for_model(HandheldModel::RogAllyX).unwrap();
        let mut cfg = HandheldHwConfig::default();

        // Opt-in is off by default.
        assert_eq!(
            resolve_game_launch_tdp(&cfg, Some(&ally), Some(20), None, false, None),
            None
        );

        // Opt-in enabled, explicit per-game TDP applies and clamps.
        cfg.custom_tdp_enabled = true;
        assert_eq!(
            resolve_game_launch_tdp(&cfg, Some(&ally), Some(40), None, true, None),
            Some(25)
        );
        assert_eq!(
            resolve_game_launch_tdp(&cfg, Some(&ally), None, Some("eco"), false, None),
            Some(10)
        );

        // Yields when Handheld Companion is running.
        assert_eq!(
            resolve_game_launch_tdp(
                &cfg,
                Some(&ally),
                Some(20),
                None,
                false,
                Some("Handheld Companion")
            ),
            None
        );

        // User can override yielding if they disable Handheld Companion's TDP.
        cfg.yield_to_external_manager = false;
        assert_eq!(
            resolve_game_launch_tdp(
                &cfg,
                Some(&ally),
                Some(20),
                None,
                false,
                Some("Handheld Companion")
            ),
            Some(20)
        );
    }

    #[test]
    fn gyro_config_sanitizes_and_exports_env() {
        let default_gyro = GyroConfig::default();
        assert!(default_gyro.is_default());
        assert!(default_gyro.env_pairs().is_empty());

        let dirty = GyroConfig {
            enabled: true,
            mode: GyroMode::Off, // promoted to Mouse when enabled
            activation: GyroActivation::Back1,
            sensitivity: 99.0,
            deadzone: -1.0,
            invert_x: true,
            invert_y: false,
            smoothing: f32::NAN,
        };
        let clean = dirty.sanitized();
        assert!(clean.enabled);
        assert_eq!(clean.mode, GyroMode::Mouse);
        assert_eq!(clean.sensitivity, 5.0);
        assert_eq!(clean.deadzone, 0.0);
        assert_eq!(clean.smoothing, 0.2);
        let env = clean.env_pairs();
        assert!(env
            .iter()
            .any(|(k, v)| k == "OMNIPLAY_GYRO_MODE" && v == "mouse"));
        assert!(env
            .iter()
            .any(|(k, v)| k == "OMNIPLAY_GYRO_ACTIVATION" && v == "back1"));
    }

    #[test]
    fn recovery_state_roundtrip() {
        let dir = std::env::temp_dir().join(format!("omniplay-hw-recovery-{}", std::process::id()));
        let file = dir.join("handheld_hw_recovery.json");
        let state = TdpRecoveryState {
            previous_tdp_watts: Some(17),
            previous_power_mode: Some("balanced".into()),
            applied_tdp_watts: 25,
            reason: "game:steam:1234".into(),
        };
        save_recovery_state(&file, &state).unwrap();
        assert_eq!(load_recovery_state(&file), Some(state));
        clear_recovery_state(&file);
        assert!(load_recovery_state(&file).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fallback_power_mode_maps_cleanly() {
        let ally = tdp_limits_for_model(HandheldModel::RogAllyX).unwrap();
        assert_eq!(fallback_power_mode_for_watts(10, &ally), PowerMode::Eco);
        assert_eq!(
            fallback_power_mode_for_watts(17, &ally),
            PowerMode::Balanced
        );
        assert_eq!(fallback_power_mode_for_watts(28, &ally), PowerMode::Turbo);
    }
}
