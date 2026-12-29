//! Detection of Steam game sessions and automatic shutdown decisions.

use super::{detect_steam_client, is_steam_running, SteamBackgroundConfig};
#[cfg(target_os = "linux")]
use crate::steam::home_dir;
use crate::steam::SteamConnector;
use crate::vdf;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

pub const DEFAULT_GRACE_SECS: u64 = 30;
pub const MAX_GRACE_SECS: u64 = 3600;
/// How long to wait for a launched game to appear before giving up. If the
/// game never appears, Steam is left running.
pub const LAUNCH_TIMEOUT: Duration = Duration::from_secs(10 * 60);
/// Missing observations required before a running game is considered ended.
const END_CONFIRMATIONS: u8 = 2;
/// Quiet period required after the last observed cloud log activity.
const CLOUD_QUIET: Duration = Duration::from_secs(10);
/// Settle time after another game, an update, or a cloud sync finishes.
const SETTLE: Duration = Duration::from_secs(5);

fn parse_id(s: &str) -> Option<u64> {
    let s = s.trim();
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<u64>().ok()
}

/// Reject files that Steam is in the middle of rewriting: the general VDF
/// parser accepts a document that ends before its blocks are closed.
fn parse_complete_vdf(text: &str) -> Option<BTreeMap<String, vdf::Value>> {
    let mut chars = text.chars().peekable();
    let mut depth = 0usize;
    let mut quoted = false;
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '\\' => {
                    chars.next()?;
                }
                '"' => quoted = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => quoted = true,
            '/' if chars.peek() == Some(&'/') => {
                for next in chars.by_ref() {
                    if next == '\n' {
                        break;
                    }
                }
            }
            '{' => depth += 1,
            '}' => depth = depth.checked_sub(1)?,
            _ => {}
        }
    }
    if quoted || depth != 0 {
        return None;
    }
    vdf::parse(text)
}

/// Read HKCU/Software/Valve/Steam/RunningAppID from a Linux registry.vdf.
/// Returns None when the file is malformed or has no Steam registry section,
/// and Some(0) when Steam has no running app (or does not record this key).
pub fn parse_registry_vdf(text: &str) -> Option<u64> {
    let doc = parse_complete_vdf(text)?;
    let mut node = doc
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("Registry"))
        .map(|(_, v)| v)?;
    for key in ["HKCU", "Software", "Valve", "Steam"] {
        node = node.get(key)?;
    }
    node.as_map()?;
    match node.get("RunningAppID") {
        Some(v) => parse_id(v.as_str()?),
        None => Some(0),
    }
}

/// Parse the output of `reg query HKCU\Software\Valve\Steam /v RunningAppID`.
pub fn parse_windows_registry(output: &str) -> Option<u64> {
    for line in output.lines() {
        let mut parts = line.split_whitespace();
        let (Some(name), Some(kind), Some(value)) = (parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        if !name.eq_ignore_ascii_case("RunningAppID") || parts.next().is_some() {
            continue;
        }
        if !kind.eq_ignore_ascii_case("REG_DWORD")
            && !kind.eq_ignore_ascii_case("REG_QWORD")
            && !kind.eq_ignore_ascii_case("REG_SZ")
        {
            return None;
        }
        if let Some(hex) = value
            .strip_prefix("0x")
            .or_else(|| value.strip_prefix("0X"))
        {
            if hex.is_empty() || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            return u64::from_str_radix(hex, 16).ok();
        }
        return parse_id(value);
    }
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamApp {
    pub appid: u64,
    pub install_dirs: Vec<String>,
    pub flags: u32,
}

/// Whether a manifest describes an update, download, validation or uninstall
/// that is actively in progress. A mere pending update (UpdateRequired) or a
/// paused download does not prevent Steam from closing.
///
/// These are Valve's EAppState values.
pub fn manifest_is_busy(flags: u32) -> bool {
    const UPDATE_RUNNING: u32 = 256;
    const UPDATE_PAUSED: u32 = 512;
    const UPDATE_STARTED: u32 = 1024;
    const UNINSTALLING: u32 = 2048;
    const BACKUP_RUNNING: u32 = 4096;
    const RECONFIGURING: u32 = 65536;
    const VALIDATING: u32 = 131072;
    const ADDING_FILES: u32 = 262144;
    const PREALLOCATING: u32 = 524288;
    const DOWNLOADING: u32 = 1048576;
    const STAGING: u32 = 2097152;
    const COMMITTING: u32 = 4194304;
    const UPDATE_STOPPING: u32 = 8388608;

    let active = UPDATE_RUNNING
        | UPDATE_STARTED
        | RECONFIGURING
        | VALIDATING
        | ADDING_FILES
        | PREALLOCATING
        | DOWNLOADING
        | STAGING
        | COMMITTING
        | UPDATE_STOPPING;
    if flags & (UNINSTALLING | BACKUP_RUNNING) != 0 {
        return true;
    }
    if flags & UPDATE_PAUSED != 0 {
        return false;
    }
    flags & active != 0
}

fn normalize_path(path: &str) -> String {
    let mut p = path.trim().trim_matches('"').replace('\\', "/");
    if cfg!(windows) {
        p = p.to_lowercase();
    } else if p.len() > 3
        && (p.starts_with("Z:/") || p.starts_with("z:/"))
        && Path::new(&p[2..]).is_absolute()
    {
        // Wine exposes the Unix root as drive Z:.
        p = p[2..].to_string();
    }
    if let Some(stripped) = p.strip_prefix("//?/") {
        p = stripped.to_string();
    }
    while p.len() > 1 && p.ends_with('/') {
        p.pop();
    }
    p
}

pub fn parse_session_manifest(text: &str, steamapps: &Path) -> Option<SteamApp> {
    let doc = parse_complete_vdf(text)?;
    let app = doc.get("AppState")?;
    let appid = parse_id(app.get("appid")?.as_str()?)?;
    if appid == 0 {
        return None;
    }
    let flags = match app.get("StateFlags") {
        Some(v) => v.as_str()?.parse::<u32>().ok()?,
        None => 4,
    };
    let mut install_dirs = Vec::new();
    if let Some(dir) = app.get("installdir").and_then(|v| v.as_str()) {
        if !dir.is_empty() && dir != "." && dir != ".." && !dir.contains('/') && !dir.contains('\\')
        {
            let path = steamapps.join("common").join(dir);
            add_dir(&mut install_dirs, &path);
        }
    }
    Some(SteamApp {
        appid,
        install_dirs,
        flags,
    })
}

fn add_dir(dirs: &mut Vec<String>, path: &Path) {
    let mut candidates = vec![path.to_path_buf()];
    if let Ok(real) = fs::canonicalize(path) {
        candidates.push(real);
    }
    for c in candidates {
        let n = normalize_path(&c.to_string_lossy());
        if n.len() > 1 && Path::new(&n).is_absolute() && !dirs.contains(&n) {
            dirs.push(n);
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProcessInfo {
    pub pid: u32,
    /// Executable path or first argument.
    pub executable: String,
    pub args: Vec<String>,
    pub cwd: String,
    /// Application identifier supplied by Steam in the process environment.
    pub steam_app: Option<u64>,
}

/// Extract the app from Steam's Linux wrapper:
/// `reaper SteamLaunch AppId=400 -- <game>`.
pub fn parse_reaper_appid(args: &[String]) -> Option<u64> {
    let launch = args.iter().position(|a| a == "SteamLaunch")?;
    args[launch + 1..]
        .iter()
        .take_while(|a| a.as_str() != "--")
        .find_map(|a| a.strip_prefix("AppId=").and_then(parse_id))
        .filter(|id| *id != 0)
}

fn inside(path: &str, dir: &str) -> bool {
    if path.is_empty() {
        return false;
    }
    let p = normalize_path(path);
    p == dir || (p.starts_with(dir) && p.as_bytes().get(dir.len()) == Some(&b'/'))
}

fn is_steam_client(p: &ProcessInfo) -> bool {
    let name = normalize_path(&p.executable);
    let name = name.rsplit('/').next().unwrap_or("").to_lowercase();
    matches!(
        name.as_str(),
        "steam"
            | "steam.exe"
            | "steam.sh"
            | "steam_osx"
            | "steamwebhelper"
            | "steamwebhelper.exe"
            | "steamcmd"
            | "steamcmd.exe"
    )
}

/// Match a process to the Steam apps it belongs to.
pub fn match_process(p: &ProcessInfo, apps: &[SteamApp]) -> BTreeSet<u64> {
    let mut found = BTreeSet::new();
    if p.pid == 0 || p.pid == std::process::id() || is_steam_client(p) {
        return found;
    }
    if let Some(id) = parse_reaper_appid(&p.args) {
        found.insert(id);
    }
    for app in apps {
        for dir in &app.install_dirs {
            let matches = inside(&p.executable, dir)
                || inside(&p.cwd, dir)
                || p.args.iter().any(|a| {
                    // Only path-like arguments identify a running executable.
                    (a.starts_with('/') || a.starts_with('"') || a.as_bytes().get(1) == Some(&b':'))
                        && inside(a, dir)
                });
            if matches {
                found.insert(app.appid);
            }
        }
    }
    if let Some(id) = p.steam_app {
        found.insert(id);
    }
    found
}

/// Parse `ps -axww -o pid=,comm=` or `pid=,args=` output (macOS).
pub fn parse_ps(output: &str) -> Vec<(u32, String)> {
    output
        .lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let split = line.find(char::is_whitespace)?;
            let pid = line[..split].parse::<u32>().ok()?;
            let rest = line[split..].trim();
            (!rest.is_empty()).then(|| (pid, rest.to_string()))
        })
        .collect()
}

/// Combine macOS executable and argument listings, preserving paths that
/// contain spaces.
pub fn parse_macos_processes(comm: &str, args: &str, apps: &[SteamApp]) -> Vec<ProcessInfo> {
    let args: BTreeMap<u32, String> = parse_ps(args).into_iter().collect();
    parse_ps(comm)
        .into_iter()
        .map(|(pid, mut executable)| {
            let command = args.get(&pid).cloned().unwrap_or_default();
            let mut extra = Vec::new();
            for app in apps {
                for dir in &app.install_dirs {
                    let prefix = format!("{dir}/");
                    let mut from = 0;
                    while let Some(pos) = command[from..].find(&prefix) {
                        let idx = from + pos;
                        let boundary =
                            idx == 0 || matches!(command.as_bytes()[idx - 1], b' ' | b'"' | b'\'');
                        if boundary {
                            extra.push(format!("{dir}/."));
                            break;
                        }
                        from = idx + prefix.len();
                    }
                }
            }
            if matches!(
                executable.as_str(),
                "steam_osx" | "steamwebhelper" | "steam"
            ) {
                executable = format!("/{executable}");
            }
            ProcessInfo {
                pid,
                executable,
                args: extra,
                ..Default::default()
            }
        })
        .collect()
}

/// Parse tab-separated Windows process output: PID and executable path.
pub fn parse_windows_processes(output: &str) -> Vec<ProcessInfo> {
    output
        .lines()
        .filter_map(|line| {
            let (pid, exe) = line.trim_start_matches('\u{feff}').split_once('\t')?;
            let pid = pid.trim().parse::<u32>().ok()?;
            let exe = exe.trim();
            if exe.is_empty() {
                return None;
            }
            Some(ProcessInfo {
                pid,
                executable: exe.to_string(),
                ..Default::default()
            })
        })
        .collect()
}

/// Incremental reader for Steam's logs/cloud_log.txt.
#[derive(Debug, Clone, Default)]
pub struct CloudSync {
    pending: BTreeSet<u64>,
    last_change: Option<Duration>,
}

impl CloudSync {
    /// Consume newly written log lines.
    pub fn feed(&mut self, text: &str, now: Duration) {
        for line in text.lines() {
            let Some(start) = line.find("[AppID ") else {
                continue;
            };
            let rest = &line[start + 7..];
            let Some(end) = rest.find(']') else {
                continue;
            };
            let Some(id) = parse_id(&rest[..end]) else {
                continue;
            };
            let msg = rest[end + 1..].trim().to_lowercase();
            if msg.starts_with("starting sync") {
                self.pending.insert(id);
            } else if msg.starts_with("successfully synced")
                || msg == "eval complete"
                || msg.starts_with("upload complete")
                || msg.starts_with("sync failed")
                || msg.starts_with("failed to sync")
                || msg.starts_with("sync canceled")
                || msg.starts_with("sync cancelled")
                || msg.contains("cloud is disabled")
                || msg.contains("cloud disabled")
            {
                self.pending.remove(&id);
            }
            self.last_change = Some(now);
        }
    }

    pub fn is_busy(&self, now: Duration) -> bool {
        let Some(last) = self.last_change else {
            return false;
        };
        let quiet = now.saturating_sub(last);
        quiet < CLOUD_QUIET || (!self.pending.is_empty() && quiet < Duration::from_secs(600))
    }

    pub fn stalled(&self, now: Duration) -> bool {
        !self.pending.is_empty()
            && self
                .last_change
                .is_some_and(|last| now.saturating_sub(last) >= Duration::from_secs(600))
    }
}

#[derive(Debug, Clone, Default)]
pub struct Observation {
    /// False when the OS state could not be read reliably.
    pub known: bool,
    pub steam_running: bool,
    /// Active Steam apps and their detected process IDs.
    pub active: BTreeMap<u64, Vec<u32>>,
    /// Downloads, updates or cloud synchronization in progress.
    pub busy: bool,
    /// Cloud synchronization never reported completion.
    pub cloud_stalled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Launching,
    Running,
    Grace,
    Finished,
}

#[derive(Debug, Clone)]
pub struct SessionTracker {
    pub appid: u64,
    pub phase: Phase,
    pub started_at: Option<Duration>,
    last_progress: Duration,
    missing: u8,
    pub pids: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionChange {
    Started,
    Ended { played: Duration },
    Abandoned,
}

impl SessionTracker {
    pub fn new(appid: u64, now: Duration) -> Self {
        Self {
            appid,
            phase: Phase::Launching,
            started_at: None,
            last_progress: now,
            missing: 0,
            pids: Vec::new(),
        }
    }

    pub fn update(&mut self, now: Duration, obs: &Observation) -> Option<SessionChange> {
        if !obs.known || self.phase == Phase::Finished {
            return None;
        }
        let active = obs.active.get(&self.appid);
        match self.phase {
            Phase::Launching | Phase::Grace => {
                if let Some(pids) = active {
                    self.phase = Phase::Running;
                    self.started_at = Some(now);
                    self.last_progress = now;
                    self.missing = 0;
                    self.pids = pids.clone();
                    Some(SessionChange::Started)
                } else if self.phase == Phase::Launching {
                    if obs.busy {
                        self.last_progress = now;
                    }
                    if now.saturating_sub(self.last_progress) >= LAUNCH_TIMEOUT {
                        self.phase = Phase::Finished;
                        Some(SessionChange::Abandoned)
                    } else {
                        None
                    }
                } else {
                    None
                }
            }
            Phase::Running => {
                if let Some(pids) = active {
                    self.missing = 0;
                    self.last_progress = now;
                    if !pids.is_empty() {
                        self.pids = pids.clone();
                    }
                    None
                } else {
                    self.missing += 1;
                    if self.missing >= END_CONFIRMATIONS {
                        self.phase = Phase::Grace;
                        self.pids.clear();
                        let played = self
                            .started_at
                            .map(|s| self.last_progress.saturating_sub(s))
                            .unwrap_or_default();
                        Some(SessionChange::Ended { played })
                    } else {
                        None
                    }
                }
            }
            Phase::Finished => None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ShutdownContext {
    pub owned_by_omniplay: bool,
    pub launching: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShutdownDecision {
    Wait,
    Shutdown,
    /// Stop monitoring and leave Steam as it is.
    Leave,
}

/// State shared by all Steam sessions after a game ends.
#[derive(Debug, Clone, Default)]
pub struct Cooldown {
    idle_since: Option<Duration>,
    last_busy: Option<Duration>,
}

impl Cooldown {
    pub fn start(&mut self, now: Duration) {
        self.idle_since = Some(now);
        self.last_busy = None;
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn decide(
        &mut self,
        now: Duration,
        obs: &Observation,
        cfg: &SteamBackgroundConfig,
        ctx: ShutdownContext,
    ) -> ShutdownDecision {
        let Some(since) = self.idle_since else {
            return ShutdownDecision::Wait;
        };
        if !obs.known {
            self.last_busy = Some(now);
            return ShutdownDecision::Wait;
        }
        if !obs.steam_running {
            return ShutdownDecision::Leave;
        }
        if !obs.active.is_empty() || ctx.launching {
            // Give a full grace period after the other game finishes.
            self.idle_since = Some(now);
            return ShutdownDecision::Wait;
        }
        if !cfg.enabled || !cfg.close_after_game || !ctx.owned_by_omniplay {
            return ShutdownDecision::Leave;
        }
        if obs.cloud_stalled {
            return ShutdownDecision::Leave;
        }
        if obs.busy {
            self.last_busy = Some(now);
            return ShutdownDecision::Wait;
        }
        if let Some(last) = self.last_busy {
            if now.saturating_sub(last) < SETTLE {
                return ShutdownDecision::Wait;
            }
        }
        let grace = Duration::from_secs(cfg.close_after_game_delay_secs.min(MAX_GRACE_SECS));
        if now.saturating_sub(since) >= grace {
            ShutdownDecision::Shutdown
        } else {
            ShutdownDecision::Wait
        }
    }
}

struct CachedManifest {
    modified: Option<SystemTime>,
    len: u64,
    app: Option<SteamApp>,
}

/// Stateful platform probe used by the monitoring thread.
pub struct Probe {
    roots: Vec<PathBuf>,
    roots_read: Instant,
    manifests: BTreeMap<PathBuf, CachedManifest>,
    apps: Vec<SteamApp>,
    extra_apps: BTreeMap<u64, PathBuf>,
    cloud_offsets: BTreeMap<PathBuf, (u64, String)>,
    cloud: CloudSync,
    processes: Option<Vec<ProcessInfo>>,
    processes_read: Option<Instant>,
    flatpak: bool,
}

impl Default for Probe {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(not(target_os = "linux"))]
fn command_output(program: &str, args: &[&str]) -> Option<std::process::Output> {
    let mut cmd = std::process::Command::new(program);
    cmd.args(args);
    crate::backends::hide_console(&mut cmd);
    cmd.output().ok()
}

fn steam_roots() -> Vec<PathBuf> {
    #[cfg(any(windows, target_os = "linux"))]
    let mut roots = SteamConnector::detect_roots();
    #[cfg(not(any(windows, target_os = "linux")))]
    let roots = SteamConnector::detect_roots();
    #[cfg(windows)]
    {
        if let Some(out) = command_output(
            "reg",
            &["query", r"HKCU\Software\Valve\Steam", "/v", "SteamPath"],
        ) {
            if out.status.success() {
                let text = String::from_utf8_lossy(&out.stdout);
                for line in text.lines() {
                    if let Some(idx) = line.find("REG_SZ") {
                        let p = PathBuf::from(line[idx + 6..].trim());
                        if p.is_dir() {
                            roots.push(p);
                        }
                    }
                }
            }
        }
    }
    #[cfg(target_os = "linux")]
    if let Some(home) = home_dir() {
        for rel in [
            "snap/steam/common/.local/share/Steam",
            ".var/app/com.valvesoftware.Steam/.steam/steam",
        ] {
            let p = home.join(rel);
            if p.is_dir() {
                roots.push(p);
            }
        }
    }
    dedup_paths(roots)
}

fn dedup_paths(paths: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = BTreeSet::new();
    paths
        .into_iter()
        .filter(|p| seen.insert(fs::canonicalize(p).unwrap_or_else(|_| p.clone())))
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RegistryRead {
    #[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
    Value(u64),
    Unavailable,
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Transient,
}

#[cfg(target_os = "linux")]
fn read_registry(flatpak: bool) -> RegistryRead {
    let Some(home) = home_dir() else {
        return RegistryRead::Unavailable;
    };
    let native = home.join(".steam/registry.vdf");
    let paths = if flatpak {
        vec![
            home.join(".var/app/com.valvesoftware.Steam/.steam/registry.vdf"),
            native,
        ]
    } else {
        vec![native, home.join("snap/steam/common/.steam/registry.vdf")]
    };
    let mut result = RegistryRead::Unavailable;
    for path in paths {
        match fs::read(&path) {
            Ok(bytes) => match parse_registry_vdf(&String::from_utf8_lossy(&bytes)) {
                Some(0) => {
                    if result == RegistryRead::Unavailable {
                        result = RegistryRead::Value(0);
                    }
                }
                Some(id) => return RegistryRead::Value(id),
                None => result = RegistryRead::Transient,
            },
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => result = RegistryRead::Transient,
        }
    }
    result
}

#[cfg(windows)]
fn read_registry(_flatpak: bool) -> RegistryRead {
    match command_output(
        "reg",
        &["query", r"HKCU\Software\Valve\Steam", "/v", "RunningAppID"],
    ) {
        Some(out) if out.status.success() => {
            match parse_windows_registry(&String::from_utf8_lossy(&out.stdout)) {
                Some(id) => RegistryRead::Value(id),
                None => RegistryRead::Unavailable,
            }
        }
        _ => RegistryRead::Unavailable,
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
fn read_registry(_flatpak: bool) -> RegistryRead {
    RegistryRead::Unavailable
}

/// Extract only Steam's numeric application identifier from a /proc environ.
pub fn parse_environ_appid(env: &[u8]) -> Option<u64> {
    let mut fallback = None;
    for item in env.split(|b| *b == 0) {
        let Ok(item) = std::str::from_utf8(item) else {
            continue;
        };
        if let Some(v) = item.strip_prefix("SteamAppId=") {
            if let Some(id) = parse_id(v).filter(|id| *id != 0) {
                return Some(id);
            }
        } else if let Some(v) = item.strip_prefix("SteamGameId=") {
            fallback = parse_id(v).filter(|id| *id != 0);
        }
    }
    fallback
}

#[cfg(target_os = "linux")]
fn linux_processes() -> Option<Vec<ProcessInfo>> {
    let entries = fs::read_dir("/proc").ok()?;
    let mut out = Vec::new();
    // If OmniPlay itself was launched from Steam, ignore the identifier it
    // inherited unless a process also matches a game directly.
    let inherited = std::env::var("SteamAppId")
        .ok()
        .and_then(|v| parse_id(&v))
        .or_else(|| std::env::var("SteamGameId").ok().and_then(|v| parse_id(&v)));
    let mut parents: BTreeMap<u32, u32> = BTreeMap::new();
    for entry in entries.flatten() {
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<u32>() else {
            continue;
        };
        if pid == std::process::id() {
            continue;
        }
        let base = entry.path();
        let Ok(raw) = fs::read(base.join("cmdline")) else {
            continue;
        };
        if raw.is_empty() {
            continue;
        }
        if let Ok(stat) = fs::read_to_string(base.join("stat")) {
            if let Some(idx) = stat.rfind(')') {
                let mut fields = stat[idx + 1..].split_whitespace();
                if fields.next() == Some("Z") {
                    continue;
                }
                if let Some(parent) = fields.next().and_then(|p| p.parse::<u32>().ok()) {
                    parents.insert(pid, parent);
                }
            }
        }
        let args: Vec<String> = raw
            .split(|b| *b == 0)
            .filter(|a| !a.is_empty())
            .map(|a| String::from_utf8_lossy(a).into_owned())
            .collect();
        let exe = fs::read_link(base.join("exe"))
            .map(|p| {
                p.to_string_lossy()
                    .trim_end_matches(" (deleted)")
                    .to_string()
            })
            .unwrap_or_else(|_| args.first().cloned().unwrap_or_default());
        let cwd = fs::read_link(base.join("cwd"))
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut p = ProcessInfo {
            pid,
            executable: exe,
            args,
            cwd,
            steam_app: None,
        };
        if !is_steam_client(&p) {
            if let Ok(env) = fs::read(base.join("environ")) {
                p.steam_app = parse_environ_appid(&env);
            }
        }
        out.push(p);
    }

    // OmniPlay may launch Steam and non-Steam games. Do not treat other
    // OmniPlay children as Steam games solely because of an inherited ID.
    if inherited.is_some() {
        for p in &mut out {
            if p.steam_app == inherited && descendants_check(p.pid, std::process::id(), &parents) {
                p.steam_app = None;
            }
        }
    }
    Some(out)
}

#[cfg(target_os = "linux")]
fn descendants_check(mut pid: u32, ancestor: u32, parents: &BTreeMap<u32, u32>) -> bool {
    for _ in 0..64 {
        match parents.get(&pid) {
            Some(parent) if *parent == ancestor => return true,
            Some(parent) if *parent != 0 && *parent != pid => pid = *parent,
            _ => return false,
        }
    }
    false
}

impl Probe {
    pub fn new() -> Self {
        let roots = steam_roots();
        let cloud_offsets = roots
            .iter()
            .map(|root| {
                let path = root.join("logs/cloud_log.txt");
                let len = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
                (path, (len, String::new()))
            })
            .collect();
        Self {
            roots,
            roots_read: Instant::now(),
            manifests: BTreeMap::new(),
            apps: Vec::new(),
            extra_apps: BTreeMap::new(),
            cloud_offsets,
            cloud: CloudSync::default(),
            processes: None,
            processes_read: None,
            flatpak: detect_steam_client().map(|i| i.is_flatpak).unwrap_or(false),
        }
    }

    pub fn add_game(&mut self, appid: u64, install_dir: Option<PathBuf>) {
        if let Some(dir) = install_dir {
            self.extra_apps.insert(appid, dir);
        }
    }

    fn refresh_manifests(&mut self) -> bool {
        if self.roots_read.elapsed() >= Duration::from_secs(60) {
            self.roots = steam_roots();
            for root in &self.roots {
                let path = root.join("logs/cloud_log.txt");
                self.cloud_offsets.entry(path.clone()).or_insert_with(|| {
                    (
                        fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
                        String::new(),
                    )
                });
            }
            self.roots_read = Instant::now();
        }

        let mut libraries = Vec::new();
        for root in &self.roots {
            libraries.extend(SteamConnector::library_folders(root));
        }
        let mut known = true;
        let mut present = BTreeSet::new();
        for lib in dedup_paths(libraries) {
            let steamapps = lib.join("steamapps");
            let entries = match fs::read_dir(&steamapps) {
                Ok(e) => e,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(_) => {
                    known = false;
                    continue;
                }
            };
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) {
                    continue;
                }
                let path = entry.path();
                present.insert(path.clone());
                let Ok(meta) = fs::metadata(&path) else {
                    known = false;
                    continue;
                };
                let modified = meta.modified().ok();
                let len = meta.len();
                if let Some(c) = self.manifests.get(&path) {
                    if c.app.is_some() && c.modified == modified && c.len == len {
                        continue;
                    }
                }
                let app = fs::read(&path)
                    .ok()
                    .and_then(|b| parse_session_manifest(&String::from_utf8_lossy(&b), &steamapps));
                self.manifests
                    .insert(path, CachedManifest { modified, len, app });
            }
        }
        self.manifests.retain(|p, _| present.contains(p));

        let mut apps: Vec<SteamApp> = Vec::new();
        for c in self.manifests.values() {
            match &c.app {
                Some(a) => {
                    let mut a = a.clone();
                    // Steam can leave the "update started" flag set after an
                    // interrupted update. Count that flag alone only while the
                    // manifest is changing recently.
                    let recent = c
                        .modified
                        .and_then(|m| m.elapsed().ok())
                        .map(|age| age < Duration::from_secs(120))
                        .unwrap_or(false);
                    if !recent {
                        a.flags &= !1024;
                    }
                    apps.push(a);
                }
                None => known = false,
            }
        }
        for (id, dir) in &self.extra_apps {
            if let Some(app) = apps.iter_mut().find(|a| a.appid == *id) {
                let mut dirs = std::mem::take(&mut app.install_dirs);
                add_dir(&mut dirs, dir);
                app.install_dirs = dirs;
            } else {
                let mut dirs = Vec::new();
                add_dir(&mut dirs, dir);
                apps.push(SteamApp {
                    appid: *id,
                    install_dirs: dirs,
                    flags: 4,
                });
            }
        }
        self.apps = apps;
        known
    }

    fn scan_processes(&self) -> Option<Vec<ProcessInfo>> {
        #[cfg(target_os = "linux")]
        {
            linux_processes()
        }
        #[cfg(target_os = "macos")]
        {
            let comm = command_output("/bin/ps", &["-axww", "-o", "pid=,comm="])?;
            let args = command_output("/bin/ps", &["-axww", "-o", "pid=,args="])?;
            if !comm.status.success() || !args.status.success() {
                return None;
            }
            Some(parse_macos_processes(
                &String::from_utf8_lossy(&comm.stdout),
                &String::from_utf8_lossy(&args.stdout),
                &self.apps,
            ))
        }
        #[cfg(windows)]
        {
            let script = "[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false; \
                Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath } | \
                ForEach-Object { $_.ProcessId.ToString() + [char]9 + $_.ExecutablePath }";
            let out = command_output(
                "powershell",
                &["-NoProfile", "-NonInteractive", "-Command", script],
            )?;
            if !out.status.success() {
                return None;
            }
            Some(parse_windows_processes(&String::from_utf8_lossy(
                &out.stdout,
            )))
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
        {
            None
        }
    }

    fn read_cloud(&mut self, now: Duration) {
        for (path, (offset, partial)) in &mut self.cloud_offsets {
            let Ok(mut file) = fs::File::open(path) else {
                continue;
            };
            let Ok(meta) = file.metadata() else {
                continue;
            };
            if meta.len() < *offset {
                *offset = 0;
                partial.clear();
            }
            if meta.len() == *offset {
                continue;
            }
            const MAX_READ: u64 = 1024 * 1024;
            if meta.len() - *offset > MAX_READ {
                *offset = meta.len() - MAX_READ;
                partial.clear();
            }
            if file.seek(SeekFrom::Start(*offset)).is_err() {
                continue;
            }
            let mut bytes = Vec::new();
            if file.take(MAX_READ).read_to_end(&mut bytes).is_err() {
                continue;
            }
            *offset += bytes.len() as u64;
            partial.push_str(&String::from_utf8_lossy(&bytes));
            if let Some(end) = partial.rfind('\n') {
                let complete: String = partial.drain(..=end).collect();
                self.cloud.feed(&complete, now);
            }
            if partial.len() > 65536 {
                partial.clear();
            }
        }
    }

    /// Collect the current state. force_processes performs a fresh process
    /// scan even when Windows can report the running app through its registry.
    pub fn observe(
        &mut self,
        now: Duration,
        force_processes: bool,
        need_pids: bool,
    ) -> Observation {
        let manifests_known = self.refresh_manifests();
        self.read_cloud(now);
        let steam_running = is_steam_running();
        let registry = read_registry(self.flatpak);

        let mut scan = true;
        if cfg!(windows) && !force_processes {
            if let RegistryRead::Value(_) = registry {
                let interval = if need_pids { 6 } else { 15 };
                scan = self
                    .processes_read
                    .map(|t| t.elapsed() >= Duration::from_secs(interval))
                    .unwrap_or(true);
            }
        }
        let mut process_error = false;
        if scan {
            self.processes = self.scan_processes();
            self.processes_read = Some(Instant::now());
            process_error = self.processes.is_none();
        }

        let mut active: BTreeMap<u64, Vec<u32>> = BTreeMap::new();
        if let Some(processes) = &self.processes {
            for p in processes {
                for id in match_process(p, &self.apps) {
                    let entry = active.entry(id).or_default();
                    // List the actual game process before Steam's reaper.
                    if parse_reaper_appid(&p.args).is_some() {
                        entry.push(p.pid);
                    } else {
                        entry.insert(0, p.pid);
                    }
                }
            }
        }
        if cfg!(windows) && !scan {
            if let RegistryRead::Value(id) = registry {
                active.retain(|app, _| *app == id);
            }
        }
        if steam_running {
            if let RegistryRead::Value(id) = registry {
                if id != 0 {
                    active.entry(id).or_default();
                }
            }
        }

        let busy = self.cloud.is_busy(now)
            || !manifests_known
            || self.apps.iter().any(|a| manifest_is_busy(a.flags));

        let detection_known = if cfg!(windows) && !force_processes {
            matches!(registry, RegistryRead::Value(_)) || !process_error
        } else {
            !process_error && (registry != RegistryRead::Transient || !active.is_empty())
        };

        Observation {
            known: detection_known,
            steam_running,
            active,
            busy,
            cloud_stalled: self.cloud.stalled(now),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(secs: u64) -> Duration {
        Duration::from_secs(secs)
    }

    fn registry(value: &str) -> String {
        format!(
            "\"Registry\"\n{{\n\"HKLM\" {{ \"Software\" {{ \"Valve\" {{ \"Steam\" {{ \"RunningAppID\" \"999\" }} }} }} }}\n\"HKCU\"\n{{\n\"Software\"\n{{\n\"Valve\"\n{{\n\"Steam\"\n{{\n\"language\" \"english\"\n{}\n}}\n}}\n}}\n}}\n}}\n",
            value
        )
    }

    #[test]
    fn reads_linux_registry_running_app() {
        assert_eq!(
            parse_registry_vdf(&registry("\"RunningAppID\" \"570\"")),
            Some(570)
        );
        assert_eq!(
            parse_registry_vdf(&registry("\"runningappid\" \"0\"")),
            Some(0)
        );
        // Current Linux clients may omit the key entirely.
        assert_eq!(parse_registry_vdf(&registry("")), Some(0));
        assert_eq!(
            parse_registry_vdf(&registry("\"RunningAppID\" \"invalid\"")),
            None
        );
        assert_eq!(parse_registry_vdf(""), None);
        let full = registry("\"RunningAppID\" \"570\"");
        assert_eq!(parse_registry_vdf(&full[..full.len() - 8]), None);
        assert_eq!(
            parse_registry_vdf("\"Registry\" { \"HKCU\" { \"Software\" \"unfinished"),
            None
        );
    }

    #[test]
    fn reads_windows_registry_running_app() {
        let out = "\r\nHKEY_CURRENT_USER\\Software\\Valve\\Steam\r\n    RunningAppID    REG_DWORD    0x23a\r\n";
        assert_eq!(parse_windows_registry(out), Some(570));
        assert_eq!(
            parse_windows_registry("    RunningAppID    REG_DWORD    0x0\r\n"),
            Some(0)
        );
        assert_eq!(
            parse_windows_registry("    RunningAppID    REG_DWORD    0xZZ"),
            None
        );
        assert_eq!(
            parse_windows_registry("    RunningAppID    REG_BINARY    00"),
            None
        );
        assert_eq!(
            parse_windows_registry(
                "ERROR: The system was unable to find the specified registry key or value."
            ),
            None
        );
    }

    fn steamapps() -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(r"C:\Steam Library\steamapps")
        } else {
            PathBuf::from("/Steam Library/steamapps")
        }
    }

    fn manifest(dir: &str, flags: u32) -> String {
        format!(
            "\"AppState\" {{ \"appid\" \"400\" \"installdir\" \"{}\" \"StateFlags\" \"{}\" }}",
            dir, flags
        )
    }

    fn app() -> SteamApp {
        parse_session_manifest(&manifest("Portal", 4), &steamapps()).unwrap()
    }

    #[test]
    fn reads_manifests_and_update_states() {
        let a = app();
        assert_eq!(a.appid, 400);
        assert!(
            a.install_dirs[0].ends_with("/common/portal")
                || a.install_dirs[0].ends_with("/common/Portal")
        );
        assert!(parse_session_manifest(&manifest("..", 4), &steamapps())
            .unwrap()
            .install_dirs
            .is_empty());
        assert!(parse_session_manifest("\"AppState\" { \"appid\" \"400\"", &steamapps()).is_none());

        for idle in [1, 2, 4, 6, 64, 4 | 512 | 1024, 4 | 512 | 1048576] {
            assert!(!manifest_is_busy(idle), "flags {idle} should be idle");
        }
        for active in [
            256, 1024, 2048, 4096, 65536, 131072, 262144, 524288, 1048576, 2097152, 4194304,
            8388608,
        ] {
            assert!(
                manifest_is_busy(4 | active),
                "flags {active} should be busy"
            );
        }
    }

    #[test]
    fn matches_linux_game_and_proton_processes() {
        let a = app();
        let dir = a.install_dirs[0].clone();
        let apps = [a];
        let reaper = ProcessInfo {
            pid: 900001,
            executable: "/steam/reaper".into(),
            args: vec![
                "reaper".into(),
                "SteamLaunch".into(),
                "AppId=400".into(),
                "--".into(),
            ],
            ..Default::default()
        };
        assert_eq!(match_process(&reaper, &apps), BTreeSet::from([400]));

        let game = ProcessInfo {
            pid: 900002,
            executable: format!("{dir}/bin/portal"),
            ..Default::default()
        };
        assert_eq!(match_process(&game, &apps), BTreeSet::from([400]));

        let similar = ProcessInfo {
            pid: 900003,
            executable: format!("{dir} 2/portal"),
            ..Default::default()
        };
        assert!(match_process(&similar, &apps).is_empty());

        let steam = ProcessInfo {
            pid: 900004,
            executable: "steam_osx".into(),
            cwd: dir.clone(),
            steam_app: Some(400),
            ..Default::default()
        };
        assert!(match_process(&steam, &apps).is_empty());

        #[cfg(not(windows))]
        {
            let wine = ProcessInfo {
                pid: 900005,
                executable: "/proton/wine64".into(),
                args: vec![
                    "wine64".into(),
                    "Z:\\Steam Library\\steamapps\\common\\Portal\\portal.exe".into(),
                ],
                ..Default::default()
            };
            assert_eq!(match_process(&wine, &apps), BTreeSet::from([400]));
        }

        assert_eq!(
            parse_environ_appid(b"HOME=/home/user\0SteamGameId=620\0SteamAppId=400\0"),
            Some(400)
        );
        assert_eq!(
            parse_environ_appid(b"SteamAppId=0\0SteamGameId=620\0"),
            Some(620)
        );
        assert_eq!(parse_environ_appid(b"HOME=/home/user\0"), None);
        assert_eq!(
            parse_reaper_appid(&["game".into(), "--".into(), "AppId=400".into()]),
            None
        );
    }

    #[test]
    fn reads_macos_and_windows_processes() {
        let a = app();
        let dir = a.install_dirs[0].clone();
        let apps = [a];
        let comm =
            "  101 /Applications/Steam.app/Contents/MacOS/steam_osx\n  102 portal\n".to_string();
        let args = format!(
            "  101 /Applications/Steam.app/Contents/MacOS/steam_osx -silent\n  102 {dir}/Portal.app/Contents/MacOS/Portal -novid\n"
        );
        let mac = parse_macos_processes(&comm, &args, &apps);
        assert_eq!(mac.len(), 2);
        assert!(match_process(&mac[0], &apps).is_empty());
        assert_eq!(match_process(&mac[1], &apps), BTreeSet::from([400]));

        let win =
            parse_windows_processes(&format!("201\t{dir}/portal.exe\r\ninvalid\r\n202\t\r\n"));
        assert_eq!(win.len(), 1);
        assert_eq!(win[0].pid, 201);
        assert_eq!(match_process(&win[0], &apps), BTreeSet::from([400]));
    }

    fn idle() -> Observation {
        Observation {
            known: true,
            steam_running: true,
            ..Default::default()
        }
    }

    fn running(id: u64) -> Observation {
        let mut o = idle();
        o.active.insert(id, vec![900001]);
        o
    }

    fn owned() -> ShutdownContext {
        ShutdownContext {
            owned_by_omniplay: true,
            launching: false,
        }
    }

    fn cooldown() -> Cooldown {
        let mut c = Cooldown::default();
        c.start(t(100));
        c
    }

    #[test]
    fn tracks_launch_running_and_end() {
        let mut s = SessionTracker::new(400, t(0));
        // Nothing is assumed to have ended before the game actually starts.
        assert_eq!(s.update(t(2), &idle()), None);
        assert_eq!(s.update(t(4), &running(620)), None);
        assert_eq!(s.update(t(6), &running(400)), Some(SessionChange::Started));
        assert_eq!(s.pids, vec![900001]);
        assert_eq!(s.update(t(66), &running(400)), None);

        let unknown = Observation::default();
        assert_eq!(s.update(t(68), &unknown), None);
        assert_eq!(s.phase, Phase::Running);

        // A single missing poll does not end the game.
        assert_eq!(s.update(t(70), &idle()), None);
        assert_eq!(s.update(t(72), &running(400)), None);
        assert_eq!(s.update(t(74), &idle()), None);
        assert_eq!(
            s.update(t(76), &idle()),
            Some(SessionChange::Ended { played: t(66) })
        );
        assert_eq!(s.phase, Phase::Grace);
        assert_eq!(s.update(t(78), &running(400)), Some(SessionChange::Started));
    }

    #[test]
    fn abandons_launches_that_never_start_but_extends_for_updates() {
        let mut s = SessionTracker::new(400, t(0));
        let mut busy = idle();
        busy.busy = true;
        assert_eq!(s.update(t(500), &busy), None);
        assert_eq!(s.update(t(1000), &idle()), None);
        assert_eq!(s.update(t(1100), &idle()), Some(SessionChange::Abandoned));
        assert_eq!(s.phase, Phase::Finished);
    }

    #[test]
    fn shuts_down_only_after_grace_and_only_owned_steam() {
        let cfg = SteamBackgroundConfig::default();
        let mut c = cooldown();
        assert_eq!(
            c.decide(t(129), &idle(), &cfg, owned()),
            ShutdownDecision::Wait
        );
        assert_eq!(
            c.decide(t(130), &idle(), &cfg, owned()),
            ShutdownDecision::Shutdown
        );

        let custom = SteamBackgroundConfig {
            close_after_game_delay_secs: 60,
            ..Default::default()
        };
        let mut c = cooldown();
        assert_eq!(
            c.decide(t(159), &idle(), &custom, owned()),
            ShutdownDecision::Wait
        );
        assert_eq!(
            c.decide(t(160), &idle(), &custom, owned()),
            ShutdownDecision::Shutdown
        );

        let external = ShutdownContext {
            owned_by_omniplay: false,
            launching: false,
        };
        assert_eq!(
            cooldown().decide(t(200), &idle(), &cfg, external),
            ShutdownDecision::Leave
        );
        let disabled = SteamBackgroundConfig {
            close_after_game: false,
            ..Default::default()
        };
        assert_eq!(
            cooldown().decide(t(200), &idle(), &disabled, owned()),
            ShutdownDecision::Leave
        );
        let no_background = SteamBackgroundConfig {
            enabled: false,
            ..Default::default()
        };
        assert_eq!(
            cooldown().decide(t(200), &idle(), &no_background, owned()),
            ShutdownDecision::Leave
        );

        // The independent option to close Steam on OmniPlay exit is unchanged.
        let mut lc = super::super::SteamLifecycle::new(true);
        lc.mark_starting();
        lc.mark_ready_hidden();
        assert!(!lc.should_shutdown_after_session(&cfg));
    }

    #[test]
    fn waits_for_other_games_updates_and_unknown_state() {
        let cfg = SteamBackgroundConfig::default();
        let mut c = cooldown();
        assert_eq!(
            c.decide(t(140), &running(620), &cfg, owned()),
            ShutdownDecision::Wait
        );
        assert_eq!(
            c.decide(t(160), &idle(), &cfg, owned()),
            ShutdownDecision::Wait
        );
        assert_eq!(
            c.decide(t(170), &idle(), &cfg, owned()),
            ShutdownDecision::Shutdown
        );

        let launching = ShutdownContext {
            owned_by_omniplay: true,
            launching: true,
        };
        let mut c = cooldown();
        assert_eq!(
            c.decide(t(200), &idle(), &cfg, launching),
            ShutdownDecision::Wait
        );

        let mut busy = idle();
        busy.busy = true;
        let mut c = cooldown();
        assert_eq!(
            c.decide(t(131), &busy, &cfg, owned()),
            ShutdownDecision::Wait
        );
        assert_eq!(
            c.decide(t(133), &idle(), &cfg, owned()),
            ShutdownDecision::Wait
        );
        assert_eq!(
            c.decide(t(136), &idle(), &cfg, owned()),
            ShutdownDecision::Shutdown
        );

        assert_eq!(
            cooldown().decide(t(200), &Observation::default(), &cfg, owned()),
            ShutdownDecision::Wait
        );
        let mut stopped = idle();
        stopped.steam_running = false;
        assert_eq!(
            cooldown().decide(t(200), &stopped, &cfg, owned()),
            ShutdownDecision::Leave
        );
        let mut stalled = idle();
        stalled.cloud_stalled = true;
        assert_eq!(
            cooldown().decide(t(200), &stalled, &cfg, owned()),
            ShutdownDecision::Leave
        );
    }

    #[test]
    fn follows_cloud_sync_log() {
        let mut c = CloudSync::default();
        assert!(!c.is_busy(t(0)));
        c.feed(
            "[2026-03-19 10:58:27] [AppID 400] Starting sync (up,exit,)\n\
             [2026-03-19 10:58:27] [AppID 620] Starting sync (down,init,)\n\
             [2026-03-19 10:58:28] [AppID 620] Successfully synced to ChangeNumber 3\n",
            t(1),
        );
        assert!(c.is_busy(t(60)));
        c.feed(
            "[2026-03-19 10:59:28] [U:1:123] [AppID 400] Upload complete, result OK\n",
            t(61),
        );
        assert!(c.is_busy(t(65)));
        assert!(!c.is_busy(t(71)));

        c.feed(
            "[2026-03-19 11:00:00] [AppID 400] Starting sync (up,exit,)\n",
            t(80),
        );
        assert!(!c.stalled(t(679)));
        assert!(c.stalled(t(680)));
    }

    #[test]
    fn old_configurations_receive_new_defaults() {
        let cfg: SteamBackgroundConfig =
            serde_json::from_str(r#"{"enabled":true,"shutdown_after_session":true}"#).unwrap();
        assert!(cfg.close_after_game);
        assert_eq!(cfg.close_after_game_delay_secs, 30);
        assert!(cfg.shutdown_after_session);

        let saved = SteamBackgroundConfig {
            close_after_game: false,
            close_after_game_delay_secs: 120,
            ..Default::default()
        };
        let json = serde_json::to_string(&saved).unwrap();
        assert_eq!(
            serde_json::from_str::<SteamBackgroundConfig>(&json).unwrap(),
            saved
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn detects_a_real_linux_process() {
        let mut child = std::process::Command::new("sh")
            .args(["-c", "exec sleep 30", "SteamLaunch"])
            .env("SteamAppId", "4000000001")
            .spawn()
            .unwrap();
        // Wait briefly for the child to exec with its new environment.
        let mut detected = false;
        for _ in 0..50 {
            if let Some(processes) = linux_processes() {
                if processes
                    .iter()
                    .any(|p| p.pid == child.id() && p.steam_app == Some(4000000001))
                {
                    detected = true;
                    break;
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = child.kill();
        let _ = child.wait();
        assert!(detected);
    }
}
