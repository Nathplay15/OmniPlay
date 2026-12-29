//! Classification of a launched game's output and exit status.
//!
//! Wine, Proton, umu, DXVK and gamescope print many informational lines
//! to stderr ("fsync: up and running.", `fixme:` traces, ProtonFixes
//! logs...). None of them means the game failed to start, so they must
//! never be shown as the reason of a launch failure. This module picks
//! the line that actually explains a failure and decides whether a
//! non-zero exit really was a failed launch.

use std::time::Duration;

/// A non-zero exit within this window after spawning is treated as a
/// failed launch. After it, the game is assumed to have started and a
/// non-zero exit code is just how many games (and Wine) report a normal
/// quit.
pub const STARTUP_WINDOW: Duration = Duration::from_secs(20);

/// Environment variable stamped on every launched game so processes
/// that outlive a forking launcher (Wine/Proton detach `wineserver`
/// and the game into their own session) can still be found.
pub const SESSION_ENV: &str = "OMNIPLAY_SESSION";

fn strip_wine_prefix(line: &str) -> &str {
    // Wine log lines look like "002c:fixme:module:...".
    if let Some((head, rest)) = line.split_once(':') {
        if head.len() == 4 && head.chars().all(|c| c.is_ascii_hexdigit()) {
            return rest;
        }
    }
    line
}

/// Lines that compatibility layers print during a normal startup.
pub fn is_informational_line(line: &str) -> bool {
    let line = line.trim();
    let lower = line.to_ascii_lowercase();
    let body = strip_wine_prefix(&lower);

    const PREFIXES: &[&str] = &[
        "fsync:",
        "esync:",
        "ntsync:",
        "wineserver: ntsync",
        "fixme:",
        "trace:",
        "warn:",
        "protonfixes[",
        "proton:",
        "info:",
        "warning:",
        "dxvk:",
        "gamescope",
        "[gamescope]",
        "gamemode",
        "mangohud",
        "[mvk-",
        "chdir ",
        "executing ",
        "wine: created the configuration directory",
        "wine: configuration in",
        "it looks like wine32 is missing",
        "multiarch needs to be enabled",
        "as root, please",
        "execute \"dpkg",
        "setlocale",
        "pv-locale-gen",
        "pv-adverb",
        "pressure-vessel",
        "wine: using fast synchronization",
    ];
    if PREFIXES
        .iter()
        .any(|p| body.starts_with(p) || lower.starts_with(p))
    {
        // "Proton: Error: ..." is a real failure, unlike Proton's
        // informational path logs.
        return !(lower.contains("error") || lower.contains("fatal"));
    }
    // umu-launcher and winetricks progress output.
    if lower.starts_with("------------------------------------------------------")
        || lower.starts_with("winetricks ")
    {
        return true;
    }
    // Bare sync status lines, with or without the trailing period.
    matches!(
        lower.trim_end_matches('.'),
        "fsync: up and running" | "esync: up and running" | "ntsync: up and running"
    )
}

/// Noise that looks like an error but is emitted on healthy launches.
fn is_benign_error(lower: &str) -> bool {
    const BENIGN: &[&str] = &[
        "winebth",
        "openxr",
        "xalia",
        "no displays available",
        "protonfixes",
        "unable to use parent for game drive",
        "ntoskrnl:zwloaddriver",
        "steamrt4 validation failed",
        "could not find steamrt4",
        "err:winediag",
        "fixme:",
        "ignoring exception",
        "user_callback_handler",
    ];
    BENIGN.iter().any(|b| lower.contains(b))
}

fn looks_like_error(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    let body = strip_wine_prefix(&lower);
    body.starts_with("err:")
        || body.starts_with("wine:")
        || body.starts_with("error")
        || body.starts_with("fatal")
        || body.starts_with("critical")
        || body.starts_with("traceback")
        || lower.contains(": error")
        || lower.contains("] error")
        || lower.contains("error:")
        || lower.contains("error ")
        || lower.contains("fatal")
        || lower.contains("critical:")
        || lower.contains("failed")
        || lower.contains("not found")
        || lower.contains("no such file")
        || lower.contains("cannot ")
        || lower.contains("could not ")
        || lower.contains("unhandled exception")
        || lower.contains("segmentation fault")
        || lower.contains("permission denied")
        || lower.contains("is not recognized")
        || lower.contains("exception:")
}

fn clean(line: &str) -> String {
    let line = line.trim();
    // Strip "[cli] ERROR: " / "CRITICAL: " style prefixes.
    for marker in ["ERROR: ", "CRITICAL: ", "FATAL: "] {
        if let Some(i) = line.find(marker) {
            let rest = line[i + marker.len()..].trim();
            if !rest.is_empty() {
                return rest.to_string();
            }
        }
    }
    line.to_string()
}

/// The line that best explains why a launch failed, ignoring the
/// informational chatter of Wine, Proton, umu, DXVK and gamescope.
/// `None` when the output holds no real error.
pub fn meaningful_error(output: &str) -> Option<String> {
    let lines: Vec<&str> = output
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();

    // Drop Xalia (Proton's controller UI helper) crash reports: they are
    // printed on headless or unusual setups even when the game runs.
    let mut in_xalia = false;
    let mut candidates: Vec<&str> = Vec::new();
    for line in &lines {
        let lower = line.to_ascii_lowercase();
        if lower.contains("xalia") {
            in_xalia = true;
            continue;
        }
        if in_xalia {
            if line.starts_with("at ")
                || lower.starts_with("system.")
                || lower.contains("fatal unhandled exception")
                || lower.starts_with("[error]")
            {
                continue;
            }
            in_xalia = false;
        }
        if is_informational_line(line) || is_benign_error(&lower) {
            continue;
        }
        candidates.push(line);
    }

    // Prefer explicit errors, searching from the end (the last error is
    // usually the fatal one).
    if let Some(line) = candidates.iter().rev().find(|l| looks_like_error(l)) {
        return Some(clean(line));
    }
    // A Python traceback: report the exception line that follows it.
    if let Some(pos) = lines
        .iter()
        .rposition(|l| l.starts_with("Traceback (most recent call last)"))
    {
        if let Some(last) = lines[pos + 1..]
            .iter()
            .rev()
            .find(|l| !l.starts_with("File ") && !l.starts_with('^') && !l.starts_with('~'))
        {
            return Some(clean(last));
        }
    }
    None
}

/// Explain that a failed Windows game ran with the plain system Wine,
/// and point the user to GE-Proton. Other runners and platforms are
/// left unchanged.
pub fn add_system_wine_hint(
    detail: &mut String,
    os: &str,
    system_wine: bool,
    proton_installed: bool,
) {
    if os != "linux" || !system_wine {
        return;
    }
    if detail.contains("This game ran with the system Wine") {
        return;
    }
    if !detail.is_empty() && !detail.ends_with(['.', '!', '?', ':']) {
        detail.push('.');
    }
    if !detail.is_empty() {
        detail.push(' ');
    }
    detail.push_str(
        "This game ran with the system Wine, which usually lacks DXVK, VKD3D-Proton and other components that Windows games need. ",
    );
    if proton_installed {
        detail.push_str(
            "Select an installed Proton build in Settings → Proton (or install GE-Proton there), set this game to Default or to that build in its settings, and launch it again.",
        );
    } else {
        detail.push_str("Install GE-Proton in Settings → Proton, then launch the game again.");
    }
}

/// Outcome of a watched game process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitVerdict {
    /// The game ran and closed (normally or after playing).
    Closed,
    /// The game failed to start; the string explains why.
    Failed(String),
}

/// Decide whether a finished game session was a failed launch.
///
/// * exit code 0 is always a normal close;
/// * a process stopped by the user (App Switcher "Close") is a normal close;
/// * a non-zero exit after the startup window is a normal close, since
///   games and Wine frequently return non-zero when quitting;
/// * a quick non-zero exit is a failed launch, reported with the most
///   meaningful error line, or with the exit code when the output only
///   contains informational messages such as "fsync: up and running.".
pub fn classify_exit(
    exit_code: Option<i32>,
    success: bool,
    runtime: Duration,
    output: &str,
    stopped_by_user: bool,
) -> ExitVerdict {
    if success || stopped_by_user || runtime >= STARTUP_WINDOW {
        return ExitVerdict::Closed;
    }
    if let Some(detail) = meaningful_error(output) {
        return ExitVerdict::Failed(detail);
    }
    ExitVerdict::Failed(match exit_code {
        Some(code) => format!("the game exited with code {code} right after starting"),
        None => "the game was terminated by a signal right after starting".to_string(),
    })
}

/// PIDs of live processes that carry `OMNIPLAY_SESSION=<token>` in
/// their environment.
#[cfg(target_os = "linux")]
pub fn session_processes(token: &str) -> Vec<u32> {
    let needle = format!("{SESSION_ENV}={token}");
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
        let Ok(environ) = std::fs::read(entry.path().join("environ")) else {
            continue;
        };
        if environ
            .split(|b| *b == 0)
            .any(|var| var == needle.as_bytes())
        {
            // Skip zombies: they already exited.
            let stat = std::fs::read_to_string(entry.path().join("stat")).unwrap_or_default();
            let zombie = stat
                .rsplit_once(')')
                .and_then(|(_, rest)| rest.split_whitespace().next())
                .is_some_and(|state| state == "Z");
            if !zombie {
                pids.push(pid);
            }
        }
    }
    pids
}

/// PIDs of live processes that carry `OMNIPLAY_SESSION=<token>`.
#[cfg(all(unix, not(target_os = "linux")))]
pub fn session_processes(token: &str) -> Vec<u32> {
    let needle = format!("{SESSION_ENV}={token}");
    let Ok(out) = std::process::Command::new("ps")
        .args(["-axeww", "-o", "pid=,command="])
        .output()
    else {
        return Vec::new();
    };
    let me = std::process::id();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let (pid, rest) = line.split_once(char::is_whitespace)?;
            let pid: u32 = pid.parse().ok()?;
            (pid != me && rest.split_whitespace().any(|w| w == needle)).then_some(pid)
        })
        .collect()
}

/// Windows launchers are spawned directly, so there is no detached
/// session to follow.
#[cfg(not(unix))]
pub fn session_processes(_token: &str) -> Vec<u32> {
    Vec::new()
}

/// Ask every process of a launch session to exit.
pub fn terminate_session(token: &str) -> usize {
    let pids = session_processes(token);
    for pid in &pids {
        #[cfg(unix)]
        {
            let _ = std::process::Command::new("kill")
                .args(["-TERM", &pid.to_string()])
                .status();
        }
        #[cfg(not(unix))]
        let _ = pid;
    }
    pids.len()
}

/// Unique token for one launch.
pub fn new_session_token(game_id: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let safe: String = game_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    format!("{safe}-{}-{nanos}", std::process::id())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROTON_STARTUP: &str = "\
ProtonFixes[186591] INFO: Running protonfixes on \"GE-Proton11-20\"
ProtonFixes[186591] WARN: Error while reading version file \"/pfx/upscaler_files\"
fsync: up and running.
002c:fixme:winediag:loader_init wine-staging 11.0 is a testing version containing experimental patches.
00a4:err:ntoskrnl:ZwLoadDriver failed to create driver L\"winebth\": c0000142
013c:err:openxr:get_vulkan_extensions Error getting openxr_vulkan_instance_extensions, status 0x2.
";

    #[test]
    fn system_wine_failures_suggest_ge_proton() {
        for code in [53, 1] {
            let verdict = classify_exit(
                Some(code),
                false,
                Duration::from_secs(1),
                "fsync: up and running.",
                false,
            );
            let ExitVerdict::Failed(mut detail) = verdict else {
                panic!("expected an early failure");
            };
            add_system_wine_hint(&mut detail, "linux", true, false);
            assert!(detail.contains(&format!("code {code}")));
            assert!(detail.contains("Install GE-Proton in Settings → Proton"));
            let once = detail.clone();
            add_system_wine_hint(&mut detail, "linux", true, false);
            assert_eq!(detail, once);
        }
        let mut detail = "failed".to_string();
        add_system_wine_hint(&mut detail, "linux", true, true);
        assert!(detail.contains("Select an installed Proton build in Settings → Proton"));
    }

    #[test]
    fn proton_and_non_linux_failures_get_no_system_wine_hint() {
        for (os, wine) in [("linux", false), ("windows", true), ("macos", true)] {
            let mut detail = "failed".to_string();
            add_system_wine_hint(&mut detail, os, wine, false);
            assert_eq!(detail, "failed");
        }
    }

    #[test]
    fn fsync_line_is_informational() {
        assert!(is_informational_line("fsync: up and running."));
        assert!(is_informational_line("  esync: up and running."));
        assert!(is_informational_line(
            "002c:fixme:winediag:loader_init wine-staging 11.0"
        ));
        assert!(is_informational_line("ProtonFixes[1] INFO: Running checks"));
        assert!(!is_informational_line(
            "0024:err:module:import_dll Library mfc110u.dll not found"
        ));
    }

    #[test]
    fn informational_output_never_becomes_the_error() {
        assert_eq!(meaningful_error(PROTON_STARTUP), None);
        assert_eq!(meaningful_error("fsync: up and running.\n"), None);
    }

    #[test]
    fn quick_failure_with_only_fsync_reports_exit_code() {
        let verdict = classify_exit(
            Some(1),
            false,
            Duration::from_secs(2),
            "fsync: up and running.\n",
            false,
        );
        assert_eq!(
            verdict,
            ExitVerdict::Failed("the game exited with code 1 right after starting".into())
        );
    }

    #[test]
    fn quick_failure_reports_real_wine_error() {
        let output = format!(
            "{PROTON_STARTUP}0024:err:module:import_dll Library mfc110u.dll (needed by L\"Hob.exe\") not found\n0024:err:module:LdrInitializeThunk Importing dlls failed\n"
        );
        let verdict = classify_exit(Some(53), false, Duration::from_secs(3), &output, false);
        match verdict {
            ExitVerdict::Failed(msg) => {
                assert!(msg.contains("Importing dlls failed") || msg.contains("mfc110u"));
                assert!(!msg.contains("fsync"));
            }
            ExitVerdict::Closed => panic!("expected failure"),
        }
    }

    #[test]
    fn missing_executable_is_reported() {
        let output = "fsync: up and running.\n0024:err:steam:run_process Failed to create process L\"Z:\\\\nope\\\\Hob.exe\": 2\n";
        let msg = meaningful_error(output).unwrap();
        assert!(msg.contains("Failed to create process"));
    }

    #[test]
    fn engine_error_prefix_is_stripped() {
        assert_eq!(
            meaningful_error("[cli] INFO: Logging in...\n[cli] ERROR: Login failed: bad code\n"),
            Some("Login failed: bad code".into())
        );
    }

    #[test]
    fn success_is_never_a_failure() {
        assert_eq!(
            classify_exit(Some(0), true, Duration::from_secs(1), PROTON_STARTUP, false),
            ExitVerdict::Closed
        );
    }

    #[test]
    fn nonzero_exit_after_playing_is_a_normal_close() {
        assert_eq!(
            classify_exit(
                Some(1),
                false,
                Duration::from_secs(600),
                PROTON_STARTUP,
                false
            ),
            ExitVerdict::Closed
        );
    }

    #[test]
    fn user_stop_is_a_normal_close() {
        assert_eq!(
            classify_exit(None, false, Duration::from_secs(2), "", true),
            ExitVerdict::Closed
        );
    }

    #[test]
    fn python_traceback_reports_exception() {
        let output = "fsync: up and running.\nTraceback (most recent call last):\n  File \"proton\", line 46, in <module>\n    import protonfixes\nIndexError: list index out of range\n";
        assert_eq!(
            meaningful_error(output),
            Some("IndexError: list index out of range".into())
        );
    }

    // macOS does not expose other processes' environments through `ps`,
    // so session tracking by token is only exercised on Linux.
    #[cfg(target_os = "linux")]
    #[test]
    fn detached_child_keeps_session_alive_after_launcher_exits() {
        let token = new_session_token("epic:Hob");
        // A launcher that forks a detached child and exits non-zero.
        let status = std::process::Command::new("sh")
            .args(["-c", "sleep 30 >/dev/null 2>&1 & exit 3"])
            .env(SESSION_ENV, &token)
            .status()
            .unwrap();
        assert_eq!(status.code(), Some(3));
        let alive = session_processes(&token);
        assert!(
            !alive.is_empty(),
            "detached child should still carry the session token"
        );
        terminate_session(&token);
        // Busy runners can take longer than a fixed delay to reap the
        // process. Wait for it, but fail well before the sleep ends on its own.
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while !session_processes(&token).is_empty() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(session_processes(&token).is_empty());
    }
}
