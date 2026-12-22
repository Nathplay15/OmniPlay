//! Gaming Mode & handheld/console telemetry.
//!
//! Reversible performance boost when a game runs (or when toggled
//! from the Quick Console panel):
//! - Windows: switches to the High Performance power plan (saving the
//!   previous scheme to restore on exit) and optionally closes
//!   user-chosen background bloat processes (never system services).
//! - Linux: inhibits idle/sleep via `systemd-inhibit` and reads
//!   battery / power profile telemetry from sysfs.
//! - macOS: inhibits display/system sleep via `caffeinate -di`.

use serde::{Deserialize, Serialize};
use std::path::Path;

/// High Performance power scheme GUID on Windows.
pub const WINDOWS_HIGH_PERF_GUID: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GamingModeConfig {
    /// Automatically activate Gaming Mode when launching a game and
    /// restore everything when the game exits.
    pub auto_on_launch: bool,
    /// Switch OS power profile to High Performance while gaming.
    pub high_performance_power: bool,
    /// Prevent screen saver / system sleep while gaming.
    pub inhibit_sleep: bool,
    /// Close listed background apps (e.g. "OneDrive.exe", "Teams.exe")
    /// when Gaming Mode activates. Empty by default — user opts in.
    pub background_apps_to_close: Vec<String>,
}

impl Default for GamingModeConfig {
    fn default() -> Self {
        GamingModeConfig {
            auto_on_launch: true,
            high_performance_power: true,
            inhibit_sleep: true,
            background_apps_to_close: vec![],
        }
    }
}

/// A running non-critical background app detected on the machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackgroundAppInfo {
    pub process_name: String,
    pub label: String,
    pub ram_mb: u64,
    pub running: bool,
}

/// Live system status shown in the Quick Console panel.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SystemStatus {
    pub os: String,
    pub gaming_mode_active: bool,
    pub running_game: Option<String>,
    pub battery_percent: Option<u8>,
    pub battery_charging: Option<bool>,
    pub power_profile: Option<String>,
    pub free_disk_gb: Option<f64>,
    pub ram_used_gb: Option<f64>,
    pub ram_total_gb: Option<f64>,
    pub background_apps: Vec<BackgroundAppInfo>,
}

#[cfg(any(target_os = "linux", target_os = "windows"))]
const KNOWN_BG_APPS: &[(&str, &str)] = &[
    ("chrome", "Google Chrome"),
    ("chromium", "Chromium"),
    ("firefox", "Firefox"),
    ("msedge", "Microsoft Edge"),
    ("brave", "Brave Browser"),
    ("discord", "Discord"),
    ("spotify", "Spotify"),
    ("onedrive", "OneDrive"),
    ("teams", "Microsoft Teams"),
    ("slack", "Slack"),
    ("telegram", "Telegram"),
    ("epicgameslauncher", "Epic Games Launcher"),
    ("eadesktop", "EA app"),
    ("upc", "Ubisoft Connect"),
    ("battle.net", "Battle.net"),
];

#[cfg(target_os = "linux")]
pub fn detect_running_background_apps() -> Vec<BackgroundAppInfo> {
    let Ok(out) = std::process::Command::new("ps")
        .args(["-eo", "comm=,rss="])
        .output()
    else {
        return vec![];
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut ram_by_key: std::collections::HashMap<&'static str, (String, u64)> =
        std::collections::HashMap::new();
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        let Some(comm) = parts.next() else { continue };
        let kb: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
        let lower = comm.to_lowercase();
        for &(key, _) in KNOWN_BG_APPS {
            if lower.starts_with(key) {
                let entry = ram_by_key
                    .entry(key)
                    .or_insert_with(|| (comm.to_string(), 0));
                entry.1 = entry.1.saturating_add(kb);
                break;
            }
        }
    }
    let mut list: Vec<BackgroundAppInfo> = KNOWN_BG_APPS
        .iter()
        .filter_map(|&(key, label)| {
            let (proc_name, kb) = ram_by_key.get(key)?;
            Some(BackgroundAppInfo {
                process_name: proc_name.clone(),
                label: label.to_string(),
                ram_mb: kb / 1024,
                running: true,
            })
        })
        .collect();
    list.sort_by_key(|a| std::cmp::Reverse(a.ram_mb));
    list
}

#[cfg(target_os = "windows")]
pub fn detect_running_background_apps() -> Vec<BackgroundAppInfo> {
    let mut cmd = std::process::Command::new("tasklist");
    cmd.args(["/FO", "CSV", "/NH"]);
    crate::backends::hide_console(&mut cmd);
    let Ok(out) = cmd.output() else {
        return vec![];
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut ram_by_key: std::collections::HashMap<&'static str, (String, u64)> =
        std::collections::HashMap::new();
    for line in text.lines() {
        let cols: Vec<&str> = line.split("\",\"").collect();
        if cols.len() < 5 {
            continue;
        }
        let img = cols[0].trim_matches('"');
        let mem_str: String = cols[4].chars().filter(|c| c.is_ascii_digit()).collect();
        let kb: u64 = mem_str.parse().unwrap_or(0);
        let lower = img.to_lowercase();
        let stem = lower.strip_suffix(".exe").unwrap_or(&lower);
        for &(key, _) in KNOWN_BG_APPS {
            if stem == key || stem.starts_with(key) {
                let entry = ram_by_key
                    .entry(key)
                    .or_insert_with(|| (img.to_string(), 0));
                entry.1 = entry.1.saturating_add(kb);
                break;
            }
        }
    }
    let mut list: Vec<BackgroundAppInfo> = KNOWN_BG_APPS
        .iter()
        .filter_map(|&(key, label)| {
            let (proc_name, kb) = ram_by_key.get(key)?;
            Some(BackgroundAppInfo {
                process_name: proc_name.clone(),
                label: label.to_string(),
                ram_mb: kb / 1024,
                running: true,
            })
        })
        .collect();
    list.sort_by_key(|a| std::cmp::Reverse(a.ram_mb));
    list
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn detect_running_background_apps() -> Vec<BackgroundAppInfo> {
    vec![]
}

#[cfg(target_os = "linux")]
fn detect_ram_gb() -> (Option<f64>, Option<f64>) {
    let Ok(text) = std::fs::read_to_string("/proc/meminfo") else {
        return (None, None);
    };
    let mut total_kb = None;
    let mut avail_kb = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u64>().ok());
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u64>().ok());
        }
    }
    match (total_kb, avail_kb) {
        (Some(t), Some(a)) if t > 0 => {
            let used = t.saturating_sub(a) as f64 / (1024.0 * 1024.0);
            let total = t as f64 / (1024.0 * 1024.0);
            (Some(used), Some(total))
        }
        _ => (None, None),
    }
}

#[cfg(not(target_os = "linux"))]
fn detect_ram_gb() -> (Option<f64>, Option<f64>) {
    (None, None)
}

/// Read battery percentage and charging state on Linux sysfs.
pub fn read_linux_battery_from(power_supply_dir: &Path) -> (Option<u8>, Option<bool>) {
    let Ok(entries) = std::fs::read_dir(power_supply_dir) else {
        return (None, None);
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("BAT") {
            continue;
        }
        let dir = entry.path();
        let cap = std::fs::read_to_string(dir.join("capacity"))
            .ok()
            .and_then(|s| s.trim().parse::<u8>().ok());
        let status = std::fs::read_to_string(dir.join("status")).ok().map(|s| {
            s.trim().eq_ignore_ascii_case("charging") || s.trim().eq_ignore_ascii_case("full")
        });
        if cap.is_some() {
            return (cap, status);
        }
    }
    (None, None)
}

/// Parse the active power scheme GUID from `powercfg /getactivescheme`.
pub fn parse_windows_power_guid(output: &str) -> Option<String> {
    for token in output.split_whitespace() {
        let clean = token.trim_matches(|c: char| !c.is_ascii_hexdigit() && c != '-');
        if clean.len() == 36 && clean.chars().filter(|&c| c == '-').count() == 4 {
            return Some(clean.to_string());
        }
    }
    None
}

/// Collect honest, lightweight system telemetry without external crates.
pub fn collect_system_status(
    gaming_mode_active: bool,
    running_game: Option<String>,
    install_dir: &Path,
) -> SystemStatus {
    let (battery_percent, battery_charging) = detect_battery();
    let power_profile = detect_power_profile();
    let free_disk_gb = free_space_gb(install_dir);
    let (ram_used_gb, ram_total_gb) = detect_ram_gb();
    let background_apps = detect_running_background_apps();
    SystemStatus {
        os: std::env::consts::OS.to_string(),
        gaming_mode_active,
        running_game,
        battery_percent,
        battery_charging,
        power_profile,
        free_disk_gb,
        ram_used_gb,
        ram_total_gb,
        background_apps,
    }
}

#[cfg(target_os = "linux")]
fn detect_battery() -> (Option<u8>, Option<bool>) {
    read_linux_battery_from(Path::new("/sys/class/power_supply"))
}

#[cfg(not(target_os = "linux"))]
fn detect_battery() -> (Option<u8>, Option<bool>) {
    (None, None)
}

#[cfg(target_os = "linux")]
fn detect_power_profile() -> Option<String> {
    let out = std::process::Command::new("powerprofilesctl")
        .arg("get")
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
}

#[cfg(not(target_os = "linux"))]
fn detect_power_profile() -> Option<String> {
    None
}

#[cfg(unix)]
fn free_space_gb(path: &Path) -> Option<f64> {
    let target = if path.exists() {
        path
    } else {
        path.parent()
            .filter(|p| p.exists())
            .unwrap_or(Path::new("/"))
    };
    let out = std::process::Command::new("df")
        .args(["-Pk"])
        .arg(target)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().nth(1)?;
    let avail_kb: u64 = line.split_whitespace().nth(3)?.parse().ok()?;
    Some((avail_kb as f64) / (1024.0 * 1024.0))
}

#[cfg(not(unix))]
fn free_space_gb(_path: &Path) -> Option<f64> {
    None
}

/// Active Gaming Mode handle holding reversible state (sleep inhibitor
/// child PID + previous Windows power scheme GUID).
#[derive(Debug, Default)]
pub struct GamingModeHandle {
    pub active: bool,
    pub previous_windows_power_guid: Option<String>,
    pub inhibitor_pid: Option<u32>,
    pub closed_apps: Vec<String>,
}

impl GamingModeHandle {
    pub fn activate(&mut self, cfg: &GamingModeConfig) -> Vec<String> {
        let mut actions = Vec::new();
        self.active = true;

        #[cfg(target_os = "windows")]
        {
            if cfg.high_performance_power {
                let mut q = std::process::Command::new("powercfg");
                q.arg("/getactivescheme");
                crate::backends::hide_console(&mut q);
                if let Ok(out) = q.output() {
                    let text = String::from_utf8_lossy(&out.stdout);
                    self.previous_windows_power_guid = parse_windows_power_guid(&text);
                }
                let mut set = std::process::Command::new("powercfg");
                set.args(["/setactive", WINDOWS_HIGH_PERF_GUID]);
                crate::backends::hide_console(&mut set);
                if set.status().map(|s| s.success()).unwrap_or(false) {
                    actions.push("High Performance power plan enabled".into());
                }
            }
            for app in &cfg.background_apps_to_close {
                let app = app.trim();
                if !is_safe_process_name(app) {
                    continue;
                }
                let mut k = std::process::Command::new("taskkill");
                k.args(["/IM", app, "/F"]);
                crate::backends::hide_console(&mut k);
                if k.status().map(|s| s.success()).unwrap_or(false) {
                    self.closed_apps.push(app.to_string());
                    actions.push(format!("Paused {app}"));
                }
            }
        }

        #[cfg(target_os = "linux")]
        {
            if cfg.inhibit_sleep && self.inhibitor_pid.is_none() {
                if let Ok(child) = std::process::Command::new("systemd-inhibit")
                    .args([
                        "--what=idle:sleep",
                        "--who=OmniPlay",
                        "--why=Gaming Mode active",
                        "sleep",
                        "86400",
                    ])
                    .spawn()
                {
                    self.inhibitor_pid = Some(child.id());
                    actions.push("Sleep & screen lock inhibited".into());
                }
            }
            if cfg.high_performance_power
                && std::process::Command::new("powerprofilesctl")
                    .args(["set", "performance"])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
            {
                actions.push("Linux performance power profile enabled".into());
            }
            for app in &cfg.background_apps_to_close {
                let app = app.trim();
                if !is_safe_process_name(app) {
                    continue;
                }
                if std::process::Command::new("pkill")
                    .args(["-x", "--", app])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false)
                {
                    self.closed_apps.push(app.to_string());
                    actions.push(format!("Stopped {app}"));
                }
            }
        }

        #[cfg(target_os = "macos")]
        {
            if cfg.inhibit_sleep && self.inhibitor_pid.is_none() {
                if let Ok(child) = std::process::Command::new("caffeinate")
                    .args(["-di"])
                    .spawn()
                {
                    self.inhibitor_pid = Some(child.id());
                    actions.push("macOS sleep inhibited (caffeinate)".into());
                }
            }
        }

        actions
    }

    pub fn deactivate(&mut self) -> Vec<String> {
        let mut actions = Vec::new();
        self.active = false;

        #[cfg(unix)]
        if let Some(pid) = self.inhibitor_pid.take() {
            let _ = std::process::Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .status();
            actions.push("Sleep inhibition released".into());
        }

        #[cfg(target_os = "linux")]
        {
            let _ = std::process::Command::new("powerprofilesctl")
                .args(["set", "balanced"])
                .status();
        }

        #[cfg(target_os = "windows")]
        if let Some(guid) = self.previous_windows_power_guid.take() {
            let mut set = std::process::Command::new("powercfg");
            set.args(["/setactive", &guid]);
            crate::backends::hide_console(&mut set);
            let _ = set.status();
            actions.push("Previous Windows power plan restored".into());
        }

        self.closed_apps.clear();
        actions
    }
}

/// Reject flag-like strings, shell characters, and critical OS/OmniPlay
/// processes so Gaming Mode can never harm system stability.
pub fn is_safe_process_name(name: &str) -> bool {
    let n = name.trim();
    if n.is_empty() || n.len() > 80 || n.starts_with('-') || n.starts_with('/') {
        return false;
    }
    if !n
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return false;
    }
    let lower = n.to_ascii_lowercase();
    let stem = lower.strip_suffix(".exe").unwrap_or(&lower);
    !matches!(
        stem,
        "omniplay"
            | "explorer"
            | "winlogon"
            | "wininit"
            | "csrss"
            | "lsass"
            | "services"
            | "svchost"
            | "dwm"
            | "system"
            | "smss"
            | "systemd"
            | "init"
            | "xorg"
            | "xwayland"
            | "wayland"
            | "kwin_wayland"
            | "gnome-shell"
            | "sshd"
            | "dbus-daemon"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn process_name_guard_blocks_flags_and_critical_procs() {
        assert!(is_safe_process_name("chrome.exe"));
        assert!(is_safe_process_name("discord"));
        assert!(!is_safe_process_name("-f"));
        assert!(!is_safe_process_name("explorer.exe"));
        assert!(!is_safe_process_name("omniplay"));
        assert!(!is_safe_process_name("chrome;rm -rf /"));
    }

    #[test]
    fn parses_windows_powercfg_guid() {
        let out = "Power Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)\r\n";
        assert_eq!(
            parse_windows_power_guid(out).as_deref(),
            Some("381b4222-f694-41f0-9685-ff5bb260df2e")
        );
        assert_eq!(parse_windows_power_guid("nothing here"), None);
    }

    #[test]
    fn reads_fake_linux_battery() {
        let dir = std::env::temp_dir().join(format!("omniplay-bat-{}", std::process::id()));
        let bat = dir.join("BAT0");
        std::fs::create_dir_all(&bat).unwrap();
        std::fs::write(bat.join("capacity"), "84\n").unwrap();
        std::fs::write(bat.join("status"), "Charging\n").unwrap();
        let (pct, chg) = read_linux_battery_from(&dir);
        assert_eq!(pct, Some(84));
        assert_eq!(chg, Some(true));
        std::fs::remove_dir_all(dir).ok();
    }
}
