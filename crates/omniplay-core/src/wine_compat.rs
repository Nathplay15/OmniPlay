//! Wine/Proton prefix health, Epic prerequisites and missing-DLL
//! diagnostics.
//!
//! Epic games installed with Legendary never get their prerequisites
//! (Visual C++ / DirectX redistributables listed in the manifest's
//! `prereq_info`) on Linux, because Legendary only runs them on
//! Windows. A prefix can also have been prepared by a different Wine or
//! Proton build than the one launching the game, which Proton reports
//! as "Prefix has an invalid version?!". Both lead to Wine exit code 53
//! (STATUS_DLL_NOT_FOUND). This module reads the prerequisite metadata,
//! records per-prefix completion, inspects which runner prepared a
//! prefix, backs up and resets prefixes, and extracts missing DLL names
//! from Wine/Proton output.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A prerequisite installer declared by an Epic game manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prerequisite {
    pub name: String,
    /// Path relative to the install directory, Windows separators allowed.
    pub path: String,
    pub args: String,
    /// Legendary's own flag (set when it ran or skipped the installer on
    /// Windows). Informational only: it says nothing about a Wine prefix.
    pub legendary_installed: bool,
}

/// Read `prereq_info` for `app_name` from a Legendary `installed.json`.
/// Returns `None` when the game is unknown or declares no prerequisite.
pub fn parse_prereq_info(installed_json: &str, app_name: &str) -> Option<Prerequisite> {
    let root: serde_json::Value = serde_json::from_str(installed_json).ok()?;
    let entry = root.get(app_name).or_else(|| {
        root.as_object()?
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(app_name))
            .map(|(_, v)| v)
    })?;
    let info = entry.get("prereq_info")?;
    if info.is_null() {
        return None;
    }
    let path = info
        .get("path")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if path.is_empty() {
        return None;
    }
    Some(Prerequisite {
        name: info
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("Prerequisites")
            .to_string(),
        path: path.to_string(),
        args: info
            .get("args")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        legendary_installed: info
            .get("installed")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
    })
}

fn install_path_of(installed_json: &str, app_name: &str) -> Option<PathBuf> {
    let root: serde_json::Value = serde_json::from_str(installed_json).ok()?;
    let obj = root.as_object()?;
    obj.iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(app_name))
        .and_then(|(_, g)| g.get("install_path"))
        .and_then(|s| s.as_str())
        .map(PathBuf::from)
}

/// Candidate Legendary configuration folders, OmniPlay's own first.
pub fn legendary_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![crate::config_dir().join("legendary")];
    if let Some(home) = crate::steam::home_dir() {
        let xdg = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"));
        dirs.push(xdg.join("legendary"));
        dirs.push(
            home.join(
                ".var/app/com.heroicgameslauncher.hgl/config/heroic/legendaryConfig/legendary",
            ),
        );
    }
    dirs.dedup();
    dirs
}

/// Look up the prerequisite of an installed Epic game, with its
/// install directory.
pub fn find_prerequisite(app_name: &str) -> Option<(Prerequisite, PathBuf)> {
    for dir in legendary_dirs() {
        let Ok(text) = std::fs::read_to_string(dir.join("installed.json")) else {
            continue;
        };
        if let Some(p) = parse_prereq_info(&text, app_name) {
            return Some((p, install_path_of(&text, app_name).unwrap_or_default()));
        }
        // The game is known here but declares no prerequisite.
        if install_path_of(&text, app_name).is_some() {
            return None;
        }
    }
    None
}

/// Resolve the prerequisite installer on disk.
pub fn prerequisite_installer(install_dir: &Path, prereq: &Prerequisite) -> PathBuf {
    let rel = crate::epic_launch::normalize_separators(&prereq.path, cfg!(target_os = "windows"));
    let joined = install_dir.join(rel.trim_start_matches('/'));
    crate::epic_launch::find_case_insensitive(&joined).unwrap_or(joined)
}

/// Split prerequisite arguments the way a Windows command line would,
/// honouring double quotes.
pub fn split_args(args: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut any = false;
    for c in args.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            c => {
                cur.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(cur);
    }
    out
}

/// Arguments for the installer: the manifest arguments, plus silent
/// flags for well-known redistributables when the manifest gives none.
pub fn installer_args(prereq: &Prerequisite) -> Vec<String> {
    let mut args = split_args(&prereq.args);
    if args.is_empty() {
        let name = prereq.path.to_lowercase();
        if name.contains("vcredist") || name.contains("vc_redist") {
            args.extend(["/install".into(), "/quiet".into(), "/norestart".into()]);
        } else if name.contains("dxsetup") {
            args.push("/silent".into());
        } else if name.contains("prereqsetup") {
            args.push("/quiet".into());
        }
    }
    args
}

/// Ubisoft titles list the Ubisoft Connect installer as prerequisite;
/// running it unattended inside a prefix is not supported.
pub fn is_supported_prerequisite(prereq: &Prerequisite) -> bool {
    let p = prereq.path.to_lowercase();
    !(p.contains("uplay") || p.contains("ubisoft"))
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct PrereqRecord {
    done: BTreeMap<String, String>,
}

fn record_path(prefix: &Path) -> PathBuf {
    prefix.join(".omniplay-prereqs.json")
}

fn prereq_key(app: &str, prereq: &Prerequisite) -> String {
    format!("{app}|{}|{}", prereq.path.to_lowercase(), prereq.args)
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Whether the prerequisite already ran successfully in this prefix.
pub fn prerequisite_done(prefix: &Path, app: &str, prereq: &Prerequisite) -> bool {
    std::fs::read_to_string(record_path(prefix))
        .ok()
        .and_then(|t| serde_json::from_str::<PrereqRecord>(&t).ok())
        .map(|r| r.done.contains_key(&prereq_key(app, prereq)))
        .unwrap_or(false)
}

/// Record a successful prerequisite installation for this prefix.
pub fn mark_prerequisite_done(
    prefix: &Path,
    app: &str,
    prereq: &Prerequisite,
) -> std::io::Result<()> {
    std::fs::create_dir_all(prefix)?;
    let mut rec: PrereqRecord = std::fs::read_to_string(record_path(prefix))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    rec.done
        .insert(prereq_key(app, prereq), unix_now().to_string());
    std::fs::write(record_path(prefix), serde_json::to_string_pretty(&rec)?)
}

/// Installer exit codes treated as success (0, reboot required 3010,
/// reboot initiated 1641, already installed 1638).
pub fn installer_succeeded(code: Option<i32>) -> bool {
    matches!(code, Some(0) | Some(3010) | Some(1641) | Some(1638))
}

/// Sidecar written by OmniPlay describing the runner that last
/// prepared a prefix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunnerStamp {
    /// "proton" or "wine".
    pub kind: String,
    /// Runner identifier or program path.
    pub runner: String,
}

fn stamp_path(prefix: &Path) -> PathBuf {
    prefix.join(".omniplay-runner.json")
}

pub fn read_runner_stamp(prefix: &Path) -> Option<RunnerStamp> {
    serde_json::from_str(&std::fs::read_to_string(stamp_path(prefix)).ok()?).ok()
}

pub fn write_runner_stamp(prefix: &Path, stamp: &RunnerStamp) {
    if std::fs::create_dir_all(prefix).is_ok() {
        if let Ok(text) = serde_json::to_string_pretty(stamp) {
            let _ = std::fs::write(stamp_path(prefix), text);
        }
    }
}

/// Result of inspecting a prefix before launch.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PrefixStatus {
    pub prefix: String,
    pub exists: bool,
    /// Version string Proton wrote in `<prefix>/version`.
    pub version: Option<String>,
    /// Runner OmniPlay last used for this prefix.
    pub last_runner: Option<String>,
    /// A plain Wine prefix (`drive_c` at the root) sits where Proton
    /// expects its own layout (`pfx/`).
    pub wine_layout: bool,
    pub mismatch: bool,
    pub reason: Option<String>,
    pub backups: Vec<String>,
}

/// Compare the prefix state with the runner about to use it.
///
/// `runner_kind` is "proton" or "wine". A mismatch is reported when
/// the prefix was last prepared by another runner type or another
/// runner, or when the prefix layout belongs to the other runner type.
pub fn inspect_prefix(
    prefix: &Path,
    runner_kind: &str,
    runner_id: &str,
    backups_root: &Path,
    game_id: &str,
) -> PrefixStatus {
    let mut st = PrefixStatus {
        prefix: prefix.display().to_string(),
        exists: prefix.is_dir(),
        backups: list_backups(backups_root, game_id),
        ..Default::default()
    };
    if !st.exists {
        return st;
    }
    st.version = std::fs::read_to_string(prefix.join("version"))
        .ok()
        .map(|s| s.lines().next().unwrap_or("").trim().to_string())
        .filter(|s| !s.is_empty());
    st.wine_layout = prefix.join("drive_c").is_dir() && !prefix.join("pfx").is_dir();
    let stamp = read_runner_stamp(prefix);
    st.last_runner = stamp.as_ref().map(|s| s.runner.clone());
    let has_proton_data = prefix.join("pfx").is_dir() || st.version.is_some();
    let has_wine_data = st.wine_layout && prefix.join("system.reg").is_file();

    if runner_kind == "proton" && has_wine_data {
        st.mismatch = true;
        st.reason = Some(
            "This prefix was created by plain Wine, but the game now runs with Proton, which uses a different prefix layout."
                .into(),
        );
    } else if runner_kind == "wine" && has_proton_data {
        st.mismatch = true;
        st.reason = Some(
            "This prefix was created by Proton, but the game now runs with plain Wine, which uses a different prefix layout."
                .into(),
        );
    } else if let Some(stamp) = stamp {
        if stamp.kind != runner_kind || stamp.runner != runner_id {
            st.mismatch = true;
            st.reason = Some(format!(
                "This prefix was last prepared by {} but the game now runs with {runner_id}.",
                stamp.runner
            ));
        }
    }
    st
}

fn backup_key(game_id: &str) -> String {
    let safe: String = game_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '-'
            }
        })
        .collect();
    format!("{safe}-")
}

pub fn backups_root() -> PathBuf {
    crate::config_dir().join("prefix-backups")
}

pub fn list_backups(root: &Path, game_id: &str) -> Vec<String> {
    let key = backup_key(game_id);
    let mut out: Vec<String> = std::fs::read_dir(root)
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.file_name().to_string_lossy().starts_with(&key) && e.path().is_dir())
                .map(|e| e.path().display().to_string())
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// Move the prefix aside into the backups folder (the whole prefix,
/// including `pfx/drive_c/users` and saves stored inside it) and leave
/// an empty prefix directory so the next launch recreates it.
pub fn reset_prefix(prefix: &Path, backups_root: &Path, game_id: &str) -> Result<PathBuf, String> {
    if !prefix.is_dir() {
        std::fs::create_dir_all(prefix).map_err(|e| e.to_string())?;
        return Ok(PathBuf::new());
    }
    std::fs::create_dir_all(backups_root).map_err(|e| e.to_string())?;
    let backup = backups_root.join(format!("{}{}", backup_key(game_id), unix_now()));
    if std::fs::rename(prefix, &backup).is_err() {
        copy_dir(prefix, &backup).map_err(|e| format!("Could not back up the prefix: {e}"))?;
        std::fs::remove_dir_all(prefix).map_err(|e| e.to_string())?;
    }
    std::fs::create_dir_all(prefix).map_err(|e| e.to_string())?;
    Ok(backup)
}

fn copy_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let target = dst.join(entry.file_name());
        let ty = entry.file_type()?;
        if ty.is_symlink() {
            continue;
        } else if ty.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

/// Extract missing module names from Wine/Proton output
/// (`WINEDEBUG=+loaddll`, `warn+module`, `err+module`).
pub fn missing_dlls(output: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |name: &str| {
        let name = name
            .trim()
            .trim_matches(|c| c == '"' || c == '\'' || c == '.')
            .to_string();
        if name.is_empty() || name.len() > 128 {
            return;
        }
        if !out.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
            out.push(name);
        }
    };
    for raw in output.lines() {
        let line = raw.trim();
        // err:module:import_dll Library MSVCP140.dll (which is needed by L"...") not found
        if let Some(i) = line.find("Library ") {
            if line.contains("not found") {
                let rest = &line[i + "Library ".len()..];
                if let Some(end) = rest.find(" (") {
                    push(&rest[..end]);
                    continue;
                }
            }
        }
        // err:module:loader_init Failed to load L"C:\\windows\\system32\\foo.dll", error c0000135
        if line.contains("Failed to load")
            && (line.contains("c0000135") || line.contains("not found"))
        {
            if let Some(start) = line.find("L\"") {
                let rest = &line[start + 2..];
                if let Some(end) = rest.find('"') {
                    let path = &rest[..end];
                    push(path.rsplit(['\\', '/']).next().unwrap_or(path));
                    continue;
                }
            }
        }
        // wine: could not load kernel32.dll, status c0000135
        if let Some(i) = line.find("could not load ") {
            let rest = &line[i + "could not load ".len()..];
            let name = rest.split([',', ' ']).next().unwrap_or("");
            push(name);
        }
    }
    out
}

/// Read Proton logs written with `PROTON_LOG=1` (`steam-<id>.log` in
/// the home folder) that were modified at or after `since`.
pub fn recent_proton_logs(since: std::time::SystemTime) -> String {
    let Some(home) = crate::steam::home_dir() else {
        return String::new();
    };
    let mut text = String::new();
    if let Ok(rd) = std::fs::read_dir(&home) {
        for entry in rd.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !(name.starts_with("steam-") && name.ends_with(".log")) {
                continue;
            }
            let fresh = entry
                .metadata()
                .and_then(|m| m.modified())
                .map(|m| m + std::time::Duration::from_secs(2) >= since)
                .unwrap_or(false);
            if fresh {
                if let Ok(bytes) = std::fs::read(entry.path()) {
                    text.push_str(&String::from_utf8_lossy(&bytes));
                    text.push('\n');
                }
            }
        }
    }
    text
}

/// Whether Proton reported an unreadable prefix version in its output.
pub fn reports_invalid_prefix(output: &str) -> bool {
    output.contains("Prefix has an invalid version")
}

/// Look up the umu id of a store codename in an umu database CSV
/// (`TITLE,STORE,CODENAME,UMU_ID,...`).
pub fn umu_id_from_csv(csv: &str, store: &str, codename: &str) -> Option<String> {
    for line in csv.lines().skip(1) {
        let cols: Vec<&str> = line.split(',').collect();
        if cols.len() >= 4
            && cols[1].trim().eq_ignore_ascii_case(store)
            && cols[2].trim().eq_ignore_ascii_case(codename)
        {
            let id = cols[3].trim();
            if !id.is_empty() {
                return Some(id.to_string());
            }
        }
    }
    None
}

/// Find the umu id for an Epic game from installed umu databases.
pub fn umu_id_for_epic(app_name: &str) -> Option<String> {
    let mut candidates = vec![
        PathBuf::from("/usr/share/umu-launcher/umu-database.csv"),
        PathBuf::from("/usr/share/umu/umu-database.csv"),
        PathBuf::from("/usr/share/protonfixes/umu-database.csv"),
    ];
    if let Some(home) = crate::steam::home_dir() {
        candidates.push(home.join(".local/share/umu/umu-database.csv"));
        candidates.push(home.join(".cache/umu/umu-database.csv"));
        candidates.push(home.join(".local/share/umu-launcher/umu-database.csv"));
    }
    for path in candidates {
        if let Ok(text) = std::fs::read_to_string(path) {
            if let Some(id) = umu_id_from_csv(&text, "egs", app_name) {
                return Some(id);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const INSTALLED: &str = r#"{
      "Lyrebird": {"app_name": "Lyrebird", "install_path": "/games/Hob",
        "prereq_info": {"ids": ["abc"], "name": "VC++ 2015 Redistributable",
          "path": "Engine/Extras/Redist/en-us/vc_redist.x86.exe", "args": "/quiet"}},
      "NoPrereq": {"app_name": "NoPrereq", "prereq_info": null},
      "Quoted": {"prereq_info": {"name": "DirectX", "path": "Redist\\DXSETUP.exe",
          "args": "/silent \"/extra arg\"", "installed": true}}
    }"#;

    #[test]
    fn parses_prereq_info() {
        let p = parse_prereq_info(INSTALLED, "Lyrebird").unwrap();
        assert_eq!(p.name, "VC++ 2015 Redistributable");
        assert_eq!(p.path, "Engine/Extras/Redist/en-us/vc_redist.x86.exe");
        assert_eq!(installer_args(&p), vec!["/quiet"]);
        assert!(parse_prereq_info(INSTALLED, "NoPrereq").is_none());
        assert!(parse_prereq_info(INSTALLED, "Missing").is_none());
        let q = parse_prereq_info(INSTALLED, "quoted").unwrap();
        assert!(q.legendary_installed);
        assert_eq!(installer_args(&q), vec!["/silent", "/extra arg"]);
        let bare = Prerequisite {
            name: String::new(),
            path: "vcredist_x86.exe".into(),
            args: String::new(),
            legendary_installed: false,
        };
        assert_eq!(
            installer_args(&bare),
            vec!["/install", "/quiet", "/norestart"]
        );
    }

    #[test]
    fn prereq_completion_is_per_prefix() {
        let base = std::env::temp_dir().join(format!("omniplay-prereq-{}", std::process::id()));
        let a = base.join("a");
        let b = base.join("b");
        let p = parse_prereq_info(INSTALLED, "Lyrebird").unwrap();
        assert!(!prerequisite_done(&a, "Lyrebird", &p));
        mark_prerequisite_done(&a, "Lyrebird", &p).unwrap();
        assert!(prerequisite_done(&a, "Lyrebird", &p));
        assert!(!prerequisite_done(&b, "Lyrebird", &p));
        assert!(installer_succeeded(Some(3010)));
        assert!(!installer_succeeded(Some(53)));
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn detects_prefix_mismatch() {
        let base = std::env::temp_dir().join(format!("omniplay-pfx-{}", std::process::id()));
        let prefix = base.join("epic-Lyrebird");
        let backups = base.join("backups");
        std::fs::create_dir_all(prefix.join("pfx/drive_c/users/steamuser")).unwrap();
        std::fs::write(prefix.join("version"), "11.0-100\n").unwrap();
        let st = inspect_prefix(
            &prefix,
            "proton",
            "GE-Proton11-1",
            &backups,
            "epic:Lyrebird",
        );
        assert!(!st.mismatch);
        assert_eq!(st.version.as_deref(), Some("11.0-100"));
        write_runner_stamp(
            &prefix,
            &RunnerStamp {
                kind: "wine".into(),
                runner: "wine:system:wine".into(),
            },
        );
        let st = inspect_prefix(
            &prefix,
            "proton",
            "GE-Proton11-1",
            &backups,
            "epic:Lyrebird",
        );
        assert!(st.mismatch);
        write_runner_stamp(
            &prefix,
            &RunnerStamp {
                kind: "proton".into(),
                runner: "proton:heroic:GE-Proton-latest".into(),
            },
        );
        assert!(
            inspect_prefix(
                &prefix,
                "proton",
                "GE-Proton11-1",
                &backups,
                "epic:Lyrebird"
            )
            .mismatch
        );
        assert!(
            !inspect_prefix(
                &prefix,
                "proton",
                "proton:heroic:GE-Proton-latest",
                &backups,
                "epic:Lyrebird"
            )
            .mismatch
        );

        let wine = base.join("wine-prefix");
        std::fs::create_dir_all(wine.join("drive_c")).unwrap();
        std::fs::write(wine.join("system.reg"), "WINE REGISTRY Version 2\n").unwrap();
        assert!(inspect_prefix(&wine, "proton", "GE-Proton", &backups, "epic:Lyrebird").mismatch);

        std::fs::write(prefix.join("pfx/drive_c/users/steamuser/save.dat"), "s").unwrap();
        let backup = reset_prefix(&prefix, &backups, "epic:Lyrebird").unwrap();
        assert!(backup
            .join("pfx/drive_c/users/steamuser/save.dat")
            .is_file());
        assert!(prefix.is_dir());
        assert!(!prefix.join("version").exists());
        assert_eq!(list_backups(&backups, "epic:Lyrebird").len(), 1);
        std::fs::remove_dir_all(&base).ok();
    }

    #[test]
    fn parses_missing_dll_names() {
        let out = "0024:err:module:import_dll Library MSVCP140.dll (which is needed by L\"C:\\\\Hob\\\\HobLauncher.exe\") not found\n\
                   0024:err:module:loader_init Failed to load L\"C:\\\\windows\\\\system32\\\\XINPUT1_3.dll\", error c0000135\n\
                   wine: could not load kernel32.dll, status c0000135\n\
                   0024:err:module:import_dll Library msvcp140.dll (which is needed by L\"x\") not found\n";
        assert_eq!(
            missing_dlls(out),
            vec!["MSVCP140.dll", "XINPUT1_3.dll", "kernel32.dll"]
        );
        assert!(missing_dlls("everything fine").is_empty());
        assert!(reports_invalid_prefix(
            "Prefix has an invalid version?! You may want to back up user files"
        ));
    }

    #[test]
    fn umu_database_lookup() {
        let csv = "TITLE,STORE,CODENAME,UMU_ID\nBorderlands 3,egs,Catnip,umu-397540,bl3,,\n";
        assert_eq!(
            umu_id_from_csv(csv, "egs", "catnip").as_deref(),
            Some("umu-397540")
        );
        assert!(umu_id_from_csv(csv, "egs", "Lyrebird").is_none());
    }
}
