//! Epic Games launch helpers.
//!
//! OmniPlay installs Epic games with Legendary and starts them by
//! spawning the game executable from the Legendary launch JSON. This
//! module holds the platform-independent decisions around that:
//! turning Legendary paths into real files (Windows separators, case
//! differences), choosing between the Epic Games Launcher URI and the
//! Legendary direct launch, redacting Epic credentials from logged
//! command lines, explaining exit codes, and matching the game process
//! when a launcher hands off and exits.

use std::path::{Path, PathBuf};
use std::time::Duration;

/// How an Epic game is started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EpicLaunchMethod {
    /// The Epic Games Launcher URI, handed to the installed Epic Games
    /// Launcher, which authenticates the game itself.
    EpicGamesLauncherUri,
    /// The game executable from the Legendary launch JSON, started with
    /// the Epic exchange-code arguments Legendary generates, through
    /// Wine/Proton on Linux.
    LegendaryDirect,
}

impl EpicLaunchMethod {
    pub fn label(self) -> &'static str {
        match self {
            EpicLaunchMethod::EpicGamesLauncherUri => "Epic Games Launcher URI",
            EpicLaunchMethod::LegendaryDirect => "Legendary direct launch",
        }
    }
}

/// Pick the launch method. On Windows the Epic Games Launcher is
/// preferred when it is installed: it owns the Epic session and starts
/// the game exactly as the store does. Legendary stays the fallback,
/// and is always used on Linux and macOS where the launcher does not
/// run natively.
pub fn choose_method(
    os: &str,
    egl_installed: bool,
    legendary_available: bool,
) -> Option<EpicLaunchMethod> {
    if os == "windows" && egl_installed {
        return Some(EpicLaunchMethod::EpicGamesLauncherUri);
    }
    legendary_available.then_some(EpicLaunchMethod::LegendaryDirect)
}

/// Epic app names are ASCII letters, digits, '.', '_' and '-'.
pub fn is_safe_app_name(app: &str) -> bool {
    !app.is_empty()
        && app.len() <= 128
        && app
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// Launch URI for the Epic Games Launcher.
pub fn egl_launch_uri(app_name: &str) -> Option<String> {
    is_safe_app_name(app_name)
        .then(|| format!("com.epicgames.launcher://apps/{app_name}?action=launch&silent=true"))
}

/// Command that opens an Epic Games Launcher URI on Windows without
/// cmd.exe, so the ampersand in the query string is never interpreted
/// by the shell.
pub fn egl_uri_command(uri: &str) -> (String, Vec<String>) {
    ("explorer.exe".to_string(), vec![uri.to_string()])
}

/// Candidate locations of EpicGamesLauncher.exe on Windows.
pub fn egl_candidate_paths(
    program_files_x86: Option<&str>,
    program_files: Option<&str>,
    local_app_data: Option<&str>,
) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for base in [program_files_x86, program_files].into_iter().flatten() {
        let base = base.trim_end_matches(['\\', '/']);
        if base.is_empty() {
            continue;
        }
        out.push(PathBuf::from(format!(
            r"{base}\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe"
        )));
        out.push(PathBuf::from(format!(
            r"{base}\Epic Games\Launcher\Portal\Binaries\Win32\EpicGamesLauncher.exe"
        )));
    }
    if let Some(local) = local_app_data {
        let local = local.trim_end_matches(['\\', '/']);
        if !local.is_empty() {
            out.push(PathBuf::from(format!(
                r"{local}\Epic Games\Launcher\Portal\Binaries\Win64\EpicGamesLauncher.exe"
            )));
        }
    }
    out
}

/// Whether the Epic Games Launcher is installed (Windows only).
pub fn egl_installed() -> bool {
    if !cfg!(target_os = "windows") {
        return false;
    }
    let pf86 = std::env::var("ProgramFiles(x86)").ok();
    let pf = std::env::var("ProgramFiles").ok();
    let local = std::env::var("LOCALAPPDATA").ok();
    if egl_candidate_paths(pf86.as_deref(), pf.as_deref(), local.as_deref())
        .iter()
        .any(|p| p.is_file())
    {
        return true;
    }
    // Fall back to the launcher's manifest folder, which exists once
    // the launcher has run at least once.
    std::env::var("ProgramData")
        .map(|d| {
            PathBuf::from(d)
                .join("Epic")
                .join("EpicGamesLauncher")
                .join("Data")
                .join("Manifests")
                .is_dir()
        })
        .unwrap_or(false)
}

/// Convert Windows separators to the host separator on Unix. Legendary
/// already normalizes most paths, but manifests and overrides can keep
/// backslashes, which Unix treats as ordinary filename characters.
pub fn normalize_separators(path: &str, windows_host: bool) -> String {
    if windows_host {
        path.to_string()
    } else {
        path.replace('\\', "/")
    }
}

fn is_windows_absolute(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

/// Join a Legendary game directory and executable the way the host
/// file system expects.
pub fn resolve_executable(game_dir: &str, game_exe: &str, windows_host: bool) -> PathBuf {
    let dir = normalize_separators(game_dir, windows_host);
    let mut exe = normalize_separators(game_exe.trim(), windows_host);
    if !windows_host {
        exe = exe.trim_start_matches('/').to_string();
        if is_windows_absolute(&exe) {
            return PathBuf::from(exe);
        }
        return Path::new(&dir).join(exe);
    }
    if is_windows_absolute(&exe) || exe.starts_with("\\\\") || Path::new(&exe).is_absolute() {
        PathBuf::from(exe)
    } else {
        Path::new(&dir).join(exe)
    }
}

/// Find a path on disk, retrying each component case-insensitively.
/// Epic manifests sometimes disagree with the extracted files on case,
/// which Windows ignores but Linux and Wine do not.
pub fn find_case_insensitive(path: &Path) -> Option<PathBuf> {
    if path.exists() {
        return Some(path.to_path_buf());
    }
    let mut current = PathBuf::new();
    for comp in path.components() {
        let part = comp.as_os_str();
        let candidate = current.join(part);
        if current.as_os_str().is_empty() || candidate.exists() {
            current = candidate;
            continue;
        }
        let wanted = part.to_string_lossy().to_lowercase();
        let found = std::fs::read_dir(&current)
            .ok()?
            .flatten()
            .find(|e| e.file_name().to_string_lossy().to_lowercase() == wanted)?;
        current = found.path();
    }
    current.exists().then_some(current)
}

/// Replace Epic credentials in a command line with a redaction marker.
pub fn redact_command_line(command: &str) -> String {
    const SECRETS: &[&str] = &[
        "-AUTH_PASSWORD=",
        "-epicovt=",
        "-AUTH_TOKEN=",
        "-epicusername=",
    ];
    command
        .split(' ')
        .map(|word| {
            for key in SECRETS {
                if let Some(pos) = word.find(key) {
                    return format!("{}{}<redacted>", &word[..pos], key);
                }
            }
            word.to_string()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Human explanation of an exit code seen right after an Epic launch.
pub fn explain_exit_code(code: i32, os: &str) -> Option<String> {
    match (code, os) {
        (53, "linux") | (53, "macos") => Some(
            "exit code 53 from Wine/Proton is STATUS_DLL_NOT_FOUND: Wine could not open the game executable or load a DLL it needs"
                .to_string(),
        ),
        (53, "windows") => Some(
            "exit code 53 on Windows is ERROR_BAD_NETPATH (a path could not be reached), or the game's own error code"
                .to_string(),
        ),
        (127, "linux") => {
            Some("exit code 127: the launcher or compatibility tool was not found".to_string())
        }
        (c, _) if c as u32 == 0xC000_0135 => {
            Some("STATUS_DLL_NOT_FOUND: the executable or a required DLL is missing".to_string())
        }
        _ => None,
    }
}

/// How long to wait for the game process to show up after a launcher
/// or URI shim exits.
pub const HANDOFF_GRACE: Duration = Duration::from_secs(45);

/// File name of an executable path, lowercased, for process matching.
pub fn exe_file_name(path: &Path) -> Option<String> {
    let s = path.to_string_lossy();
    let name = s.rsplit(['/', '\\']).next()?.trim();
    (!name.is_empty()).then(|| name.to_lowercase())
}

/// Whether a running process belongs to the launched game: same
/// executable file name, or an executable located inside the install
/// directory (bootstrappers start the real game under another name).
pub fn process_matches_game(
    process_exe: &str,
    game_exe_name: Option<&str>,
    install_dir: Option<&str>,
) -> bool {
    let exe = process_exe.to_lowercase().replace('\\', "/");
    if exe.is_empty() {
        return false;
    }
    if let Some(name) = game_exe_name {
        let base = exe.rsplit('/').next().unwrap_or(&exe);
        if base == name.to_lowercase() {
            return true;
        }
    }
    if let Some(dir) = install_dir {
        let dir = dir.to_lowercase().replace('\\', "/");
        let dir = dir.trim_end_matches('/');
        if !dir.is_empty() && exe.starts_with(&format!("{dir}/")) {
            return true;
        }
    }
    false
}

/// PIDs of running processes that belong to the launched game.
#[cfg(target_os = "linux")]
pub fn game_processes(game_exe_name: Option<&str>, install_dir: Option<&str>) -> Vec<u32> {
    let mut pids = Vec::new();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return pids;
    };
    let me = std::process::id();
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|s| s.parse::<u32>().ok())
        else {
            continue;
        };
        if pid == me {
            continue;
        }
        let exe = std::fs::read_link(entry.path().join("exe"))
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        let cmdline = std::fs::read(entry.path().join("cmdline")).unwrap_or_default();
        let cmdline = String::from_utf8_lossy(&cmdline).replace('\0', " ");
        // Wine processes show the Windows path in their command line.
        let hit = process_matches_game(&exe, game_exe_name, install_dir)
            || game_exe_name.is_some_and(|name| {
                cmdline
                    .to_lowercase()
                    .replace('\\', "/")
                    .split_whitespace()
                    .any(|w| w.trim_matches('"').rsplit('/').next() == Some(name))
            });
        if hit {
            pids.push(pid);
        }
    }
    pids
}

/// PIDs of running processes that belong to the launched game.
#[cfg(target_os = "windows")]
pub fn game_processes(game_exe_name: Option<&str>, install_dir: Option<&str>) -> Vec<u32> {
    use std::os::windows::process::CommandExt;
    let mut cmd = std::process::Command::new("powershell");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-Command",
        "Get-CimInstance Win32_Process | ForEach-Object { \"$($_.ProcessId)`t$($_.ExecutablePath)`t$($_.Name)\" }",
    ]);
    cmd.creation_flags(0x0800_0000);
    let Ok(out) = cmd.output() else {
        return Vec::new();
    };
    let me = std::process::id();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let mut parts = line.trim_end().split('\t');
            let pid: u32 = parts.next()?.trim().parse().ok()?;
            let path = parts.next().unwrap_or("").trim();
            let name = parts.next().unwrap_or("").trim();
            let exe = if path.is_empty() { name } else { path };
            let hit = process_matches_game(exe, game_exe_name, None)
                || process_matches_game(exe, None, install_dir);
            (pid != me && hit).then_some(pid)
        })
        .collect()
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn game_processes(_game_exe_name: Option<&str>, _install_dir: Option<&str>) -> Vec<u32> {
    Vec::new()
}

/// Append a diagnostic block to the per-game launch diagnostics file
/// under the OmniPlay config folder (logs/launch). Best effort:
/// diagnostics must never make a launch fail.
pub fn append_diagnostic(game_id: &str, lines: &[String]) {
    let safe: String = game_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let dir = crate::config_dir().join("logs").join("launch");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join(format!("{safe}.log"));
    // Keep the file bounded.
    if std::fs::metadata(&path)
        .map(|m| m.len() > 512 * 1024)
        .unwrap_or(false)
    {
        let _ = std::fs::remove_file(&path);
    }
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let _ = writeln!(f, "--- launch at unix {stamp}");
        for line in lines {
            let _ = writeln!(f, "{}", redact_command_line(line));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_prefers_epic_launcher_when_installed() {
        assert_eq!(
            choose_method("windows", true, true),
            Some(EpicLaunchMethod::EpicGamesLauncherUri)
        );
        assert_eq!(
            choose_method("windows", false, true),
            Some(EpicLaunchMethod::LegendaryDirect)
        );
        assert_eq!(choose_method("windows", false, false), None);
        assert_eq!(
            choose_method("linux", true, true),
            Some(EpicLaunchMethod::LegendaryDirect)
        );
    }

    #[test]
    fn uri_is_built_only_for_safe_app_names() {
        assert_eq!(
            egl_launch_uri("Hob").as_deref(),
            Some("com.epicgames.launcher://apps/Hob?action=launch&silent=true")
        );
        assert!(egl_launch_uri("Hob&calc").is_none());
        assert!(egl_launch_uri("").is_none());
        let (program, args) = egl_uri_command(&egl_launch_uri("Hob").unwrap());
        assert_eq!(program, "explorer.exe");
        assert_eq!(args.len(), 1);
    }

    #[test]
    fn backslash_paths_resolve_on_unix() {
        let p = resolve_executable("/games/Epic/Hob", "Binaries\\Win32\\Hob.exe", false);
        assert_eq!(p, PathBuf::from("/games/Epic/Hob/Binaries/Win32/Hob.exe"));
        let p = resolve_executable("C:\\Games\\Hob", "Hob.exe", true);
        assert_eq!(p, PathBuf::from("C:\\Games\\Hob").join("Hob.exe"));
    }

    #[test]
    fn case_mismatch_is_found() {
        let dir = std::env::temp_dir().join(format!("omniplay-epic-case-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("binaries")).unwrap();
        std::fs::write(dir.join("binaries").join("hob.exe"), b"MZ").unwrap();
        let wanted = dir.join("Binaries").join("Hob.exe");
        let found = find_case_insensitive(&wanted).unwrap();
        assert!(found.is_file());
        assert!(find_case_insensitive(&dir.join("nope.exe")).is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn credentials_are_redacted() {
        let cmd =
            "wine /games/Hob.exe -AUTH_LOGIN=unused -AUTH_PASSWORD=abc123 -epicapp=Hob -epicovt=/tmp/x.ovt";
        let red = redact_command_line(cmd);
        assert!(!red.contains("abc123"));
        assert!(!red.contains("/tmp/x.ovt"));
        assert!(red.contains("-AUTH_PASSWORD=<redacted>"));
        assert!(red.contains("-epicapp=Hob"));
    }

    #[test]
    fn exit_code_53_is_explained() {
        assert!(explain_exit_code(53, "linux")
            .unwrap()
            .contains("STATUS_DLL_NOT_FOUND"));
        assert!(explain_exit_code(53, "windows")
            .unwrap()
            .contains("ERROR_BAD_NETPATH"));
        assert!(explain_exit_code(1, "linux").is_none());
    }

    #[test]
    fn game_process_matching() {
        assert_eq!(
            exe_file_name(Path::new("C:\\Games\\Hob\\Hob.exe")).as_deref(),
            Some("hob.exe")
        );
        assert!(process_matches_game(
            "/games/Epic/Hob/Hob.exe",
            Some("hob.exe"),
            None
        ));
        assert!(process_matches_game(
            "C:\\Games\\Epic\\Hob\\Bin\\Shipping.exe",
            Some("hob.exe"),
            Some("C:\\Games\\Epic\\Hob")
        ));
        assert!(!process_matches_game(
            "/usr/bin/explorer.exe",
            Some("hob.exe"),
            Some("/games/Epic/Hob")
        ));
        assert!(!process_matches_game("", Some("hob.exe"), None));
    }

    #[test]
    fn egl_paths_cover_standard_locations() {
        let paths = egl_candidate_paths(Some("C:\\Program Files (x86)"), None, None);
        assert!(paths[0]
            .to_string_lossy()
            .replace('/', "\\")
            .ends_with("Epic Games\\Launcher\\Portal\\Binaries\\Win64\\EpicGamesLauncher.exe"));
    }
}
