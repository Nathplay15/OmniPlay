//! Invisible Steam client orchestration & optional SteamCMD download path.
//!
//! OmniPlay never bypasses DRM or Steamworks. Instead, when "Invisible Steam"
//! (Steam background mode) is enabled, OmniPlay starts the official Steam
//! client silently/minimized to the system tray (or hidden on macOS), waits
//! until it is ready, and dispatches `steam://rungameid/<appid>`,
//! `steam://install/<appid>`, and `steam://uninstall/<appid>` URIs without
//! bringing up the Steam library UI.
//!
//! Optionally, power users who have installed Valve's `steamcmd` CLI tool
//! can use it for downloads (relying solely on SteamCMD's own cached login
//! and Steam Guard flow; OmniPlay never prompts for or stores passwords).

use crate::backends::find_on_path;
use crate::launch::{is_safe_uri, LaunchCommand};
#[cfg(not(target_os = "windows"))]
use crate::steam::home_dir;
use crate::steam::SteamConnector;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub mod session;

/// Persisted settings for Invisible Steam (background mode) and SteamCMD.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SteamBackgroundConfig {
    /// Start Steam silently in the background when launching or installing
    /// Steam games. Enabled by default.
    pub enabled: bool,
    /// Start Steam silently in the background as soon as OmniPlay opens.
    pub start_on_launch: bool,
    /// Automatically shut down Steam after a Steam game session ends
    /// (only when OmniPlay itself started Steam).
    pub shutdown_after_session: bool,
    /// Close Steam after a Steam game launched from OmniPlay ends (only when
    /// OmniPlay itself started Steam).
    pub close_after_game: bool,
    /// Delay before closing Steam, allowing cloud saves to finish.
    pub close_after_game_delay_secs: u64,
    /// Advanced: prefer an installed SteamCMD binary for Steam downloads.
    pub use_steamcmd: bool,
    /// Optional custom path to the `steamcmd` executable.
    pub steamcmd_path: Option<PathBuf>,
    /// Optional Steam account username for SteamCMD cached logins.
    /// Passwords are never stored by OmniPlay.
    pub steamcmd_username: Option<String>,
}

impl Default for SteamBackgroundConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            start_on_launch: false,
            shutdown_after_session: false,
            close_after_game: true,
            close_after_game_delay_secs: session::DEFAULT_GRACE_SECS,
            use_steamcmd: false,
            steamcmd_path: None,
            steamcmd_username: None,
        }
    }
}

/// Runtime state of the local Steam client as seen by OmniPlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SteamClientState {
    NotInstalled,
    Stopped,
    Starting,
    RunningHidden,
    Running,
    Stopping,
}

/// Snapshot of Steam client & SteamCMD status sent to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SteamStatus {
    pub state: SteamClientState,
    pub installed: bool,
    pub executable: Option<String>,
    pub is_flatpak: bool,
    pub started_by_omniplay: bool,
    pub steamcmd_available: bool,
    pub steamcmd_path: Option<String>,
    pub message: String,
}

/// Detected local Steam client installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamInstallation {
    pub executable: PathBuf,
    pub is_flatpak: bool,
    pub root: Option<PathBuf>,
}

/// Supported `steam://` URI actions dispatched by OmniPlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SteamUriAction {
    RunGame,
    Install,
    Uninstall,
}

/// Pure state machine tracking Steam client lifecycle and ownership.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamLifecycle {
    state: SteamClientState,
    started_by_omniplay: bool,
}

impl Default for SteamLifecycle {
    fn default() -> Self {
        Self::new(false)
    }
}

impl SteamLifecycle {
    pub fn new(installed: bool) -> Self {
        Self {
            state: if installed {
                SteamClientState::Stopped
            } else {
                SteamClientState::NotInstalled
            },
            started_by_omniplay: false,
        }
    }

    pub fn state(&self) -> SteamClientState {
        self.state
    }

    pub fn started_by_omniplay(&self) -> bool {
        self.started_by_omniplay
    }

    /// Synchronize with an OS-level observation of whether Steam is installed
    /// and currently running.
    pub fn sync_observation(&mut self, installed: bool, running: bool) {
        if !installed {
            self.state = SteamClientState::NotInstalled;
            self.started_by_omniplay = false;
            return;
        }
        if running {
            match self.state {
                SteamClientState::Starting | SteamClientState::RunningHidden => {
                    self.state = SteamClientState::RunningHidden;
                }
                SteamClientState::Stopping => {}
                _ => {
                    self.state = if self.started_by_omniplay {
                        SteamClientState::RunningHidden
                    } else {
                        SteamClientState::Running
                    };
                }
            }
        } else if self.state != SteamClientState::Starting {
            self.state = SteamClientState::Stopped;
            self.started_by_omniplay = false;
        }
    }

    pub fn mark_starting(&mut self) {
        self.state = SteamClientState::Starting;
        self.started_by_omniplay = true;
    }

    pub fn mark_ready_hidden(&mut self) {
        self.state = SteamClientState::RunningHidden;
        self.started_by_omniplay = true;
    }

    pub fn mark_running_external(&mut self) {
        self.state = SteamClientState::Running;
        self.started_by_omniplay = false;
    }

    pub fn mark_stopping(&mut self) {
        self.state = SteamClientState::Stopping;
    }

    pub fn mark_stopped(&mut self) {
        self.state = SteamClientState::Stopped;
        self.started_by_omniplay = false;
    }

    /// Only shut down Steam automatically after a session if the user enabled
    /// the option AND OmniPlay itself launched Steam (so we never kill a Steam
    /// session the user opened manually).
    pub fn should_shutdown_after_session(&self, cfg: &SteamBackgroundConfig) -> bool {
        cfg.enabled
            && cfg.shutdown_after_session
            && self.started_by_omniplay
            && matches!(
                self.state,
                SteamClientState::RunningHidden | SteamClientState::Running
            )
    }
}

/// Clear, user-facing error when Steam is not installed on the host.
pub fn not_installed_message() -> &'static str {
    "Steam is not installed on this machine. Install the Steam client from https://store.steampowered.com/about/ to play or install Steam games (required for Steamworks/DRM)."
}

/// Validate a Steam AppID (strictly non-empty ASCII digits).
pub fn is_valid_appid(appid: &str) -> bool {
    !appid.is_empty() && appid.bytes().all(|b| b.is_ascii_digit())
}

/// Build a validated `steam://` URI for running, installing, or uninstalling an app.
pub fn build_steam_uri(action: SteamUriAction, appid: &str) -> Option<String> {
    if !is_valid_appid(appid) {
        return None;
    }
    let verb = match action {
        SteamUriAction::RunGame => "rungameid",
        SteamUriAction::Install => "install",
        SteamUriAction::Uninstall => "uninstall",
    };
    let uri = format!("steam://{verb}/{appid}");
    is_safe_uri(&uri).then_some(uri)
}

/// Flags passed to the Steam client to keep it minimized/hidden in the
/// background without opening the main store/library or Friends windows.
///
/// Note: Valve removed `-no-browser` in 2023 when the current CEF UI replaced
/// legacy VGUI, so we intentionally do not pass it. `-silent`, `-nofriendsui`,
/// and `-nochatui` remain safe across Windows, Linux, and macOS.
pub fn silent_flags_for(os: &str) -> Vec<String> {
    match os {
        "windows" | "linux" | "macos" => vec![
            "-silent".to_string(),
            "-nofriendsui".to_string(),
            "-nochatui".to_string(),
        ],
        _ => vec!["-silent".to_string()],
    }
}

/// Build the OS-specific command to start the Steam client silently in the
/// background without stealing focus.
pub fn silent_start_command_for(os: &str, install: &SteamInstallation) -> LaunchCommand {
    let flags = silent_flags_for(os);
    match os {
        "macos" => {
            // `open -g -j -a Steam --args ...` launches Steam in the
            // background (`-g`) and hidden (`-j`) so it does not steal
            // fullscreen focus from OmniPlay.
            let mut args = vec![
                "-g".to_string(),
                "-j".to_string(),
                "-a".to_string(),
                "Steam".to_string(),
                "--args".to_string(),
            ];
            args.extend(flags);
            LaunchCommand {
                program: "open".to_string(),
                args,
                working_dir: None,
                env: vec![],
            }
        }
        "linux" if install.is_flatpak => {
            let mut args = vec!["run".to_string(), "com.valvesoftware.Steam".to_string()];
            args.extend(flags);
            LaunchCommand {
                program: "flatpak".to_string(),
                args,
                working_dir: None,
                env: vec![],
            }
        }
        _ => LaunchCommand {
            program: install.executable.to_string_lossy().to_string(),
            args: flags,
            working_dir: install.root.clone(),
            env: vec![],
        },
    }
}

/// Build the OS-specific command to dispatch a `steam://` URI through the
/// silent Steam client without popping up the main Steam window.
pub fn uri_launch_command_for(
    os: &str,
    install: &SteamInstallation,
    uri: &str,
) -> Option<LaunchCommand> {
    if !uri.starts_with("steam://") || !is_safe_uri(uri) {
        return None;
    }
    match os {
        "macos" => Some(LaunchCommand {
            program: "open".to_string(),
            args: vec![
                "-g".to_string(),
                "-j".to_string(),
                "-a".to_string(),
                "Steam".to_string(),
                "--args".to_string(),
                "-silent".to_string(),
                uri.to_string(),
            ],
            working_dir: None,
            env: vec![],
        }),
        "linux" if install.is_flatpak => Some(LaunchCommand {
            program: "flatpak".to_string(),
            args: vec![
                "run".to_string(),
                "com.valvesoftware.Steam".to_string(),
                "-silent".to_string(),
                uri.to_string(),
            ],
            working_dir: None,
            env: vec![],
        }),
        _ => Some(LaunchCommand {
            program: install.executable.to_string_lossy().to_string(),
            args: vec!["-silent".to_string(), uri.to_string()],
            working_dir: install.root.clone(),
            env: vec![],
        }),
    }
}

/// Build the OS-specific command to gracefully shut down the Steam client.
pub fn shutdown_command_for(os: &str, install: &SteamInstallation) -> LaunchCommand {
    match os {
        "macos" => {
            if install.executable.exists() {
                LaunchCommand {
                    program: install.executable.to_string_lossy().to_string(),
                    args: vec!["-shutdown".to_string()],
                    working_dir: None,
                    env: vec![],
                }
            } else {
                LaunchCommand {
                    program: "open".to_string(),
                    args: vec![
                        "-g".to_string(),
                        "-j".to_string(),
                        "-a".to_string(),
                        "Steam".to_string(),
                        "--args".to_string(),
                        "-shutdown".to_string(),
                    ],
                    working_dir: None,
                    env: vec![],
                }
            }
        }
        "linux" if install.is_flatpak => LaunchCommand {
            program: "flatpak".to_string(),
            args: vec![
                "run".to_string(),
                "com.valvesoftware.Steam".to_string(),
                "-shutdown".to_string(),
            ],
            working_dir: None,
            env: vec![],
        },
        _ => LaunchCommand {
            program: install.executable.to_string_lossy().to_string(),
            args: vec!["-shutdown".to_string()],
            working_dir: install.root.clone(),
            env: vec![],
        },
    }
}

/// Detect the Steam client executable on the current platform.
pub fn detect_steam_client() -> Option<SteamInstallation> {
    let roots = SteamConnector::detect_roots();
    let root = roots.first().cloned();

    #[cfg(target_os = "windows")]
    {
        for r in &roots {
            let exe = r.join("steam.exe");
            if exe.is_file() {
                return Some(SteamInstallation {
                    executable: exe,
                    is_flatpak: false,
                    root: Some(r.clone()),
                });
            }
        }
        for candidate in [
            PathBuf::from(r"C:Program Files (x86)Steamsteam.exe"),
            PathBuf::from(r"C:Program FilesSteamsteam.exe"),
        ] {
            if candidate.is_file() {
                let r = candidate.parent().map(Path::to_path_buf);
                return Some(SteamInstallation {
                    executable: candidate,
                    is_flatpak: false,
                    root: r,
                });
            }
        }
        if let Some(exe) = find_on_path("steam.exe") {
            let r = exe.parent().map(Path::to_path_buf).or(root);
            return Some(SteamInstallation {
                executable: exe,
                is_flatpak: false,
                root: r,
            });
        }
        None
    }

    #[cfg(target_os = "macos")]
    {
        let mut candidates = vec![PathBuf::from(
            "/Applications/Steam.app/Contents/MacOS/steam_osx",
        )];
        if let Some(home) = home_dir() {
            candidates.push(home.join("Applications/Steam.app/Contents/MacOS/steam_osx"));
        }
        for candidate in candidates {
            if candidate.is_file() {
                return Some(SteamInstallation {
                    executable: candidate,
                    is_flatpak: false,
                    root,
                });
            }
        }
        if Path::new("/Applications/Steam.app").is_dir() {
            return Some(SteamInstallation {
                executable: PathBuf::from("/Applications/Steam.app/Contents/MacOS/steam_osx"),
                is_flatpak: false,
                root,
            });
        }
        None
    }

    #[cfg(target_os = "linux")]
    {
        if let Some(exe) = find_on_path("steam") {
            return Some(SteamInstallation {
                executable: exe,
                is_flatpak: false,
                root,
            });
        }
        for candidate in ["/usr/bin/steam", "/usr/games/steam", "/usr/local/bin/steam"] {
            let p = PathBuf::from(candidate);
            if p.is_file() {
                return Some(SteamInstallation {
                    executable: p,
                    is_flatpak: false,
                    root,
                });
            }
        }
        // Check Flatpak Steam installation.
        let has_flatpak_dir = home_dir()
            .map(|h| h.join(".var/app/com.valvesoftware.Steam").is_dir())
            .unwrap_or(false)
            || Path::new("/var/lib/flatpak/app/com.valvesoftware.Steam").is_dir();
        if has_flatpak_dir && find_on_path("flatpak").is_some() {
            return Some(SteamInstallation {
                executable: PathBuf::from("flatpak"),
                is_flatpak: true,
                root,
            });
        }
        None
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        let _ = root;
        None
    }
}

/// Check whether the Steam client process is currently running.
pub fn is_steam_running() -> bool {
    #[cfg(target_os = "linux")]
    {
        // Fast path: check ~/.steam/steam.pid first.
        if let Some(home) = home_dir() {
            if let Ok(pid_str) = std::fs::read_to_string(home.join(".steam/steam.pid")) {
                let pid = pid_str.trim();
                if !pid.is_empty()
                    && pid.bytes().all(|b| b.is_ascii_digit())
                    && Path::new("/proc").join(pid).is_dir()
                {
                    return true;
                }
            }
        }
        // Fallback: scan /proc/*/comm for steam / steamwebhelper.
        if let Ok(entries) = std::fs::read_dir("/proc") {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if !name.bytes().all(|b| b.is_ascii_digit()) {
                    continue;
                }
                if let Ok(comm) = std::fs::read_to_string(entry.path().join("comm")) {
                    let c = comm.trim();
                    if c == "steam" || c == "steamwebhelper" {
                        return true;
                    }
                }
            }
        }
        false
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("pgrep")
            .args(["-x", "steam_osx"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    #[cfg(target_os = "windows")]
    {
        let mut cmd = std::process::Command::new("tasklist");
        cmd.args(["/FI", "IMAGENAME eq steam.exe", "/NH"]);
        crate::backends::hide_console(&mut cmd);
        cmd.output()
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .to_lowercase()
                    .contains("steam.exe")
            })
            .unwrap_or(false)
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        false
    }
}

/// Poll until the Steam client is running and ready to accept URI commands,
/// or until `timeout` elapses.
pub fn wait_until_ready(timeout: Duration, poll: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if is_steam_running() {
            // Give Steam's IPC pipe a brief settle window after appearing in
            // the process list so URI dispatch succeeds.
            std::thread::sleep(Duration::from_millis(1200));
            return true;
        }
        std::thread::sleep(poll);
    }
    false
}

/// Build a complete `SteamStatus` snapshot for the UI.
pub fn current_status(lifecycle: &mut SteamLifecycle, cfg: &SteamBackgroundConfig) -> SteamStatus {
    let install = detect_steam_client();
    let installed = install.is_some();
    let running = if installed { is_steam_running() } else { false };
    lifecycle.sync_observation(installed, running);

    let steamcmd = detect_steamcmd(cfg.steamcmd_path.as_deref());
    let message = match lifecycle.state() {
        SteamClientState::NotInstalled => not_installed_message().to_string(),
        SteamClientState::Stopped => "Steam is installed and currently stopped.".to_string(),
        SteamClientState::Starting => "Starting Steam silently in the background…".to_string(),
        SteamClientState::RunningHidden => {
            "Steam is running silently in the background (DRM/Steamworks ready).".to_string()
        }
        SteamClientState::Running => "Steam is running (started outside OmniPlay).".to_string(),
        SteamClientState::Stopping => "Shutting down Steam…".to_string(),
    };

    SteamStatus {
        state: lifecycle.state(),
        installed,
        executable: install
            .as_ref()
            .map(|i| i.executable.to_string_lossy().to_string()),
        is_flatpak: install.as_ref().map(|i| i.is_flatpak).unwrap_or(false),
        started_by_omniplay: lifecycle.started_by_omniplay(),
        steamcmd_available: steamcmd.is_some(),
        steamcmd_path: steamcmd.map(|p| p.to_string_lossy().to_string()),
        message,
    }
}

// ---- Optional SteamCMD support (never bundles binaries, never stores passwords) ----

/// Validate a SteamCMD username so it cannot inject extra SteamCMD commands
/// or shell metacharacters.
pub fn is_safe_steamcmd_username(username: &str) -> bool {
    let u = username.trim();
    !u.is_empty()
        && u.len() <= 64
        && u.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'@'))
}

/// Detect an already-installed `steamcmd` binary on the host.
pub fn detect_steamcmd(custom_path: Option<&Path>) -> Option<PathBuf> {
    if let Some(p) = custom_path {
        if !p.as_os_str().is_empty() && p.is_file() {
            return Some(p.to_path_buf());
        }
    }
    let exe_name = if cfg!(target_os = "windows") {
        "steamcmd.exe"
    } else {
        "steamcmd"
    };
    if let Some(p) = find_on_path(exe_name) {
        return Some(p);
    }

    let mut candidates: Vec<PathBuf> = Vec::new();
    #[cfg(target_os = "linux")]
    {
        candidates.push(PathBuf::from("/usr/games/steamcmd"));
        candidates.push(PathBuf::from("/usr/bin/steamcmd"));
        candidates.push(PathBuf::from("/usr/local/bin/steamcmd"));
        if let Some(home) = home_dir() {
            candidates.push(home.join(".local/share/steamcmd/steamcmd.sh"));
            candidates.push(home.join("steamcmd/steamcmd.sh"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        candidates.push(PathBuf::from("/opt/homebrew/bin/steamcmd"));
        candidates.push(PathBuf::from("/usr/local/bin/steamcmd"));
        if let Some(home) = home_dir() {
            candidates.push(home.join("steamcmd/steamcmd.sh"));
        }
    }
    #[cfg(target_os = "windows")]
    {
        candidates.push(PathBuf::from(r"C:steamcmdsteamcmd.exe"));
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            candidates.push(PathBuf::from(local).join(r"steamcmdsteamcmd.exe"));
        }
    }

    candidates.into_iter().find(|p| p.is_file())
}

/// Build a non-interactive SteamCMD download command that relies strictly on
/// SteamCMD's own cached credentials (or `anonymous` when no username is set).
/// Never accepts or passes a password.
pub fn build_steamcmd_install_command(
    steamcmd: &Path,
    install_dir: &Path,
    username: Option<&str>,
    appid: &str,
) -> Option<LaunchCommand> {
    if !is_valid_appid(appid) {
        return None;
    }
    let login = match username.map(str::trim).filter(|s| !s.is_empty()) {
        Some(u) if is_safe_steamcmd_username(u) => u.to_string(),
        Some(_) => return None,
        None => "anonymous".to_string(),
    };
    Some(LaunchCommand {
        program: steamcmd.to_string_lossy().to_string(),
        args: vec![
            "+force_install_dir".to_string(),
            install_dir.to_string_lossy().to_string(),
            "+login".to_string(),
            login,
            "+app_update".to_string(),
            appid.to_string(),
            "validate".to_string(),
            "+quit".to_string(),
        ],
        working_dir: None,
        env: vec![],
    })
}

/// Build an OS-specific command that opens an interactive terminal running
/// `steamcmd +login <user> +quit` so the user can complete password and
/// Steam Guard authentication directly without OmniPlay ever seeing secrets.
pub fn build_steamcmd_login_terminal_command_for(
    os: &str,
    steamcmd: &Path,
    username: Option<&str>,
) -> Option<LaunchCommand> {
    let user = username.map(str::trim).filter(|s| !s.is_empty());
    if let Some(u) = user {
        if !is_safe_steamcmd_username(u) {
            return None;
        }
    }
    let exe = steamcmd.to_string_lossy().to_string();
    match os {
        "windows" => {
            let mut args = vec![
                "/C".to_string(),
                "start".to_string(),
                "SteamCMD Login".to_string(),
                exe,
            ];
            if let Some(u) = user {
                args.extend(["+login".to_string(), u.to_string(), "+quit".to_string()]);
            }
            Some(LaunchCommand {
                program: "cmd".to_string(),
                args,
                working_dir: None,
                env: vec![],
            })
        }
        "macos" => {
            // Open Terminal.app with a safe AppleScript invocation.
            let escaped_exe = exe.replace('\\', "\\\\").replace('"', "\\\"");
            let script = match user {
                Some(u) => format!(
                    "tell application \"Terminal\" to do script \"'{escaped_exe}' +login {u} +quit\""
                ),
                None => format!("tell application \"Terminal\" to do script \"'{escaped_exe}'\""),
            };
            Some(LaunchCommand {
                program: "osascript".to_string(),
                args: vec!["-e".to_string(), script],
                working_dir: None,
                env: vec![],
            })
        }
        "linux" => {
            let mut cmd_args = vec![exe];
            if let Some(u) = user {
                cmd_args.extend(["+login".to_string(), u.to_string(), "+quit".to_string()]);
            }
            // Pick an installed terminal emulator (or fall back to x-terminal-emulator).
            let (term, flag) = if find_on_path("x-terminal-emulator").is_some() {
                ("x-terminal-emulator", "-e")
            } else if find_on_path("konsole").is_some() {
                ("konsole", "-e")
            } else if find_on_path("gnome-terminal").is_some() {
                ("gnome-terminal", "--")
            } else if find_on_path("xterm").is_some() {
                ("xterm", "-e")
            } else {
                ("x-terminal-emulator", "-e")
            };
            let mut args = vec![flag.to_string()];
            args.extend(cmd_args);
            Some(LaunchCommand {
                program: term.to_string(),
                args,
                working_dir: None,
                env: vec![],
            })
        }
        _ => None,
    }
}

/// Parsed event from a line of SteamCMD stdout/stderr.
#[derive(Debug, Clone, PartialEq)]
pub enum SteamCmdLineEvent {
    Progress { percent: f64, stage: String },
    NeedsInteractiveAuth,
    Success,
    Error(String),
}

/// Parse one output line from SteamCMD into a structured progress/auth event.
pub fn parse_steamcmd_progress_line(line: &str) -> Option<SteamCmdLineEvent> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_lowercase();
    if lower.contains("password:")
        || lower.contains("steam guard")
        || lower.contains("two-factor code")
        || lower.contains("cached credentials not found")
        || lower.contains("login failure: invalid password")
    {
        return Some(SteamCmdLineEvent::NeedsInteractiveAuth);
    }
    if lower.contains("fully installed") && lower.contains("success!") {
        return Some(SteamCmdLineEvent::Success);
    }
    if lower.starts_with("error!") {
        return Some(SteamCmdLineEvent::Error(trimmed.to_string()));
    }
    // Typical line: " Update state (0x61) downloading, progress: 42.35 (1234 / 2914)"
    if let Some(idx) = lower.find("progress:") {
        let rest = trimmed[idx + "progress:".len()..].trim();
        let num_str = rest.split_whitespace().next()?;
        if let Ok(pct) = num_str.parse::<f64>() {
            let stage = if lower.contains("verifying") {
                "Verifying"
            } else if lower.contains("staging") {
                "Staging"
            } else if lower.contains("preallocating") {
                "Preallocating"
            } else {
                "Downloading"
            };
            return Some(SteamCmdLineEvent::Progress {
                percent: pct.clamp(0.0, 100.0),
                stage: stage.to_string(),
            });
        }
    }
    None
}

/// Sanitize a game title into a safe folder name under `steamapps/common/`.
pub fn safe_install_folder_name(title: &str, appid: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == ' ' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim()
        .to_string();
    if cleaned.is_empty() {
        format!("app_{appid}")
    } else {
        cleaned
    }
}

/// After SteamCMD installs into `<library_root>/steamapps/common/<folder_name>`,
/// SteamCMD writes `appmanifest_<appid>.acf` inside
/// `<game_install_dir>/steamapps/`. Copy it into `<library_root>/steamapps/`
/// with `installdir` set to `folder_name` so the Steam client recognizes the
/// game immediately without redownloading.
pub fn sync_steamcmd_manifest(
    game_install_dir: &Path,
    library_root: &Path,
    appid: &str,
    folder_name: &str,
) -> std::io::Result<bool> {
    if !is_valid_appid(appid) {
        return Ok(false);
    }
    let filename = format!("appmanifest_{appid}.acf");
    let src = game_install_dir.join("steamapps").join(&filename);
    if !src.is_file() {
        return Ok(false);
    }
    let dst_dir = library_root.join("steamapps");
    std::fs::create_dir_all(&dst_dir)?;
    let dst = dst_dir.join(&filename);
    let content = std::fs::read_to_string(&src)?;
    let updated = rewrite_installdir(&content, folder_name);
    std::fs::write(&dst, updated)?;
    Ok(true)
}

fn rewrite_installdir(acf: &str, folder_name: &str) -> String {
    let safe = folder_name.replace('"', "");
    let mut out = String::with_capacity(acf.len() + 32);
    let mut replaced = false;
    for line in acf.lines() {
        if !replaced && line.trim_start().starts_with("\"installdir\"") {
            out.push_str(&format!("\t\"installdir\"\t\t\"{safe}\"\n"));
            replaced = true;
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_install(path: &str, is_flatpak: bool) -> SteamInstallation {
        SteamInstallation {
            executable: PathBuf::from(path),
            is_flatpak,
            root: Some(PathBuf::from("/steam")),
        }
    }

    #[test]
    fn default_config_enables_invisible_steam() {
        let cfg = SteamBackgroundConfig::default();
        assert!(cfg.enabled);
        assert!(!cfg.start_on_launch);
        assert!(!cfg.shutdown_after_session);
        assert!(!cfg.use_steamcmd);
        assert!(cfg.steamcmd_path.is_none());
        assert!(cfg.steamcmd_username.is_none());
    }

    #[test]
    fn silent_flags_omit_removed_no_browser() {
        for os in ["windows", "linux", "macos"] {
            let flags = silent_flags_for(os);
            assert!(flags.contains(&"-silent".to_string()));
            assert!(flags.contains(&"-nofriendsui".to_string()));
            assert!(flags.contains(&"-nochatui".to_string()));
            assert!(!flags.contains(&"-no-browser".to_string()));
        }
    }

    #[test]
    fn silent_start_commands_per_os() {
        let win = silent_start_command_for(
            "windows",
            &fake_install(r"C:Program Files (x86)Steamsteam.exe", false),
        );
        assert_eq!(win.program, r"C:Program Files (x86)Steamsteam.exe");
        assert!(win.args.contains(&"-silent".to_string()));

        let linux = silent_start_command_for("linux", &fake_install("/usr/bin/steam", false));
        assert_eq!(linux.program, "/usr/bin/steam");
        assert!(linux.args.contains(&"-silent".to_string()));

        let flatpak = silent_start_command_for("linux", &fake_install("flatpak", true));
        assert_eq!(flatpak.program, "flatpak");
        assert_eq!(flatpak.args[0], "run");
        assert_eq!(flatpak.args[1], "com.valvesoftware.Steam");
        assert!(flatpak.args.contains(&"-silent".to_string()));

        let mac = silent_start_command_for(
            "macos",
            &fake_install("/Applications/Steam.app/Contents/MacOS/steam_osx", false),
        );
        assert_eq!(mac.program, "open");
        assert_eq!(mac.args[0], "-g");
        assert_eq!(mac.args[1], "-j");
        assert!(mac.args.contains(&"-silent".to_string()));
    }

    #[test]
    fn uri_launch_validates_and_builds_per_os() {
        let install = fake_install("/usr/bin/steam", false);
        let cmd = uri_launch_command_for("linux", &install, "steam://rungameid/570").unwrap();
        assert_eq!(cmd.program, "/usr/bin/steam");
        assert_eq!(cmd.args, vec!["-silent", "steam://rungameid/570"]);

        let mac = uri_launch_command_for("macos", &install, "steam://install/570").unwrap();
        assert_eq!(mac.program, "open");
        assert!(mac.args.contains(&"steam://install/570".to_string()));

        // Non-steam or unsafe URIs must be rejected.
        assert!(uri_launch_command_for("linux", &install, "https://example.com").is_none());
        assert!(
            uri_launch_command_for("linux", &install, "steam://rungameid/570 | calc").is_none()
        );
    }

    #[test]
    fn shutdown_commands_per_os() {
        let win = shutdown_command_for(
            "windows",
            &fake_install(r"C:Program Files (x86)Steamsteam.exe", false),
        );
        assert_eq!(win.args, vec!["-shutdown"]);

        let flatpak = shutdown_command_for("linux", &fake_install("flatpak", true));
        assert_eq!(flatpak.program, "flatpak");
        assert_eq!(
            flatpak.args,
            vec!["run", "com.valvesoftware.Steam", "-shutdown"]
        );
    }

    #[test]
    fn build_steam_uri_rejects_non_numeric_appids() {
        assert_eq!(
            build_steam_uri(SteamUriAction::RunGame, "570").as_deref(),
            Some("steam://rungameid/570")
        );
        assert_eq!(
            build_steam_uri(SteamUriAction::Install, "440").as_deref(),
            Some("steam://install/440")
        );
        assert_eq!(
            build_steam_uri(SteamUriAction::Uninstall, "440").as_deref(),
            Some("steam://uninstall/440")
        );
        assert!(build_steam_uri(SteamUriAction::RunGame, "").is_none());
        assert!(build_steam_uri(SteamUriAction::RunGame, "570;rm").is_none());
    }

    #[test]
    fn lifecycle_state_machine_and_shutdown_policy() {
        let mut lc = SteamLifecycle::new(true);
        assert_eq!(lc.state(), SteamClientState::Stopped);
        let mut cfg = SteamBackgroundConfig {
            shutdown_after_session: true,
            ..Default::default()
        };
        assert!(!lc.should_shutdown_after_session(&cfg));

        // Started by OmniPlay -> hidden -> eligible for auto-shutdown.
        lc.mark_starting();
        assert_eq!(lc.state(), SteamClientState::Starting);
        lc.sync_observation(true, true);
        assert_eq!(lc.state(), SteamClientState::RunningHidden);
        assert!(lc.started_by_omniplay());
        assert!(lc.should_shutdown_after_session(&cfg));

        // Disabled option -> never shut down.
        cfg.shutdown_after_session = false;
        assert!(!lc.should_shutdown_after_session(&cfg));

        // Started externally -> never shut down by OmniPlay.
        cfg.shutdown_after_session = true;
        lc.mark_stopped();
        lc.sync_observation(true, true);
        assert_eq!(lc.state(), SteamClientState::Running);
        assert!(!lc.started_by_omniplay());
        assert!(!lc.should_shutdown_after_session(&cfg));

        // Uninstalled observation resets state.
        lc.sync_observation(false, false);
        assert_eq!(lc.state(), SteamClientState::NotInstalled);
    }

    #[test]
    fn steamcmd_install_command_and_validation() {
        let cmd = build_steamcmd_install_command(
            Path::new("/usr/games/steamcmd"),
            Path::new("/lib/steamapps/common/Dota 2"),
            Some("nathplay15"),
            "570",
        )
        .unwrap();
        assert_eq!(cmd.program, "/usr/games/steamcmd");
        assert_eq!(
            cmd.args,
            vec![
                "+force_install_dir",
                "/lib/steamapps/common/Dota 2",
                "+login",
                "nathplay15",
                "+app_update",
                "570",
                "validate",
                "+quit",
            ]
        );
        // Unsafe username with spaces or shell injection is rejected.
        assert!(build_steamcmd_install_command(
            Path::new("/usr/games/steamcmd"),
            Path::new("/lib"),
            Some("user pass"),
            "570",
        )
        .is_none());
        assert!(build_steamcmd_install_command(
            Path::new("/usr/games/steamcmd"),
            Path::new("/lib"),
            Some("user"),
            "bad-id",
        )
        .is_none());
    }

    #[test]
    fn steamcmd_progress_parser_handles_progress_auth_and_done() {
        assert_eq!(
            parse_steamcmd_progress_line(
                " Update state (0x61) downloading, progress: 42.35 (1234 / 2914)"
            ),
            Some(SteamCmdLineEvent::Progress {
                percent: 42.35,
                stage: "Downloading".to_string(),
            })
        );
        assert_eq!(
            parse_steamcmd_progress_line("Enter Steam Guard code:"),
            Some(SteamCmdLineEvent::NeedsInteractiveAuth)
        );
        assert_eq!(
            parse_steamcmd_progress_line("Success! App '570' fully installed."),
            Some(SteamCmdLineEvent::Success)
        );
        assert!(matches!(
            parse_steamcmd_progress_line("ERROR! Failed to install app '570' (No subscription)"),
            Some(SteamCmdLineEvent::Error(_))
        ));
    }

    #[test]
    fn sync_steamcmd_manifest_copies_and_rewrites_installdir() {
        let base =
            std::env::temp_dir().join(format!("omniplay-steamcmd-sync-{}", std::process::id()));
        let game_dir = base.join("steamapps/common/My Game");
        std::fs::create_dir_all(game_dir.join("steamapps")).unwrap();
        std::fs::write(
            game_dir.join("steamapps/appmanifest_570.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"570\"\n\t\"installdir\"\t\t\"old\"\n}\n",
        )
        .unwrap();

        let synced = sync_steamcmd_manifest(&game_dir, &base, "570", "My Game").unwrap();
        assert!(synced);
        let dst = std::fs::read_to_string(base.join("steamapps/appmanifest_570.acf")).unwrap();
        assert!(dst.contains("\"installdir\"\t\t\"My Game\""));
        std::fs::remove_dir_all(&base).ok();
    }
}
