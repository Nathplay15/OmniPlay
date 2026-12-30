//! Safe, driver-free OS controls for the Handheld Quick Menu:
//! battery %, Wi-Fi status, audio volume, display brightness
//! (WMI WmiMonitorBrightnessMethods on Windows, /sys/class/backlight on Linux),
//! Windows power mode overlays (PowerSetActiveOverlayScheme), and screenshots.

#[cfg(any(target_os = "windows", target_os = "linux"))]
use omniplay_core::handheld::{clamp_brightness, power_mode_label};
use omniplay_core::handheld::{clamp_volume, PowerMode};
use serde::Serialize;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Serialize)]
pub struct QuickSystemStatus {
    pub battery_percent: Option<u8>,
    pub charging: bool,
    pub wifi_connected: bool,
    pub wifi_ssid: Option<String>,
    pub volume_percent: Option<u8>,
    pub volume_muted: bool,
    pub brightness_percent: Option<u8>,
    pub power_mode: String,
    pub brightness_supported: bool,
    pub volume_supported: bool,
    pub power_mode_supported: bool,
}

fn screenshots_dir() -> PathBuf {
    let base = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(|h| PathBuf::from(h).join("Pictures"))
        .unwrap_or_else(omniplay_core::config_dir);
    base.join("OmniPlay Screenshots")
}

fn unique_screenshot_path(dir: &std::path::Path) -> PathBuf {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut dest = dir.join(format!("omniplay-{timestamp}.png"));
    let mut n = 1u64;
    while dest.symlink_metadata().is_ok() {
        dest = dir.join(format!("omniplay-{timestamp}-{n}.png"));
        n += 1;
    }
    dest
}

// ---- Windows implementation -----------------------------------------

#[cfg(target_os = "windows")]
mod platform {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    #[repr(C)]
    struct SystemPowerStatus {
        ac_line_status: u8,
        battery_flag: u8,
        battery_life_percent: u8,
        system_status_flag: u8,
        battery_life_time: u32,
        battery_full_life_time: u32,
    }

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemPowerStatus(lpSystemPowerStatus: *mut SystemPowerStatus) -> i32;
    }

    // These power mode functions are exported by powrprof.dll at runtime,
    // but the Windows SDK import library does not provide them for linking.
    type PowerProc = unsafe extern "system" fn() -> isize;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryExW(
            lpLibFileName: *const u16,
            hFile: *mut std::ffi::c_void,
            dwFlags: u32,
        ) -> *mut std::ffi::c_void;
        fn GetProcAddress(
            hModule: *mut std::ffi::c_void,
            lpProcName: *const std::ffi::c_char,
        ) -> Option<PowerProc>;
    }

    const ERROR_PROC_NOT_FOUND: u32 = 127;

    fn power_overlay_proc(name: &std::ffi::CStr) -> Option<PowerProc> {
        const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x0000_0800;
        static MODULE: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        // Keep the system library loaded for the lifetime of the process.
        let module = *MODULE.get_or_init(|| {
            let dll: Vec<u16> = "powrprof.dll"
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            unsafe {
                LoadLibraryExW(
                    dll.as_ptr(),
                    std::ptr::null_mut(),
                    LOAD_LIBRARY_SEARCH_SYSTEM32,
                ) as usize
            }
        });
        if module == 0 {
            return None;
        }
        unsafe { GetProcAddress(module as *mut std::ffi::c_void, name.as_ptr()) }
    }

    #[allow(non_snake_case)]
    unsafe fn PowerSetActiveOverlayScheme(overlay: *const Guid) -> u32 {
        match power_overlay_proc(c"PowerSetActiveOverlayScheme") {
            Some(proc) => {
                let f = unsafe {
                    std::mem::transmute::<PowerProc, unsafe extern "system" fn(*const Guid) -> u32>(
                        proc,
                    )
                };
                unsafe { f(overlay) }
            }
            None => ERROR_PROC_NOT_FOUND,
        }
    }

    #[allow(non_snake_case)]
    unsafe fn PowerGetEffectiveOverlayScheme(effective: *mut Guid) -> u32 {
        match power_overlay_proc(c"PowerGetEffectiveOverlayScheme") {
            Some(proc) => {
                let f = unsafe {
                    std::mem::transmute::<PowerProc, unsafe extern "system" fn(*mut Guid) -> u32>(
                        proc,
                    )
                };
                unsafe { f(effective) }
            }
            None => ERROR_PROC_NOT_FOUND,
        }
    }

    fn guid_for_mode(mode: PowerMode) -> Guid {
        match mode {
            // 961cc777-2547-4f9d-8174-7d86181b8a7a (Better Battery / Power Efficiency)
            PowerMode::Eco => Guid {
                data1: 0x961cc777,
                data2: 0x2547,
                data3: 0x4f9d,
                data4: [0x81, 0x74, 0x7d, 0x86, 0x18, 0x1b, 0x8a, 0x7a],
            },
            // 00000000-0000-0000-0000-000000000000 (Balanced)
            PowerMode::Balanced => Guid {
                data1: 0,
                data2: 0,
                data3: 0,
                data4: [0; 8],
            },
            // ded574b5-45a0-4f42-8737-46345c09c238 (Best Performance)
            PowerMode::Turbo => Guid {
                data1: 0xded574b5,
                data2: 0x45a0,
                data3: 0x4f42,
                data4: [0x87, 0x37, 0x46, 0x34, 0x5c, 0x09, 0xc2, 0x38],
            },
        }
    }

    fn ps(script: &str) -> Option<String> {
        let out = Command::new("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                script,
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        if out.status.success() {
            Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
        } else {
            None
        }
    }

    fn read_battery() -> (Option<u8>, bool) {
        let mut st = SystemPowerStatus {
            ac_line_status: 255,
            battery_flag: 255,
            battery_life_percent: 255,
            system_status_flag: 0,
            battery_life_time: u32::MAX,
            battery_full_life_time: u32::MAX,
        };
        let ok = unsafe { GetSystemPowerStatus(&mut st) } != 0;
        if !ok {
            return (None, false);
        }
        let pct = if st.battery_life_percent <= 100 {
            Some(st.battery_life_percent)
        } else {
            None
        };
        let charging = st.ac_line_status == 1 || (st.battery_flag & 8) != 0;
        (pct, charging)
    }

    fn read_wifi() -> (bool, Option<String>) {
        let out = Command::new("netsh")
            .args(["wlan", "show", "interfaces"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        let Ok(out) = out else {
            return (false, None);
        };
        let text = String::from_utf8_lossy(&out.stdout);
        let mut connected = false;
        let mut ssid = None;
        for line in text.lines() {
            let trimmed = line.trim();
            if let Some((k, v)) = trimmed.split_once(':') {
                let key = k.trim().to_ascii_lowercase();
                let val = v.trim();
                if key == "state"
                    && val.to_ascii_lowercase().contains("connected")
                    && !val.to_ascii_lowercase().contains("disconnected")
                {
                    connected = true;
                } else if key == "ssid" && !val.is_empty() {
                    ssid = Some(val.to_string());
                }
            }
        }
        (connected, ssid)
    }

    fn read_brightness() -> Option<u8> {
        let txt = ps(
            "(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness -ErrorAction SilentlyContinue | Select-Object -First 1).CurrentBrightness",
        )?;
        txt.parse::<u8>().ok()
    }

    fn read_power_mode() -> String {
        let mut g = Guid {
            data1: 0,
            data2: 0,
            data3: 0,
            data4: [0; 8],
        };
        let rc = unsafe { PowerGetEffectiveOverlayScheme(&mut g) };
        if rc == 0 {
            if g.data1 == 0x961cc777 {
                return "eco".to_string();
            }
            if g.data1 == 0xded574b5 {
                return "turbo".to_string();
            }
        }
        "balanced".to_string()
    }

    pub fn quick_status() -> QuickSystemStatus {
        let (battery_percent, charging) = read_battery();
        let (wifi_connected, wifi_ssid) = read_wifi();
        let brightness_percent = read_brightness();
        QuickSystemStatus {
            battery_percent,
            charging,
            wifi_connected,
            wifi_ssid,
            volume_percent: None,
            volume_muted: false,
            brightness_percent,
            power_mode: read_power_mode(),
            brightness_supported: brightness_percent.is_some(),
            volume_supported: true,
            power_mode_supported: power_overlay_proc(c"PowerSetActiveOverlayScheme").is_some()
                && power_overlay_proc(c"PowerGetEffectiveOverlayScheme").is_some(),
        }
    }

    pub fn set_brightness(percent: u8) -> Result<u8, String> {
        let v = clamp_brightness(percent);
        let script = format!(
            "$m = Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods -ErrorAction Stop | Select-Object -First 1; Invoke-CimMethod -InputObject $m -MethodName WmiSetBrightness -Arguments @{{ Timeout = [uint32]1; Brightness = [byte]{v} }} | Out-Null"
        );
        ps(&script).ok_or_else(|| {
            "Display brightness control is not supported on this monitor.".to_string()
        })?;
        Ok(v)
    }

    pub fn set_volume(percent: u8, muted: Option<bool>) -> Result<u8, String> {
        let v = clamp_volume(percent);
        let scalar = (v as f32) / 100.0;
        let mute_cmd = match muted {
            Some(true) => "$ep.SetMute($true, [Guid]::Empty) | Out-Null;",
            Some(false) => "$ep.SetMute($false, [Guid]::Empty) | Out-Null;",
            None => "",
        };
        let script = format!(
            r#"Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
[Guid("5CDF2C82-841E-4546-9722-0CF74078229A"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IAudioEndpointVolume {{
  int _0(); int _1(); int _2(); int _3();
  int SetMasterVolumeLevelScalar(float fLevel, Guid pguidEventContext);
  int _5(); int GetMasterVolumeLevelScalar(out float pfLevel);
  int _7(); int _8(); int _9(); int _10();
  int SetMute([MarshalAs(UnmanagedType.Bool)] bool bMute, Guid pguidEventContext);
}}
[Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IMMDevice {{
  int Activate(ref Guid iid, int dwClsCtx, IntPtr pActivationParams, [MarshalAs(UnmanagedType.IUnknown)] out object ppInterface);
}}
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IMMDeviceEnumerator {{
  int _0();
  int GetDefaultAudioEndpoint(int dataFlow, int role, out IMMDevice ppEndpoint);
}}
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")]
public class MMDeviceEnumeratorComObject {{}}
"@ -ErrorAction SilentlyContinue
$enum = (New-Object MMDeviceEnumeratorComObject) -as [IMMDeviceEnumerator]
$dev = $null; $enum.GetDefaultAudioEndpoint(0, 1, [ref]$dev) | Out-Null
$iid = [Guid]"5CDF2C82-841E-4546-9722-0CF74078229A"
$obj = $null; $dev.Activate([ref]$iid, 23, [IntPtr]::Zero, [ref]$obj) | Out-Null
$ep = $obj -as [IAudioEndpointVolume]
$ep.SetMasterVolumeLevelScalar([float]{scalar:.3}, [Guid]::Empty) | Out-Null
{mute_cmd}"#
        );
        ps(&script).ok_or_else(|| "Could not adjust Windows master volume.".to_string())?;
        Ok(v)
    }

    pub fn set_power_mode(mode: PowerMode) -> Result<String, String> {
        let g = guid_for_mode(mode);
        let rc = unsafe { PowerSetActiveOverlayScheme(&g) };
        if rc == 0 {
            Ok(power_mode_label(mode).to_string())
        } else {
            Err(format!("PowerSetActiveOverlayScheme returned error {rc}"))
        }
    }

    pub fn take_screenshot() -> Result<String, String> {
        let dir = screenshots_dir();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let dest = unique_screenshot_path(&dir);
        let escaped = dest.to_string_lossy().replace("'", "''");
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms,System.Drawing; $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $bmp = New-Object System.Drawing.Bitmap $b.Width,$b.Height; $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($b.Location,[System.Drawing.Point]::Empty,$b.Size); $bmp.Save('{escaped}',[System.Drawing.Imaging.ImageFormat]::Png); $g.Dispose(); $bmp.Dispose()"
        );
        ps(&script).ok_or_else(|| "Could not capture screenshot.".to_string())?;
        Ok(dest.to_string_lossy().to_string())
    }
}

// ---- Linux implementation -------------------------------------------

#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use std::process::Command;

    fn read_battery() -> (Option<u8>, bool) {
        let Ok(entries) = std::fs::read_dir("/sys/class/power_supply") else {
            return (None, false);
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("BAT") {
                continue;
            }
            let p = entry.path();
            let pct = std::fs::read_to_string(p.join("capacity"))
                .ok()
                .and_then(|s| s.trim().parse::<u8>().ok());
            let status = std::fs::read_to_string(p.join("status"))
                .unwrap_or_default()
                .trim()
                .to_ascii_lowercase();
            let charging = status == "charging" || status == "full";
            if pct.is_some() {
                return (pct, charging);
            }
        }
        (None, false)
    }

    fn read_wifi() -> (bool, Option<String>) {
        if let Ok(out) = Command::new("nmcli")
            .args(["-t", "-f", "ACTIVE,SSID", "dev", "wifi"])
            .output()
        {
            if out.status.success() {
                for line in String::from_utf8_lossy(&out.stdout).lines() {
                    if let Some(ssid) = line.strip_prefix("yes:") {
                        return (
                            true,
                            if ssid.is_empty() {
                                None
                            } else {
                                Some(ssid.to_string())
                            },
                        );
                    }
                }
            }
        }
        if let Ok(entries) = std::fs::read_dir("/sys/class/net") {
            for e in entries.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if n.starts_with("wl") {
                    let up = std::fs::read_to_string(e.path().join("operstate"))
                        .map(|s| s.trim() == "up")
                        .unwrap_or(false);
                    if up {
                        return (true, None);
                    }
                }
            }
        }
        (false, None)
    }

    enum DbusArg<'a> {
        Str(&'a str),
        Int(i32),
        Uint(u32),
    }

    /// True when OmniPlay runs inside its Flatpak sandbox.
    fn in_flatpak() -> bool {
        std::env::var_os("FLATPAK_ID").is_some() || std::path::Path::new("/.flatpak-info").exists()
    }

    /// Builds a desktop command. With `sandboxed` the host copy is used
    /// through `flatpak-spawn --host`, which the manifest already allows with
    /// `--talk-name=org.freedesktop.Flatpak` to launch host Steam/Proton.
    /// Native installs run the command directly and never touch flatpak-spawn.
    fn tool_command(sandboxed: bool, program: &str, args: &[&str]) -> Command {
        let mut cmd = if sandboxed {
            let mut host = Command::new("flatpak-spawn");
            host.args(["--host", "--"]).arg(program);
            host
        } else {
            Command::new(program)
        };
        cmd.args(args);
        cmd
    }

    fn succeeded(out: &std::io::Result<std::process::Output>) -> bool {
        matches!(out, Ok(o) if o.status.success())
    }

    /// Runs a desktop command and returns its output.
    ///
    /// Inside the Flatpak sandbox the command runs in the sandbox first: the
    /// GNOME runtime ships `pactl`, which reaches the host audio server
    /// through `--socket=pulseaudio`. The runtime lacks wpctl,
    /// brightnessctl, powerprofilesctl and screenshot tools, so when the
    /// sandbox attempt cannot start or fails, the host copy is tried through
    /// `flatpak-spawn --host`. Native installs only run the command directly.
    fn tool_output(program: &str, args: &[&str]) -> std::io::Result<std::process::Output> {
        let local = Command::new(program).args(args).output();
        if in_flatpak() && !succeeded(&local) {
            let host = tool_command(true, program, args).output();
            if succeeded(&host) || local.is_err() {
                return host;
            }
        }
        local
    }

    fn tool_succeeds(program: &str, args: &[&str]) -> bool {
        succeeded(&tool_output(program, args))
    }

    /// Parses `pactl get-sink-volume` output, e.g.
    /// "Volume: front-left: 45875 /  70% / -9.29 dB,   front-right: ...".
    /// The first channel percentage is used; values above 100% are clamped.
    fn parse_pactl_volume(text: &str) -> Option<u8> {
        text.split_whitespace().find_map(|tok| {
            let pct = tok.strip_suffix('%')?.trim_start_matches('/');
            pct.parse::<u32>().ok().map(|v| v.min(100) as u8)
        })
    }

    /// Parses `pactl get-sink-mute` output ("Mute: yes" / "Mute: no").
    fn parse_pactl_mute(text: &str) -> bool {
        text.lines()
            .find_map(|l| l.trim().strip_prefix("Mute:"))
            .map(|v| v.trim().eq_ignore_ascii_case("yes"))
            .unwrap_or(false)
    }

    fn kde_session() -> bool {
        [
            "XDG_CURRENT_DESKTOP",
            "XDG_SESSION_DESKTOP",
            "DESKTOP_SESSION",
        ]
        .iter()
        .filter_map(|key| std::env::var(key).ok())
        .any(|v| {
            let v = v.to_ascii_lowercase();
            v.contains("kde") || v.contains("plasma")
        })
    }

    enum DbusOutput {
        Json(serde_json::Value),
        Text(String),
    }

    fn dbus_call(
        session: bool,
        service: &str,
        path: &str,
        interface: &str,
        method: &str,
        args: &[DbusArg<'_>],
    ) -> Option<DbusOutput> {
        let signature: String = args
            .iter()
            .map(|a| match a {
                DbusArg::Str(_) => 's',
                DbusArg::Int(_) => 'i',
                DbusArg::Uint(_) => 'u',
            })
            .collect();
        let mut busctl = Command::new("busctl");
        busctl
            .args([
                if session { "--user" } else { "--system" },
                "--json=short",
                "--timeout=3",
                "call",
                service,
                path,
                interface,
                method,
            ])
            .arg(signature);
        for arg in args {
            match arg {
                DbusArg::Str(v) => busctl.arg(v),
                DbusArg::Int(v) => busctl.arg(v.to_string()),
                DbusArg::Uint(v) => busctl.arg(v.to_string()),
            };
        }
        match busctl.output() {
            Ok(out) if out.status.success() => {
                if out.stdout.iter().all(u8::is_ascii_whitespace) {
                    return Some(DbusOutput::Json(serde_json::Value::Null));
                }
                let value: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
                return Some(DbusOutput::Json(value["data"][0].clone()));
            }
            Ok(_) => return None,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return None,
        }

        let mut gdbus = Command::new("gdbus");
        gdbus.args([
            "call",
            if session { "--session" } else { "--system" },
            "--timeout",
            "3",
            "--dest",
            service,
            "--object-path",
            path,
            "--method",
            &format!("{interface}.{method}"),
        ]);
        for arg in args {
            match arg {
                // Single-quoted GVariant strings; reject characters that would
                // change the literal. All callers pass system identifiers.
                DbusArg::Str(v) => {
                    if v.contains(['\'', '\\', '\n', '\r']) {
                        return None;
                    }
                    gdbus.arg(format!("'{v}'"))
                }
                DbusArg::Int(v) => gdbus.arg(format!("int32 {v}")),
                DbusArg::Uint(v) => gdbus.arg(format!("uint32 {v}")),
            };
        }
        let out = gdbus.output().ok()?;
        if out.status.success() {
            Some(DbusOutput::Text(
                String::from_utf8_lossy(&out.stdout).trim().to_string(),
            ))
        } else {
            None
        }
    }

    const KDE_SERVICE: &str = "org.kde.Solid.PowerManagement";

    struct KdeDisplay {
        path: String,
        brightness: i32,
        max: i32,
        internal: bool,
        legacy: bool,
    }

    fn unwrap_dbus(mut value: &serde_json::Value) -> &serde_json::Value {
        while value.is_object() && value.get("data").is_some() {
            value = &value["data"];
        }
        value
    }

    fn text_property<'a>(text: &'a str, key: &str) -> Option<&'a str> {
        let rest = text.split(&format!("'{key}': <")).nth(1)?;
        rest.split('>').next()
    }

    fn kde_displays() -> Vec<KdeDisplay> {
        let Some(list) = dbus_call(
            true,
            KDE_SERVICE,
            "/org/kde/ScreenBrightness",
            "org.freedesktop.DBus.Properties",
            "Get",
            &[
                DbusArg::Str("org.kde.ScreenBrightness"),
                DbusArg::Str("DisplaysDBusNames"),
            ],
        ) else {
            return kde_legacy_display().into_iter().collect();
        };
        let names: Vec<String> = match list {
            DbusOutput::Json(v) => unwrap_dbus(&v)
                .as_array()
                .map(|a| {
                    a.iter()
                        .filter_map(|n| n.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default(),
            DbusOutput::Text(t) => t
                .split('\'')
                .enumerate()
                .filter(|&(i, _n)| i % 2 == 1)
                .map(|(_i, n)| n.to_string())
                .collect(),
        };
        let mut displays = Vec::new();
        for name in names {
            if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                continue;
            }
            let path = format!("/org/kde/ScreenBrightness/{name}");
            let Some(props) = dbus_call(
                true,
                KDE_SERVICE,
                &path,
                "org.freedesktop.DBus.Properties",
                "GetAll",
                &[DbusArg::Str("org.kde.ScreenBrightness.Display")],
            ) else {
                continue;
            };
            let parsed = match props {
                DbusOutput::Json(v) => {
                    let brightness = unwrap_dbus(&v["Brightness"]).as_i64();
                    let max = unwrap_dbus(&v["MaxBrightness"]).as_i64();
                    let internal = unwrap_dbus(&v["IsInternal"]).as_bool().unwrap_or(false);
                    brightness.zip(max).map(|(b, m)| (b, m, internal))
                }
                DbusOutput::Text(t) => {
                    let brightness = text_property(&t, "Brightness").and_then(|v| v.parse().ok());
                    let max = text_property(&t, "MaxBrightness").and_then(|v| v.parse().ok());
                    let internal = text_property(&t, "IsInternal") == Some("true");
                    brightness.zip(max).map(|(b, m)| (b, m, internal))
                }
            };
            if let Some((brightness, max, internal)) = parsed {
                if max > 0 && max <= i32::MAX as i64 {
                    displays.push(KdeDisplay {
                        path,
                        brightness: brightness.clamp(0, max) as i32,
                        max: max as i32,
                        internal,
                        legacy: false,
                    });
                }
            }
        }
        displays.sort_by_key(|d| !d.internal);
        displays
    }

    const KDE_LEGACY_PATH: &str = "/org/kde/Solid/PowerManagement/Actions/BrightnessControl";
    const KDE_LEGACY_IFACE: &str = "org.kde.Solid.PowerManagement.Actions.BrightnessControl";

    fn kde_legacy_display() -> Option<KdeDisplay> {
        let read = |method: &str| -> Option<i32> {
            let value = match dbus_call(
                true,
                KDE_SERVICE,
                KDE_LEGACY_PATH,
                KDE_LEGACY_IFACE,
                method,
                &[],
            )? {
                DbusOutput::Json(v) => v.as_i64()?,
                DbusOutput::Text(t) => t
                    .trim_start_matches('(')
                    .split([',', ')'])
                    .next()?
                    .trim()
                    .parse()
                    .ok()?,
            };
            i32::try_from(value).ok()
        };
        let max = read("brightnessMax")?;
        let brightness = read("brightness")?;
        (max > 0).then(|| KdeDisplay {
            path: KDE_LEGACY_PATH.to_string(),
            brightness: brightness.clamp(0, max),
            max,
            internal: true,
            legacy: true,
        })
    }

    fn scaled_brightness(max: u32, percent: u8) -> u32 {
        ((u64::from(max) * u64::from(percent) + 50) / 100) as u32
    }

    fn set_kde_brightness(percent: u8) -> bool {
        let mut changed = false;
        for display in kde_displays() {
            let value = scaled_brightness(display.max as u32, percent).max(1) as i32;
            let result = if display.legacy {
                dbus_call(
                    true,
                    KDE_SERVICE,
                    &display.path,
                    KDE_LEGACY_IFACE,
                    "setBrightnessSilent",
                    &[DbusArg::Int(value)],
                )
            } else {
                dbus_call(
                    true,
                    KDE_SERVICE,
                    &display.path,
                    "org.kde.ScreenBrightness.Display",
                    "SetBrightness",
                    &[DbusArg::Int(value), DbusArg::Uint(1)],
                )
            };
            changed |= result.is_some();
        }
        changed
    }

    fn set_logind_brightness(percent: u8) -> bool {
        let Ok(entries) = std::fs::read_dir("/sys/class/backlight") else {
            return false;
        };
        for entry in entries.flatten() {
            let max = std::fs::read_to_string(entry.path().join("max_brightness"))
                .ok()
                .and_then(|s| s.trim().parse::<u32>().ok());
            let Some(max) = max.filter(|m| *m > 0) else {
                continue;
            };
            let name = entry.file_name().to_string_lossy().to_string();
            let value = scaled_brightness(max, percent).max(1);
            return dbus_call(
                false,
                "org.freedesktop.login1",
                "/org/freedesktop/login1/session/auto",
                "org.freedesktop.login1.Session",
                "SetBrightness",
                &[
                    DbusArg::Str("backlight"),
                    DbusArg::Str(&name),
                    DbusArg::Uint(value),
                ],
            )
            .is_some();
        }
        false
    }

    fn read_sysfs_brightness() -> Option<u8> {
        let entries = std::fs::read_dir("/sys/class/backlight").ok()?;
        for e in entries.flatten() {
            let p = e.path();
            let cur = std::fs::read_to_string(p.join("brightness"))
                .ok()
                .and_then(|s| s.trim().parse::<f64>().ok());
            let max = std::fs::read_to_string(p.join("max_brightness"))
                .ok()
                .and_then(|s| s.trim().parse::<f64>().ok());
            if let (Some(c), Some(m)) = (cur, max) {
                if m > 0.0 {
                    return Some(((c / m) * 100.0).round().clamp(0.0, 100.0) as u8);
                }
            }
        }
        None
    }

    fn read_brightness() -> Option<u8> {
        read_sysfs_brightness().or_else(|| {
            if !kde_session() {
                return None;
            }
            let display = kde_displays().into_iter().next()?;
            Some(
                ((f64::from(display.brightness) / f64::from(display.max)) * 100.0)
                    .round()
                    .clamp(0.0, 100.0) as u8,
            )
        })
    }

    fn read_volume() -> (Option<u8>, bool) {
        if let Ok(out) = tool_output("wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]) {
            if out.status.success() {
                let txt = String::from_utf8_lossy(&out.stdout);
                let muted = txt.contains("MUTED");
                for tok in txt.split_whitespace() {
                    if let Ok(f) = tok.parse::<f32>() {
                        return (Some((f * 100.0).round().clamp(0.0, 100.0) as u8), muted);
                    }
                }
            }
        }
        // PulseAudio or pipewire-pulse without WirePlumber's wpctl.
        if let Ok(out) = tool_output("pactl", &["get-sink-volume", "@DEFAULT_SINK@"]) {
            if out.status.success() {
                if let Some(pct) = parse_pactl_volume(&String::from_utf8_lossy(&out.stdout)) {
                    let muted = tool_output("pactl", &["get-sink-mute", "@DEFAULT_SINK@"])
                        .ok()
                        .filter(|o| o.status.success())
                        .map(|o| parse_pactl_mute(&String::from_utf8_lossy(&o.stdout)))
                        .unwrap_or(false);
                    return (Some(pct), muted);
                }
            }
        }
        (None, false)
    }

    const POWER_PROFILES: [(&str, &str); 2] = [
        (
            "org.freedesktop.UPower.PowerProfiles",
            "/org/freedesktop/UPower/PowerProfiles",
        ),
        ("net.hadess.PowerProfiles", "/net/hadess/PowerProfiles"),
    ];

    fn profile_from_text(text: &str) -> Option<String> {
        ["power-saver", "performance", "balanced"]
            .iter()
            .find(|p| text.contains(*p))
            .map(|p| p.to_string())
    }

    /// Reads power-profiles-daemon's ActiveProfile directly over the system
    /// bus, for when powerprofilesctl is missing (Flatpak runtime, minimal
    /// installs). Returns None when the daemon is unreachable.
    fn read_power_profile_dbus() -> Option<String> {
        for (name, path) in POWER_PROFILES {
            let Some(value) = dbus_call(
                false,
                name,
                path,
                "org.freedesktop.DBus.Properties",
                "Get",
                &[DbusArg::Str(name), DbusArg::Str("ActiveProfile")],
            ) else {
                continue;
            };
            let text = match value {
                DbusOutput::Json(v) => unwrap_dbus(&v).as_str().unwrap_or_default().to_string(),
                DbusOutput::Text(t) => t,
            };
            if let Some(profile) = profile_from_text(&text) {
                return Some(profile);
            }
        }
        None
    }

    fn power_mode_name(profile: &str) -> String {
        match profile {
            "power-saver" => "eco",
            "performance" => "turbo",
            _ => "balanced",
        }
        .to_string()
    }

    fn read_power_mode() -> (String, bool) {
        if let Ok(out) = tool_output("powerprofilesctl", &["get"]) {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout)
                    .trim()
                    .to_ascii_lowercase();
                return (
                    power_mode_name(profile_from_text(&s).as_deref().unwrap_or("")),
                    true,
                );
            }
        }
        if let Some(profile) = read_power_profile_dbus() {
            return (power_mode_name(&profile), true);
        }
        ("balanced".to_string(), false)
    }

    pub fn quick_status() -> QuickSystemStatus {
        let (battery_percent, charging) = read_battery();
        let (wifi_connected, wifi_ssid) = read_wifi();
        let (volume_percent, volume_muted) = read_volume();
        let brightness_percent = read_brightness();
        let (power_mode, power_mode_supported) = read_power_mode();
        QuickSystemStatus {
            battery_percent,
            charging,
            wifi_connected,
            wifi_ssid,
            volume_percent,
            volume_muted,
            brightness_percent,
            power_mode,
            brightness_supported: brightness_percent.is_some(),
            volume_supported: volume_percent.is_some(),
            power_mode_supported,
        }
    }

    pub fn set_brightness(percent: u8) -> Result<u8, String> {
        let v = clamp_brightness(percent);
        if let Ok(out) = tool_output("brightnessctl", &["set", &format!("{v}%")]) {
            if out.status.success() {
                return Ok(v);
            }
        }
        if kde_session() && set_kde_brightness(v) {
            return Ok(v);
        }
        if set_logind_brightness(v) {
            return Ok(v);
        }
        Err(
            "Could not adjust brightness. Install brightnessctl or grant backlight permission."
                .to_string(),
        )
    }

    pub fn set_volume(percent: u8, muted: Option<bool>) -> Result<u8, String> {
        let v = clamp_volume(percent);
        let level = format!("{v}%");
        if tool_succeeds("wpctl", &["set-volume", "@DEFAULT_AUDIO_SINK@", &level]) {
            if let Some(m) = muted {
                let _ = tool_output(
                    "wpctl",
                    &[
                        "set-mute",
                        "@DEFAULT_AUDIO_SINK@",
                        if m { "1" } else { "0" },
                    ],
                );
            }
            return Ok(v);
        }
        if tool_succeeds("pactl", &["set-sink-volume", "@DEFAULT_SINK@", &level]) {
            if let Some(m) = muted {
                let _ = tool_output(
                    "pactl",
                    &["set-sink-mute", "@DEFAULT_SINK@", if m { "1" } else { "0" }],
                );
            }
            return Ok(v);
        }
        Err("Could not adjust volume (wpctl/pactl not available).".to_string())
    }

    pub fn set_power_mode(mode: PowerMode) -> Result<String, String> {
        let arg = match mode {
            PowerMode::Eco => "power-saver",
            PowerMode::Balanced => "balanced",
            PowerMode::Turbo => "performance",
        };
        if tool_succeeds("powerprofilesctl", &["set", arg]) {
            return Ok(power_mode_label(mode).to_string());
        }
        if set_power_profile_dbus(arg) {
            return Ok(power_mode_label(mode).to_string());
        }
        Err("Could not switch power profile (powerprofilesctl or power-profiles-daemon unavailable).".to_string())
    }

    /// Sets ActiveProfile on power-profiles-daemon over the system bus.
    fn set_power_profile_dbus(profile: &str) -> bool {
        for (name, path) in POWER_PROFILES {
            if dbus_set_string_property(name, path, name, "ActiveProfile", profile) {
                return true;
            }
        }
        false
    }

    fn dbus_set_string_property(
        service: &str,
        path: &str,
        interface: &str,
        property: &str,
        value: &str,
    ) -> bool {
        if !value.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return false;
        }
        match Command::new("busctl")
            .args([
                "--system",
                "--timeout=3",
                "set-property",
                service,
                path,
                interface,
                property,
                "s",
                value,
            ])
            .output()
        {
            Ok(out) => return out.status.success(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return false,
        }
        Command::new("gdbus")
            .args([
                "call",
                "--system",
                "--timeout",
                "3",
                "--dest",
                service,
                "--object-path",
                path,
                "--method",
                "org.freedesktop.DBus.Properties.Set",
                interface,
                property,
                &format!("<'{value}'>"),
            ])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    fn capture_file_exists(path: &std::path::Path) -> bool {
        std::fs::metadata(path)
            .map(|m| m.is_file() && m.len() > 0)
            .unwrap_or(false)
    }

    fn capture_linux(dest: &std::path::Path, kde: bool) -> Result<String, String> {
        let dest_str = dest.to_string_lossy().to_string();
        let grim = ("grim", vec![dest_str.as_str()]);
        let gnome = ("gnome-screenshot", vec!["-f", dest_str.as_str()]);
        let scrot = ("scrot", vec![dest_str.as_str()]);
        // A separate instance exits only after the screenshot has been saved.
        let spectacle = (
            "spectacle",
            vec![
                "--new-instance",
                "--background",
                "--nonotify",
                "--fullscreen",
                "--output",
                dest_str.as_str(),
            ],
        );
        let commands = if kde {
            vec![spectacle, grim, gnome, scrot]
        } else {
            vec![grim, gnome, scrot, spectacle]
        };
        for (prog, args) in commands {
            if let Ok(out) = tool_output(prog, &args) {
                if out.status.success() && capture_file_exists(dest) {
                    return Ok(dest_str.clone());
                }
            }
        }
        Err("Could not take a screenshot. Install a screenshot tool (Spectacle on KDE Plasma, grim, gnome-screenshot, or scrot).".to_string())
    }

    pub fn take_screenshot() -> Result<String, String> {
        let dir = screenshots_dir();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let dest = unique_screenshot_path(&dir);
        let mut portal_error = None;
        if in_flatpak() {
            // Prefer the desktop portal: it needs no extra permission and no
            // host screenshot tool. The caller has already minimized the
            // launcher, so the portal captures the game underneath.
            match portal_screenshot(&dest) {
                Ok(()) => return Ok(dest.to_string_lossy().to_string()),
                Err(e) => portal_error = Some(e),
            }
        }
        capture_linux(&dest, kde_session()).map_err(|e| match portal_error {
            Some(portal) => format!("{e} Screenshot portal: {portal}"),
            None => e,
        })
    }

    const PORTAL: &str = "org.freedesktop.portal.Desktop";
    const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";

    /// Extracts the request handle from a gdbus reply such as
    /// "(objectpath '/org/freedesktop/portal/desktop/request/1_42/tok',)".
    fn parse_request_handle(reply: &str) -> Option<String> {
        let start = reply.find("/org/freedesktop/portal/desktop/request/")?;
        let rest = &reply[start..];
        let end = rest
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '/' || c == '_'))
            .unwrap_or(rest.len());
        Some(rest[..end].to_string())
    }

    /// Parses an `org.freedesktop.portal.Request.Response` line from
    /// `gdbus monitor`. Returns None for unrelated lines, otherwise the
    /// response code and the `uri` result when present.
    fn parse_portal_response(line: &str, handle: &str) -> Option<(u32, Option<String>)> {
        let rest = line.strip_prefix(handle)?;
        let rest = rest.strip_prefix(':')?.trim_start();
        let rest = rest.strip_prefix("org.freedesktop.portal.Request.Response")?;
        let rest = rest.trim_start().strip_prefix('(')?;
        // The reply starts with the type, e.g. "(uint32 0, {...})".
        let code = rest
            .trim_start()
            .strip_prefix("uint32")?
            .trim_start()
            .split(|c: char| !c.is_ascii_digit())
            .next()?
            .parse::<u32>()
            .ok()?;
        let uri = rest.split("'uri':").nth(1).and_then(|u| {
            let u = u.trim_start().strip_prefix('<')?.trim_start();
            let u = u.strip_prefix('\'')?;
            u.split('\'').next().map(str::to_string)
        });
        Some((code, uri))
    }

    /// Converts a `file://` URI to a local path, decoding percent escapes.
    fn file_uri_to_path(uri: &str) -> Option<PathBuf> {
        let rest = uri.strip_prefix("file://")?;
        let path = match rest.strip_prefix("localhost/") {
            Some(p) => format!("/{p}"),
            None if rest.starts_with('/') => rest.to_string(),
            None => return None,
        };
        let bytes = path.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' && i + 2 < bytes.len() {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
                if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
            out.push(bytes[i]);
            i += 1;
        }
        String::from_utf8(out).ok().map(PathBuf::from)
    }

    fn unique_token() -> String {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        format!("omniplay_{nanos}")
    }

    /// Takes a non-interactive screenshot through the XDG desktop portal and
    /// copies it to `dest`. Works inside the Flatpak sandbox without extra
    /// permissions. Fails when the portal or its Screenshot backend (for
    /// example xdg-desktop-portal-kde) is unavailable or the request is denied.
    fn portal_screenshot(dest: &std::path::Path) -> Result<(), String> {
        use std::io::{BufRead, BufReader};
        use std::process::Stdio;
        use std::sync::mpsc;
        use std::time::{Duration, Instant};

        let token = unique_token();
        // Subscribe before calling so an immediate response is not missed.
        let mut monitor = Command::new("gdbus")
            .args(["monitor", "--session", "--dest", PORTAL])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("gdbus unavailable: {e}"))?;
        let stdout = monitor.stdout.take().expect("piped stdout");
        let (tx, rx) = mpsc::channel();
        let reader = std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let result = (|| {
            // Wait until the monitor owns a bus connection.
            let ready_deadline = Instant::now() + Duration::from_secs(3);
            loop {
                match rx.recv_timeout(ready_deadline.saturating_duration_since(Instant::now())) {
                    Ok(line) if line.contains("Monitoring") => break,
                    Ok(_) => continue,
                    Err(_) => return Err("could not monitor the desktop portal".to_string()),
                }
            }
            let options = format!("{{'interactive': <false>, 'handle_token': <'{token}'>}}");
            let call = Command::new("gdbus")
                .args([
                    "call",
                    "--session",
                    "--timeout",
                    "10",
                    "--dest",
                    PORTAL,
                    "--object-path",
                    PORTAL_PATH,
                    "--method",
                    "org.freedesktop.portal.Screenshot.Screenshot",
                    "",
                    &options,
                ])
                .output()
                .map_err(|e| format!("gdbus unavailable: {e}"))?;
            if !call.status.success() {
                let err = String::from_utf8_lossy(&call.stderr);
                return Err(err
                    .lines()
                    .next()
                    .unwrap_or("request failed")
                    .trim()
                    .to_string());
            }
            let handle = parse_request_handle(&String::from_utf8_lossy(&call.stdout))
                .ok_or_else(|| "portal returned no request handle".to_string())?;
            // The desktop may ask the user to allow screenshots once.
            let deadline = Instant::now() + Duration::from_secs(60);
            loop {
                let left = deadline.saturating_duration_since(Instant::now());
                let Ok(line) = rx.recv_timeout(left) else {
                    return Err("timed out waiting for the screenshot portal".to_string());
                };
                let Some((code, uri)) = parse_portal_response(line.trim(), &handle) else {
                    continue;
                };
                if code != 0 {
                    return Err("screenshot request was cancelled or denied".to_string());
                }
                let src = uri
                    .as_deref()
                    .and_then(file_uri_to_path)
                    .ok_or_else(|| "portal returned no screenshot file".to_string())?;
                if src != dest {
                    std::fs::copy(&src, dest)
                        .map_err(|e| format!("could not copy portal screenshot: {e}"))?;
                }
                if capture_file_exists(dest) {
                    return Ok(());
                }
                return Err("portal screenshot file is empty".to_string());
            }
        })();
        let _ = monitor.kill();
        let _ = monitor.wait();
        let _ = reader.join();
        result
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn host_tools_go_through_flatpak_spawn_only_in_sandbox() {
            let native = tool_command(false, "wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]);
            assert_eq!(native.get_program(), "wpctl");
            assert_eq!(native.get_args().count(), 2);
            let sandbox = tool_command(true, "wpctl", &["get-volume", "@DEFAULT_AUDIO_SINK@"]);
            assert_eq!(sandbox.get_program(), "flatpak-spawn");
            let args: Vec<_> = sandbox
                .get_args()
                .map(|a| a.to_string_lossy().to_string())
                .collect();
            assert_eq!(
                args,
                [
                    "--host",
                    "--",
                    "wpctl",
                    "get-volume",
                    "@DEFAULT_AUDIO_SINK@"
                ]
            );
        }

        #[test]
        fn pactl_volume_and_mute_are_parsed() {
            let stereo = "Volume: front-left: 45875 /  70% / -9.29 dB,   front-right: 45875 /  70% / -9.29 dB\n        balance 0.00\n";
            assert_eq!(parse_pactl_volume(stereo), Some(70));
            assert_eq!(
                parse_pactl_volume("Volume: mono: 72090 / 110% / 2.49 dB"),
                Some(100)
            );
            assert_eq!(
                parse_pactl_volume("Volume: mono: 0 /   0% / -inf dB"),
                Some(0)
            );
            assert_eq!(parse_pactl_volume("nonsense"), None);
            assert!(parse_pactl_mute("Mute: yes\n"));
            assert!(!parse_pactl_mute("Mute: no\n"));
        }

        #[test]
        fn portal_request_handle_and_response_are_parsed() {
            let reply = "(objectpath '/org/freedesktop/portal/desktop/request/1_42/omniplay_7',)\n";
            let handle = parse_request_handle(reply).unwrap();
            assert_eq!(
                handle,
                "/org/freedesktop/portal/desktop/request/1_42/omniplay_7"
            );
            let line = format!(
                "{handle}: org.freedesktop.portal.Request.Response (uint32 0, {{'uri': <'file:///home/deck/Pictures/Screenshot%20from%202026.png'>}})"
            );
            let (code, uri) = parse_portal_response(&line, &handle).unwrap();
            assert_eq!(code, 0);
            assert_eq!(
                file_uri_to_path(&uri.unwrap()).unwrap(),
                PathBuf::from("/home/deck/Pictures/Screenshot from 2026.png")
            );
            let other = "/org/freedesktop/portal/desktop/request/1_42/other: org.freedesktop.portal.Request.Response (uint32 0, {})";
            assert!(parse_portal_response(other, &handle).is_none());
            let cancelled =
                format!("{handle}: org.freedesktop.portal.Request.Response (uint32 1, {{}})");
            assert_eq!(parse_portal_response(&cancelled, &handle), Some((1, None)));
            assert!(parse_portal_response("Monitoring signals", &handle).is_none());
        }

        #[test]
        fn file_uris_are_decoded() {
            assert_eq!(
                file_uri_to_path("file://localhost/tmp/a.png"),
                Some(PathBuf::from("/tmp/a.png"))
            );
            assert_eq!(file_uri_to_path("https://example.com/a.png"), None);
            assert_eq!(
                file_uri_to_path("file:///tmp/100%.png"),
                Some(PathBuf::from("/tmp/100%.png"))
            );
        }

        #[test]
        fn power_profiles_map_to_quick_menu_modes() {
            assert_eq!(power_mode_name("power-saver"), "eco");
            assert_eq!(power_mode_name("performance"), "turbo");
            assert_eq!(power_mode_name("balanced"), "balanced");
            assert_eq!(
                profile_from_text("(<'power-saver'>,)").as_deref(),
                Some("power-saver")
            );
        }
    }
}

// ---- macOS / other fallback -----------------------------------------

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
mod platform {
    use super::*;
    use std::process::Command;

    pub fn quick_status() -> QuickSystemStatus {
        QuickSystemStatus {
            battery_percent: None,
            charging: false,
            wifi_connected: true,
            wifi_ssid: None,
            volume_percent: None,
            volume_muted: false,
            brightness_percent: None,
            power_mode: "balanced".to_string(),
            brightness_supported: false,
            volume_supported: true,
            power_mode_supported: false,
        }
    }

    pub fn set_brightness(_percent: u8) -> Result<u8, String> {
        Err("Brightness control is only supported on Windows and Linux handhelds.".to_string())
    }

    pub fn set_volume(percent: u8, muted: Option<bool>) -> Result<u8, String> {
        let v = clamp_volume(percent);
        let mute_clause = match muted {
            Some(true) => " with output muted",
            Some(false) => " without output muted",
            None => "",
        };
        let _ = Command::new("osascript")
            .args(["-e", &format!("set volume output volume {v}{mute_clause}")])
            .output();
        Ok(v)
    }

    pub fn set_power_mode(_mode: PowerMode) -> Result<String, String> {
        Err("Power mode presets are only supported on Windows and Linux.".to_string())
    }

    pub fn take_screenshot() -> Result<String, String> {
        let dir = screenshots_dir();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let dest = unique_screenshot_path(&dir);
        let dest_str = dest.to_string_lossy().to_string();
        let out = Command::new("screencapture")
            .args(["-x", &dest_str])
            .output()
            .map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(dest_str)
        } else {
            Err("Could not capture screenshot.".to_string())
        }
    }
}

pub fn quick_status() -> QuickSystemStatus {
    platform::quick_status()
}
pub fn set_brightness(percent: u8) -> Result<u8, String> {
    platform::set_brightness(percent)
}
pub fn set_volume(percent: u8, muted: Option<bool>) -> Result<u8, String> {
    platform::set_volume(percent, muted)
}
pub fn set_power_mode(mode: PowerMode) -> Result<String, String> {
    platform::set_power_mode(mode)
}
pub fn take_screenshot() -> Result<String, String> {
    platform::take_screenshot()
}
