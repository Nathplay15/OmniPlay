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
        if let Ok(out) = Command::new("wpctl")
            .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
            .output()
        {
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
        (None, false)
    }

    fn read_power_mode() -> String {
        if let Ok(out) = Command::new("powerprofilesctl").arg("get").output() {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout)
                    .trim()
                    .to_ascii_lowercase();
                if s.contains("power-saver") {
                    return "eco".to_string();
                }
                if s.contains("performance") {
                    return "turbo".to_string();
                }
            }
        }
        "balanced".to_string()
    }

    pub fn quick_status() -> QuickSystemStatus {
        let (battery_percent, charging) = read_battery();
        let (wifi_connected, wifi_ssid) = read_wifi();
        let (volume_percent, volume_muted) = read_volume();
        let brightness_percent = read_brightness();
        QuickSystemStatus {
            battery_percent,
            charging,
            wifi_connected,
            wifi_ssid,
            volume_percent,
            volume_muted,
            brightness_percent,
            power_mode: read_power_mode(),
            brightness_supported: brightness_percent.is_some(),
            volume_supported: volume_percent.is_some(),
            power_mode_supported: Command::new("powerprofilesctl").arg("get").output().is_ok(),
        }
    }

    pub fn set_brightness(percent: u8) -> Result<u8, String> {
        let v = clamp_brightness(percent);
        if let Ok(out) = Command::new("brightnessctl")
            .args(["set", &format!("{v}%")])
            .output()
        {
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
        if let Some(m) = muted {
            let _ = Command::new("wpctl")
                .args([
                    "set-mute",
                    "@DEFAULT_AUDIO_SINK@",
                    if m { "1" } else { "0" },
                ])
                .output();
        }
        if let Ok(out) = Command::new("wpctl")
            .args(["set-volume", "@DEFAULT_AUDIO_SINK@", &format!("{v}%")])
            .output()
        {
            if out.status.success() {
                return Ok(v);
            }
        }
        if let Ok(out) = Command::new("pactl")
            .args(["set-sink-volume", "@DEFAULT_SINK@", &format!("{v}%")])
            .output()
        {
            if out.status.success() {
                return Ok(v);
            }
        }
        Err("Could not adjust volume (wpctl/pactl not available).".to_string())
    }

    pub fn set_power_mode(mode: PowerMode) -> Result<String, String> {
        let arg = match mode {
            PowerMode::Eco => "power-saver",
            PowerMode::Balanced => "balanced",
            PowerMode::Turbo => "performance",
        };
        let out = Command::new("powerprofilesctl")
            .args(["set", arg])
            .output()
            .map_err(|e| format!("powerprofilesctl unavailable: {e}"))?;
        if out.status.success() {
            Ok(power_mode_label(mode).to_string())
        } else {
            Err("Could not switch power profile.".to_string())
        }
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
            if let Ok(out) = Command::new(prog).args(&args).output() {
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
        capture_linux(&dest, kde_session())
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
