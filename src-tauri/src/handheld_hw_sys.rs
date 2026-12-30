//! Platform hardware control for PC gaming handhelds (ASUS ROG Ally X and
//! peers): per-watt TDP control, back-paddle (M1/M2) and gyro sensor
//! detection, external-manager conflict avoidance (Handheld Companion /
//! InputPlumber), and automatic default restoration on game/app exit or
//! after an unexpected crash.

use omniplay_core::config::AppConfig;
use omniplay_core::handheld::{HandheldModel, HandheldProfile};
use omniplay_core::handheld_hw::{
    back_paddle_labels, clear_recovery_state, compute_ppt_split, fallback_power_mode_for_watts,
    load_recovery_state, resolve_game_launch_tdp, save_recovery_state, tdp_limits_for_model,
    HandheldHwConfig, HandheldHwStatus, InputBackendKind, PptSplit, TdpBackendKind, TdpLimits,
    TdpRecoveryState,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

static RECOVERED_AFTER_CRASH: AtomicBool = AtomicBool::new(false);
static LAST_APPLIED_TDP: Mutex<Option<u32>> = Mutex::new(None);

fn recovery_file_path() -> PathBuf {
    omniplay_core::config_dir().join("handheld_hw_recovery.json")
}

// ---- Windows backend (ASUS ATKACPI / optional RyzenAdj / Handheld Companion) ----

#[cfg(target_os = "windows")]
mod imp {
    use super::*;
    use omniplay_core::handheld_hw::{
        build_atkacpi_devs_packet, is_rog_ally_family, ryzenadj_args, ASUS_ATKACPI_IOCTL,
        ASUS_DEVS_PPT_FPPT, ASUS_DEVS_PPT_SPL, ASUS_DEVS_PPT_SPPT,
    };
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::process::Command;

    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const FILE_SHARE_READ: u32 = 0x0000_0001;
    const FILE_SHARE_WRITE: u32 = 0x0000_0002;
    const OPEN_EXISTING: u32 = 3;
    const FILE_ATTRIBUTE_NORMAL: u32 = 0x0000_0080;
    const ERROR_ACCESS_DENIED: u32 = 5;
    const INVALID_HANDLE_VALUE: *mut c_void = -1isize as *mut c_void;

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileW(
            lpFileName: *const u16,
            dwDesiredAccess: u32,
            dwShareMode: u32,
            lpSecurityAttributes: *const c_void,
            dwCreationDisposition: u32,
            dwFlagsAndAttributes: u32,
            hTemplateFile: *mut c_void,
        ) -> *mut c_void;

        fn DeviceIoControl(
            hDevice: *mut c_void,
            dwIoControlCode: u32,
            lpInBuffer: *const c_void,
            nInBufferSize: u32,
            lpOutBuffer: *mut c_void,
            nOutBufferSize: u32,
            lpBytesReturned: *mut u32,
            lpOverlapped: *mut c_void,
        ) -> i32;

        fn CloseHandle(hObject: *mut c_void) -> i32;
        fn GetLastError() -> u32;
    }

    struct WinHandle(*mut c_void);
    impl Drop for WinHandle {
        fn drop(&mut self) {
            if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    enum AtkAcpiOpen {
        Opened(WinHandle),
        AccessDenied,
        Unavailable,
    }

    fn open_atkacpi() -> AtkAcpiOpen {
        let wide: Vec<u16> = std::ffi::OsStr::new(r"\\.\ATKACPI")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let handle = unsafe {
            CreateFileW(
                wide.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_ATTRIBUTE_NORMAL,
                std::ptr::null_mut(),
            )
        };
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            let err = unsafe { GetLastError() };
            if err == ERROR_ACCESS_DENIED {
                AtkAcpiOpen::AccessDenied
            } else {
                AtkAcpiOpen::Unavailable
            }
        } else {
            AtkAcpiOpen::Opened(WinHandle(handle))
        }
    }

    fn atkacpi_devs(handle: &WinHandle, device_id: u32, value: u32) -> Result<(), String> {
        let packet = build_atkacpi_devs_packet(device_id, value);
        let mut out = [0u8; 16];
        let mut returned: u32 = 0;
        let ok = unsafe {
            DeviceIoControl(
                handle.0,
                ASUS_ATKACPI_IOCTL,
                packet.as_ptr().cast::<c_void>(),
                packet.len() as u32,
                out.as_mut_ptr().cast::<c_void>(),
                out.len() as u32,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            let err = unsafe { GetLastError() };
            return Err(format!(
                "ASUS ATKACPI DeviceIoControl failed (Win32 error {err})"
            ));
        }
        Ok(())
    }

    fn hidden_cmd(program: &str, args: &[&str]) -> Option<String> {
        let mut cmd = Command::new(program);
        cmd.args(args);
        omniplay_core::backends::hide_console(&mut cmd);
        let out = cmd.output().ok()?;
        if !out.status.success() {
            return None;
        }
        Some(String::from_utf8_lossy(&out.stdout).to_string())
    }

    pub fn detect_external_manager() -> Option<String> {
        if let Some(tasks) = hidden_cmd("tasklist", &["/NH", "/FO", "CSV"]) {
            let lower = tasks.to_ascii_lowercase();
            if lower.contains("handheldcompanion.exe") {
                return Some("Handheld Companion".to_string());
            }
            if lower.contains("armourycrate.usersessionhelper.exe")
                || lower.contains("armourycratese.exe")
            {
                return Some("Armoury Crate SE".to_string());
            }
        }
        None
    }

    fn handheld_companion_installed() -> bool {
        let program_files =
            std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".to_string());
        Path::new(&program_files)
            .join("Handheld Companion")
            .join("HandheldCompanion.exe")
            .exists()
    }

    fn ryzenadj_path() -> Option<PathBuf> {
        omniplay_core::backends::find_on_path("ryzenadj")
            .or_else(|| omniplay_core::backends::find_on_path("ryzenadj.exe"))
    }

    pub fn probe_backend(
        profile: &HandheldProfile,
        external_manager: Option<&str>,
        config: &HandheldHwConfig,
    ) -> (
        TdpBackendKind,
        bool,
        bool,
        Option<String>,
        Option<TdpLimits>,
    ) {
        let limits = tdp_limits_for_model(profile.model);
        if limits.is_none() {
            return (TdpBackendKind::Unsupported, false, false, None, None);
        }
        if config.yield_to_external_manager && external_manager.is_some() {
            let mgr = external_manager.unwrap_or("External manager");
            return (
                TdpBackendKind::ExternalManager,
                false,
                false,
                Some(format!(
                    "{mgr} is managing TDP. Disable 'Yield to external manager' in OmniPlay only if you turn off TDP control inside {mgr}."
                )),
                limits,
            );
        }
        if is_rog_ally_family(profile.model) {
            match open_atkacpi() {
                AtkAcpiOpen::Opened(_) => {
                    return (TdpBackendKind::AsusAtkAcpi, true, false, None, limits);
                }
                AtkAcpiOpen::AccessDenied => {
                    return (
                        TdpBackendKind::AsusAtkAcpi,
                        false,
                        true,
                        Some(
                            "Administrator privileges are required to write ASUS ATKACPI PPT limits. Run OmniPlay as Administrator for per-watt TDP, or keep using driver-free OS Power Mode."
                                .to_string(),
                        ),
                        limits,
                    );
                }
                AtkAcpiOpen::Unavailable => {}
            }
        }
        if ryzenadj_path().is_some() {
            return (
                TdpBackendKind::RyzenAdj,
                true,
                false,
                Some("Using ryzenadj on PATH (requires Administrator privileges to apply).".into()),
                limits,
            );
        }
        (
            TdpBackendKind::PlatformProfile,
            true,
            false,
            Some(
                "ASUS ATKACPI driver not detected; falling back to Windows Power Overlay modes."
                    .to_string(),
            ),
            limits,
        )
    }

    pub fn read_current_tdp() -> Option<u32> {
        LAST_APPLIED_TDP.lock().ok().and_then(|g| *g)
    }

    pub fn write_ppt(
        profile: &HandheldProfile,
        ppt: PptSplit,
        limits: &TdpLimits,
    ) -> Result<(), String> {
        if is_rog_ally_family(profile.model) {
            match open_atkacpi() {
                AtkAcpiOpen::Opened(handle) => {
                    atkacpi_devs(&handle, ASUS_DEVS_PPT_SPL, ppt.spl_watts)?;
                    let _ = atkacpi_devs(&handle, ASUS_DEVS_PPT_SPPT, ppt.sppt_watts);
                    let _ = atkacpi_devs(&handle, ASUS_DEVS_PPT_FPPT, ppt.fppt_watts);
                    return Ok(());
                }
                AtkAcpiOpen::AccessDenied => {
                    return Err(
                        "Administrator privileges are required to write ASUS ATKACPI TDP limits. Run OmniPlay as Administrator, or use Handheld Companion."
                            .to_string(),
                    );
                }
                AtkAcpiOpen::Unavailable => {}
            }
        }
        if let Some(bin) = ryzenadj_path() {
            let mut cmd = Command::new(bin);
            cmd.args(ryzenadj_args(ppt));
            omniplay_core::backends::hide_console(&mut cmd);
            let out = cmd
                .output()
                .map_err(|e| format!("Failed to invoke ryzenadj: {e}"))?;
            if out.status.success() {
                return Ok(());
            }
            let stderr = String::from_utf8_lossy(&out.stderr);
            return Err(format!(
                "ryzenadj failed (Administrator rights required): {}",
                stderr.trim()
            ));
        }
        let mode = fallback_power_mode_for_watts(ppt.spl_watts, limits);
        crate::handheld_sys::set_power_mode(mode)?;
        Ok(())
    }

    pub fn probe_input(
        profile: &HandheldProfile,
        external_manager: Option<&str>,
    ) -> (bool, bool, Option<String>, InputBackendKind, Option<String>) {
        let paddles = profile.has_back_buttons;
        let gyro_detected = is_rog_ally_family(profile.model);
        let gyro_name = if gyro_detected {
            Some("Bosch BMI323 IMU (Windows HID Sensor)".to_string())
        } else {
            None
        };
        if external_manager == Some("Handheld Companion") {
            return (
                paddles,
                gyro_detected,
                gyro_name,
                InputBackendKind::HandheldCompanion,
                Some(
                    "Handheld Companion is active: M1/M2 paddles and BMI323 gyro emulation are handled seamlessly without conflicts. OmniPlay still exports SDL remaps and gyro env vars."
                        .to_string(),
                ),
            );
        }
        let hc_note = if handheld_companion_installed() {
            "Handheld Companion is installed — start it for system-wide M1/M2 and gyro-to-mouse emulation on Windows."
        } else {
            "On Windows, M1/M2 and the BMI323 IMU sit behind ASUS's vendor HID interface. OmniPlay applies SDL paddle remaps and exports gyro settings; for system-wide gyro-to-mouse/stick on Windows, install Handheld Companion (OmniPlay automatically avoids conflicts)."
        };
        (
            paddles,
            gyro_detected,
            gyro_name,
            InputBackendKind::SdlOnly,
            Some(hc_note.to_string()),
        )
    }
}

// ---- Linux backend (asus-armoury / asus-nb-wmi / platform_profile / InputPlumber / IIO) ----

#[cfg(target_os = "linux")]
mod imp {
    use super::*;
    use omniplay_core::handheld_hw::is_rog_ally_family;
    use std::path::Path;

    const ARMOURY_ROOT: &str = "/sys/class/firmware-attributes/asus-armoury/attributes";
    const WMI_ROOT: &str = "/sys/devices/platform/asus-nb-wmi";

    fn read_u32_file(path: &Path) -> Option<u32> {
        std::fs::read_to_string(path)
            .ok()?
            .trim()
            .parse::<u32>()
            .ok()
    }

    fn is_writable_sysfs(path: &Path) -> bool {
        std::fs::OpenOptions::new().write(true).open(path).is_ok()
    }

    fn write_u32_sysfs(path: &Path, value: u32) -> Result<(), String> {
        std::fs::write(path, format!("{value}
")).map_err(|e| {
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                format!(
                    "Permission denied writing {} (requires root or a udev rule granting access to your user).",
                    path.display()
                )
            } else {
                format!("Failed to write {}: {e}", path.display())
            }
        })
    }

    fn armoury_attr(name: &str, field: &str) -> PathBuf {
        Path::new(ARMOURY_ROOT).join(name).join(field)
    }

    pub fn detect_external_manager() -> Option<String> {
        // Check for Handheld Daemon (hhd) or PowerControl daemons that manage TDP.
        if let Ok(entries) = std::fs::read_dir("/proc") {
            for entry in entries.flatten() {
                if !entry
                    .file_name()
                    .to_string_lossy()
                    .chars()
                    .all(|c| c.is_ascii_digit())
                {
                    continue;
                }
                if let Ok(comm) = std::fs::read_to_string(entry.path().join("comm")) {
                    let c = comm.trim();
                    if c == "hhd" {
                        return Some("Handheld Daemon (hhd)".to_string());
                    }
                }
            }
        }
        None
    }

    fn inputplumber_running() -> bool {
        if let Ok(entries) = std::fs::read_dir("/proc") {
            for entry in entries.flatten() {
                if !entry
                    .file_name()
                    .to_string_lossy()
                    .chars()
                    .all(|c| c.is_ascii_digit())
                {
                    continue;
                }
                if let Ok(comm) = std::fs::read_to_string(entry.path().join("comm")) {
                    if comm.trim() == "inputplumber" {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn detect_asus_hid() -> bool {
        if Path::new("/sys/bus/hid/drivers/asus").exists() {
            if let Ok(entries) = std::fs::read_dir("/sys/bus/hid/devices") {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_ascii_uppercase();
                    // ASUS ROG Ally (0B05:1ABE), Ally X (0B05:1B4C), Xbox Ally (0B05:1BF2)
                    if name.contains("0B05:1B4C")
                        || name.contains("0B05:1ABE")
                        || name.contains("0B05:1BF2")
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn detect_linux_gyro() -> (bool, Option<String>) {
        // 1. Linux IIO accelerometer/gyroscope (e.g. Bosch bmi323-imu on ROG Ally X).
        if let Ok(entries) = std::fs::read_dir("/sys/bus/iio/devices") {
            for entry in entries.flatten() {
                if let Ok(name) = std::fs::read_to_string(entry.path().join("name")) {
                    let trimmed = name.trim();
                    let lower = trimmed.to_ascii_lowercase();
                    if lower.contains("bmi323")
                        || lower.contains("bmi160")
                        || lower.contains("bmi260")
                        || lower.contains("gyro")
                        || lower.contains("lsm6ds")
                        || lower.contains("imu")
                    {
                        return (true, Some(format!("{trimmed} (IIO)")));
                    }
                }
            }
        }
        // 2. evdev motion sensor device (e.g. hid-asus / DualSense / InputPlumber).
        if let Ok(entries) = std::fs::read_dir("/sys/class/input") {
            for entry in entries.flatten() {
                let fname = entry.file_name().to_string_lossy().to_string();
                if !fname.starts_with("event") {
                    continue;
                }
                if let Ok(name) = std::fs::read_to_string(entry.path().join("device/name")) {
                    let trimmed = name.trim();
                    let lower = trimmed.to_ascii_lowercase();
                    if lower.contains("imu")
                        || lower.contains("gyro")
                        || lower.contains("motion sensor")
                    {
                        return (true, Some(format!("{trimmed} (evdev)")));
                    }
                }
            }
        }
        (false, None)
    }

    pub fn probe_backend(
        profile: &HandheldProfile,
        external_manager: Option<&str>,
        config: &HandheldHwConfig,
    ) -> (
        TdpBackendKind,
        bool,
        bool,
        Option<String>,
        Option<TdpLimits>,
    ) {
        let Some(base_limits) = tdp_limits_for_model(profile.model) else {
            return (TdpBackendKind::Unsupported, false, false, None, None);
        };

        if config.yield_to_external_manager && external_manager.is_some() {
            let mgr = external_manager.unwrap_or("External manager");
            return (
                TdpBackendKind::ExternalManager,
                false,
                false,
                Some(format!(
                    "{mgr} is managing TDP. Disable 'Yield to external manager' only if you turn off TDP control in {mgr}."
                )),
                Some(base_limits),
            );
        }

        // 1. Modern asus-armoury firmware-attributes driver (Linux 6.13+).
        let armoury_spl = armoury_attr("ppt_pl1_spl", "current_value");
        if armoury_spl.exists() {
            let hw_min = read_u32_file(&armoury_attr("ppt_pl1_spl", "min_value"));
            let hw_max = read_u32_file(&armoury_attr("ppt_pl1_spl", "max_value"));
            let limits = base_limits.tighten_with_bounds(hw_min, hw_max);
            let writable = is_writable_sysfs(&armoury_spl);
            let hint = if writable {
                None
            } else {
                Some(
                    "asus-armoury sysfs detected but not writable by your user. Add a udev rule for /sys/class/firmware-attributes/asus-armoury/attributes/ppt_*/current_value (see docs/handheld-hardware.md)."
                        .to_string(),
                )
            };
            return (
                TdpBackendKind::AsusArmourySysfs,
                writable,
                !writable,
                hint,
                Some(limits),
            );
        }

        // 2. Legacy asus-nb-wmi sysfs attributes.
        let wmi_spl = Path::new(WMI_ROOT).join("ppt_pl1_spl");
        if wmi_spl.exists() {
            let writable = is_writable_sysfs(&wmi_spl);
            let hint = if writable {
                None
            } else {
                Some(
                    "asus-nb-wmi sysfs detected but not writable by your user. Add a udev rule for /sys/devices/platform/asus-nb-wmi/ppt_* (see docs/handheld-hardware.md)."
                        .to_string(),
                )
            };
            return (
                TdpBackendKind::AsusWmiSysfs,
                writable,
                !writable,
                hint,
                Some(base_limits),
            );
        }

        // 3. Platform profile / power-profiles-daemon fallback.
        let has_pp = Path::new("/sys/firmware/acpi/platform_profile").exists()
            || omniplay_core::backends::find_on_path("powerprofilesctl").is_some();
        if has_pp {
            return (
                TdpBackendKind::PlatformProfile,
                true,
                false,
                Some(
                    "Per-watt sysfs not found; mapping TDP presets to ACPI platform_profile / power-profiles-daemon."
                        .to_string(),
                ),
                Some(base_limits),
            );
        }

        (
            TdpBackendKind::Unsupported,
            false,
            false,
            Some("No Linux TDP or power-profile interface detected on this kernel.".to_string()),
            Some(base_limits),
        )
    }

    pub fn read_current_tdp() -> Option<u32> {
        let armoury_spl = armoury_attr("ppt_pl1_spl", "current_value");
        if let Some(w) = read_u32_file(&armoury_spl) {
            return Some(w);
        }
        let wmi_spl = Path::new(WMI_ROOT).join("ppt_pl1_spl");
        if let Some(w) = read_u32_file(&wmi_spl) {
            return Some(w);
        }
        LAST_APPLIED_TDP.lock().ok().and_then(|g| *g)
    }

    pub fn write_ppt(
        _profile: &HandheldProfile,
        ppt: PptSplit,
        limits: &TdpLimits,
    ) -> Result<(), String> {
        let armoury_spl = armoury_attr("ppt_pl1_spl", "current_value");
        if armoury_spl.exists() {
            write_u32_sysfs(&armoury_spl, ppt.spl_watts)?;
            let sppt = armoury_attr("ppt_pl2_sppt", "current_value");
            if sppt.exists() {
                let _ = write_u32_sysfs(&sppt, ppt.sppt_watts);
            }
            let fppt = armoury_attr("ppt_fppt", "current_value");
            if fppt.exists() {
                let _ = write_u32_sysfs(&fppt, ppt.fppt_watts);
            }
            return Ok(());
        }

        let wmi_spl = Path::new(WMI_ROOT).join("ppt_pl1_spl");
        if wmi_spl.exists() {
            write_u32_sysfs(&wmi_spl, ppt.spl_watts)?;
            let sppt = Path::new(WMI_ROOT).join("ppt_pl2_sppt");
            if sppt.exists() {
                let _ = write_u32_sysfs(&sppt, ppt.sppt_watts);
            }
            let fppt = Path::new(WMI_ROOT).join("ppt_fppt");
            if fppt.exists() {
                let _ = write_u32_sysfs(&fppt, ppt.fppt_watts);
            }
            return Ok(());
        }

        // Fallback: platform_profile / power-profiles-daemon.
        let mode = fallback_power_mode_for_watts(ppt.spl_watts, limits);
        crate::handheld_sys::set_power_mode(mode)?;
        Ok(())
    }

    pub fn probe_input(
        profile: &HandheldProfile,
        _external_manager: Option<&str>,
    ) -> (bool, bool, Option<String>, InputBackendKind, Option<String>) {
        let has_asus_hid = detect_asus_hid();
        let paddles = profile.has_back_buttons || has_asus_hid;
        let (gyro_detected, gyro_name) = detect_linux_gyro();

        if inputplumber_running() {
            return (
                paddles,
                gyro_detected,
                gyro_name,
                InputBackendKind::InputPlumber,
                Some(
                    "InputPlumber daemon detected: M1/M2 paddles and BMI323 IMU are exposed as standard virtual gamepad/gyro inputs without conflicts."
                        .to_string(),
                ),
            );
        }
        if has_asus_hid || is_rog_ally_family(profile.model) {
            return (
                paddles,
                gyro_detected,
                gyro_name,
                InputBackendKind::HidAsus,
                Some(
                    "hid-asus driver detected. OmniPlay exports ROG Ally SDL paddle mappings (M1/M2) and gyro profile env vars; install InputPlumber for full system-wide gyro-to-mouse emulation."
                        .to_string(),
                ),
            );
        }
        (
            paddles,
            gyro_detected,
            gyro_name,
            InputBackendKind::SdlOnly,
            None,
        )
    }
}

// ---- macOS / other platforms (safe stubs, zero unused imports) ----

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
mod imp {
    use super::*;

    pub fn detect_external_manager() -> Option<String> {
        None
    }

    pub fn probe_backend(
        profile: &HandheldProfile,
        _external_manager: Option<&str>,
        _config: &HandheldHwConfig,
    ) -> (
        TdpBackendKind,
        bool,
        bool,
        Option<String>,
        Option<TdpLimits>,
    ) {
        let limits = tdp_limits_for_model(profile.model);
        (TdpBackendKind::Unsupported, false, false, None, limits)
    }

    pub fn read_current_tdp() -> Option<u32> {
        None
    }

    pub fn write_ppt(
        _profile: &HandheldProfile,
        _ppt: PptSplit,
        _limits: &TdpLimits,
    ) -> Result<(), String> {
        Err("Per-watt TDP control is only supported on Windows and Linux handhelds.".to_string())
    }

    pub fn probe_input(
        profile: &HandheldProfile,
        _external_manager: Option<&str>,
    ) -> (bool, bool, Option<String>, InputBackendKind, Option<String>) {
        (
            profile.has_back_buttons,
            false,
            None,
            InputBackendKind::SdlOnly,
            None,
        )
    }
}

// ---- Public cross-platform facade ------------------------------------------

fn current_on_battery() -> bool {
    let quick = crate::handheld_sys::quick_status();
    quick.battery_percent.is_some() && !quick.charging
}

pub fn hardware_status(profile: &HandheldProfile) -> HandheldHwStatus {
    let config = AppConfig::load().handheld_hw;
    let external_manager = imp::detect_external_manager();
    let (tdp_backend, tdp_writable, needs_elevation, elevation_hint, tdp_limits) =
        imp::probe_backend(profile, external_manager.as_deref(), &config);
    let current_tdp_watts = imp::read_current_tdp().or(config.manual_tdp_watts);
    let active_ppt = match (current_tdp_watts, tdp_limits.as_ref()) {
        (Some(w), Some(lim)) => Some(compute_ppt_split(w, lim)),
        _ => None,
    };
    let (back_paddles_detected, gyro_detected, gyro_sensor_name, input_backend, input_hint) =
        imp::probe_input(profile, external_manager.as_deref());

    HandheldHwStatus {
        model: profile.model,
        display_name: profile.display_name.clone(),
        is_handheld: profile.is_handheld,
        on_battery: current_on_battery(),
        tdp_limits,
        current_tdp_watts,
        active_ppt,
        tdp_backend,
        tdp_writable,
        needs_elevation,
        elevation_hint,
        external_manager,
        back_paddles_detected,
        back_paddle_labels: back_paddle_labels(profile.model),
        gyro_detected,
        gyro_sensor_name,
        input_backend,
        input_hint,
        config,
        recovered_after_crash: RECOVERED_AFTER_CRASH.load(Ordering::Relaxed),
    }
}

pub fn apply_tdp(
    profile: &HandheldProfile,
    requested_watts: u32,
    reason: &str,
) -> Result<HandheldHwStatus, String> {
    let cfg = AppConfig::load().handheld_hw;
    if !cfg.custom_tdp_enabled {
        return Err(
            "Custom per-watt TDP is opt-in. Enable it first in the Quick Menu or Handheld settings."
                .to_string(),
        );
    }
    let external_manager = imp::detect_external_manager();
    if cfg.yield_to_external_manager {
        if let Some(ref mgr) = external_manager {
            return Err(format!(
                "{mgr} is currently managing TDP. Yielding to avoid conflicts."
            ));
        }
    }
    let (_, _, _, _, limits) = imp::probe_backend(profile, external_manager.as_deref(), &cfg);
    let limits = limits.ok_or_else(|| {
        "Per-watt TDP control is only available on supported gaming handhelds.".to_string()
    })?;

    let on_battery = current_on_battery();
    let clamped = limits.clamp_watts(requested_watts, on_battery, cfg.allow_turbo_on_battery);
    let ppt = compute_ppt_split(clamped, &limits);

    // Record crash-recovery state before writing hardware so a crash or
    // power cut can restore the default on next launch.
    let recovery_path = recovery_file_path();
    let existing = load_recovery_state(&recovery_path);
    let previous_tdp = existing
        .as_ref()
        .and_then(|s| s.previous_tdp_watts)
        .or_else(imp::read_current_tdp)
        .or(Some(limits.default_watts));
    let previous_mode = existing
        .as_ref()
        .and_then(|s| s.previous_power_mode.clone())
        .or_else(|| Some(crate::handheld_sys::quick_status().power_mode));
    let _ = save_recovery_state(
        &recovery_path,
        &TdpRecoveryState {
            previous_tdp_watts: previous_tdp,
            previous_power_mode: previous_mode,
            applied_tdp_watts: clamped,
            reason: reason.to_string(),
        },
    );

    imp::write_ppt(profile, ppt, &limits)?;
    if let Ok(mut guard) = LAST_APPLIED_TDP.lock() {
        *guard = Some(clamped);
    }
    Ok(hardware_status(profile))
}

pub fn restore_tdp_default(profile: &HandheldProfile) -> Result<HandheldHwStatus, String> {
    let cfg = AppConfig::load().handheld_hw;
    let external_manager = imp::detect_external_manager();
    let (_, _, _, _, limits) = imp::probe_backend(profile, external_manager.as_deref(), &cfg);
    let recovery_path = recovery_file_path();
    let saved = load_recovery_state(&recovery_path);

    if let Some(limits) = limits {
        let target = saved
            .as_ref()
            .and_then(|s| s.previous_tdp_watts)
            .unwrap_or(limits.default_watts);
        let ppt = compute_ppt_split(target, &limits);
        // Best-effort hardware restore when not yielding to external manager.
        if !(cfg.yield_to_external_manager && external_manager.is_some()) {
            let _ = imp::write_ppt(profile, ppt, &limits);
        }
        if let Ok(mut guard) = LAST_APPLIED_TDP.lock() {
            *guard = Some(ppt.spl_watts);
        }
    }
    if let Some(mode_str) = saved
        .as_ref()
        .and_then(|s| s.previous_power_mode.as_deref())
    {
        if let Some(mode) = omniplay_core::handheld::parse_power_mode(mode_str) {
            let _ = crate::handheld_sys::set_power_mode(mode);
        }
    }
    clear_recovery_state(&recovery_path);
    RECOVERED_AFTER_CRASH.store(false, Ordering::Relaxed);
    Ok(hardware_status(profile))
}

/// Called once at startup: if a previous session exited abnormally while a
/// custom TDP was applied, restore the saved default and mark the flag.
pub fn recover_on_startup(profile: &HandheldProfile) {
    let recovery_path = recovery_file_path();
    if load_recovery_state(&recovery_path).is_some() {
        let _ = restore_tdp_default(profile);
        RECOVERED_AFTER_CRASH.store(true, Ordering::Relaxed);
    }
}

/// Called on graceful application exit.
pub fn restore_on_app_exit(profile: &HandheldProfile) {
    let cfg = AppConfig::load().handheld_hw;
    if cfg.restore_default_on_exit && load_recovery_state(&recovery_file_path()).is_some() {
        let _ = restore_tdp_default(profile);
    }
}

/// Best-effort per-game TDP application at launch time. Never blocks game launch.
pub fn apply_game_tdp_on_launch(
    profile: &HandheldProfile,
    game_id: &str,
    game_tdp_watts: Option<u32>,
    game_perf_profile: Option<&str>,
) {
    if profile.model == HandheldModel::Desktop {
        return;
    }
    let cfg = AppConfig::load().handheld_hw;
    let external_manager = imp::detect_external_manager();
    let (_, _, _, _, limits) = imp::probe_backend(profile, external_manager.as_deref(), &cfg);
    let on_battery = current_on_battery();
    if let Some(watts) = resolve_game_launch_tdp(
        &cfg,
        limits.as_ref(),
        game_tdp_watts,
        game_perf_profile,
        on_battery,
        external_manager.as_deref(),
    ) {
        let _ = apply_tdp(profile, watts, &format!("game:{game_id}"));
    }
}

/// Best-effort restoration when a launched game exits.
pub fn restore_game_tdp_on_exit(profile: &HandheldProfile, game_id: &str) {
    let cfg = AppConfig::load().handheld_hw;
    if !cfg.restore_default_on_exit {
        return;
    }
    let expected = format!("game:{game_id}");
    if let Some(saved) = load_recovery_state(&recovery_file_path()) {
        if saved.reason == expected {
            let _ = restore_tdp_default(profile);
        }
    }
}

// ---- Tauri commands --------------------------------------------------------

#[tauri::command]
pub async fn handheld_hw_status(
    state: tauri::State<'_, crate::AppState>,
) -> Result<HandheldHwStatus, String> {
    let profile = state.handheld_profile.clone();
    tauri::async_runtime::spawn_blocking(move || hardware_status(&profile))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn handheld_set_hw_config(
    config: HandheldHwConfig,
    state: tauri::State<'_, crate::AppState>,
) -> Result<HandheldHwStatus, String> {
    let mut app_cfg = AppConfig::load();
    let was_enabled = app_cfg.handheld_hw.custom_tdp_enabled;
    app_cfg.handheld_hw = config.clone();
    app_cfg.save().map_err(|e| e.to_string())?;
    let profile = state.handheld_profile.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if was_enabled && !config.custom_tdp_enabled {
            let _ = restore_tdp_default(&profile);
        }
        hardware_status(&profile)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn handheld_set_tdp(
    watts: u32,
    state: tauri::State<'_, crate::AppState>,
) -> Result<HandheldHwStatus, String> {
    let profile = state.handheld_profile.clone();
    let status =
        tauri::async_runtime::spawn_blocking(move || apply_tdp(&profile, watts, "quick_menu"))
            .await
            .map_err(|e| e.to_string())??;
    // Persist the user's chosen Quick Menu wattage.
    let mut app_cfg = AppConfig::load();
    app_cfg.handheld_hw.manual_tdp_watts = status.current_tdp_watts;
    let _ = app_cfg.save();
    Ok(status)
}

#[tauri::command]
pub async fn handheld_restore_tdp(
    state: tauri::State<'_, crate::AppState>,
) -> Result<HandheldHwStatus, String> {
    let profile = state.handheld_profile.clone();
    let status = tauri::async_runtime::spawn_blocking(move || restore_tdp_default(&profile))
        .await
        .map_err(|e| e.to_string())??;
    let mut app_cfg = AppConfig::load();
    app_cfg.handheld_hw.manual_tdp_watts = None;
    let _ = app_cfg.save();
    Ok(status)
}
