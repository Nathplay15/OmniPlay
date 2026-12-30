//! Local streaming PC -> handheld (Moonlight client + Sunshine host),
//! Wake-on-LAN, and generic remote co-op.
//!
//! OmniPlay does not reinvent the streaming protocol or bundle
//! unverified third-party binaries: Sunshine (host) and Moonlight
//! (client) are the free, proven stack, run as external programs just
//! like store backends. This module detects installed Moonlight and
//! Sunshine instances across Windows, Linux (native & Flatpak), and
//! macOS, manages saved streaming hosts, builds and parses Moonlight
//! CLI invocations (`pair`, `list`, `stream`), and safely exports
//! OmniPlay games into Sunshine's `apps.json` with automatic backups.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::model::{Game, LaunchKind};

/// Official Moonlight download page (no bundled/unverified binaries).
pub const MOONLIGHT_DOWNLOAD_URL: &str = "https://moonlight-stream.org/";
/// Official Sunshine releases page (no bundled/unverified binaries).
pub const SUNSHINE_DOWNLOAD_URL: &str = "https://github.com/LizardByte/Sunshine/releases";
/// Flatpak application ID for Moonlight Qt.
pub const MOONLIGHT_FLATPAK_ID: &str = "com.moonlight_stream.Moonlight";
/// Flatpak application ID for Sunshine.
pub const SUNSHINE_FLATPAK_ID: &str = "dev.lizardbyte.app.Sunshine";
/// Marker field written on OmniPlay-managed Sunshine `apps.json` entries
/// so re-exports are idempotent and user-created entries are never touched.
pub const OMNIPLAY_SUNSHINE_MARKER: &str = "_omniplay_id";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum StreamQuality {
    /// 720p30, for weak Wi-Fi or battery saving.
    Saver,
    /// 1080p60, the ROG Ally X sweet spot.
    #[default]
    Balanced,
    /// 1440p60+ for a wired host and strong Wi-Fi.
    Max,
}

impl StreamQuality {
    pub fn default_resolution_flag(self) -> &'static str {
        match self {
            StreamQuality::Saver => "--720",
            StreamQuality::Balanced => "--1080",
            StreamQuality::Max => "--1440",
        }
    }

    pub fn default_fps(self) -> u32 {
        match self {
            StreamQuality::Saver => 30,
            StreamQuality::Balanced => 60,
            StreamQuality::Max => 60,
        }
    }

    pub fn default_bitrate_kbps(self) -> u32 {
        match self {
            StreamQuality::Saver => 10_000,
            StreamQuality::Balanced => 25_000,
            StreamQuality::Max => 60_000,
        }
    }
}

pub fn recommended_bitrate_mbps(quality: StreamQuality, wifi_mbps_measured: u32) -> u32 {
    let target = match quality {
        StreamQuality::Saver => 10,
        StreamQuality::Balanced => 25,
        StreamQuality::Max => 60,
    };
    // Never ask for more than ~70% of measured Wi-Fi throughput.
    target.min((wifi_mbps_measured * 7 / 10).max(5))
}

/// Sunshine host configuration snippet for one game (legacy helper).
pub fn sunshine_app_config(game_title: &str, executable: &str) -> String {
    format!("[[apps]]\nname = \"{game_title}\"\ncmd = \"{executable}\"\nauto-detach = \"true\"\n")
}

/// Wake-on-LAN magic packet for a MAC address ("aa:bb:cc:dd:ee:ff").
pub fn wake_on_lan_packet(mac: &str) -> Option<Vec<u8>> {
    let parts: Vec<&str> = mac.split([':', '-']).collect();
    if parts.len() != 6 {
        return None;
    }
    let mut bytes = [0u8; 6];
    for (i, part) in parts.iter().enumerate() {
        bytes[i] = u8::from_str_radix(part, 16).ok()?;
    }
    let mut packet = vec![0xFF; 6];
    for _ in 0..16 {
        packet.extend_from_slice(&bytes);
    }
    Some(packet)
}

// ---------------------------------------------------------------------------
// Detection: Moonlight client & Sunshine host
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MoonlightDetection {
    pub installed: bool,
    /// "native", "flatpak", or "none".
    pub kind: String,
    pub command: Option<String>,
    pub prefix_args: Vec<String>,
    pub download_url: String,
}

impl MoonlightDetection {
    pub fn none() -> Self {
        Self {
            installed: false,
            kind: "none".into(),
            command: None,
            prefix_args: Vec::new(),
            download_url: MOONLIGHT_DOWNLOAD_URL.into(),
        }
    }

    pub fn native(path: impl Into<String>) -> Self {
        Self {
            installed: true,
            kind: "native".into(),
            command: Some(path.into()),
            prefix_args: Vec::new(),
            download_url: MOONLIGHT_DOWNLOAD_URL.into(),
        }
    }

    pub fn flatpak(flatpak_bin: impl Into<String>) -> Self {
        Self {
            installed: true,
            kind: "flatpak".into(),
            command: Some(flatpak_bin.into()),
            prefix_args: vec!["run".into(), MOONLIGHT_FLATPAK_ID.into()],
            download_url: MOONLIGHT_DOWNLOAD_URL.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SunshineDetection {
    pub installed: bool,
    /// "native", "flatpak", or "none".
    pub kind: String,
    pub binary_path: Option<String>,
    pub apps_json_path: Option<String>,
    pub apps_json_exists: bool,
    pub download_url: String,
}

impl SunshineDetection {
    pub fn none() -> Self {
        Self {
            installed: false,
            kind: "none".into(),
            binary_path: None,
            apps_json_path: None,
            apps_json_exists: false,
            download_url: SUNSHINE_DOWNLOAD_URL.into(),
        }
    }
}

/// Detect an installed Moonlight Qt client on the current platform.
pub fn detect_moonlight() -> MoonlightDetection {
    for bin in ["moonlight-qt", "moonlight", "Moonlight"] {
        if let Some(path) = crate::backends::find_on_path(bin) {
            return MoonlightDetection::native(path.to_string_lossy().to_string());
        }
    }

    #[cfg(target_os = "windows")]
    {
        for candidate in windows_moonlight_candidates() {
            if candidate.is_file() {
                return MoonlightDetection::native(candidate.to_string_lossy().to_string());
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        for candidate in macos_moonlight_candidates() {
            if candidate.is_file() {
                return MoonlightDetection::native(candidate.to_string_lossy().to_string());
            }
        }
    }

    #[cfg(target_os = "linux")]
    {
        for candidate in [
            "/usr/bin/moonlight-qt",
            "/usr/local/bin/moonlight-qt",
            "/usr/bin/moonlight",
        ] {
            let p = Path::new(candidate);
            if p.is_file() {
                return MoonlightDetection::native(candidate);
            }
        }
        if is_flatpak_app_installed(MOONLIGHT_FLATPAK_ID) {
            let flatpak = crate::backends::find_on_path("flatpak")
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| "flatpak".into());
            return MoonlightDetection::flatpak(flatpak);
        }
    }

    MoonlightDetection::none()
}

/// Detect an installed Sunshine host and its `apps.json` location.
pub fn detect_sunshine(override_apps_json: Option<&str>) -> SunshineDetection {
    let mut det = SunshineDetection::none();

    if let Some(path) = crate::backends::find_on_path("sunshine") {
        det.installed = true;
        det.kind = "native".into();
        det.binary_path = Some(path.to_string_lossy().to_string());
    }

    #[cfg(target_os = "windows")]
    if !det.installed {
        for candidate in windows_sunshine_bin_candidates() {
            if candidate.is_file() {
                det.installed = true;
                det.kind = "native".into();
                det.binary_path = Some(candidate.to_string_lossy().to_string());
                break;
            }
        }
    }

    #[cfg(target_os = "macos")]
    if !det.installed {
        for candidate in [
            "/Applications/Sunshine.app/Contents/MacOS/sunshine",
            "/opt/homebrew/bin/sunshine",
            "/usr/local/bin/sunshine",
        ] {
            if Path::new(candidate).is_file() {
                det.installed = true;
                det.kind = "native".into();
                det.binary_path = Some(candidate.into());
                break;
            }
        }
    }

    #[cfg(target_os = "linux")]
    if !det.installed && is_flatpak_app_installed(SUNSHINE_FLATPAK_ID) {
        det.installed = true;
        det.kind = "flatpak".into();
        det.binary_path = Some(format!("flatpak run {SUNSHINE_FLATPAK_ID}"));
    }

    if let Some(ovr) = override_apps_json.map(str::trim).filter(|s| !s.is_empty()) {
        let p = PathBuf::from(ovr);
        det.apps_json_exists = p.is_file();
        det.apps_json_path = Some(ovr.to_string());
        if det.apps_json_exists && !det.installed {
            det.installed = true;
            det.kind = "native".into();
        }
        return det;
    }

    let candidates = sunshine_apps_json_candidates();
    if let Some(existing) = candidates.iter().find(|p| p.is_file()) {
        det.apps_json_path = Some(existing.to_string_lossy().to_string());
        det.apps_json_exists = true;
        if !det.installed {
            det.installed = true;
            det.kind = if existing.to_string_lossy().contains(SUNSHINE_FLATPAK_ID) {
                "flatpak".into()
            } else {
                "native".into()
            };
        }
    } else if det.installed {
        if let Some(default_path) = candidates.into_iter().next() {
            det.apps_json_path = Some(default_path.to_string_lossy().to_string());
            det.apps_json_exists = false;
        }
    }

    det
}

#[cfg(target_os = "windows")]
fn windows_moonlight_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(base) = std::env::var(var) {
            out.push(
                PathBuf::from(&base)
                    .join("Moonlight Game Streaming")
                    .join("Moonlight.exe"),
            );
            out.push(
                PathBuf::from(&base)
                    .join("Moonlight Game Streaming Project")
                    .join("Moonlight.exe"),
            );
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        out.push(
            PathBuf::from(local)
                .join("Programs")
                .join("Moonlight Game Streaming")
                .join("Moonlight.exe"),
        );
    }
    out
}

#[cfg(target_os = "windows")]
fn windows_sunshine_bin_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(pf) = std::env::var("ProgramFiles") {
        out.push(PathBuf::from(pf).join("Sunshine").join("sunshine.exe"));
    }
    out.push(PathBuf::from(r"C:\Program Files\Sunshine\sunshine.exe"));
    out
}

#[cfg(target_os = "macos")]
fn macos_moonlight_candidates() -> Vec<PathBuf> {
    let mut out = vec![PathBuf::from(
        "/Applications/Moonlight.app/Contents/MacOS/Moonlight",
    )];
    if let Some(home) = crate::steam::home_dir() {
        out.push(home.join("Applications/Moonlight.app/Contents/MacOS/Moonlight"));
    }
    out
}

#[cfg(target_os = "linux")]
fn is_flatpak_app_installed(app_id: &str) -> bool {
    if let Some(home) = crate::steam::home_dir() {
        if home.join(".local/share/flatpak/app").join(app_id).exists() {
            return true;
        }
    }
    Path::new("/var/lib/flatpak/app").join(app_id).exists()
}

fn sunshine_apps_json_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    #[cfg(target_os = "windows")]
    {
        if let Ok(pf) = std::env::var("ProgramFiles") {
            out.push(
                PathBuf::from(pf)
                    .join("Sunshine")
                    .join("config")
                    .join("apps.json"),
            );
        }
        out.push(PathBuf::from(r"C:\Program Files\Sunshine\config\apps.json"));
        if let Ok(appdata) = std::env::var("APPDATA") {
            out.push(PathBuf::from(appdata).join("Sunshine").join("apps.json"));
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(home) = crate::steam::home_dir() {
            out.push(home.join(".config/sunshine/apps.json"));
            out.push(
                home.join(".var/app")
                    .join(SUNSHINE_FLATPAK_ID)
                    .join("config/sunshine/apps.json"),
            );
        }
        out.push(PathBuf::from("/etc/sunshine/apps.json"));
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = crate::steam::home_dir() {
            out.push(home.join(".config/sunshine/apps.json"));
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Saved streaming hosts & streamable apps
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamApp {
    pub name: String,
    pub host_id: String,
    pub host_name: String,
    pub host_address: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamHost {
    pub id: String,
    pub name: String,
    pub address: String,
    #[serde(default)]
    pub mac: Option<String>,
    #[serde(default)]
    pub quality: StreamQuality,
    /// Optional resolution override: "720p", "1080p", "1440p", "4k".
    #[serde(default)]
    pub resolution: Option<String>,
    /// Optional FPS override: 30, 60, 90, 120.
    #[serde(default)]
    pub fps: Option<u32>,
    /// Optional bitrate override in Kbps (1000..=150000).
    #[serde(default)]
    pub bitrate_kbps: Option<u32>,
    #[serde(default = "default_true")]
    pub fullscreen: bool,
    #[serde(default)]
    pub audio_on_host: bool,
    #[serde(default)]
    pub paired: bool,
    #[serde(default)]
    pub apps: Vec<StreamApp>,
    #[serde(default)]
    pub last_refreshed_unix: Option<u64>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamingStore {
    #[serde(default)]
    pub hosts: Vec<StreamHost>,
    #[serde(default)]
    pub sunshine_apps_json_override: Option<String>,
}

impl StreamingStore {
    pub fn default_path() -> PathBuf {
        crate::config_dir().join("streaming.json")
    }

    pub fn load(path: &Path) -> Self {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let body = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, body).map_err(|e| e.to_string())?;
        fs::rename(&tmp, path).map_err(|e| e.to_string())
    }

    /// Migrate legacy `moonlight_host` / `moonlight_mac` fields from
    /// `config.json` into the multi-host store if not already present.
    pub fn migrate_legacy_host(&mut self, host: Option<&str>, mac: Option<&str>) -> bool {
        let Some(addr) = host.map(str::trim).filter(|s| !s.is_empty()) else {
            return false;
        };
        if validate_host_address(addr).is_err() {
            return false;
        }
        if self
            .hosts
            .iter()
            .any(|h| h.address.eq_ignore_ascii_case(addr))
        {
            return false;
        }
        let id = make_host_id("gaming-pc", &self.hosts);
        self.hosts.push(StreamHost {
            id,
            name: "Gaming PC".into(),
            address: addr.to_string(),
            mac: mac
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(String::from),
            quality: StreamQuality::Balanced,
            resolution: None,
            fps: None,
            bitrate_kbps: None,
            fullscreen: true,
            audio_on_host: false,
            paired: false,
            apps: Vec::new(),
            last_refreshed_unix: None,
        });
        true
    }

    /// Flatten all cached streamable apps across all configured hosts.
    pub fn all_apps(&self) -> Vec<StreamApp> {
        let mut out = Vec::new();
        for host in &self.hosts {
            for app in &host.apps {
                out.push(app.clone());
            }
        }
        out
    }
}

pub fn make_host_id(name: &str, existing: &[StreamHost]) -> String {
    let base: String = name
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .trim_matches('-')
        .to_string();
    let stem = if base.is_empty() {
        "host".to_string()
    } else {
        base
    };
    if !existing.iter().any(|h| h.id == stem) {
        return stem;
    }
    for n in 2..1000 {
        let candidate = format!("{stem}-{n}");
        if !existing.iter().any(|h| h.id == candidate) {
            return candidate;
        }
    }
    format!("{stem}-{}", unix_now())
}

pub fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Validation & Moonlight CLI command builders + output parsers
// ---------------------------------------------------------------------------

/// Validate a host IPv4/IPv6/hostname before passing it to Moonlight CLI.
/// Prevents option injection (leading `-`) and control/whitespace characters.
pub fn validate_host_address(raw: &str) -> Result<String, String> {
    let addr = raw.trim();
    if addr.is_empty() {
        return Err("Enter a host PC IP address or hostname.".into());
    }
    if addr.len() > 253 {
        return Err("Host address is too long.".into());
    }
    if addr.starts_with('-') {
        return Err("Host address cannot start with '-'.".into());
    }
    if addr
        .chars()
        .any(|c| !(c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']' | '_')))
    {
        return Err("Host address contains invalid characters.".into());
    }
    if !addr.chars().any(|c| c.is_ascii_alphanumeric()) {
        return Err("Host address contains invalid characters.".into());
    }
    Ok(addr.to_string())
}

/// Validate a remote Moonlight application name.
pub fn validate_app_name(raw: &str) -> Result<String, String> {
    let name = raw.trim();
    if name.is_empty() {
        return Err("Choose an application to stream.".into());
    }
    if name.len() > 200 {
        return Err("Application name is too long.".into());
    }
    if name.chars().any(|c| c.is_control()) {
        return Err("Application name contains invalid control characters.".into());
    }
    Ok(name.to_string())
}

/// Validate a 4-digit pairing PIN.
pub fn validate_pair_pin(raw: &str) -> Result<String, String> {
    let pin = raw.trim();
    if pin.len() != 4 || !pin.chars().all(|c| c.is_ascii_digit()) {
        return Err("Pairing PIN must be exactly 4 digits.".into());
    }
    Ok(pin.to_string())
}

/// Generate a 4-digit numeric pairing PIN using current time + process id entropy.
pub fn generate_pair_pin() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64 ^ d.as_secs().wrapping_mul(2654435761))
        .unwrap_or(1337);
    let mixed = nanos ^ (std::process::id() as u64).wrapping_mul(0x9E37_79B9);
    format!("{:04}", mixed % 10_000)
}

/// Build CLI args for `moonlight pair [--pin <pin>] <host>`.
pub fn build_pair_args(
    det: &MoonlightDetection,
    host: &str,
    pin: Option<&str>,
) -> Result<Vec<String>, String> {
    let host = validate_host_address(host)?;
    let mut args = det.prefix_args.clone();
    args.push("pair".into());
    if let Some(p) = pin {
        let valid_pin = validate_pair_pin(p)?;
        args.push("--pin".into());
        args.push(valid_pin);
    }
    args.push(host);
    Ok(args)
}

/// Build CLI args for `moonlight list <host>`.
pub fn build_list_args(det: &MoonlightDetection, host: &str) -> Result<Vec<String>, String> {
    let host = validate_host_address(host)?;
    let mut args = det.prefix_args.clone();
    args.push("list".into());
    args.push(host);
    Ok(args)
}

/// Build CLI args for `moonlight stream [options] <host> <app>`.
pub fn build_stream_args(
    det: &MoonlightDetection,
    host: &StreamHost,
    app_name: &str,
) -> Result<Vec<String>, String> {
    let addr = validate_host_address(&host.address)?;
    let app = validate_app_name(app_name)?;
    let mut args = det.prefix_args.clone();
    args.push("stream".into());

    let res_flag = match host.resolution.as_deref().map(|s| s.to_ascii_lowercase()) {
        Some(ref s) if s == "720p" || s == "720" => "--720",
        Some(ref s) if s == "1080p" || s == "1080" => "--1080",
        Some(ref s) if s == "1440p" || s == "1440" => "--1440",
        Some(ref s) if s == "4k" || s == "2160p" || s == "2160" => "--4K",
        _ => host.quality.default_resolution_flag(),
    };
    args.push(res_flag.into());

    let fps = host
        .fps
        .unwrap_or_else(|| host.quality.default_fps())
        .clamp(30, 240);
    args.push("--fps".into());
    args.push(fps.to_string());

    let bitrate = host
        .bitrate_kbps
        .unwrap_or_else(|| host.quality.default_bitrate_kbps())
        .clamp(1_000, 150_000);
    args.push("--bitrate".into());
    args.push(bitrate.to_string());

    args.push("--display-mode".into());
    args.push(if host.fullscreen {
        "fullscreen".into()
    } else {
        "windowed".into()
    });

    if host.audio_on_host {
        args.push("--audio-on-host".into());
    } else {
        args.push("--no-audio-on-host".into());
    }

    args.push(addr);
    args.push(app);
    Ok(args)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairOutput {
    pub already_paired: bool,
    pub paired: bool,
    pub pin: Option<String>,
    pub message: String,
}

/// Parse stdout + stderr from `moonlight pair`.
pub fn parse_pair_output(stdout: &str, stderr: &str, exit_ok: bool) -> PairOutput {
    let combined = format!("{stdout}\n{stderr}");
    let lower = combined.to_ascii_lowercase();

    let already_paired = lower.contains("already paired");
    let pin = extract_four_digit_pin(&combined);

    if already_paired {
        return PairOutput {
            already_paired: true,
            paired: true,
            pin,
            message: "Host is already paired with Moonlight.".into(),
        };
    }

    if exit_ok
        && (lower.contains("paired") || lower.contains("success") || combined.trim().is_empty())
    {
        return PairOutput {
            already_paired: false,
            paired: true,
            pin,
            message: "Host paired successfully.".into(),
        };
    }

    let first_err = stderr
        .lines()
        .chain(stdout.lines())
        .map(str::trim)
        .find(|l| !l.is_empty() && !is_moonlight_noise_line(l))
        .unwrap_or("Moonlight pairing did not complete.");

    PairOutput {
        already_paired: false,
        paired: false,
        pin,
        message: first_err.to_string(),
    }
}

fn extract_four_digit_pin(text: &str) -> Option<String> {
    for line in text.lines() {
        if !line.to_ascii_lowercase().contains("pin") {
            continue;
        }
        for token in line.split(|c: char| !c.is_ascii_digit()) {
            if token.len() == 4 {
                return Some(token.to_string());
            }
        }
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListAppsResult {
    pub apps: Vec<String>,
    pub unpaired: bool,
    pub error: Option<String>,
}

/// Parse stdout + stderr from `moonlight list <host>`.
pub fn parse_list_apps_output(stdout: &str, stderr: &str, exit_ok: bool) -> ListAppsResult {
    let err_lower = stderr.to_ascii_lowercase();
    let out_lower = stdout.to_ascii_lowercase();
    let unpaired = err_lower.contains("not been paired")
        || out_lower.contains("not been paired")
        || err_lower.contains("not paired");

    if unpaired {
        return ListAppsResult {
            apps: Vec::new(),
            unpaired: true,
            error: Some("This PC is not paired yet. Pair it with Moonlight first.".into()),
        };
    }

    let mut seen = HashSet::new();
    let mut apps = Vec::new();
    for raw in stdout.lines() {
        let line = raw.trim();
        if line.is_empty() || is_moonlight_noise_line(line) {
            continue;
        }
        if seen.insert(line.to_ascii_lowercase()) {
            apps.push(line.to_string());
        }
    }

    if !exit_ok && apps.is_empty() {
        let msg = stderr
            .lines()
            .chain(stdout.lines())
            .map(str::trim)
            .find(|l| !l.is_empty() && !is_moonlight_noise_line(l))
            .unwrap_or("Failed to query apps from host.");
        return ListAppsResult {
            apps: Vec::new(),
            unpaired: false,
            error: Some(msg.to_string()),
        };
    }

    ListAppsResult {
        apps,
        unpaired: false,
        error: None,
    }
}

/// Filter out Moonlight Qt / Qt / SDL diagnostic & progress lines printed to stdout.
fn is_moonlight_noise_line(line: &str) -> bool {
    let l = line.trim();
    if l.is_empty() {
        return true;
    }
    let lower = l.to_ascii_lowercase();
    if lower.starts_with("establishing connection to pc")
        || lower.starts_with("loading app list")
        || lower.starts_with("searching for")
        || lower.starts_with("connecting to")
        || lower.starts_with("qt.")
        || lower.starts_with("qpa.")
        || lower.starts_with("libva ")
        || lower.starts_with("libvdpau ")
        || lower.starts_with("mesa:")
        || lower.starts_with("warning:")
        || lower.starts_with("info:")
    {
        return true;
    }
    if l.len() > 11
        && l.as_bytes()[2] == b':'
        && l.as_bytes()[5] == b':'
        && l[..2].chars().all(|c| c.is_ascii_digit())
        && l[3..5].chars().all(|c| c.is_ascii_digit())
        && l[6..8].chars().all(|c| c.is_ascii_digit())
        && l[8..].trim_start().starts_with('-')
    {
        return true;
    }
    false
}

// ---------------------------------------------------------------------------
// Sunshine host-side apps.json generation, safe merge & backup
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SunshineExportEntry {
    pub omniplay_id: String,
    pub name: String,
    pub cmd: String,
    pub working_dir: Option<String>,
    pub image_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SunshineExportReport {
    pub apps_json_path: String,
    pub backup_path: Option<String>,
    pub exported_count: usize,
    pub preserved_existing_count: usize,
    pub total_apps_count: usize,
}

/// Convert an installed OmniPlay `Game` into a Sunshine app entry if it has
/// a direct launchable executable, command, or store URI.
pub fn game_to_sunshine_entry(game: &Game) -> Option<SunshineExportEntry> {
    if !game.installed {
        return None;
    }
    let cmd = match &game.launch {
        LaunchKind::Native => {
            let exe = game.executable.as_ref()?;
            quote_shell_arg(&exe.to_string_lossy())
        }
        LaunchKind::Command { program, args } => {
            let mut parts = vec![quote_shell_arg(program)];
            for arg in args {
                parts.push(quote_shell_arg(arg));
            }
            parts.join(" ")
        }
        LaunchKind::StoreUri { uri } => {
            #[cfg(target_os = "windows")]
            {
                format!("cmd /c start \"\" {}", quote_shell_arg(uri))
            }
            #[cfg(target_os = "macos")]
            {
                format!("open {}", quote_shell_arg(uri))
            }
            #[cfg(not(any(target_os = "windows", target_os = "macos")))]
            {
                format!("xdg-open {}", quote_shell_arg(uri))
            }
        }
        LaunchKind::Proton { .. }
        | LaunchKind::Umu { .. }
        | LaunchKind::Wine { .. }
        | LaunchKind::MacCompat { .. } => {
            let exe = game.executable.as_ref()?;
            quote_shell_arg(&exe.to_string_lossy())
        }
    };

    let working_dir = game
        .install_dir
        .as_ref()
        .map(|p| p.to_string_lossy().to_string());

    let image_path = game
        .cover
        .as_deref()
        .filter(|c| !c.starts_with("http://") && !c.starts_with("https://") && !c.is_empty())
        .map(String::from);

    Some(SunshineExportEntry {
        omniplay_id: game.id.clone(),
        name: game.title.clone(),
        cmd,
        working_dir,
        image_path,
    })
}

/// Build an entry that launches OmniPlay itself in Big Picture mode from Sunshine.
pub fn omniplay_big_picture_sunshine_entry(omniplay_exe: &Path) -> SunshineExportEntry {
    SunshineExportEntry {
        omniplay_id: "omniplay:big-picture".into(),
        name: "OmniPlay Big Picture".into(),
        cmd: format!(
            "{} --big-picture",
            quote_shell_arg(&omniplay_exe.to_string_lossy())
        ),
        working_dir: omniplay_exe
            .parent()
            .map(|p| p.to_string_lossy().to_string()),
        image_path: None,
    }
}

fn quote_shell_arg(s: &str) -> String {
    if s.is_empty() {
        return "\"\"".into();
    }
    if s.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '\\' | '.' | '_' | '-' | ':'))
    {
        return s.to_string();
    }
    let escaped = s.replace('"', "\\\"");
    format!("\"{escaped}\"")
}

/// Convert a `SunshineExportEntry` to a Sunshine `apps.json` object.
pub fn entry_to_sunshine_json(entry: &SunshineExportEntry) -> Value {
    let mut obj = Map::new();
    obj.insert("name".into(), Value::String(entry.name.clone()));
    obj.insert("cmd".into(), Value::String(entry.cmd.clone()));
    if let Some(ref wd) = entry.working_dir {
        if !wd.is_empty() {
            obj.insert("working-dir".into(), Value::String(wd.clone()));
        }
    }
    if let Some(ref img) = entry.image_path {
        if !img.is_empty() {
            obj.insert("image-path".into(), Value::String(img.clone()));
        }
    }
    obj.insert("auto-detach".into(), Value::Bool(true));
    obj.insert("wait-all".into(), Value::Bool(true));
    obj.insert(
        OMNIPLAY_SUNSHINE_MARKER.into(),
        Value::String(entry.omniplay_id.clone()),
    );
    Value::Object(obj)
}

/// Merge OmniPlay-exported entries into an existing Sunshine `apps.json` value.
pub fn merge_sunshine_apps_json(
    existing_json: Option<&str>,
    entries: &[SunshineExportEntry],
) -> Result<(String, usize, usize, usize), String> {
    let mut root: Map<String, Value> = match existing_json {
        Some(raw) if !raw.trim().is_empty() => serde_json::from_str::<Value>(raw)
            .map_err(|e| format!("Existing Sunshine apps.json is not valid JSON: {e}"))?
            .as_object()
            .cloned()
            .ok_or_else(|| "Existing Sunshine apps.json root must be a JSON object.".to_string())?,
        _ => {
            let mut m = Map::new();
            m.insert("env".into(), json!({}));
            m.insert(
                "apps".into(),
                json!([{ "name": "Desktop", "image-path": "desktop.png" }]),
            );
            m
        }
    };

    if !root.contains_key("env") {
        root.insert("env".into(), json!({}));
    }

    let existing_apps = root
        .get("apps")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut preserved: Vec<Value> = existing_apps
        .into_iter()
        .filter(|app| {
            app.as_object()
                .and_then(|o| o.get(OMNIPLAY_SUNSHINE_MARKER))
                .is_none()
        })
        .collect();

    let preserved_count = preserved.len();
    let mut taken_names: HashSet<String> = preserved
        .iter()
        .filter_map(|v| v.get("name").and_then(|n| n.as_str()))
        .map(|s| s.to_ascii_lowercase())
        .collect();

    let mut exported_count = 0usize;
    for entry in entries {
        let key = entry.name.to_ascii_lowercase();
        if taken_names.contains(&key) {
            continue;
        }
        taken_names.insert(key);
        preserved.push(entry_to_sunshine_json(entry));
        exported_count += 1;
    }

    let total_count = preserved.len();
    root.insert("apps".into(), Value::Array(preserved));

    let formatted =
        serde_json::to_string_pretty(&Value::Object(root)).map_err(|e| e.to_string())?;
    Ok((formatted, exported_count, preserved_count, total_count))
}

/// Safely write Sunshine `apps.json` with a timestamped backup and atomic rename.
pub fn write_sunshine_apps_json_safely(
    apps_json_path: &Path,
    entries: &[SunshineExportEntry],
) -> Result<SunshineExportReport, String> {
    let existing = if apps_json_path.is_file() {
        Some(
            fs::read_to_string(apps_json_path)
                .map_err(|e| format!("Could not read {}: {e}", apps_json_path.display()))?,
        )
    } else {
        None
    };

    let (merged, exported_count, preserved_existing_count, total_apps_count) =
        merge_sunshine_apps_json(existing.as_deref(), entries)?;

    if let Some(parent) = apps_json_path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create {}: {e}", parent.display()))?;
    }

    let backup_path = if let Some(ref orig) = existing {
        let ts = unix_now();
        let file_name = apps_json_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("apps.json");
        let backup = apps_json_path.with_file_name(format!("{file_name}.omniplay-backup-{ts}"));
        fs::write(&backup, orig)
            .map_err(|e| format!("Could not write backup {}: {e}", backup.display()))?;
        Some(backup.to_string_lossy().to_string())
    } else {
        None
    };

    let tmp_name = format!(
        "{}.omniplay-tmp-{}",
        apps_json_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("apps.json"),
        std::process::id()
    );
    let tmp_path = apps_json_path.with_file_name(tmp_name);
    fs::write(&tmp_path, merged.as_bytes())
        .map_err(|e| format!("Could not write temporary file {}: {e}", tmp_path.display()))?;
    if let Err(e) = fs::rename(&tmp_path, apps_json_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "Could not replace {} (check file permissions — on Windows Sunshine in Program Files may require running as Administrator or choosing a user-writable config path): {e}",
            apps_json_path.display()
        ));
    }

    Ok(SunshineExportReport {
        apps_json_path: apps_json_path.to_string_lossy().to_string(),
        backup_path,
        exported_count,
        preserved_existing_count,
        total_apps_count,
    })
}

/// Remove all OmniPlay-managed entries from Sunshine `apps.json` (with backup).
pub fn remove_omniplay_from_sunshine_apps_json(
    apps_json_path: &Path,
) -> Result<SunshineExportReport, String> {
    write_sunshine_apps_json_safely(apps_json_path, &[])
}

// ---------------------------------------------------------------------------
// Generic remote co-op session (existing model)
// ---------------------------------------------------------------------------

/// A generic remote co-op session: the host runs the game, guests
/// watch the stream and their controllers appear as local pads.
/// Transport (WebRTC/Moonlight) is roadmap; the session rules and
/// input-slot assignment live here and are tested.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoopSession {
    pub game_id: String,
    pub host: String,
    /// Guest names in controller-slot order (slot 2, 3, 4...).
    pub guests: Vec<String>,
    pub max_players: usize,
}

impl CoopSession {
    pub fn join(&mut self, guest: &str) -> Result<usize, String> {
        if self.guests.iter().any(|g| g == guest) {
            return Err("already in session".to_string());
        }
        if 1 + self.guests.len() >= self.max_players {
            return Err("session full".to_string());
        }
        self.guests.push(guest.to_string());
        Ok(self.guests.len() + 1) // controller slot number
    }

    pub fn leave(&mut self, guest: &str) {
        self.guests.retain(|g| g != guest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Store;

    #[test]
    fn bitrate_respects_wifi() {
        assert_eq!(recommended_bitrate_mbps(StreamQuality::Balanced, 200), 25);
        assert_eq!(recommended_bitrate_mbps(StreamQuality::Max, 50), 35);
        assert_eq!(recommended_bitrate_mbps(StreamQuality::Saver, 4), 5);
    }

    #[test]
    fn wol_packet_shape() {
        let packet = wake_on_lan_packet("aa:bb:cc:dd:ee:ff").unwrap();
        assert_eq!(packet.len(), 102);
        assert!(packet[..6].iter().all(|b| *b == 0xFF));
        assert_eq!(&packet[6..12], &[0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF]);
        assert!(wake_on_lan_packet("not-a-mac").is_none());
    }

    #[test]
    fn coop_slots() {
        let mut session = CoopSession {
            game_id: "steam:1".into(),
            host: "Alex".into(),
            guests: vec![],
            max_players: 3,
        };
        assert_eq!(session.join("Sam").unwrap(), 2);
        assert_eq!(session.join("Jo").unwrap(), 3);
        assert!(session.join("Kim").is_err());
        session.leave("Sam");
        assert_eq!(session.join("Kim").unwrap(), 3);
    }

    #[test]
    fn host_address_validation_blocks_injection() {
        assert!(validate_host_address("192.168.1.42").is_ok());
        assert!(validate_host_address("gaming-pc.local").is_ok());
        assert!(validate_host_address("fe80::1").is_ok());
        assert!(validate_host_address("").is_err());
        assert!(validate_host_address("--help").is_err());
        assert!(validate_host_address("192.168.1.1; rm -rf /").is_err());
        assert!(validate_host_address("host name").is_err());
        assert!(validate_host_address("[fe80::1]:47989").is_ok());
        assert!(validate_host_address("pc.local:47989").is_ok());
        for bad in ["pc/../../x", "pc?x=1", "pc\nname", "[]", "pc\"name"] {
            assert!(validate_host_address(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn pin_validation_and_generation() {
        assert_eq!(validate_pair_pin("0429").unwrap(), "0429");
        assert!(validate_pair_pin("123").is_err());
        assert!(validate_pair_pin("12ab").is_err());
        let generated = generate_pair_pin();
        assert_eq!(generated.len(), 4);
        assert!(generated.chars().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn build_cli_args_native_and_flatpak() {
        let native = MoonlightDetection::native("/usr/bin/moonlight-qt");
        let flatpak = MoonlightDetection::flatpak("/usr/bin/flatpak");

        let pair = build_pair_args(&flatpak, "192.168.1.42", Some("4821")).unwrap();
        assert_eq!(
            pair,
            vec![
                "run",
                MOONLIGHT_FLATPAK_ID,
                "pair",
                "--pin",
                "4821",
                "192.168.1.42"
            ]
        );

        let list = build_list_args(&native, "gaming-pc.local").unwrap();
        assert_eq!(list, vec!["list", "gaming-pc.local"]);

        let host = StreamHost {
            id: "pc".into(),
            name: "Gaming PC".into(),
            address: "192.168.1.42".into(),
            mac: None,
            quality: StreamQuality::Balanced,
            resolution: Some("1080p".into()),
            fps: Some(120),
            bitrate_kbps: Some(40_000),
            fullscreen: true,
            audio_on_host: false,
            paired: true,
            apps: vec![],
            last_refreshed_unix: None,
        };
        let stream = build_stream_args(&native, &host, "Cyberpunk 2077").unwrap();
        assert_eq!(
            stream,
            vec![
                "stream",
                "--1080",
                "--fps",
                "120",
                "--bitrate",
                "40000",
                "--display-mode",
                "fullscreen",
                "--no-audio-on-host",
                "192.168.1.42",
                "Cyberpunk 2077"
            ]
        );
    }

    #[test]
    fn parse_moonlight_list_filters_noise_and_dedups() {
        let stdout = concat!(
            "00:00:00 - Qt Info: Starting Moonlight\n",
            "Establishing connection to PC...\n",
            "Loading app list...\n",
            "Desktop\n",
            "Steam Big Picture\n",
            "Cyberpunk 2077\n",
            "desktop\n",
            "Hades II\n"
        );
        let res = parse_list_apps_output(stdout, "", true);
        assert!(!res.unpaired);
        assert!(res.error.is_none());
        assert_eq!(
            res.apps,
            vec!["Desktop", "Steam Big Picture", "Cyberpunk 2077", "Hades II"]
        );
    }

    #[test]
    fn parse_moonlight_list_detects_unpaired_and_errors() {
        let res = parse_list_apps_output(
            "",
            "Computer GAMING-PC has not been paired. Please pair it first.\n",
            false,
        );
        assert!(res.unpaired);
        assert!(res.apps.is_empty());
        assert!(res.error.is_some());

        let err = parse_list_apps_output("", "Failed to connect to 192.168.1.99\n", false);
        assert!(!err.unpaired);
        assert!(err.error.unwrap().contains("Failed to connect"));
    }

    #[test]
    fn parse_moonlight_pair_output_variants() {
        let already = parse_pair_output("GAMING-PC is already paired\n", "", true);
        assert!(already.already_paired);
        assert!(already.paired);

        let with_pin = parse_pair_output("Please enter PIN 7391 on your host PC\n", "", false);
        assert!(!with_pin.paired);
        assert_eq!(with_pin.pin.as_deref(), Some("7391"));

        let ok = parse_pair_output("Successfully paired with GAMING-PC\n", "", true);
        assert!(ok.paired);
        assert!(!ok.already_paired);
    }

    #[test]
    fn merge_sunshine_apps_json_preserves_user_entries_and_is_idempotent() {
        let existing = r#"{
  "env": { "PATH": "$(PATH):/usr/local/bin" },
  "apps": [
    { "name": "Desktop", "image-path": "desktop.png" },
    { "name": "Hades II", "cmd": "/custom/hades" },
    { "name": "Old OmniPlay Game", "cmd": "/old", "_omniplay_id": "manual:old" }
  ]
}"#;
        let entries = vec![
            SunshineExportEntry {
                omniplay_id: "manual:hades".into(),
                name: "Hades II".into(),
                cmd: "/omniplay/hades".into(),
                working_dir: None,
                image_path: None,
            },
            SunshineExportEntry {
                omniplay_id: "manual:celeste".into(),
                name: "Celeste".into(),
                cmd: "/games/celeste/Celeste".into(),
                working_dir: Some("/games/celeste".into()),
                image_path: Some("/covers/celeste.png".into()),
            },
        ];

        let (merged, exported, preserved, total) =
            merge_sunshine_apps_json(Some(existing), &entries).unwrap();
        assert_eq!(preserved, 2);
        assert_eq!(exported, 1);
        assert_eq!(total, 3);

        let v: Value = serde_json::from_str(&merged).unwrap();
        assert_eq!(v["env"]["PATH"], "$(PATH):/usr/local/bin");
        let apps = v["apps"].as_array().unwrap();
        assert_eq!(apps.len(), 3);
        assert_eq!(apps[1]["cmd"], "/custom/hades");
        assert_eq!(apps[2]["name"], "Celeste");
        assert_eq!(apps[2][OMNIPLAY_SUNSHINE_MARKER], "manual:celeste");

        let (_, exported2, preserved2, total2) =
            merge_sunshine_apps_json(Some(&merged), &entries).unwrap();
        assert_eq!(preserved2, 2);
        assert_eq!(exported2, 1);
        assert_eq!(total2, 3);
    }

    #[test]
    fn write_sunshine_apps_json_creates_backup_and_can_clean_up() {
        let dir = std::env::temp_dir().join(format!(
            "omniplay-sunshine-test-{}-{}",
            std::process::id(),
            unix_now()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("apps.json");
        let initial = r#"{"env":{},"apps":[{"name":"Desktop"}]}"#;
        fs::write(&path, initial).unwrap();

        let entry = SunshineExportEntry {
            omniplay_id: "steam:620".into(),
            name: "Portal 2".into(),
            cmd: "/usr/bin/portal2".into(),
            working_dir: Some("/games/portal2".into()),
            image_path: None,
        };
        let report = write_sunshine_apps_json_safely(&path, &[entry]).unwrap();
        assert_eq!(report.exported_count, 1);
        assert_eq!(report.preserved_existing_count, 1);
        assert_eq!(report.total_apps_count, 2);
        let backup = PathBuf::from(report.backup_path.as_ref().unwrap());
        assert!(backup.is_file());
        assert_eq!(fs::read_to_string(&backup).unwrap(), initial);

        let cleaned = remove_omniplay_from_sunshine_apps_json(&path).unwrap();
        assert_eq!(cleaned.exported_count, 0);
        assert_eq!(cleaned.total_apps_count, 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn game_to_sunshine_entry_converts_installed_games() {
        let mut game = Game::new(Store::Manual, "hollow", "Hollow Knight");
        game.installed = true;
        game.install_dir = Some(PathBuf::from("/games/Hollow Knight"));
        game.executable = Some(PathBuf::from("/games/Hollow Knight/hollow_knight"));
        game.launch = LaunchKind::Native;
        game.cover = Some("/covers/hk.png".into());

        let entry = game_to_sunshine_entry(&game).unwrap();
        assert_eq!(entry.name, "Hollow Knight");
        assert_eq!(entry.cmd, "\"/games/Hollow Knight/hollow_knight\"");
        assert_eq!(entry.working_dir.as_deref(), Some("/games/Hollow Knight"));
        assert_eq!(entry.image_path.as_deref(), Some("/covers/hk.png"));
    }

    #[test]
    fn store_migrates_legacy_host_once() {
        let mut store = StreamingStore::default();
        assert!(store.migrate_legacy_host(Some("192.168.1.42"), Some("AA:BB:CC:DD:EE:FF")));
        assert_eq!(store.hosts.len(), 1);
        assert_eq!(store.hosts[0].address, "192.168.1.42");
        assert_eq!(store.hosts[0].mac.as_deref(), Some("AA:BB:CC:DD:EE:FF"));
        assert!(!store.migrate_legacy_host(Some("192.168.1.42"), None));
        assert_eq!(store.hosts.len(), 1);
    }
}
