//! Built-in launch logs: per-game capture of a launched game's output.
//!
//! Every watched game launch gets its own log file under
//! `<config dir>/launch-logs/<game>/<session>.log`, holding the
//! standard output and standard error of the game process (Wine,
//! Proton, umu, Legendary, Heroic or native). Files are capped in
//! size (the most recent output is kept) and only the last few
//! sessions of each game are retained.
//!
//! Game ids come from the UI and may contain `:`, `/` or `..`, so
//! directory names are sanitized and session ids are validated before
//! any path is built: no request can read or delete files outside the
//! launch-logs folder.

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

/// Number of launch sessions kept per game.
pub const MAX_SESSIONS: usize = 5;
/// Maximum size of one session log on disk, in bytes.
pub const MAX_LOG_BYTES: usize = 1024 * 1024;
/// Longest single line kept, in bytes (guards against binary dumps).
const MAX_LINE_BYTES: usize = 8 * 1024;
/// Name of the launch-logs folder inside the OmniPlay config dir.
pub const LOGS_DIR_NAME: &str = "launch-logs";

/// Default launch-logs folder.
pub fn default_logs_root() -> PathBuf {
    crate::config_dir().join(LOGS_DIR_NAME)
}

/// FNV-1a 64-bit hash, used to keep sanitized ids unique.
fn fnv1a(input: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in input.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Turn a game id into a single safe directory name.
///
/// Only ASCII letters, digits, `-` and `_` are kept; everything else
/// (path separators, `:`, dots, spaces, non-ASCII) becomes `_`. A hash
/// of the original id is appended so distinct ids never share a folder.
pub fn safe_game_dir_name(game_id: &str) -> String {
    let mut cleaned: String = game_id
        .chars()
        .take(64)
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        cleaned.push_str("game");
    }
    format!("{cleaned}-{:016x}", fnv1a(game_id))
}

/// Session ids are millisecond timestamps, optionally with a numeric
/// suffix (`<ms>-<n>`) when two sessions start in the same millisecond.
pub fn is_valid_session_id(session: &str) -> bool {
    if session.is_empty() || session.len() > 40 {
        return false;
    }
    let mut parts = session.split('-');
    let Some(first) = parts.next() else {
        return false;
    };
    if first.is_empty() || !first.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    match parts.next() {
        None => true,
        Some(second) => {
            !second.is_empty()
                && second.bytes().all(|b| b.is_ascii_digit())
                && parts.next().is_none()
        }
    }
}

fn game_dir(root: &Path, game_id: &str) -> PathBuf {
    root.join(safe_game_dir_name(game_id))
}

/// Resolve `<root>/<game>/<session>.log` and make sure the result stays
/// inside the game's log folder (rejects symlinks pointing elsewhere).
fn session_path(root: &Path, game_id: &str, session: &str) -> Result<PathBuf, String> {
    if game_id.trim().is_empty() {
        return Err("Missing game id.".into());
    }
    if !is_valid_session_id(session) {
        return Err("Invalid launch log session.".into());
    }
    let dir = game_dir(root, game_id);
    let path = dir.join(format!("{session}.log"));
    if path.exists() {
        let real_dir = dir.canonicalize().map_err(|e| e.to_string())?;
        let real_root = root.canonicalize().map_err(|e| e.to_string())?;
        let real_path = path.canonicalize().map_err(|e| e.to_string())?;
        if !real_dir.starts_with(&real_root) || real_path.parent() != Some(real_dir.as_path()) {
            return Err("Launch log path is outside the logs folder.".into());
        }
    }
    Ok(path)
}

fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// Metadata about one recorded launch session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchLogSession {
    pub session: String,
    /// Session start, milliseconds since the Unix epoch.
    pub started_unix_ms: u64,
    pub size_bytes: u64,
    /// `running`, `ok`, `failed` or `unknown` (from the log footer).
    pub status: String,
}

/// One line of a launch log, flagged when it looks like an error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchLogLine {
    pub text: String,
    pub error: bool,
}

/// Contents of one launch log, ready for the viewer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchLogView {
    pub game_id: String,
    pub session: Option<LaunchLogSession>,
    /// All sessions of this game, newest first.
    pub sessions: Vec<LaunchLogSession>,
    pub lines: Vec<LaunchLogLine>,
    pub path: Option<String>,
    /// True when older output was dropped because of the size cap.
    pub truncated: bool,
}

fn session_sort_key(session: &str) -> (u128, u64) {
    let mut parts = session.split('-');
    let ms = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let n = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    (ms, n)
}

fn read_status(path: &Path) -> String {
    let Ok(text) = fs::read_to_string(path) else {
        return "unknown".into();
    };
    for line in text.lines().rev().take(6) {
        if let Some(rest) = line.strip_prefix("=== Session ended: ") {
            return rest.trim_end_matches(" ===").trim().to_string();
        }
    }
    "running".into()
}

/// List the recorded sessions of a game, newest first.
pub fn list_sessions(root: &Path, game_id: &str) -> Vec<LaunchLogSession> {
    if game_id.trim().is_empty() {
        return Vec::new();
    }
    let dir = game_dir(root, game_id);
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut sessions = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let Some(session) = name.strip_suffix(".log") else {
            continue;
        };
        if !is_valid_session_id(session) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        sessions.push(LaunchLogSession {
            session: session.to_string(),
            started_unix_ms: session_sort_key(session).0 as u64,
            size_bytes: meta.len(),
            status: read_status(&entry.path()),
        });
    }
    sessions.sort_by_key(|s| std::cmp::Reverse(session_sort_key(&s.session)));
    sessions
}

/// Delete the oldest sessions of a game beyond `keep`.
pub fn prune_sessions(root: &Path, game_id: &str, keep: usize) -> usize {
    let sessions = list_sessions(root, game_id);
    let dir = game_dir(root, game_id);
    let mut removed = 0;
    for old in sessions.iter().skip(keep) {
        if fs::remove_file(dir.join(format!("{}.log", old.session))).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// Strip ANSI escape sequences and control characters from a line.
pub fn clean_line(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            match chars.peek() {
                Some('[') => {
                    chars.next();
                    // CSI: parameters then a final byte in 0x40..=0x7e.
                    for n in chars.by_ref() {
                        if ('@'..='~').contains(&n) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    // OSC: ends with BEL or ESC \.
                    while let Some(n) = chars.next() {
                        if n == '\u{7}' {
                            break;
                        }
                        if n == '\u{1b}' {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {
                    chars.next();
                }
            }
            continue;
        }
        if c == '\t' || !c.is_control() {
            out.push(c);
        }
    }
    if out.len() > MAX_LINE_BYTES {
        let mut cut = MAX_LINE_BYTES;
        while !out.is_char_boundary(cut) {
            cut -= 1;
        }
        out.truncate(cut);
        out.push_str(" [...]");
    }
    out
}

/// Whether a command-line option, query parameter or field holds a credential.
fn is_secret_key(key: &str) -> bool {
    let key = key
        .trim_start_matches('-')
        .to_ascii_lowercase()
        .replace(['-', '.'], "_");
    matches!(
        key.as_str(),
        "password"
            | "passwd"
            | "token"
            | "secret"
            | "authorization"
            | "proxy_authorization"
            | "api_key"
            | "apikey"
            | "auth_code"
            | "authcode"
            | "authorization_code"
            | "exchange_code"
            | "exchangecode"
    ) || [
        "_password",
        "_passwd",
        "_token",
        "_secret",
        "_api_key",
        "_apikey",
        "_authorization_code",
    ]
    .iter()
    .any(|suffix| key.ends_with(suffix))
}

/// Hide credentials (such as the Epic exchange code passed to games) before
/// writing a launch log, since users copy these logs into bug reports.
pub fn redact_secrets(line: &str) -> String {
    let chars: Vec<char> = line.chars().collect();
    let n = chars.len();
    let is_key = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.');
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < n {
        if !is_key(chars[i]) {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        let start = i;
        while i < n && is_key(chars[i]) {
            i += 1;
        }
        let original: String = chars[start..i].iter().collect();
        out.push_str(&original);

        let lower = original.to_ascii_lowercase();
        let bearer = lower == "bearer";
        if !is_secret_key(&original) && !bearer {
            continue;
        }

        let mut j = i;
        if j < n && matches!(chars[j], '"' | '\'') {
            j += 1;
        }
        let after_quote = j;
        while j < n && chars[j].is_whitespace() {
            j += 1;
        }
        let mut value_start = None;
        if j < n && matches!(chars[j], '=' | ':') {
            j += 1;
            while j < n && chars[j].is_whitespace() {
                j += 1;
            }
            value_start = Some(j);
        } else if after_quote == i && j > i && (bearer || original.starts_with('-')) {
            value_start = Some(j);
        }
        let Some(mut v) = value_start else {
            continue;
        };
        if v >= n {
            continue;
        }
        // Never swallow the next option when this one has no value
        // (AUTH_PASSWORD is empty for offline Epic launches).
        if chars[v] == '-' && v + 1 < n && chars[v + 1].is_ascii_alphabetic() {
            continue;
        }

        if lower.contains("authorization") {
            let mut k = v;
            while k < n && chars[k].is_ascii_alphabetic() {
                k += 1;
            }
            let scheme: String = chars[v..k].iter().collect::<String>().to_ascii_lowercase();
            if matches!(scheme.as_str(), "bearer" | "basic") && k < n && chars[k].is_whitespace() {
                while k < n && chars[k].is_whitespace() {
                    k += 1;
                }
                v = k;
            }
        }
        if v >= n {
            continue;
        }

        out.extend(chars[i..v].iter());
        if matches!(chars[v], '"' | '\'') {
            let quote = chars[v];
            let mut end = v + 1;
            while end < n && chars[end] != quote {
                if chars[end] == '\\' && end + 1 < n {
                    end += 1;
                }
                end += 1;
            }
            out.push(quote);
            if end > v + 1 {
                out.push_str("[redacted]");
            }
            if end < n {
                out.push(quote);
                end += 1;
            }
            i = end;
        } else {
            let mut end = v;
            while end < n
                && !chars[end].is_whitespace()
                && !matches!(chars[end], '&' | ',' | ';' | '"' | '\'' | '}' | ']' | ')')
            {
                end += 1;
            }
            if end > v {
                out.push_str("[redacted]");
            }
            i = end;
        }
    }
    out
}

/// Whether a log line is worth highlighting as an error in the viewer.
pub fn is_error_line(line: &str) -> bool {
    let lower = line.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    // Strip a Wine thread prefix such as "002c:".
    let body = match lower.split_once(':') {
        Some((head, rest)) if head.len() == 4 && head.chars().all(|c| c.is_ascii_hexdigit()) => {
            rest.trim_start()
        }
        _ => lower.as_str(),
    };
    const BENIGN: &[&str] = &[
        "fixme:",
        "trace:",
        "fsync:",
        "esync:",
        "ntsync:",
        "winebth",
        "openxr",
        "xalia",
        "err:winediag",
        "no errors",
        "0 errors",
        "errors: 0",
    ];
    if BENIGN
        .iter()
        .any(|b| body.starts_with(b) || lower.contains(b))
    {
        return false;
    }
    if body.starts_with("err:") || body.starts_with("error") {
        return true;
    }
    const MARKERS: &[&str] = &[
        "error:",
        "error ",
        " error",
        "fatal",
        "failed",
        "failure",
        "exception",
        "traceback",
        "panic",
        "not found",
        "no such file",
        "cannot ",
        "could not ",
        "unable to ",
        "segmentation fault",
        "access denied",
        "permission denied",
        "missing",
        "unhandled",
        "crash",
        "aborted",
        "is not recognized",
    ];
    MARKERS.iter().any(|m| lower.contains(m))
}

/// Read one session (or the newest when `session` is `None`).
pub fn read_log(
    root: &Path,
    game_id: &str,
    session: Option<&str>,
) -> Result<LaunchLogView, String> {
    if game_id.trim().is_empty() {
        return Err("Missing game id.".into());
    }
    let sessions = list_sessions(root, game_id);
    let chosen = match session {
        Some(s) => {
            if !is_valid_session_id(s) {
                return Err("Invalid launch log session.".into());
            }
            sessions.iter().find(|x| x.session == s).cloned()
        }
        None => sessions.first().cloned(),
    };
    let Some(info) = chosen else {
        if session.is_some() {
            return Err("Launch log session not found.".into());
        }
        return Ok(LaunchLogView {
            game_id: game_id.to_string(),
            session: None,
            sessions,
            lines: Vec::new(),
            path: None,
            truncated: false,
        });
    };
    let path = session_path(root, game_id, &info.session)?;
    let mut bytes = Vec::new();
    File::open(&path)
        .and_then(|f| f.take(MAX_LOG_BYTES as u64 * 2).read_to_end(&mut bytes))
        .map_err(|e| format!("Could not read launch log: {e}"))?;
    let text = String::from_utf8_lossy(&bytes);
    let truncated = text
        .lines()
        .any(|l| l.starts_with("=== Earlier output dropped"));
    let lines = text
        .lines()
        .map(|l| {
            let text = redact_secrets(l);
            let error = is_error_line(&text);
            LaunchLogLine { text, error }
        })
        .collect();
    Ok(LaunchLogView {
        game_id: game_id.to_string(),
        session: Some(info),
        sessions,
        lines,
        path: Some(path.display().to_string()),
        truncated,
    })
}

/// Delete every recorded launch log of a game. Returns how many were removed.
pub fn clear_logs(root: &Path, game_id: &str) -> Result<usize, String> {
    if game_id.trim().is_empty() {
        return Err("Missing game id.".into());
    }
    let sessions = list_sessions(root, game_id);
    let dir = game_dir(root, game_id);
    let mut removed = 0;
    for s in &sessions {
        let path = session_path(root, game_id, &s.session)?;
        if fs::remove_file(path).is_ok() {
            removed += 1;
        }
    }
    let _ = fs::remove_dir(&dir);
    Ok(removed)
}

struct SinkState {
    path: PathBuf,
    lines: VecDeque<(String, usize)>,
    bytes: usize,
    dropped: bool,
    dirty: bool,
    finished: bool,
}

/// Shared handle that receives the output of one launch session.
#[derive(Clone)]
pub struct LaunchLogSink {
    state: Arc<Mutex<SinkState>>,
}

impl LaunchLogSink {
    /// Start a new session log for `game_id` and prune older sessions.
    pub fn start(
        root: &Path,
        game_id: &str,
        title: &str,
        command: &str,
    ) -> io::Result<LaunchLogSink> {
        if game_id.trim().is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "missing game id",
            ));
        }
        let dir = game_dir(root, game_id);
        fs::create_dir_all(&dir)?;
        let ms = now_millis();
        let mut session = ms.to_string();
        let mut n = 1;
        while dir.join(format!("{session}.log")).exists() {
            session = format!("{ms}-{n}");
            n += 1;
        }
        let path = dir.join(format!("{session}.log"));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        options.open(&path)?;
        let sink = LaunchLogSink {
            state: Arc::new(Mutex::new(SinkState {
                path,
                lines: VecDeque::new(),
                bytes: 0,
                dropped: false,
                dirty: false,
                finished: false,
            })),
        };
        sink.push_raw(&format!("=== OmniPlay launch log: {title} ({game_id}) ==="));
        sink.push_raw(&format!("=== Started (unix ms): {ms} ==="));
        if !command.is_empty() {
            sink.push_raw(&format!("=== Command: {} ===", clean_line(command)));
        }
        sink.flush();
        prune_sessions(root, game_id, MAX_SESSIONS);
        Ok(sink)
    }

    fn push_raw(&self, line: &str) {
        let Ok(mut st) = self.state.lock() else {
            return;
        };
        if st.finished {
            return;
        }
        let redacted = redact_secrets(line);
        let line = redacted.as_str();
        let size = line.len() + 1;
        st.lines.push_back((line.to_string(), size));
        st.bytes += size;
        // Keep room for the header marker and footer.
        let budget = MAX_LOG_BYTES.saturating_sub(512);
        while st.bytes > budget && st.lines.len() > 1 {
            if let Some((_, s)) = st.lines.pop_front() {
                st.bytes -= s;
                st.dropped = true;
            }
        }
        st.dirty = true;
    }

    /// Append one line of game output (`stream` is "out" or "err").
    pub fn write_line(&self, stream: &str, line: &str) {
        let cleaned = clean_line(line);
        if stream == "err" {
            self.push_raw(&format!("[stderr] {cleaned}"));
        } else {
            self.push_raw(&cleaned);
        }
    }

    /// Rewrite the file from the in-memory tail when something changed.
    pub fn flush(&self) {
        let Ok(mut st) = self.state.lock() else {
            return;
        };
        if !st.dirty {
            return;
        }
        let mut out = String::with_capacity(st.bytes + 128);
        if st.dropped {
            out.push_str("=== Earlier output dropped (log size cap reached) ===\n");
        }
        for (line, _) in &st.lines {
            out.push_str(line);
            out.push('\n');
        }
        if fs::write(&st.path, out.as_bytes()).is_ok() {
            st.dirty = false;
        }
    }

    /// Record a line written by OmniPlay itself (diagnostics).
    pub fn note(&self, text: &str) {
        self.push_raw(&format!("=== {} ===", clean_line(text)));
    }

    /// Write the footer and the final contents.
    pub fn finish(&self, status: &str, detail: Option<&str>) {
        if let Some(d) = detail {
            self.push_raw(&format!("=== Detail: {} ===", clean_line(d)));
        }
        self.push_raw(&format!("=== Session ended: {status} ==="));
        self.flush();
        if let Ok(mut st) = self.state.lock() {
            st.finished = true;
        }
    }

    pub fn path(&self) -> PathBuf {
        self.state
            .lock()
            .map(|s| s.path.clone())
            .unwrap_or_default()
    }
}

/// Copy a child stream line by line into `sink` (and optionally into a
/// buffer used for failure diagnosis). Reads bytes so invalid UTF-8
/// never stops the capture.
pub fn pump_stream<R: Read>(
    reader: R,
    stream: &'static str,
    sink: Option<LaunchLogSink>,
    collected: Option<Arc<Mutex<String>>>,
) {
    let mut reader = BufReader::new(reader);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                let text = String::from_utf8_lossy(&buf);
                let line = redact_secrets(text.trim_end_matches(['\n', '\r']));
                let line = line.as_str();
                if let Some(s) = &sink {
                    s.write_line(stream, line);
                }
                if let Some(c) = &collected {
                    if let Ok(mut c) = c.lock() {
                        c.push_str(line);
                        c.push('\n');
                    }
                }
            }
        }
    }
}

/// Periodically flush a live session so the log can be read while the
/// game is running. Stops when `done` is set.
pub fn flush_periodically(sink: LaunchLogSink, done: Arc<std::sync::atomic::AtomicBool>) {
    std::thread::spawn(move || {
        while !done.load(std::sync::atomic::Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(1000));
            sink.flush();
        }
    });
}

/// Record a launch that failed before the game process could be watched
/// (for example the executable could not be started).
pub fn record_launch_error(root: &Path, game_id: &str, title: &str, message: &str) {
    if let Ok(sink) = LaunchLogSink::start(root, game_id, title, "") {
        sink.note(&format!("Launch failed: {message}"));
        sink.finish("failed", None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "omniplay-launch-log-{name}-{}-{}",
            std::process::id(),
            now_millis()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn sanitizes_game_ids_without_traversal() {
        let a = safe_game_dir_name("../../etc/passwd");
        assert!(!a.contains('/') && !a.contains(".."));
        let b = safe_game_dir_name("..\\..\\windows");
        assert!(!b.contains('\\') && !b.contains(".."));
        assert_eq!(safe_game_dir_name(""), format!("game-{:016x}", fnv1a("")));
        // Ids that sanitize to the same text still get distinct folders.
        assert_ne!(safe_game_dir_name("steam:1"), safe_game_dir_name("steam_1"));
        assert_eq!(
            safe_game_dir_name("steam:440"),
            safe_game_dir_name("steam:440")
        );
    }

    #[test]
    fn validates_session_ids() {
        assert!(is_valid_session_id("1735500000000"));
        assert!(is_valid_session_id("1735500000000-2"));
        for bad in [
            "", "..", "../x", "12/3", "abc", "1-", "-1", "1-2-3", "1.log",
        ] {
            assert!(!is_valid_session_id(bad), "{bad}");
        }
    }

    #[test]
    fn writes_reads_and_lists_sessions() {
        let root = temp_root("rw");
        let sink = LaunchLogSink::start(&root, "epic:Hob", "Hob", "legendary launch Hob").unwrap();
        sink.write_line("err", "fsync: up and running.");
        sink.write_line("out", "hello");
        sink.write_line("err", "wine: could not load kernel32.dll, status c0000135");
        sink.finish("failed", Some("kernel32 missing"));
        let view = read_log(&root, "epic:Hob", None).unwrap();
        assert_eq!(view.sessions.len(), 1);
        assert_eq!(view.session.as_ref().unwrap().status, "failed");
        let texts: Vec<&str> = view.lines.iter().map(|l| l.text.as_str()).collect();
        assert!(texts.contains(&"[stderr] fsync: up and running."));
        assert!(texts.contains(&"hello"));
        assert!(view
            .lines
            .iter()
            .any(|l| l.error && l.text.contains("kernel32")));
        assert!(!view
            .lines
            .iter()
            .any(|l| l.error && l.text.contains("fsync")));
        assert!(view.path.unwrap().starts_with(root.to_str().unwrap()));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn keeps_only_last_sessions() {
        let root = temp_root("rotate");
        for i in 0..(MAX_SESSIONS + 3) {
            let sink = LaunchLogSink::start(&root, "steam:1", "Game", "").unwrap();
            sink.note(&format!("run {i}"));
            sink.finish("ok", None);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let sessions = list_sessions(&root, "steam:1");
        assert_eq!(sessions.len(), MAX_SESSIONS);
        let newest = read_log(&root, "steam:1", None).unwrap();
        assert!(newest
            .lines
            .iter()
            .any(|l| l.text.contains(&format!("run {}", MAX_SESSIONS + 2))));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn caps_log_size_keeping_the_end() {
        let root = temp_root("cap");
        let sink = LaunchLogSink::start(&root, "gog:1", "Big", "").unwrap();
        let filler = "x".repeat(1000);
        for i in 0..3000 {
            sink.write_line("out", &format!("{i} {filler}"));
        }
        sink.write_line("err", "final error line");
        sink.finish("failed", None);
        let view = read_log(&root, "gog:1", None).unwrap();
        assert!(view.session.as_ref().unwrap().size_bytes <= MAX_LOG_BYTES as u64);
        assert!(view.truncated);
        assert!(view
            .lines
            .last()
            .unwrap()
            .text
            .contains("Session ended: failed"));
        assert!(view
            .lines
            .iter()
            .any(|l| l.text.contains("final error line")));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rejects_traversal_in_session_and_clears() {
        let root = temp_root("trav");
        let sink = LaunchLogSink::start(&root, "steam:2", "Two", "").unwrap();
        sink.finish("ok", None);
        let outside = root.join("outside.log");
        fs::write(&outside, "secret").unwrap();
        assert!(read_log(&root, "steam:2", Some("../../outside")).is_err());
        assert!(read_log(&root, "steam:2", Some("..")).is_err());
        assert!(read_log(&root, "", None).is_err());
        assert!(read_log(&root, "steam:2", Some("999")).is_err());
        // A traversal-looking game id only maps to its own folder.
        let other = read_log(&root, "../outside", None).unwrap();
        assert!(other.sessions.is_empty());
        assert_eq!(clear_logs(&root, "steam:2").unwrap(), 1);
        assert!(list_sessions(&root, "steam:2").is_empty());
        assert!(outside.exists());
        let empty = read_log(&root, "steam:2", None).unwrap();
        assert!(empty.session.is_none() && empty.lines.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symlinked_session_files() {
        let root = temp_root("link");
        let sink = LaunchLogSink::start(&root, "steam:3", "Three", "").unwrap();
        sink.finish("ok", None);
        let session = list_sessions(&root, "steam:3")[0].session.clone();
        let path = sink.path();
        let outside = root.join("outside.txt");
        fs::write(&outside, "secret").unwrap();
        fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink(&outside, &path).unwrap();
        assert!(read_log(&root, "steam:3", Some(&session)).is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn cleans_ansi_sequences() {
        assert_eq!(clean_line("\u{1b}[31mred\u{1b}[0m"), "red");
        assert_eq!(clean_line("a\u{0}b\tc"), "ab\tc");
    }

    #[test]
    fn pumps_stream_lines() {
        let root = temp_root("pump");
        let sink = LaunchLogSink::start(&root, "steam:4", "Four", "").unwrap();
        let collected = Arc::new(Mutex::new(String::new()));
        let data: &[u8] = b"first\nsecond\xff\nthird";
        pump_stream(data, "err", Some(sink.clone()), Some(collected.clone()));
        sink.finish("ok", None);
        let view = read_log(&root, "steam:4", None).unwrap();
        assert!(view.lines.iter().any(|l| l.text == "[stderr] first"));
        assert!(view.lines.iter().any(|l| l.text == "[stderr] third"));
        assert_eq!(collected.lock().unwrap().lines().count(), 3);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn records_pre_spawn_failures() {
        let root = temp_root("pre");
        record_launch_error(&root, "epic:Hob", "Hob", "executable not found");
        let view = read_log(&root, "epic:Hob", None).unwrap();
        assert_eq!(view.session.unwrap().status, "failed");
        assert!(view
            .lines
            .iter()
            .any(|l| l.text.contains("executable not found")));
        let _ = fs::remove_dir_all(&root);
    }
    #[test]
    fn redacts_credentials_from_commands_and_output() {
        let root = temp_root("redact");
        let command = "wine Hob.exe -AUTH_LOGIN=unused -AUTH_PASSWORD=fake-exchange -AUTH_TYPE=exchangecode -epicapp=Hob";
        let sink = LaunchLogSink::start(&root, "epic:Hob", "Hob", command).unwrap();
        let collected = Arc::new(Mutex::new(String::new()));
        let data: &[u8] = b"args: -AUTH_PASSWORD=fake-output -epicapp=Hob\n";
        pump_stream(data, "err", Some(sink.clone()), Some(collected.clone()));
        sink.finish(
            "failed",
            Some("Could not start Hob.exe --token fake-failure"),
        );
        let saved = fs::read_to_string(sink.path()).unwrap();
        assert!(!saved.contains("fake-"), "{saved}");
        assert!(saved.contains("-AUTH_PASSWORD=[redacted] -AUTH_TYPE=exchangecode -epicapp=Hob"));
        assert!(!collected.lock().unwrap().contains("fake-"));

        assert_eq!(
            redact_secrets(r##"{"access_token": "fake value", "name": "Hob"}"##),
            r##"{"access_token": "[redacted]", "name": "Hob"}"##
        );
        assert_eq!(
            redact_secrets("https://example.com/?refresh_token=fake&x=1"),
            "https://example.com/?refresh_token=[redacted]&x=1"
        );
        assert_eq!(
            redact_secrets("Authorization: Bearer fake"),
            "Authorization: Bearer [redacted]"
        );
        assert_eq!(
            redact_secrets("-AUTH_PASSWORD= -AUTH_TYPE=exchangecode"),
            "-AUTH_PASSWORD= -AUTH_TYPE=exchangecode"
        );
        assert_eq!(
            redact_secrets("wine: could not load kernel32.dll (é) ==="),
            "wine: could not load kernel32.dll (é) ==="
        );

        // Logs written before redaction was added are hidden when read too.
        fs::write(
            sink.path(),
            "-AUTH_PASSWORD=fake-legacy\n=== Session ended: ok ===\n",
        )
        .unwrap();
        let view = read_log(&root, "epic:Hob", None).unwrap();
        assert_eq!(view.lines[0].text, "-AUTH_PASSWORD=[redacted]");
        let _ = fs::remove_dir_all(&root);
    }
}
