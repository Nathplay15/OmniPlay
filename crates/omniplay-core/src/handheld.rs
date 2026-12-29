//! Handheld awareness: device detection (ROG Ally / Ally X / ROG Xbox Ally,
//! Legion Go, Steam Deck, MSI Claw, GPD, AYANEO), boot CLI arguments,
//! quick-overlay controller combo parsing, battery/thermal heuristics,
//! per-game performance profiles and travel mode.
//!
//! Sensors and OS controls are bridged by the shell per platform; this module
//! keeps all detection, parsing and decision logic pure and unit-testable.

use serde::{Deserialize, Serialize};

// ---- Device detection -----------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HandheldModel {
    RogAlly,
    RogAllyX,
    RogXboxAlly,
    RogXboxAllyX,
    LegionGo,
    SteamDeck,
    MsiClaw,
    GpdWin,
    Ayaneo,
    GenericHandheld,
    Desktop,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HandheldProfile {
    pub model: HandheldModel,
    pub display_name: String,
    pub is_handheld: bool,
    /// Recommended CSS UI scale multiplier on this device (1.0 = desktop default).
    pub recommended_scale: f32,
    /// Typical balanced TDP ceiling in watts when known.
    pub default_tdp_watts: Option<u32>,
    /// Short display hint (e.g. "7\" 1080p 120 Hz").
    pub screen_hint: Option<String>,
    /// Whether the device ships with grip/back buttons.
    pub has_back_buttons: bool,
}

impl HandheldProfile {
    pub fn desktop() -> Self {
        Self {
            model: HandheldModel::Desktop,
            display_name: "Desktop / Laptop".to_string(),
            is_handheld: false,
            recommended_scale: 1.0,
            default_tdp_watts: None,
            screen_hint: None,
            has_back_buttons: false,
        }
    }
}

/// Match DMI / WMI hardware strings against known PC gaming handhelds.
///
/// Accepts vendor, product name, and motherboard/board name in any case.
pub fn detect_handheld_from_dmi(manufacturer: &str, product: &str, board: &str) -> HandheldProfile {
    let m = manufacturer.to_ascii_lowercase();
    let p = product.to_ascii_lowercase();
    let b = board.to_ascii_lowercase();
    let combined = format!("{m} {p} {b}");

    // ASUS ROG Xbox Ally / Ally X (RC73 / Xbox Ally naming)
    if combined.contains("xbox ally x") || combined.contains("rc73xa") {
        return HandheldProfile {
            model: HandheldModel::RogXboxAllyX,
            display_name: "ASUS ROG Xbox Ally X".to_string(),
            is_handheld: true,
            recommended_scale: 1.15,
            default_tdp_watts: Some(17),
            screen_hint: Some("7\" 1080p 120 Hz".to_string()),
            has_back_buttons: true,
        };
    }
    if combined.contains("xbox ally") || combined.contains("rc73") {
        return HandheldProfile {
            model: HandheldModel::RogXboxAlly,
            display_name: "ASUS ROG Xbox Ally".to_string(),
            is_handheld: true,
            recommended_scale: 1.15,
            default_tdp_watts: Some(15),
            screen_hint: Some("7\" 1080p 120 Hz".to_string()),
            has_back_buttons: true,
        };
    }
    // ASUS ROG Ally X (RC72LA)
    if combined.contains("rc72la") || combined.contains("rog ally x") {
        return HandheldProfile {
            model: HandheldModel::RogAllyX,
            display_name: "ASUS ROG Ally X".to_string(),
            is_handheld: true,
            recommended_scale: 1.15,
            default_tdp_watts: Some(17),
            screen_hint: Some("7\" 1080p 120 Hz".to_string()),
            has_back_buttons: true,
        };
    }
    // ASUS ROG Ally (RC71L)
    if combined.contains("rc71l") || combined.contains("rog ally") {
        return HandheldProfile {
            model: HandheldModel::RogAlly,
            display_name: "ASUS ROG Ally".to_string(),
            is_handheld: true,
            recommended_scale: 1.15,
            default_tdp_watts: Some(15),
            screen_hint: Some("7\" 1080p 120 Hz".to_string()),
            has_back_buttons: true,
        };
    }
    // Lenovo Legion Go (83E1 / Legion Go)
    if combined.contains("legion go") || (m.contains("lenovo") && combined.contains("83e1")) {
        return HandheldProfile {
            model: HandheldModel::LegionGo,
            display_name: "Lenovo Legion Go".to_string(),
            is_handheld: true,
            recommended_scale: 1.12,
            default_tdp_watts: Some(15),
            screen_hint: Some("8.8\" 1600p 144 Hz".to_string()),
            has_back_buttons: true,
        };
    }
    // Valve Steam Deck (Jupiter = LCD, Galileo = OLED)
    if combined.contains("steam deck")
        || (m.contains("valve") && (combined.contains("jupiter") || combined.contains("galileo")))
    {
        return HandheldProfile {
            model: HandheldModel::SteamDeck,
            display_name: "Valve Steam Deck".to_string(),
            is_handheld: true,
            recommended_scale: 1.10,
            default_tdp_watts: Some(12),
            screen_hint: Some("7–7.4\" 800p".to_string()),
            has_back_buttons: true,
        };
    }
    // MSI Claw (Claw A1M / Claw 7 / Claw 8)
    if combined.contains("msi claw") || (m.contains("micro-star") && combined.contains("claw")) {
        return HandheldProfile {
            model: HandheldModel::MsiClaw,
            display_name: "MSI Claw".to_string(),
            is_handheld: true,
            recommended_scale: 1.15,
            default_tdp_watts: Some(17),
            screen_hint: Some("7–8\" 1080p 120 Hz".to_string()),
            has_back_buttons: true,
        };
    }
    // GPD Win series
    if m.contains("gpd") || combined.contains("g1618") || combined.contains("g1619") {
        return HandheldProfile {
            model: HandheldModel::GpdWin,
            display_name: "GPD Win Handheld".to_string(),
            is_handheld: true,
            recommended_scale: 1.15,
            default_tdp_watts: Some(15),
            screen_hint: Some("6–7\" 1080p".to_string()),
            has_back_buttons: true,
        };
    }
    // AYANEO
    if combined.contains("ayaneo") {
        return HandheldProfile {
            model: HandheldModel::Ayaneo,
            display_name: "AYANEO Handheld".to_string(),
            is_handheld: true,
            recommended_scale: 1.15,
            default_tdp_watts: Some(15),
            screen_hint: Some("7\" Handheld".to_string()),
            has_back_buttons: true,
        };
    }

    HandheldProfile::desktop()
}

/// Heuristic fallback when DMI strings are generic: detects typical handheld
/// screen dimensions + DPI scale factors (e.g. 7" 1080p at 150% Windows DPI,
/// 1280x800 Steam Deck, or 8.8" 2560x1600 at 200% DPI).
pub fn detect_handheld_from_screen(width_px: u32, height_px: u32, scale_factor: f64) -> bool {
    if width_px == 0 || height_px == 0 || scale_factor <= 0.0 {
        return false;
    }
    let logical_w = (width_px as f64) / scale_factor;
    let logical_h = (height_px as f64) / scale_factor;

    // Classic 800p / 720p handhelds at 1.0x
    if (width_px <= 1280 && height_px <= 800) && width_px >= 960 {
        return true;
    }
    // Small high-DPI panels (e.g., 1920x1080 @ 1.5x => 1280x720 logical, or 2560x1600 @ 2.0x => 1280x800 logical)
    scale_factor >= 1.4 && logical_w <= 1366.0 && logical_h <= 860.0
}

/// Read hardware DMI/WMI identifiers on the current OS and classify the device.
pub fn detect_current_handheld() -> HandheldProfile {
    #[cfg(target_os = "linux")]
    {
        let read_dmi = |name: &str| {
            std::fs::read_to_string(format!("/sys/class/dmi/id/{name}"))
                .unwrap_or_default()
                .trim()
                .to_string()
        };
        let vendor = read_dmi("sys_vendor");
        let product = read_dmi("product_name");
        let board = read_dmi("board_name");
        detect_handheld_from_dmi(&vendor, &product, &board)
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let query = |value: &str| -> String {
            let out = std::process::Command::new("reg")
                .args(["query", r"HKLMHARDWAREDESCRIPTIONSystemBIOS", "/v", value])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
            let Ok(out) = out else {
                return String::new();
            };
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                if let Some(idx) = line.find("REG_SZ") {
                    return line[idx + 6..].trim().to_string();
                }
            }
            String::new()
        };
        let vendor = query("SystemManufacturer");
        let product = query("SystemProductName");
        let board = query("BaseBoardProduct");
        detect_handheld_from_dmi(&vendor, &product, &board)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        HandheldProfile::desktop()
    }
}

// ---- Boot CLI arguments ---------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootArgs {
    /// True when launched with `--big-picture` or legacy `--big-screen`.
    pub big_picture: bool,
    /// True when explicitly launched with `--windowed`.
    pub windowed: bool,
}

/// Parse startup CLI arguments into normalized boot flags.
pub fn parse_boot_args<I, S>(args: I) -> BootArgs
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut out = BootArgs::default();
    for raw in args {
        match raw.as_ref().trim() {
            "--big-picture" | "--big-screen" | "-b" => out.big_picture = true,
            "--windowed" | "-w" => out.windowed = true,
            _ => {}
        }
    }
    out
}

// ---- Quick-overlay controller combo & handheld config ---------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum OverlayCombo {
    /// View (Back/Select) + Menu (Start) pressed together — safe default on ROG Ally X.
    #[default]
    ViewPlusMenu,
    /// LB + RB + Menu pressed together.
    LbRbMenu,
    /// Long-press Guide/Xbox button (when not intercepted by Windows Game Bar).
    GuideLongPress,
    /// Disable controller combo (keyboard Ctrl+Shift+O / F12 still works).
    Disabled,
}

pub fn parse_overlay_combo(raw: &str) -> OverlayCombo {
    let norm = raw.trim().to_ascii_lowercase().replace(['-', ' '], "_");
    match norm.as_str() {
        "view_plus_menu" | "view+menu" | "back+start" | "select+start" => {
            OverlayCombo::ViewPlusMenu
        }
        "lb_rb_menu" | "lb+rb+menu" | "lb+rb+start" => OverlayCombo::LbRbMenu,
        "guide_long_press" | "guide_hold" | "xbox_hold" => OverlayCombo::GuideLongPress,
        "disabled" | "none" | "off" => OverlayCombo::Disabled,
        _ => OverlayCombo::ViewPlusMenu,
    }
}

pub fn format_overlay_combo(combo: OverlayCombo) -> &'static str {
    match combo {
        OverlayCombo::ViewPlusMenu => "View + Menu",
        OverlayCombo::LbRbMenu => "LB + RB + Menu",
        OverlayCombo::GuideLongPress => "Hold Guide",
        OverlayCombo::Disabled => "Disabled",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum HandheldUiScale {
    #[default]
    Auto,
    Off,
    Standard,
    Large,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HandheldConfig {
    pub ui_scale: HandheldUiScale,
    pub overlay_combo: OverlayCombo,
    pub nav_haptics: bool,
    pub fast_cold_start: bool,
    pub osk_enabled: bool,
}

impl Default for HandheldConfig {
    fn default() -> Self {
        Self {
            ui_scale: HandheldUiScale::Auto,
            overlay_combo: OverlayCombo::ViewPlusMenu,
            nav_haptics: true,
            fast_cold_start: true,
            osk_enabled: true,
        }
    }
}

// ---- Quick-menu system control helpers ----------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerMode {
    Eco,
    Balanced,
    Turbo,
}

/// Clamp screen brightness to a safe readable floor (5%..=100%) so a user
/// on a handheld never accidentally blacks out their panel.
pub fn clamp_brightness(percent: u8) -> u8 {
    percent.clamp(5, 100)
}

/// Clamp audio volume to 0%..=100%.
pub fn clamp_volume(percent: u8) -> u8 {
    percent.min(100)
}

pub fn parse_power_mode(raw: &str) -> Option<PowerMode> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "eco" | "power_saver" | "power-saver" | "battery" | "silent" => Some(PowerMode::Eco),
        "balanced" | "normal" | "performance" => Some(PowerMode::Balanced),
        "turbo" | "best_performance" | "best-performance" | "high" | "max" => {
            Some(PowerMode::Turbo)
        }
        _ => None,
    }
}

pub fn power_mode_label(mode: PowerMode) -> &'static str {
    match mode {
        PowerMode::Eco => "eco",
        PowerMode::Balanced => "balanced",
        PowerMode::Turbo => "turbo",
    }
}

/// Standard Windows 10/11 Power Overlay Scheme GUIDs for
/// `PowerSetActiveOverlayScheme` (kernel-driver-free, per-session safe).
pub fn windows_power_overlay_guid(mode: PowerMode) -> &'static str {
    match mode {
        PowerMode::Eco => "961cc777-2547-4f9d-8174-7d86181b8a7a",
        PowerMode::Balanced => "00000000-0000-0000-0000-000000000000",
        PowerMode::Turbo => "ded574b5-45a0-4f42-8737-46345c09c238",
    }
}

// ---- Sensors, performance profiles & travel mode --------------------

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
            recommend_perf(&readings(80, true, 70.0), false, true).profile,
            PerfProfile::Turbo
        );
        assert_eq!(
            recommend_perf(&readings(80, true, 90.0), false, true).profile,
            PerfProfile::Balanced
        );
        assert_eq!(
            recommend_perf(&readings(80, true, 65.0), true, true).profile,
            PerfProfile::Eco
        );
    }

    #[test]
    fn thermal_thresholds() {
        assert_eq!(thermal_state(&readings(80, true, 75.0)), ThermalState::Ok);
        assert_eq!(thermal_state(&readings(80, true, 88.0)), ThermalState::Warm);
        assert_eq!(thermal_state(&readings(80, true, 96.0)), ThermalState::Hot);
    }

    #[test]
    fn travel_check_reports_missing_items() {
        let ok = TravelCheck {
            offline_games_ready: 3,
            pending_updates: 0,
            saves_synced: true,
            battery_percent: 95,
        };
        assert!(ok.ready());
        assert!(ok.warnings().is_empty());

        let bad = TravelCheck {
            offline_games_ready: 0,
            pending_updates: 2,
            saves_synced: false,
            battery_percent: 50,
        };
        assert!(!bad.ready());
        assert_eq!(bad.warnings().len(), 4);
    }

    #[test]
    fn detects_known_handhelds_from_dmi() {
        let ally_x =
            detect_handheld_from_dmi("ASUSTeK COMPUTER INC.", "ROG Ally X RC72LA", "RC72LA");
        assert_eq!(ally_x.model, HandheldModel::RogAllyX);
        assert!(ally_x.is_handheld);
        assert!(ally_x.has_back_buttons);

        let ally = detect_handheld_from_dmi("ASUSTeK COMPUTER INC.", "ROG Ally RC71L", "RC71L");
        assert_eq!(ally.model, HandheldModel::RogAlly);

        let xbox_ally_x = detect_handheld_from_dmi("ASUSTeK", "ROG Xbox Ally X", "RC73XA");
        assert_eq!(xbox_ally_x.model, HandheldModel::RogXboxAllyX);

        let legion = detect_handheld_from_dmi("LENOVO", "83E1", "LNVNB161216");
        assert_eq!(legion.model, HandheldModel::LegionGo);

        let deck = detect_handheld_from_dmi("Valve", "Galileo", "Galileo");
        assert_eq!(deck.model, HandheldModel::SteamDeck);

        let claw =
            detect_handheld_from_dmi("Micro-Star International Co., Ltd.", "Claw A1M", "MS-1T41");
        assert_eq!(claw.model, HandheldModel::MsiClaw);

        let desktop =
            detect_handheld_from_dmi("Gigabyte Technology Co., Ltd.", "B650 AORUS ELITE", "B650");
        assert_eq!(desktop.model, HandheldModel::Desktop);
        assert!(!desktop.is_handheld);
    }

    #[test]
    fn screen_heuristic_identifies_handheld_panels() {
        // ROG Ally X: 1920x1080 @ 150% DPI
        assert!(detect_handheld_from_screen(1920, 1080, 1.5));
        // Steam Deck: 1280x800 @ 100% DPI
        assert!(detect_handheld_from_screen(1280, 800, 1.0));
        // Legion Go: 2560x1600 @ 200% DPI
        assert!(detect_handheld_from_screen(2560, 1600, 2.0));
        // Desktop 1080p @ 100% DPI
        assert!(!detect_handheld_from_screen(1920, 1080, 1.0));
        // Desktop 4K @ 150% DPI (2560x1440 logical)
        assert!(!detect_handheld_from_screen(3840, 2160, 1.5));
    }

    #[test]
    fn parses_boot_cli_flags() {
        assert_eq!(
            parse_boot_args(["omniplay", "--big-picture"]),
            BootArgs {
                big_picture: true,
                windowed: false
            }
        );
        assert_eq!(
            parse_boot_args(["omniplay", "--big-screen"]),
            BootArgs {
                big_picture: true,
                windowed: false
            }
        );
        assert_eq!(
            parse_boot_args(["omniplay", "--windowed"]),
            BootArgs {
                big_picture: false,
                windowed: true
            }
        );
        assert_eq!(
            parse_boot_args(["omniplay"]),
            BootArgs {
                big_picture: false,
                windowed: false
            }
        );
    }

    #[test]
    fn parses_and_formats_overlay_combos() {
        assert_eq!(parse_overlay_combo("view+menu"), OverlayCombo::ViewPlusMenu);
        assert_eq!(
            parse_overlay_combo("back+start"),
            OverlayCombo::ViewPlusMenu
        );
        assert_eq!(parse_overlay_combo("lb_rb_menu"), OverlayCombo::LbRbMenu);
        assert_eq!(
            parse_overlay_combo("guide-long-press"),
            OverlayCombo::GuideLongPress
        );
        assert_eq!(parse_overlay_combo("off"), OverlayCombo::Disabled);
        assert_eq!(parse_overlay_combo("unknown"), OverlayCombo::ViewPlusMenu);
        assert_eq!(
            format_overlay_combo(OverlayCombo::ViewPlusMenu),
            "View + Menu"
        );
    }

    #[test]
    fn quick_menu_clamping_and_power_modes() {
        assert_eq!(clamp_brightness(0), 5);
        assert_eq!(clamp_brightness(4), 5);
        assert_eq!(clamp_brightness(72), 72);
        assert_eq!(clamp_brightness(140), 100);
        assert_eq!(clamp_volume(0), 0);
        assert_eq!(clamp_volume(55), 55);
        assert_eq!(clamp_volume(180), 100);

        assert_eq!(parse_power_mode("eco"), Some(PowerMode::Eco));
        assert_eq!(parse_power_mode("power-saver"), Some(PowerMode::Eco));
        assert_eq!(parse_power_mode("balanced"), Some(PowerMode::Balanced));
        assert_eq!(parse_power_mode("turbo"), Some(PowerMode::Turbo));
        assert_eq!(parse_power_mode("best-performance"), Some(PowerMode::Turbo));
        assert_eq!(parse_power_mode("invalid"), None);
        assert_eq!(
            windows_power_overlay_guid(PowerMode::Turbo),
            "ded574b5-45a0-4f42-8737-46345c09c238"
        );
    }

    #[test]
    fn handheld_config_roundtrips_json() {
        let cfg = HandheldConfig {
            ui_scale: HandheldUiScale::Large,
            overlay_combo: OverlayCombo::LbRbMenu,
            nav_haptics: false,
            fast_cold_start: true,
            osk_enabled: true,
        };
        let raw = serde_json::to_string(&cfg).unwrap();
        let back: HandheldConfig = serde_json::from_str(&raw).unwrap();
        assert_eq!(cfg, back);
    }
}
