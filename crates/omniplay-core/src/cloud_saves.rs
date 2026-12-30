//! Cloud save synchronization for Epic Games (via Legendary) and GOG (via gogdl).
//!
//! Data safety comes first:
//! - OmniPlay tracks a local directory snapshot from the last successful sync
//!   so it can detect true two-sided conflicts (both local and cloud changed,
//!   or first sync when both local and cloud saves already exist).
//! - OmniPlay NEVER silently overwrites local or cloud saves on a conflict:
//!   it records a pending `CloudConflict` and asks the user to choose.
//! - Before ANY cloud download (automatic or user-confirmed), OmniPlay backs up
//!   the existing local save directory under
//!   `<config_dir>/cloud-save-backups/<game_id>/`. If the backup fails, the
//!   download is aborted.

use crate::backends::{self, BackendCommand, BackendConnector};
use crate::model::{Game, Store};
use crate::savesync::{fingerprint, SaveFile};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Tolerance in seconds when comparing cloud and local timestamps to avoid
/// false conflicts from FAT32 / cloud rounding.
pub const TIMESTAMP_TOLERANCE_SECS: i64 = 2;

/// Maximum number of local save backups retained per game (the oldest backup
/// is always kept as an escape hatch).
pub const MAX_BACKUPS_PER_GAME: usize = 10;

/// Cache lifetime for GOG remote-config cloud storage metadata (24 hours).
const GOG_REMOTE_CONFIG_TTL_SECS: u64 = 24 * 3600;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloudSyncStatus {
    NeverSynced,
    Synced,
    Syncing,
    Conflict,
    Error,
    Disabled,
    Unsupported,
    SteamManaged,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncPhase {
    BeforeLaunch,
    AfterExit,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncDirection {
    Upload,
    Download,
    UpToDate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictResolution {
    /// Keep local saves and upload them to the cloud (force upload).
    KeepLocal,
    /// Back up local saves, then download cloud saves (force download).
    UseCloud,
    /// Do not sync right now.
    Skip,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalDirSnapshot {
    pub taken_unix: i64,
    pub total_bytes: u64,
    pub newest_modified_unix: Option<i64>,
    pub files: Vec<SaveFile>,
}

impl LocalDirSnapshot {
    pub fn empty(taken_unix: i64) -> Self {
        Self {
            taken_unix,
            total_bytes: 0,
            newest_modified_unix: None,
            files: Vec::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Compare two snapshots by their file list (relative paths and content
    /// fingerprints), ignoring timestamp jitter.
    pub fn same_contents(&self, other: &Self) -> bool {
        if self.files.len() != other.files.len() {
            return false;
        }
        self.files.iter().zip(other.files.iter()).all(|(a, b)| {
            a.relative_path == b.relative_path
                && a.size_bytes == b.size_bytes
                && a.fingerprint == b.fingerprint
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CloudConflict {
    pub detected_unix: i64,
    pub phase: SyncPhase,
    pub local_modified_unix: Option<i64>,
    pub remote_modified_unix: Option<i64>,
    pub local_file_count: usize,
    pub local_size_bytes: u64,
    pub save_path: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveBackupRecord {
    pub id: String,
    pub created_unix: i64,
    pub reason: String,
    pub backup_dir: String,
    pub source_dir: String,
    pub file_count: usize,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CloudSaveEntry {
    pub enabled: bool,
    pub custom_save_path: Option<String>,
    pub gog_dirname: Option<String>,
    pub last_sync_unix: Option<i64>,
    pub last_remote_unix: Option<i64>,
    pub last_direction: Option<SyncDirection>,
    pub last_status: CloudSyncStatus,
    pub last_error: Option<String>,
    pub last_local_snapshot: Option<LocalDirSnapshot>,
    pub pending_conflict: Option<CloudConflict>,
    pub backups: Vec<SaveBackupRecord>,
}

impl Default for CloudSaveEntry {
    fn default() -> Self {
        Self {
            enabled: true,
            custom_save_path: None,
            gog_dirname: None,
            last_sync_unix: None,
            last_remote_unix: None,
            last_direction: None,
            last_status: CloudSyncStatus::NeverSynced,
            last_error: None,
            last_local_snapshot: None,
            pending_conflict: None,
            backups: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CloudSaveStore {
    pub games: HashMap<String, CloudSaveEntry>,
}

impl CloudSaveStore {
    pub fn path() -> PathBuf {
        crate::config_dir().join("cloud_saves.json")
    }

    pub fn backup_root() -> PathBuf {
        crate::config_dir().join("cloud-save-backups")
    }

    pub fn load() -> Self {
        Self::load_from(&Self::path())
    }

    pub fn load_from(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&Self::path())
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let payload = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        #[cfg(unix)]
        {
            use std::io::Write;
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(path)?;
            file.write_all(payload.as_bytes())?;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
            Ok(())
        }
        #[cfg(not(unix))]
        {
            std::fs::write(path, payload)
        }
    }

    pub fn entry(&self, game_id: &str) -> CloudSaveEntry {
        self.games.get(game_id).cloned().unwrap_or_default()
    }

    pub fn entry_mut(&mut self, game_id: &str) -> &mut CloudSaveEntry {
        self.games.entry(game_id.to_string()).or_default()
    }
}

/// Decision produced by conservative 3-way conflict assessment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncDecision {
    UpToDate,
    Download,
    Upload,
    /// Local has newer unsynced changes while remote is unchanged; safe to
    /// launch without downloading and upload after exit.
    KeepLocalForLaunch,
    /// Both sides changed (or first sync has both local and remote saves).
    Conflict {
        reason: String,
    },
}

/// Assess whether a sync should upload, download, stay up-to-date, or ask the
/// user to resolve a conflict.
pub fn assess_sync(
    phase: SyncPhase,
    base: Option<&LocalDirSnapshot>,
    local: &LocalDirSnapshot,
    remote_modified_unix: Option<i64>,
    last_remote_unix: Option<i64>,
    last_sync_unix: Option<i64>,
) -> SyncDecision {
    let local_changed = match base {
        Some(prev) => !local.same_contents(prev),
        None => !local.is_empty(),
    };

    let remote_changed = match remote_modified_unix {
        Some(remote_ts) => match (last_remote_unix, last_sync_unix) {
            (Some(prev_remote), _) => (remote_ts - prev_remote).abs() > TIMESTAMP_TOLERANCE_SECS,
            (None, Some(prev_sync)) => remote_ts > prev_sync + TIMESTAMP_TOLERANCE_SECS,
            (None, None) => true,
        },
        None => false,
    };

    match (local_changed, remote_changed) {
        (false, false) => SyncDecision::UpToDate,
        (true, true) => {
            let reason = if base.is_none() {
                "Both local saves and cloud saves already exist from before the first sync."
                    .to_string()
            } else {
                "Both local saves and cloud saves have changed since the last sync.".to_string()
            };
            SyncDecision::Conflict { reason }
        }
        (false, true) => SyncDecision::Download,
        (true, false) => match phase {
            SyncPhase::BeforeLaunch => SyncDecision::KeepLocalForLaunch,
            SyncPhase::AfterExit | SyncPhase::Manual => SyncDecision::Upload,
        },
    }
}

/// Scan a local save directory into a deterministic snapshot.
/// Symlinks are skipped to prevent directory loops or escaping the save root.
pub fn scan_local_dir(dir: &Path, now_unix: i64) -> std::io::Result<LocalDirSnapshot> {
    if !dir.exists() {
        return Ok(LocalDirSnapshot::empty(now_unix));
    }
    let mut files = Vec::new();
    let mut total_bytes = 0u64;
    let mut newest: Option<i64> = None;
    collect_files_recursive(dir, dir, &mut files, &mut total_bytes, &mut newest)?;
    files.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
    Ok(LocalDirSnapshot {
        taken_unix: now_unix,
        total_bytes,
        newest_modified_unix: newest,
        files,
    })
}

fn collect_files_recursive(
    root: &Path,
    current: &Path,
    out: &mut Vec<SaveFile>,
    total_bytes: &mut u64,
    newest: &mut Option<i64>,
) -> std::io::Result<()> {
    let entries = match std::fs::read_dir(current) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    for entry in entries {
        let entry = entry?;
        let meta = std::fs::symlink_metadata(entry.path())?;
        if meta.file_type().is_symlink() {
            continue;
        }
        let path = entry.path();
        if meta.is_dir() {
            collect_files_recursive(root, &path, out, total_bytes, newest)?;
        } else if meta.is_file() {
            let rel = path
                .strip_prefix(root)
                .map_err(std::io::Error::other)?
                .to_string_lossy()
                .replace('\\', "/");
            let bytes = std::fs::read(&path)?;
            let modified_unix = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            *total_bytes = total_bytes.saturating_add(bytes.len() as u64);
            *newest = Some(match *newest {
                Some(prev) => prev.max(modified_unix),
                None => modified_unix,
            });
            out.push(SaveFile {
                relative_path: rel,
                size_bytes: bytes.len() as u64,
                fingerprint: fingerprint(&bytes),
                modified_unix,
            });
        }
    }
    Ok(())
}

/// Sanitize a game id or reason string for safe use as a single path component.
pub fn safe_path_segment(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "unknown".to_string()
    } else {
        cleaned
    }
}

/// Back up all regular files in `save_dir` into `backup_root/<game>/<id>/`.
/// Returns `Ok(None)` when `save_dir` does not exist or contains no files.
pub fn create_backup(
    backup_root: &Path,
    game_id: &str,
    save_dir: &Path,
    reason: &str,
    now_unix: i64,
) -> std::io::Result<Option<SaveBackupRecord>> {
    let snap = scan_local_dir(save_dir, now_unix)?;
    if snap.is_empty() {
        return Ok(None);
    }
    let game_seg = safe_path_segment(game_id);
    let reason_seg = safe_path_segment(reason);
    let id = format!("{now_unix}-{reason_seg}");
    let dest = backup_root.join(&game_seg).join(&id);
    std::fs::create_dir_all(&dest)?;

    let mut copied = 0usize;
    let mut total_bytes = 0u64;
    for f in &snap.files {
        let rel = Path::new(&f.relative_path);
        if !is_safe_relative_path(rel) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("Unsafe relative save path: {}", f.relative_path),
            ));
        }
        let src_file = save_dir.join(rel);
        let dst_file = dest.join(rel);
        if let Some(parent) = dst_file.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let n = std::fs::copy(&src_file, &dst_file)?;
        copied += 1;
        total_bytes = total_bytes.saturating_add(n);
    }

    Ok(Some(SaveBackupRecord {
        id,
        created_unix: now_unix,
        reason: reason.to_string(),
        backup_dir: dest.display().to_string(),
        source_dir: save_dir.display().to_string(),
        file_count: copied,
        total_bytes,
    }))
}

/// Restore a previously taken backup into `target_dir`.
/// If `target_dir` already contains files, a safety backup (`"before_restore"`)
/// is created first and returned.
pub fn restore_backup(
    backup_root: &Path,
    game_id: &str,
    backup: &SaveBackupRecord,
    target_dir: &Path,
    now_unix: i64,
) -> std::io::Result<Option<SaveBackupRecord>> {
    let backup_path = PathBuf::from(&backup.backup_dir);
    let canon_root = std::fs::canonicalize(backup_root)?;
    let canon_backup = std::fs::canonicalize(&backup_path)?;
    if !canon_backup.starts_with(&canon_root) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "Backup path is outside the OmniPlay backup directory",
        ));
    }

    let safety = create_backup(backup_root, game_id, target_dir, "before_restore", now_unix)?;
    std::fs::create_dir_all(target_dir)?;

    let snap = scan_local_dir(&canon_backup, now_unix)?;
    for f in &snap.files {
        let rel = Path::new(&f.relative_path);
        if !is_safe_relative_path(rel) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!("Unsafe relative backup path: {}", f.relative_path),
            ));
        }
        let src = canon_backup.join(rel);
        let dst = target_dir.join(rel);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(&src, &dst)?;
    }

    Ok(safety)
}

/// Keep the newest `keep` backups plus the oldest backup (as an escape hatch),
/// removing pruned backup directories from disk.
pub fn prune_backups(backups: &mut Vec<SaveBackupRecord>, keep: usize) {
    let limit = keep.max(2);
    if backups.len() <= limit {
        return;
    }
    backups.sort_by_key(|b| b.created_unix);
    let excess = backups.len() - limit;
    let removed: Vec<SaveBackupRecord> = backups.drain(1..=excess).collect();
    for rec in removed {
        let _ = std::fs::remove_dir_all(&rec.backup_dir);
    }
}

fn is_safe_relative_path(path: &Path) -> bool {
    !path.is_absolute()
        && path
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
}

// ---- Path resolution & placeholders ---------------------------------

/// Resolved cloud save target for a game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedSaveTarget {
    pub path: PathBuf,
    /// GOG cloud save folder identifier (usually `"__default"`).
    pub gog_dirname: Option<String>,
    /// True if the game's store metadata indicates cloud save support.
    pub supported: bool,
    /// Optional note explaining why a path was or wasn't resolved.
    pub note: Option<String>,
}

/// Platform roots used to expand Epic/GOG save path variables.
#[derive(Debug, Clone)]
pub struct PathEnv {
    pub install_dir: Option<PathBuf>,
    pub user_profile: PathBuf,
    pub documents: PathBuf,
    pub saved_games: PathBuf,
    pub appdata_local: PathBuf,
    pub appdata_roaming: PathBuf,
    pub appdata_locallow: PathBuf,
    pub epic_id: Option<String>,
}

impl PathEnv {
    /// Build path roots for native execution on the current OS, or inside a
    /// Wine/Proton prefix on Linux.
    pub fn detect(
        install_dir: Option<&Path>,
        wine_prefix: Option<&Path>,
        epic_id: Option<String>,
    ) -> Self {
        if let Some(prefix) = wine_prefix {
            let pfx_user = wine_prefix_user_dir(prefix);
            return Self {
                install_dir: install_dir.map(Path::to_path_buf),
                documents: pfx_user.join("Documents"),
                saved_games: pfx_user.join("Saved Games"),
                appdata_local: pfx_user.join("AppData/Local"),
                appdata_roaming: pfx_user.join("AppData/Roaming"),
                appdata_locallow: pfx_user.join("AppData/LocalLow"),
                user_profile: pfx_user,
                epic_id,
            };
        }
        let home = crate::steam::home_dir().unwrap_or_else(|| PathBuf::from("."));
        #[cfg(target_os = "windows")]
        {
            let local = std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join("AppData/Local"));
            let roaming = std::env::var_os("APPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join("AppData/Roaming"));
            Self {
                install_dir: install_dir.map(Path::to_path_buf),
                documents: home.join("Documents"),
                saved_games: home.join("Saved Games"),
                appdata_local: local,
                appdata_roaming: roaming,
                appdata_locallow: home.join("AppData/LocalLow"),
                user_profile: home,
                epic_id,
            }
        }
        #[cfg(target_os = "macos")]
        {
            Self {
                install_dir: install_dir.map(Path::to_path_buf),
                documents: home.join("Documents"),
                saved_games: home.join("Library/Application Support"),
                appdata_local: home.join("Library/Application Support"),
                appdata_roaming: home.join("Library/Application Support"),
                appdata_locallow: home.join("Library/Application Support"),
                user_profile: home,
                epic_id,
            }
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            let xdg_data = std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".local/share"));
            let xdg_config = std::env::var_os("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".config"));
            Self {
                install_dir: install_dir.map(Path::to_path_buf),
                documents: home.join("Documents"),
                saved_games: xdg_data.clone(),
                appdata_local: xdg_data,
                appdata_roaming: xdg_config,
                appdata_locallow: home.join(".local/share"),
                user_profile: home,
                epic_id,
            }
        }
    }
}

fn wine_prefix_user_dir(prefix: &Path) -> PathBuf {
    let pfx = if prefix.join("pfx/drive_c").exists() {
        prefix.join("pfx")
    } else if prefix.join("drive_c").exists() {
        prefix.to_path_buf()
    } else {
        prefix.join("pfx")
    };
    let steamuser = pfx.join("drive_c/users/steamuser");
    if steamuser.exists() {
        return steamuser;
    }
    if let Ok(user) = std::env::var("USER") {
        let named = pfx.join("drive_c/users").join(&user);
        if named.exists() {
            return named;
        }
    }
    steamuser
}

/// Expand Epic / Legendary cloud save path templates such as
/// `{AppData}/MyGame/Saves` or `{InstallDir}/Saved`.
pub fn expand_epic_save_path(template: &str, env: &PathEnv) -> Option<PathBuf> {
    let mut out = template.trim().to_string();
    if out.is_empty() {
        return None;
    }
    let install_str = env
        .install_dir
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let replacements: [(&str, String); 13] = [
        ("{InstallDir}", install_str.clone()),
        ("{installdir}", install_str),
        ("{AppData}", env.appdata_local.display().to_string()),
        ("{appdata}", env.appdata_local.display().to_string()),
        ("{UserDir}", env.documents.display().to_string()),
        ("{userdir}", env.documents.display().to_string()),
        ("{UserSavedGames}", env.saved_games.display().to_string()),
        ("{usersavedgames}", env.saved_games.display().to_string()),
        ("{EpicID}", env.epic_id.clone().unwrap_or_default()),
        ("%LOCALAPPDATA%", env.appdata_local.display().to_string()),
        ("%APPDATA%", env.appdata_roaming.display().to_string()),
        ("%USERPROFILE%", env.user_profile.display().to_string()),
        ("%DOCUMENTS%", env.documents.display().to_string()),
    ];
    for (needle, value) in &replacements {
        if out.contains(needle) {
            if value.is_empty() {
                return None;
            }
            out = out.replace(needle, value);
        }
    }
    // Reject templates that still contain unresolved placeholders.
    if out.contains('{') || out.contains('}') || out.contains('%') {
        return None;
    }
    Some(normalize_separators(&out))
}

/// Expand GOG remote-config cloud save path templates such as
/// `<?SAVED_GAMES?>/MyGame` or `<?LOCAL_APP_DATA?>/Studio/Game`.
pub fn expand_gog_save_path(template: &str, env: &PathEnv) -> Option<PathBuf> {
    let mut out = template.trim().to_string();
    if out.is_empty() {
        return None;
    }
    let install_str = env
        .install_dir
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let replacements: [(&str, String); 10] = [
        ("<?INSTALL?>", install_str),
        ("<?SAVED_GAMES?>", env.saved_games.display().to_string()),
        ("<?DOCUMENTS?>", env.documents.display().to_string()),
        (
            "<?LOCAL_APP_DATA?>",
            env.appdata_local.display().to_string(),
        ),
        (
            "<?APPLICATION_DATA_LOCAL?>",
            env.appdata_local.display().to_string(),
        ),
        (
            "<?APPLICATION_DATA_ROAMING?>",
            env.appdata_roaming.display().to_string(),
        ),
        (
            "<?APPLICATION_DATA_LOCAL_LOW?>",
            env.appdata_locallow.display().to_string(),
        ),
        ("<?USER_PROFILE?>", env.user_profile.display().to_string()),
        ("<?HOME?>", env.user_profile.display().to_string()),
        (
            "<?APPLICATION_SUPPORT?>",
            env.appdata_local.display().to_string(),
        ),
    ];
    for (needle, value) in &replacements {
        if out.contains(needle) {
            if value.is_empty() {
                return None;
            }
            out = out.replace(needle, value);
        }
    }
    if out.contains("<?") || out.contains("?>") {
        return None;
    }
    Some(normalize_separators(&out))
}

fn normalize_separators(raw: &str) -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(raw.replace('/', "\\"))
    }
    #[cfg(not(windows))]
    {
        PathBuf::from(raw.replace('\\', "/"))
    }
}

// ---- Epic & GOG metadata / CLI parsing ------------------------------

/// Read Legendary's `installed.json` and `metadata/<app_name>.json` to detect
/// whether an Epic game supports cloud saves and where its local saves live.
pub fn discover_epic_save_target(
    legendary_dir: &Path,
    store_id: &str,
    env: &PathEnv,
) -> Option<ResolvedSaveTarget> {
    // 1. Check installed.json for an already configured save_path.
    if let Ok(text) = std::fs::read_to_string(legendary_dir.join("installed.json")) {
        if let Ok(val) = serde_json::from_str::<Value>(&text) {
            if let Some(sp) = val
                .get(store_id)
                .and_then(|g| g.get("save_path"))
                .and_then(Value::as_str)
                .filter(|s| !s.trim().is_empty())
            {
                return Some(ResolvedSaveTarget {
                    path: normalize_separators(sp),
                    gog_dirname: None,
                    supported: true,
                    note: None,
                });
            }
        }
    }

    // 2. Check Legendary metadata for CloudSaveFolder / CloudSaveFolder_MAC.
    let meta_path = legendary_dir
        .join("metadata")
        .join(format!("{store_id}.json"));
    let text = std::fs::read_to_string(&meta_path).ok()?;
    let val: Value = serde_json::from_str(&text).ok()?;
    let attrs = val
        .get("metadata")
        .and_then(|m| m.get("customAttributes"))?;
    let key = if cfg!(target_os = "macos") {
        if attrs.get("CloudSaveFolder_MAC").is_some() {
            "CloudSaveFolder_MAC"
        } else {
            "CloudSaveFolder"
        }
    } else {
        "CloudSaveFolder"
    };
    let template = attrs
        .get(key)
        .and_then(|v| v.get("value"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())?;

    match expand_epic_save_path(template, env) {
        Some(path) => Some(ResolvedSaveTarget {
            path,
            gog_dirname: None,
            supported: true,
            note: None,
        }),
        None => Some(ResolvedSaveTarget {
            path: PathBuf::new(),
            gog_dirname: None,
            supported: true,
            note: Some(format!(
                "Could not resolve Epic save path template \"{template}\". Set a custom save folder."
            )),
        }),
    }
}

/// Extract the GOG Galaxy `clientId` from `goggame-<store_id>.info` inside
/// the game's installation folder.
pub fn read_gog_client_id(install_dir: &Path, store_id: &str) -> Option<String> {
    let info_path = install_dir.join(format!("goggame-{store_id}.info"));
    let text = std::fs::read_to_string(&info_path).ok()?;
    let val: Value = serde_json::from_str(&text).ok()?;
    val.get("clientId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GogCloudLocation {
    pub name: String,
    pub location: String,
}

/// Parse GOG remote-config JSON for the target platform (`"Windows"`, `"OSX"`, `"Linux"`).
pub fn parse_gog_remote_config(val: &Value, platform_key: &str) -> Vec<GogCloudLocation> {
    let Some(content) = val.get("content") else {
        return Vec::new();
    };
    let section = content.get(platform_key).or_else(|| content.get("Windows"));
    let Some(locations) = section
        .and_then(|p| p.get("cloudStorage"))
        .and_then(|cs| cs.get("locations"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    locations
        .iter()
        .filter_map(|item| {
            let location = item.get("location")?.as_str()?.trim();
            if location.is_empty() {
                return None;
            }
            let name = item
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("__default");
            Some(GogCloudLocation {
                name: name.to_string(),
                location: location.to_string(),
            })
        })
        .collect()
}

/// Fetch (with 24h local cache) GOG remote-config cloud save locations.
pub fn discover_gog_save_target(
    gog_dir: &Path,
    install_dir: Option<&Path>,
    store_id: &str,
    gog_os: &str,
    env: &PathEnv,
) -> Option<ResolvedSaveTarget> {
    let client_id = install_dir.and_then(|d| read_gog_client_id(d, store_id))?;
    let cache_path = gog_dir.join(format!("cloud_config_{store_id}.json"));
    let fresh = std::fs::metadata(&cache_path)
        .and_then(|m| m.modified())
        .map(|t| {
            t.elapsed()
                .map(|e| e.as_secs() < GOG_REMOTE_CONFIG_TTL_SECS)
                .unwrap_or(false)
        })
        .unwrap_or(false);

    let json_val: Option<Value> = if fresh {
        std::fs::read_to_string(&cache_path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
    } else {
        let url = format!(
            "https://remote-config.gog.com/components/galaxy_client/clients/{client_id}?component_version=2.0.45"
        );
        match backends::http_get_json(&url, None) {
            Ok(v) => {
                let _ = std::fs::create_dir_all(gog_dir);
                let _ = std::fs::write(&cache_path, v.to_string());
                Some(v)
            }
            Err(_) => std::fs::read_to_string(&cache_path)
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok()),
        }
    };

    let platform_key = match gog_os {
        "osx" => "OSX",
        "linux" => "Linux",
        _ => "Windows",
    };
    let val = json_val?;
    let locations = parse_gog_remote_config(&val, platform_key);
    let first = locations.first()?;
    match expand_gog_save_path(&first.location, env) {
        Some(path) => Some(ResolvedSaveTarget {
            path,
            gog_dirname: Some(first.name.clone()),
            supported: true,
            note: None,
        }),
        None => Some(ResolvedSaveTarget {
            path: PathBuf::new(),
            gog_dirname: Some(first.name.clone()),
            supported: true,
            note: Some(format!(
                "Could not resolve GOG save path template \"{}\". Set a custom save folder.",
                first.location
            )),
        }),
    }
}

/// Parse the newest remote save timestamp (Unix seconds, UTC) from
/// `legendary list-saves <app_name>` output.
pub fn parse_legendary_list_saves(stdout: &str, app_name: &str) -> Option<i64> {
    let mut newest: Option<i64> = None;
    let mut in_app = app_name.is_empty();
    for raw_line in stdout.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if !app_name.is_empty() && (line.contains(app_name) || line.starts_with("App name:")) {
            in_app = line.contains(app_name);
        }
        if !in_app {
            continue;
        }
        if let Some(ts) = extract_iso_datetime_unix(line) {
            newest = Some(match newest {
                Some(prev) => prev.max(ts),
                None => ts,
            });
        }
    }
    newest
}

/// Extract a `YYYY-MM-DD HH:MM:SS` or `YYYY-MM-DDTHH:MM:SS` timestamp from a
/// line of text and convert it to UTC Unix seconds.
pub fn extract_iso_datetime_unix(line: &str) -> Option<i64> {
    let bytes = line.as_bytes();
    if bytes.len() < 19 {
        return None;
    }
    for i in 0..=bytes.len() - 19 {
        let slice = &line[i..i + 19];
        let b = slice.as_bytes();
        if b[4] == b'-'
            && b[7] == b'-'
            && (b[10] == b' ' || b[10] == b'T')
            && b[13] == b':'
            && b[16] == b':'
        {
            let year: i64 = slice[0..4].parse().ok()?;
            let month: i64 = slice[5..7].parse().ok()?;
            let day: i64 = slice[8..10].parse().ok()?;
            let hour: i64 = slice[11..13].parse().ok()?;
            let min: i64 = slice[14..16].parse().ok()?;
            let sec: i64 = slice[17..19].parse().ok()?;
            if (1970..=9999).contains(&year)
                && (1..=12).contains(&month)
                && (1..=31).contains(&day)
                && (0..=23).contains(&hour)
                && (0..=59).contains(&min)
                && (0..=60).contains(&sec)
            {
                let days = civil_days_since_epoch(year, month, day);
                return Some(days * 86_400 + hour * 3600 + min * 60 + sec);
            }
        }
    }
    None
}

/// Howard Hinnant's civil-from-days inverse: days since 1970-01-01.
fn civil_days_since_epoch(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GogSyncOutput {
    Conflict(String),
    UpToDate(Option<i64>),
    Synced {
        direction: SyncDirection,
        timestamp: Option<i64>,
    },
}

/// Interpret `gogdl save-sync` stdout and stderr.
pub fn parse_gogdl_sync_output(stdout: &str, stderr: &str) -> GogSyncOutput {
    let combined = format!("{stdout}\n{stderr}");
    let lower = combined.to_ascii_lowercase();
    if lower.contains("files in conflict") {
        return GogSyncOutput::Conflict(
            "GOG Cloud reported conflicting local and cloud saves.".to_string(),
        );
    }
    if lower.contains("refused to download") {
        return GogSyncOutput::Conflict(
            "Local saves are newer than GOG Cloud; choose whether to keep local saves or download from cloud."
                .to_string(),
        );
    }
    if lower.contains("refused to upload") {
        return GogSyncOutput::Conflict(
            "GOG Cloud has newer saves than local; choose whether to download cloud saves or upload local saves."
                .to_string(),
        );
    }

    let ts = stdout
        .lines()
        .rev()
        .find_map(|line| line.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
        .map(|v| v.round() as i64);

    if lower.contains("nothing to do") {
        return GogSyncOutput::UpToDate(ts);
    }
    if lower.contains("downloading files") || lower.contains("no files locally, downloading") {
        return GogSyncOutput::Synced {
            direction: SyncDirection::Download,
            timestamp: ts,
        };
    }
    if lower.contains("uploading files") || lower.contains("no files in cloud, uploading") {
        return GogSyncOutput::Synced {
            direction: SyncDirection::Upload,
            timestamp: ts,
        };
    }
    GogSyncOutput::UpToDate(ts)
}

// ---- Command builders -----------------------------------------------

/// Build the `legendary sync-saves` command for a specific direction.
pub fn build_epic_sync_command(
    connector: &BackendConnector,
    store_id: &str,
    save_path: &Path,
    mode: SyncCommandMode,
) -> BackendCommand {
    let path_str = save_path.display().to_string();
    let mut args = vec!["-y", "sync-saves", store_id, "--save-path", &path_str];
    match mode {
        SyncCommandMode::DownloadOnly => args.push("--skip-upload"),
        SyncCommandMode::UploadOnly => args.push("--skip-download"),
        SyncCommandMode::ForceDownload => args.push("--force-download"),
        SyncCommandMode::ForceUpload => args.push("--force-upload"),
        SyncCommandMode::Bidirectional => {}
    }
    connector.cmd(&args)
}

/// Build the `gogdl save-sync` command.
pub fn build_gog_sync_command(
    connector: &BackendConnector,
    store_id: &str,
    save_path: &Path,
    dirname: &str,
    last_ts: i64,
    gog_os: &str,
    mode: SyncCommandMode,
) -> BackendCommand {
    let path_str = save_path.display().to_string();
    let ts_str = last_ts.max(0).to_string();
    let mut args = vec![
        "save-sync",
        &path_str,
        store_id,
        "--ts",
        &ts_str,
        "--name",
        dirname,
        "--os",
        gog_os,
    ];
    match mode {
        SyncCommandMode::DownloadOnly => args.push("--skip-upload"),
        SyncCommandMode::UploadOnly => args.push("--skip-download"),
        SyncCommandMode::ForceDownload => args.push("--force-download"),
        SyncCommandMode::ForceUpload => args.push("--force-upload"),
        SyncCommandMode::Bidirectional => {}
    }
    connector.cmd(&args)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncCommandMode {
    DownloadOnly,
    UploadOnly,
    ForceDownload,
    ForceUpload,
    Bidirectional,
}

// ---- Orchestration --------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct CloudSaveInfo {
    pub game_id: String,
    pub store: String,
    pub supported: bool,
    pub steam_managed: bool,
    pub tool_ready: bool,
    pub signed_in: bool,
    pub enabled: bool,
    pub status: CloudSyncStatus,
    pub resolved_save_path: Option<String>,
    pub custom_save_path: Option<String>,
    pub gog_dirname: Option<String>,
    pub last_sync_unix: Option<i64>,
    pub last_direction: Option<SyncDirection>,
    pub last_error: Option<String>,
    pub pending_conflict: Option<CloudConflict>,
    pub backups: Vec<SaveBackupRecord>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum CloudSyncOutcome {
    Synced {
        direction: SyncDirection,
        backup_created: Option<String>,
        message: String,
    },
    UpToDate {
        message: String,
    },
    Skipped {
        message: String,
    },
    Conflict {
        conflict: CloudConflict,
    },
    Error {
        message: String,
    },
}

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Determine the GOG target OS (`"windows"`, `"osx"`, or `"linux"`) for a game.
pub fn gog_os_for_game(game: &Game) -> &'static str {
    if let Some(dir) = game.install_dir.as_deref() {
        if dir.join("gameinfo").exists() || dir.join("start.sh").exists() {
            return "linux";
        }
    }
    if cfg!(target_os = "macos") {
        "osx"
    } else {
        "windows"
    }
}

/// Build the PathEnv for a game, taking into account Wine/Proton prefix on Linux.
pub fn path_env_for_game(
    game: &Game,
    compat_dir: Option<&Path>,
    legendary_dir: Option<&Path>,
) -> PathEnv {
    let use_wine_prefix = cfg!(target_os = "linux")
        && match game.store {
            Store::Epic => true,
            Store::Gog => gog_os_for_game(game) != "linux",
            _ => false,
        };
    let wine_prefix = if use_wine_prefix { compat_dir } else { None };
    let epic_id = legendary_dir.and_then(|dir| {
        let text = std::fs::read_to_string(dir.join("user.json")).ok()?;
        let val: Value = serde_json::from_str(&text).ok()?;
        val.get("account_id")
            .and_then(Value::as_str)
            .map(str::to_string)
    });
    PathEnv::detect(game.install_dir.as_deref(), wine_prefix, epic_id)
}

/// Inspect cloud save status & metadata for a game without running any sync.
pub fn inspect_game(
    game: &Game,
    store: &CloudSaveStore,
    compat_dir: Option<&Path>,
) -> CloudSaveInfo {
    let entry = store.entry(&game.id);

    if game.store == Store::Steam {
        return CloudSaveInfo {
            game_id: game.id.clone(),
            store: game.store.id().to_string(),
            supported: true,
            steam_managed: true,
            tool_ready: true,
            signed_in: true,
            enabled: true,
            status: CloudSyncStatus::SteamManaged,
            resolved_save_path: None,
            custom_save_path: None,
            gog_dirname: None,
            last_sync_unix: None,
            last_direction: None,
            last_error: None,
            pending_conflict: None,
            backups: Vec::new(),
            note: Some("Managed automatically by Steam Cloud.".to_string()),
        };
    }

    if !matches!(game.store, Store::Epic | Store::Gog) {
        return CloudSaveInfo {
            game_id: game.id.clone(),
            store: game.store.id().to_string(),
            supported: false,
            steam_managed: false,
            tool_ready: false,
            signed_in: false,
            enabled: false,
            status: CloudSyncStatus::Unsupported,
            resolved_save_path: None,
            custom_save_path: None,
            gog_dirname: None,
            last_sync_unix: None,
            last_direction: None,
            last_error: None,
            pending_conflict: None,
            backups: Vec::new(),
            note: None,
        };
    }

    let connector = BackendConnector::for_store(game.store);
    let tool_ready = connector.as_ref().is_some_and(|c| c.tool_path().is_some());
    let signed_in = connector.as_ref().is_some_and(|c| c.account().signed_in);

    let resolved = resolve_target_for_game(game, &entry, connector.as_ref(), compat_dir);
    let supported =
        entry.custom_save_path.is_some() || resolved.as_ref().is_some_and(|r| r.supported);
    let resolved_path = resolved
        .as_ref()
        .filter(|r| !r.path.as_os_str().is_empty())
        .map(|r| r.path.display().to_string());
    let gog_dirname = entry
        .gog_dirname
        .clone()
        .or_else(|| resolved.as_ref().and_then(|r| r.gog_dirname.clone()));
    let note = resolved.as_ref().and_then(|r| r.note.clone());

    let status = if !entry.enabled {
        CloudSyncStatus::Disabled
    } else if entry.pending_conflict.is_some() {
        CloudSyncStatus::Conflict
    } else if !supported {
        CloudSyncStatus::Unsupported
    } else {
        entry.last_status
    };

    CloudSaveInfo {
        game_id: game.id.clone(),
        store: game.store.id().to_string(),
        supported,
        steam_managed: false,
        tool_ready,
        signed_in,
        enabled: entry.enabled,
        status,
        resolved_save_path: resolved_path,
        custom_save_path: entry.custom_save_path,
        gog_dirname,
        last_sync_unix: entry.last_sync_unix,
        last_direction: entry.last_direction,
        last_error: entry.last_error,
        pending_conflict: entry.pending_conflict,
        backups: entry.backups,
        note,
    }
}

fn resolve_target_for_game(
    game: &Game,
    entry: &CloudSaveEntry,
    connector: Option<&BackendConnector>,
    compat_dir: Option<&Path>,
) -> Option<ResolvedSaveTarget> {
    if let Some(custom) = entry
        .custom_save_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Some(ResolvedSaveTarget {
            path: normalize_separators(custom),
            gog_dirname: entry
                .gog_dirname
                .clone()
                .or_else(|| (game.store == Store::Gog).then(|| "__default".to_string())),
            supported: true,
            note: None,
        });
    }
    let store_id = game.store_id.as_deref()?;
    let connector = connector?;
    match game.store {
        Store::Epic => {
            let leg_dir = connector.legendary_dir();
            let env = path_env_for_game(game, compat_dir, Some(&leg_dir));
            discover_epic_save_target(&leg_dir, store_id, &env)
        }
        Store::Gog => {
            let gog_dir = connector.gog_dir();
            let gog_os = gog_os_for_game(game);
            let env = path_env_for_game(game, compat_dir, None);
            discover_gog_save_target(
                &gog_dir,
                game.install_dir.as_deref(),
                store_id,
                gog_os,
                &env,
            )
        }
        _ => None,
    }
}

/// Synchronize cloud saves for an Epic or GOG game.
/// Never silently overwrites on conflict; always backs up local saves before
/// downloading.
pub fn sync_game_cloud_saves(
    game: &Game,
    phase: SyncPhase,
    resolution: Option<ConflictResolution>,
    compat_dir: Option<&Path>,
) -> CloudSyncOutcome {
    if !matches!(game.store, Store::Epic | Store::Gog) {
        return CloudSyncOutcome::Skipped {
            message: "Cloud saves are only synced by OmniPlay for Epic and GOG games.".to_string(),
        };
    }

    let mut store = CloudSaveStore::load();
    let entry = store.entry(&game.id);

    if !entry.enabled {
        return CloudSyncOutcome::Skipped {
            message: "Cloud saves are disabled for this game.".to_string(),
        };
    }

    if resolution == Some(ConflictResolution::Skip) {
        return CloudSyncOutcome::Skipped {
            message: "Cloud save sync skipped.".to_string(),
        };
    }

    let Some(store_id) = game.store_id.as_deref() else {
        return record_error(
            &mut store,
            &game.id,
            format!("{} has no store identifier for cloud saves.", game.title),
        );
    };

    let Some(connector) = BackendConnector::for_store(game.store) else {
        return record_error(
            &mut store,
            &game.id,
            format!("No backend connector available for {}.", game.store.label()),
        );
    };

    if connector.tool_path().is_none() {
        return record_error(
            &mut store,
            &game.id,
            format!(
                "{} is not installed. Install it from Stores to sync cloud saves.",
                connector.tool
            ),
        );
    }

    if !connector.account().signed_in {
        return record_error(
            &mut store,
            &game.id,
            format!(
                "Sign in to {} in Stores to sync cloud saves.",
                game.store.label()
            ),
        );
    }

    let Some(target) = resolve_target_for_game(game, &entry, Some(&connector), compat_dir) else {
        return CloudSyncOutcome::Skipped {
            message: format!(
                "{} does not advertise a cloud save folder. You can set a custom save path in Game Details.",
                game.title
            ),
        };
    };

    if target.path.as_os_str().is_empty() {
        return record_error(
            &mut store,
            &game.id,
            target.note.unwrap_or_else(|| {
                "Could not resolve the local save folder. Set a custom save path in Game Details."
                    .to_string()
            }),
        );
    }

    match game.store {
        Store::Epic => sync_epic(
            game,
            store_id,
            &connector,
            &target.path,
            phase,
            resolution,
            &mut store,
        ),
        Store::Gog => {
            let dirname = entry
                .gog_dirname
                .clone()
                .or(target.gog_dirname)
                .unwrap_or_else(|| "__default".to_string());
            sync_gog(
                game,
                store_id,
                &connector,
                &target.path,
                &dirname,
                phase,
                resolution,
                &mut store,
            )
        }
        _ => CloudSyncOutcome::Skipped {
            message: "Unsupported store.".to_string(),
        },
    }
}

fn sync_epic(
    game: &Game,
    store_id: &str,
    connector: &BackendConnector,
    save_path: &Path,
    phase: SyncPhase,
    resolution: Option<ConflictResolution>,
    store: &mut CloudSaveStore,
) -> CloudSyncOutcome {
    let now = now_unix();
    let local = match scan_local_dir(save_path, now) {
        Ok(s) => s,
        Err(e) => {
            return record_error(
                store,
                &game.id,
                format!(
                    "Could not read local save folder {}: {e}",
                    save_path.display()
                ),
            );
        }
    };

    // Query remote saves via legendary list-saves.
    let (ok, list_out, list_err) = match connector.cmd(&["list-saves", store_id]).run_raw() {
        Ok(res) => res,
        Err(e) => {
            return record_error(
                store,
                &game.id,
                format!("Failed to query Epic cloud saves: {e}"),
            );
        }
    };
    if !ok {
        return record_error(
            store,
            &game.id,
            format!(
                "Epic cloud save check failed: {}",
                backends::last_error_line(&list_err)
            ),
        );
    }
    let remote_ts = parse_legendary_list_saves(&list_out, store_id);

    let prev = store.entry(&game.id);
    let (mode, direction, needs_backup) = match resolution {
        Some(ConflictResolution::KeepLocal) => {
            (SyncCommandMode::ForceUpload, SyncDirection::Upload, false)
        }
        Some(ConflictResolution::UseCloud) => (
            SyncCommandMode::ForceDownload,
            SyncDirection::Download,
            true,
        ),
        Some(ConflictResolution::Skip) => {
            return CloudSyncOutcome::Skipped {
                message: "Cloud save sync skipped.".to_string(),
            };
        }
        None => match assess_sync(
            phase,
            prev.last_local_snapshot.as_ref(),
            &local,
            remote_ts,
            prev.last_remote_unix,
            prev.last_sync_unix,
        ) {
            SyncDecision::UpToDate => {
                let e = store.entry_mut(&game.id);
                e.last_status = CloudSyncStatus::Synced;
                e.last_error = None;
                e.pending_conflict = None;
                e.last_sync_unix = Some(now);
                e.last_direction = Some(SyncDirection::UpToDate);
                let _ = store.save();
                return CloudSyncOutcome::UpToDate {
                    message: "Cloud saves are already up to date.".to_string(),
                };
            }
            SyncDecision::KeepLocalForLaunch => {
                return CloudSyncOutcome::Skipped {
                    message:
                        "Local saves are newer than the cloud; keeping local saves for launch."
                            .to_string(),
                };
            }
            SyncDecision::Conflict { reason } => {
                let conflict = CloudConflict {
                    detected_unix: now,
                    phase,
                    local_modified_unix: local.newest_modified_unix,
                    remote_modified_unix: remote_ts,
                    local_file_count: local.files.len(),
                    local_size_bytes: local.total_bytes,
                    save_path: save_path.display().to_string(),
                    reason,
                };
                let e = store.entry_mut(&game.id);
                e.last_status = CloudSyncStatus::Conflict;
                e.pending_conflict = Some(conflict.clone());
                e.last_error = None;
                let _ = store.save();
                return CloudSyncOutcome::Conflict { conflict };
            }
            SyncDecision::Download => {
                (SyncCommandMode::DownloadOnly, SyncDirection::Download, true)
            }
            SyncDecision::Upload => (SyncCommandMode::UploadOnly, SyncDirection::Upload, false),
        },
    };

    // Data safety: ALWAYS back up local saves before any download.
    let backup_record = if needs_backup {
        let reason = if resolution == Some(ConflictResolution::UseCloud) {
            "before_force_download"
        } else {
            "before_download"
        };
        match create_backup(
            &CloudSaveStore::backup_root(),
            &game.id,
            save_path,
            reason,
            now,
        ) {
            Ok(rec) => rec,
            Err(e) => {
                return record_error(
                    store,
                    &game.id,
                    format!(
                        "Aborted cloud save download because creating a local backup failed: {e}"
                    ),
                );
            }
        }
    } else {
        None
    };

    if let Err(e) = std::fs::create_dir_all(save_path) {
        return record_error(
            store,
            &game.id,
            format!("Could not prepare save folder {}: {e}", save_path.display()),
        );
    }

    let cmd = build_epic_sync_command(connector, store_id, save_path, mode);
    let (ok, _stdout, stderr) = match cmd.run_raw() {
        Ok(res) => res,
        Err(e) => {
            return record_error(
                store,
                &game.id,
                format!("Failed to run Legendary cloud save sync: {e}"),
            );
        }
    };
    if !ok {
        return record_error(
            store,
            &game.id,
            format!(
                "Epic cloud save sync failed: {}",
                backends::last_error_line(&stderr)
            ),
        );
    }

    let finished = now_unix();
    let updated_snap = scan_local_dir(save_path, finished).ok();
    let backup_id = backup_record.as_ref().map(|b| b.id.clone());

    let e = store.entry_mut(&game.id);
    if let Some(rec) = backup_record {
        e.backups.push(rec);
        prune_backups(&mut e.backups, MAX_BACKUPS_PER_GAME);
    }
    e.last_sync_unix = Some(finished);
    e.last_remote_unix = match direction {
        SyncDirection::Upload => Some(finished),
        SyncDirection::Download => remote_ts.or(Some(finished)),
        SyncDirection::UpToDate => remote_ts.or(e.last_remote_unix),
    };
    e.last_direction = Some(direction);
    e.last_status = CloudSyncStatus::Synced;
    e.last_error = None;
    e.pending_conflict = None;
    if let Some(snap) = updated_snap {
        e.last_local_snapshot = Some(snap);
    }
    let _ = store.save();

    let message = match direction {
        SyncDirection::Download => "Downloaded cloud saves from Epic Games.".to_string(),
        SyncDirection::Upload => "Uploaded local saves to Epic Games Cloud.".to_string(),
        SyncDirection::UpToDate => "Cloud saves are up to date.".to_string(),
    };
    CloudSyncOutcome::Synced {
        direction,
        backup_created: backup_id,
        message,
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_gog(
    game: &Game,
    store_id: &str,
    connector: &BackendConnector,
    save_path: &Path,
    dirname: &str,
    phase: SyncPhase,
    resolution: Option<ConflictResolution>,
    store: &mut CloudSaveStore,
) -> CloudSyncOutcome {
    let now = now_unix();
    let local = match scan_local_dir(save_path, now) {
        Ok(s) => s,
        Err(e) => {
            return record_error(
                store,
                &game.id,
                format!(
                    "Could not read local save folder {}: {e}",
                    save_path.display()
                ),
            );
        }
    };

    let prev = store.entry(&game.id);
    let last_ts = prev.last_sync_unix.unwrap_or(0);
    let gog_os = gog_os_for_game(game);

    let (mode, may_download) = match resolution {
        Some(ConflictResolution::KeepLocal) => (SyncCommandMode::ForceUpload, false),
        Some(ConflictResolution::UseCloud) => (SyncCommandMode::ForceDownload, true),
        Some(ConflictResolution::Skip) => {
            return CloudSyncOutcome::Skipped {
                message: "Cloud save sync skipped.".to_string(),
            };
        }
        None => match phase {
            SyncPhase::BeforeLaunch => (SyncCommandMode::DownloadOnly, true),
            SyncPhase::AfterExit => (SyncCommandMode::UploadOnly, false),
            SyncPhase::Manual => (SyncCommandMode::Bidirectional, true),
        },
    };

    // Data safety: ALWAYS back up local saves before any command that may download.
    let backup_record = if may_download && !local.is_empty() {
        let reason = if resolution == Some(ConflictResolution::UseCloud) {
            "before_force_download"
        } else {
            "before_download"
        };
        match create_backup(
            &CloudSaveStore::backup_root(),
            &game.id,
            save_path,
            reason,
            now,
        ) {
            Ok(rec) => rec,
            Err(e) => {
                return record_error(
                    store,
                    &game.id,
                    format!(
                        "Aborted GOG cloud save sync because creating a local backup failed: {e}"
                    ),
                );
            }
        }
    } else {
        None
    };

    if let Err(e) = std::fs::create_dir_all(save_path) {
        return record_error(
            store,
            &game.id,
            format!("Could not prepare save folder {}: {e}", save_path.display()),
        );
    }

    let cmd = build_gog_sync_command(
        connector, store_id, save_path, dirname, last_ts, gog_os, mode,
    );
    let (ok, stdout, stderr) = match cmd.run_raw() {
        Ok(res) => res,
        Err(e) => {
            return record_error(
                store,
                &game.id,
                format!("Failed to run gogdl cloud save sync: {e}"),
            );
        }
    };
    if !ok {
        return record_error(
            store,
            &game.id,
            format!(
                "GOG cloud save sync failed: {}",
                backends::last_error_line(&stderr)
            ),
        );
    }

    match parse_gogdl_sync_output(&stdout, &stderr) {
        GogSyncOutput::Conflict(reason) => {
            // Remove the unused speculative backup since gogdl did not overwrite anything.
            if let Some(rec) = &backup_record {
                let _ = std::fs::remove_dir_all(&rec.backup_dir);
            }
            let conflict = CloudConflict {
                detected_unix: now,
                phase,
                local_modified_unix: local.newest_modified_unix,
                remote_modified_unix: None,
                local_file_count: local.files.len(),
                local_size_bytes: local.total_bytes,
                save_path: save_path.display().to_string(),
                reason,
            };
            let e = store.entry_mut(&game.id);
            e.last_status = CloudSyncStatus::Conflict;
            e.pending_conflict = Some(conflict.clone());
            e.last_error = None;
            let _ = store.save();
            CloudSyncOutcome::Conflict { conflict }
        }
        GogSyncOutput::UpToDate(ts) => {
            // Nothing downloaded; remove redundant speculative backup.
            if let Some(rec) = &backup_record {
                let _ = std::fs::remove_dir_all(&rec.backup_dir);
            }
            let finished = ts.unwrap_or_else(now_unix);
            let e = store.entry_mut(&game.id);
            e.last_status = CloudSyncStatus::Synced;
            e.last_error = None;
            e.pending_conflict = None;
            e.last_sync_unix = Some(finished);
            e.last_direction = Some(SyncDirection::UpToDate);
            e.last_local_snapshot = Some(local);
            let _ = store.save();
            CloudSyncOutcome::UpToDate {
                message: "GOG cloud saves are already up to date.".to_string(),
            }
        }
        GogSyncOutput::Synced {
            direction,
            timestamp,
        } => {
            let finished = timestamp.unwrap_or_else(now_unix);
            let updated_snap = scan_local_dir(save_path, finished).ok();
            let kept_backup = if direction == SyncDirection::Download {
                backup_record
            } else {
                if let Some(rec) = &backup_record {
                    let _ = std::fs::remove_dir_all(&rec.backup_dir);
                }
                None
            };
            let backup_id = kept_backup.as_ref().map(|b| b.id.clone());

            let e = store.entry_mut(&game.id);
            if let Some(rec) = kept_backup {
                e.backups.push(rec);
                prune_backups(&mut e.backups, MAX_BACKUPS_PER_GAME);
            }
            e.last_sync_unix = Some(finished);
            e.last_remote_unix = Some(finished);
            e.last_direction = Some(direction);
            e.last_status = CloudSyncStatus::Synced;
            e.last_error = None;
            e.pending_conflict = None;
            if let Some(snap) = updated_snap {
                e.last_local_snapshot = Some(snap);
            }
            let _ = store.save();

            let message = match direction {
                SyncDirection::Download => "Downloaded cloud saves from GOG Cloud.".to_string(),
                SyncDirection::Upload => "Uploaded local saves to GOG Cloud.".to_string(),
                SyncDirection::UpToDate => "GOG cloud saves are up to date.".to_string(),
            };
            CloudSyncOutcome::Synced {
                direction,
                backup_created: backup_id,
                message,
            }
        }
    }
}

fn record_error(store: &mut CloudSaveStore, game_id: &str, message: String) -> CloudSyncOutcome {
    let e = store.entry_mut(game_id);
    e.last_status = CloudSyncStatus::Error;
    e.last_error = Some(message.clone());
    let _ = store.save();
    CloudSyncOutcome::Error { message }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snap(files: &[(&str, u64, i64)]) -> LocalDirSnapshot {
        let mut total = 0u64;
        let mut newest = None;
        let list = files
            .iter()
            .map(|(path, fp, mtime)| {
                total += 16;
                newest = Some(newest.map_or(*mtime, |prev: i64| prev.max(*mtime)));
                SaveFile {
                    relative_path: (*path).to_string(),
                    size_bytes: 16,
                    fingerprint: *fp,
                    modified_unix: *mtime,
                }
            })
            .collect();
        LocalDirSnapshot {
            taken_unix: 1000,
            total_bytes: total,
            newest_modified_unix: newest,
            files: list,
        }
    }

    #[test]
    fn assess_sync_first_sync_both_exist_is_conflict() {
        let local = snap(&[("slot1.sav", 42, 1000)]);
        let decision = assess_sync(
            SyncPhase::BeforeLaunch,
            None,
            &local,
            Some(1050),
            None,
            None,
        );
        assert!(matches!(decision, SyncDecision::Conflict { .. }));
    }

    #[test]
    fn assess_sync_first_sync_remote_only_downloads() {
        let local = LocalDirSnapshot::empty(1000);
        let decision = assess_sync(
            SyncPhase::BeforeLaunch,
            None,
            &local,
            Some(1050),
            None,
            None,
        );
        assert_eq!(decision, SyncDecision::Download);
    }

    #[test]
    fn assess_sync_first_sync_local_only_uploads_after_exit() {
        let local = snap(&[("slot1.sav", 42, 1000)]);
        assert_eq!(
            assess_sync(SyncPhase::BeforeLaunch, None, &local, None, None, None),
            SyncDecision::KeepLocalForLaunch
        );
        assert_eq!(
            assess_sync(SyncPhase::AfterExit, None, &local, None, None, None),
            SyncDecision::Upload
        );
        assert_eq!(
            assess_sync(SyncPhase::Manual, None, &local, None, None, None),
            SyncDecision::Upload
        );
    }

    #[test]
    fn assess_sync_both_changed_since_base_is_conflict() {
        let base = snap(&[("slot1.sav", 1, 1000)]);
        let local = snap(&[("slot1.sav", 2, 1100)]);
        let decision = assess_sync(
            SyncPhase::Manual,
            Some(&base),
            &local,
            Some(1200),
            Some(1000),
            Some(1000),
        );
        assert!(matches!(decision, SyncDecision::Conflict { .. }));
    }

    #[test]
    fn assess_sync_only_remote_changed_downloads() {
        let base = snap(&[("slot1.sav", 1, 1000)]);
        let local = snap(&[("slot1.sav", 1, 1000)]);
        let decision = assess_sync(
            SyncPhase::BeforeLaunch,
            Some(&base),
            &local,
            Some(1200),
            Some(1000),
            Some(1000),
        );
        assert_eq!(decision, SyncDecision::Download);
    }

    #[test]
    fn assess_sync_respects_timestamp_tolerance() {
        let base = snap(&[("slot1.sav", 1, 1000)]);
        let local = snap(&[("slot1.sav", 1, 1000)]);
        let decision = assess_sync(
            SyncPhase::Manual,
            Some(&base),
            &local,
            Some(1002),
            Some(1000),
            Some(1000),
        );
        assert_eq!(decision, SyncDecision::UpToDate);
    }

    #[test]
    fn backup_restore_and_prune_round_trip() {
        let tmp =
            std::env::temp_dir().join(format!("omniplay_cloud_saves_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let save_dir = tmp.join("saves");
        let backup_root = tmp.join("backups");
        std::fs::create_dir_all(save_dir.join("nested")).unwrap();
        std::fs::write(save_dir.join("slot1.sav"), b"original-save-data").unwrap();
        std::fs::write(save_dir.join("nested/profile.dat"), b"profile-v1").unwrap();

        // Create backup before download.
        let rec = create_backup(&backup_root, "epic:hob", &save_dir, "before_download", 2000)
            .unwrap()
            .expect("backup should be created");
        assert_eq!(rec.file_count, 2);
        assert_eq!(
            rec.total_bytes,
            (b"original-save-data".len() + b"profile-v1".len()) as u64
        );

        // Simulate cloud download overwriting local saves.
        std::fs::write(save_dir.join("slot1.sav"), b"cloud-save-data").unwrap();
        std::fs::write(save_dir.join("nested/profile.dat"), b"profile-cloud").unwrap();

        // Restore original backup; should also take a pre-restore safety backup.
        let safety = restore_backup(&backup_root, "epic:hob", &rec, &save_dir, 2100)
            .unwrap()
            .expect("pre-restore safety backup should be created");
        assert_eq!(safety.reason, "before_restore");
        assert_eq!(
            std::fs::read(save_dir.join("slot1.sav")).unwrap(),
            b"original-save-data"
        );
        assert_eq!(
            std::fs::read(save_dir.join("nested/profile.dat")).unwrap(),
            b"profile-v1"
        );

        // Verify pruning keeps oldest + newest and removes pruned dirs from disk.
        let mut records = Vec::new();
        for i in 0..5 {
            let b = create_backup(
                &backup_root,
                "epic:hob",
                &save_dir,
                &format!("run_{i}"),
                3000 + i * 10,
            )
            .unwrap()
            .unwrap();
            records.push(b);
        }
        let middle_dir = records[1].backup_dir.clone();
        prune_backups(&mut records, 3);
        assert_eq!(records.len(), 3);
        assert_eq!(records[0].created_unix, 3000);
        assert_eq!(records[1].created_unix, 3030);
        assert_eq!(records[2].created_unix, 3040);
        assert!(!Path::new(&middle_dir).exists());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn restore_backup_rejects_outside_path() {
        let tmp = std::env::temp_dir().join(format!(
            "omniplay_cloud_saves_escape_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&tmp);
        let backup_root = tmp.join("backups");
        let outside = tmp.join("outside");
        let target = tmp.join("target");
        std::fs::create_dir_all(&backup_root).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("a.sav"), b"x").unwrap();

        let fake = SaveBackupRecord {
            id: "fake".into(),
            created_unix: 1,
            reason: "manual".into(),
            backup_dir: outside.display().to_string(),
            source_dir: target.display().to_string(),
            file_count: 1,
            total_bytes: 1,
        };
        let err = restore_backup(&backup_root, "epic:x", &fake, &target, 10).unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn expand_epic_and_gog_paths() {
        let env = PathEnv {
            install_dir: Some(PathBuf::from("/games/Hob")),
            user_profile: PathBuf::from("/pfx/drive_c/users/steamuser"),
            documents: PathBuf::from("/pfx/drive_c/users/steamuser/Documents"),
            saved_games: PathBuf::from("/pfx/drive_c/users/steamuser/Saved Games"),
            appdata_local: PathBuf::from("/pfx/drive_c/users/steamuser/AppData/Local"),
            appdata_roaming: PathBuf::from("/pfx/drive_c/users/steamuser/AppData/Roaming"),
            appdata_locallow: PathBuf::from("/pfx/drive_c/users/steamuser/AppData/LocalLow"),
            epic_id: Some("epic-uid-123".into()),
        };

        let epic = expand_epic_save_path("{AppData}/Runic Games/Hob/{EpicID}", &env).unwrap();
        assert!(epic.to_string_lossy().contains("Runic Games"));
        assert!(epic.to_string_lossy().contains("epic-uid-123"));
        assert!(expand_epic_save_path("{UnknownVar}/saves", &env).is_none());

        let gog = expand_gog_save_path("<?SAVED_GAMES?>/CD Projekt Red/Witcher 3", &env).unwrap();
        assert!(gog.to_string_lossy().contains("Saved Games"));
        assert!(gog.to_string_lossy().contains("Witcher 3"));
        assert!(expand_gog_save_path("<?UNKNOWN?>/saves", &env).is_none());
    }

    #[test]
    fn parse_legendary_and_gogdl_outputs() {
        let leg = r#"
[cli] INFO: Got 1 remote save game(s)
- App name: Sugar | Game: Hob | Date: 2026-12-30 14:20:05 | Size: 12.3 KiB
"#;
        let ts = parse_legendary_list_saves(leg, "Sugar").unwrap();
        assert!(ts > 1_700_000_000);

        assert!(matches!(
            parse_gogdl_sync_output(
                "",
                "WARNING: Files in conflict force downloading or uploading"
            ),
            GogSyncOutput::Conflict(_)
        ));
        assert!(matches!(
            parse_gogdl_sync_output("1767104405.25\n", "INFO: Downloading files\nINFO: Done"),
            GogSyncOutput::Synced {
                direction: SyncDirection::Download,
                timestamp: Some(1767104405)
            }
        ));
        assert!(matches!(
            parse_gogdl_sync_output("1767104405.0\n", "INFO: Nothing to do"),
            GogSyncOutput::UpToDate(Some(1767104405))
        ));
    }

    #[test]
    fn parse_gog_remote_config_locations() {
        let json: Value = serde_json::json!({
            "content": {
                "Windows": {
                    "cloudStorage": {
                        "locations": [
                            { "name": "__default", "location": "<?SAVED_GAMES?>/Cyberpunk 2077" }
                        ]
                    }
                }
            }
        });
        let locs = parse_gog_remote_config(&json, "Windows");
        assert_eq!(locs.len(), 1);
        assert_eq!(locs[0].name, "__default");
        assert_eq!(locs[0].location, "<?SAVED_GAMES?>/Cyberpunk 2077");
    }

    #[test]
    fn build_commands_include_safety_flags() {
        let epic = BackendConnector::epic();
        let cmd = build_epic_sync_command(
            &epic,
            "Sugar",
            Path::new("/tmp/hob-saves"),
            SyncCommandMode::DownloadOnly,
        );
        assert!(cmd.args.contains(&"sync-saves".to_string()));
        assert!(cmd.args.contains(&"--skip-upload".to_string()));
        assert!(cmd.args.contains(&"--save-path".to_string()));

        let gog = BackendConnector::gog();
        let gcmd = build_gog_sync_command(
            &gog,
            "1207658924",
            Path::new("/tmp/gog-saves"),
            "__default",
            1700000000,
            "windows",
            SyncCommandMode::ForceDownload,
        );
        assert!(gcmd.args.contains(&"save-sync".to_string()));
        assert!(gcmd.args.contains(&"--force-download".to_string()));
        assert!(gcmd.args.contains(&"--ts".to_string()));
        assert!(gcmd.args.contains(&"1700000000".to_string()));
    }
}
