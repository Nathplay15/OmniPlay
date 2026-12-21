//! itch.io connector: local app scan + owned library via API.
//!
//! Two honest sources, merged:
//!
//! 1. **Local scan** of the official itch.io desktop app. Installed
//!    games ("caves" in butler terminology) are read from the app's
//!    SQLite database (`db/butler.db` inside the itch user-data
//!    directory), joined with install locations and cached game
//!    metadata. The launch executable comes from butler's own
//!    `verdict` scan when present. As a fallback (and to catch
//!    installs the database lost track of), install locations are
//!    also scanned for `.itch/receipt.json.gz` receipts, the same
//!    on-disk record butler itself uses to rebuild its database.
//!    No account or key is needed for the local scan.
//! 2. **Owned library** through the documented itch.io server-side
//!    API (`GET https://api.itch.io/profile/owned-keys`), only when
//!    the user provides their own API key (bring your own key, from
//!    their itch.io account settings; OmniPlay ships no key and never
//!    stores one in the repository). Owned-but-not-installed games
//!    appear in the library; installing/updating them still happens
//!    in the official app for now (butlerd integration is roadmap).
//!
//! Launching runs the game's executable directly. A Windows-only
//! build installed on Linux is handed to the Proton/umu profile,
//! like a manual entry. HTML/Love2D/JAR payloads have no native
//! executable to run, so they are listed without one instead of
//! pretending they launch.

use crate::connector::{Connector, ConnectorError, ConnectorResult};
use crate::model::{Game, LaunchKind, Store};
use crate::steam::home_dir;
use serde_json::Value;
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Environment variable carrying the user's own itch.io API key.
/// The settings UI will offer the same field later; the key is only
/// ever read from the user's machine, never from the repository.
pub const API_KEY_ENV: &str = "OMNIPLAY_ITCH_API_KEY";

pub struct ItchConnector {
    /// itch.io app user-data directories to inspect (usually one).
    pub app_dirs: Vec<PathBuf>,
    /// The user's own itch.io API key, when they provided one.
    pub api_key: Option<String>,
}

impl ItchConnector {
    pub fn new(app_dirs: Vec<PathBuf>, api_key: Option<String>) -> Self {
        ItchConnector { app_dirs, api_key }
    }

    /// Detected app directories plus the API key from the environment.
    pub fn detected() -> Self {
        let api_key = std::env::var(API_KEY_ENV)
            .ok()
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty());
        ItchConnector::new(Self::detect_app_dirs(), api_key)
    }

    /// Well-known itch.io app user-data locations per platform,
    /// filtered to those that exist.
    pub fn detect_app_dirs() -> Vec<PathBuf> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Some(home) = home_dir() {
            // Linux: XDG config, plus the Flatpak sandbox layout.
            if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
                candidates.push(PathBuf::from(xdg).join("itch"));
            }
            candidates.push(home.join(".config/itch"));
            candidates.push(home.join(".var/app/io.itch.itch/config/itch"));
            // macOS.
            candidates.push(home.join("Library/Application Support/itch"));
            // Windows (%APPDATA%\itch).
            candidates.push(home.join("AppData/Roaming/itch"));
        }
        candidates.retain(|p| p.is_dir());
        candidates.dedup();
        candidates
    }

    /// Local scan only: database first, receipts as a safety net.
    pub fn scan_local(&self) -> Vec<Game> {
        let mut by_id: HashMap<String, Game> = HashMap::new();
        for app_dir in &self.app_dirs {
            let mut locations = vec![app_dir.join("apps")];
            // Receipts first so database rows (richer: playtime,
            // verdict executables, custom folders) win the merge.
            for game in scan_receipts(&locations) {
                by_id.insert(game.id.clone(), game);
            }
            if let Ok((games, db_locations)) = scan_database(app_dir) {
                for location in db_locations {
                    if !locations.contains(&location) {
                        locations.push(location);
                    }
                }
                for game in scan_receipts(&locations) {
                    by_id.entry(game.id.clone()).or_insert(game);
                }
                for game in games {
                    by_id.insert(game.id.clone(), game);
                }
            }
        }
        let mut games: Vec<Game> = by_id.into_values().collect();
        games.sort_by_key(|a| a.title.to_lowercase());
        games
    }
}

impl Connector for ItchConnector {
    fn store(&self) -> Store {
        Store::Itch
    }

    fn scan(&self) -> ConnectorResult<Vec<Game>> {
        let mut games = self.scan_local();
        let mut api_error: Option<String> = None;
        if let Some(key) = &self.api_key {
            match fetch_owned_library(key) {
                Ok(owned) => {
                    // Local installs win; owned adds the rest.
                    let known: std::collections::HashSet<String> =
                        games.iter().map(|g| g.id.clone()).collect();
                    games.extend(owned.into_iter().filter(|g| !known.contains(&g.id)));
                    games.sort_by_key(|a| a.title.to_lowercase());
                }
                Err(e) => api_error = Some(e.to_string()),
            }
        }
        if games.is_empty() {
            if let Some(e) = api_error {
                return Err(ConnectorError::Parse(format!(
                    "itch.io owned-library request failed: {e}"
                )));
            }
            if self.app_dirs.is_empty() && self.api_key.is_none() {
                return Err(ConnectorError::NotFound(
                    "no itch.io app detected and no API key provided".to_string(),
                ));
            }
        }
        Ok(games)
    }
}

/// Read `db/butler.db` (read-only) and return installed games plus
/// every install location it knows about. Column sets vary between
/// butler versions, so the query is built from the actual schema
/// instead of assuming one.
fn scan_database(app_dir: &Path) -> Result<(Vec<Game>, Vec<PathBuf>), ConnectorError> {
    let db_path = app_dir.join("db/butler.db");
    if !db_path.is_file() {
        return Err(ConnectorError::NotFound(
            "itch.io app database not found".to_string(),
        ));
    }
    let conn =
        rusqlite::Connection::open_with_flags(&db_path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|e| ConnectorError::Parse(format!("cannot open itch.io database: {e}")))?;

    let locations = read_install_locations(&conn, app_dir);
    let location_paths: HashMap<String, PathBuf> = locations.iter().cloned().collect();

    let cave_cols = table_columns(&conn, "caves");
    if cave_cols.is_empty() {
        return Ok((Vec::new(), locations.into_iter().map(|(_, p)| p).collect()));
    }
    let game_cols = table_columns(&conn, "games");
    // Optional columns become NULL when this butler version lacks them.
    let pick = |cols: &[String], alias: &str, name: &str| -> String {
        if cols.iter().any(|c| c == name) {
            format!("{alias}.{name}")
        } else {
            "NULL".to_string()
        }
    };
    let join_games = if game_cols.is_empty() {
        String::new()
    } else {
        " LEFT JOIN games g ON g.id = c.game_id".to_string()
    };
    let sql = format!(
        "SELECT c.game_id, {seconds}, {verdict}, {folder}, {custom}, {loc_id}, \
         {title}, {cover}, {short} FROM caves c{join_games}",
        seconds = pick(&cave_cols, "c", "seconds_run"),
        verdict = pick(&cave_cols, "c", "verdict"),
        folder = pick(&cave_cols, "c", "install_folder_name"),
        custom = pick(&cave_cols, "c", "custom_install_folder"),
        loc_id = pick(&cave_cols, "c", "install_location_id"),
        title = pick(&game_cols, "g", "title"),
        cover = pick(&game_cols, "g", "cover_url"),
        short = pick(&game_cols, "g", "short_text"),
    );
    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| ConnectorError::Parse(format!("itch.io database query failed: {e}")))?;
    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, Option<i64>>(0)?,
                row.get::<_, Option<i64>>(1)?,
                row.get::<_, Option<String>>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, Option<String>>(6)?,
                row.get::<_, Option<String>>(7)?,
                row.get::<_, Option<String>>(8)?,
            ))
        })
        .map_err(|e| ConnectorError::Parse(format!("itch.io database query failed: {e}")))?;

    let mut games = Vec::new();
    for row in rows.flatten() {
        let (game_id, seconds, verdict, folder, custom, loc_id, title, cover, short) = row;
        let Some(game_id) = game_id else { continue };
        let install_dir = match custom.filter(|c| !c.is_empty()) {
            Some(custom) => Some(PathBuf::from(custom)),
            None => {
                let base = loc_id
                    .as_deref()
                    .and_then(|id| location_paths.get(id).cloned())
                    .unwrap_or_else(|| app_dir.join("apps"));
                folder.filter(|f| !f.is_empty()).map(|f| base.join(f))
            }
        };
        let title = title
            .filter(|t| !t.is_empty())
            .or_else(|| {
                install_dir
                    .as_ref()
                    .and_then(|d| d.file_name())
                    .map(|n| n.to_string_lossy().to_string())
            })
            .unwrap_or_else(|| format!("itch.io game {game_id}"));
        let mut game = Game::new(Store::Itch, &game_id.to_string(), &title);
        game.cover = cover.filter(|c| !c.is_empty());
        game.description = short.filter(|s| !s.is_empty());
        game.playtime_minutes = seconds.filter(|s| *s > 0).map(|s| (s / 60) as u64);
        if let Some(dir) = install_dir {
            game.installed = dir.is_dir();
            if game.installed {
                game.executable = verdict
                    .as_deref()
                    .and_then(|v| pick_verdict_executable(v, &dir))
                    .or_else(|| guess_executable(&dir));
                game.launch = launch_kind_for(game.executable.as_deref());
            }
            game.install_dir = Some(dir);
        }
        games.push(game);
    }
    Ok((games, locations.into_iter().map(|(_, p)| p).collect()))
}

fn table_columns(conn: &rusqlite::Connection, table: &str) -> Vec<String> {
    let Ok(mut stmt) = conn.prepare(&format!("PRAGMA table_info({table})")) else {
        return Vec::new();
    };
    let Ok(rows) = stmt.query_map([], |row| row.get::<_, String>(1)) else {
        return Vec::new();
    };
    rows.flatten().collect()
}

/// Install locations from the database: `(id, path)`. The built-in
/// `appdata` location may have no stored path; it is `apps/` inside
/// the user-data directory by definition.
fn read_install_locations(conn: &rusqlite::Connection, app_dir: &Path) -> Vec<(String, PathBuf)> {
    let cols = table_columns(conn, "install_locations");
    if cols.is_empty() || !cols.iter().any(|c| c == "id") {
        return Vec::new();
    }
    let path_expr = if cols.iter().any(|c| c == "path") {
        "path"
    } else {
        "NULL"
    };
    let Ok(mut stmt) = conn.prepare(&format!("SELECT id, {path_expr} FROM install_locations"))
    else {
        return Vec::new();
    };
    let Ok(rows) = stmt.query_map([], |row| {
        Ok((
            row.get::<_, Option<String>>(0)?,
            row.get::<_, Option<String>>(1)?,
        ))
    }) else {
        return Vec::new();
    };
    rows.flatten()
        .filter_map(|(id, path)| {
            let id = id?;
            let path = match path.filter(|p| !p.is_empty()) {
                Some(p) => PathBuf::from(p),
                None if id == "appdata" => app_dir.join("apps"),
                None => return None,
            };
            Some((id, path))
        })
        .collect()
}

/// Pick the launch executable from butler's verdict JSON: the first
/// candidate matching this platform, else a Windows candidate (which
/// Linux then runs through Proton/umu). HTML/Love2D/JAR candidates
/// are not native executables and are skipped.
pub fn pick_verdict_executable(verdict_json: &str, install_dir: &Path) -> Option<PathBuf> {
    let verdict: Value = serde_json::from_str(verdict_json).ok()?;
    let candidates = verdict.get("candidates")?.as_array()?;
    let wanted: &[&str] = if cfg!(target_os = "windows") {
        &["windows", "pe"]
    } else if cfg!(target_os = "macos") {
        &["macos", "app-macos", "osx", "darwin"]
    } else {
        &["linux"]
    };
    let mut windows_fallback: Option<PathBuf> = None;
    for candidate in candidates {
        let Some(rel) = candidate.get("path").and_then(Value::as_str) else {
            continue;
        };
        let flavor = candidate
            .get("flavor")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_lowercase();
        let path = install_dir.join(rel);
        if wanted.iter().any(|w| flavor.contains(w)) {
            return Some(path);
        }
        if (flavor.contains("windows") || flavor == "pe") && windows_fallback.is_none() {
            windows_fallback = Some(path);
        }
    }
    windows_fallback
}

/// Last-resort executable guess inside an install folder, used when
/// there is no verdict (receipt-only installs). Only unambiguous
/// top-level candidates count.
fn guess_executable(install_dir: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(install_dir).ok()?;
    let mut found: Vec<PathBuf> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.starts_with('.') {
            continue;
        }
        let is_candidate = if cfg!(target_os = "windows") {
            name.ends_with(".exe")
        } else if cfg!(target_os = "macos") {
            name.ends_with(".app") || is_executable_file(&path)
        } else {
            is_executable_file(&path) || name.ends_with(".exe")
        };
        if is_candidate {
            found.push(path);
        }
    }
    // Prefer a native candidate over a Windows one on Linux.
    found.sort_by_key(|p| {
        p.extension()
            .map(|e| e.to_string_lossy().to_lowercase() == "exe")
            .unwrap_or(false)
    });
    found.into_iter().next()
}

#[cfg(unix)]
fn is_executable_file(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    path.is_file()
        && std::fs::metadata(path)
            .map(|m| m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable_file(path: &Path) -> bool {
    path.is_file()
}

/// A Windows executable on Linux goes through Proton/umu, like a
/// manual entry; everything else runs natively.
fn launch_kind_for(executable: Option<&Path>) -> LaunchKind {
    let is_exe = executable
        .and_then(|p| p.extension())
        .map(|e| e.to_string_lossy().eq_ignore_ascii_case("exe"))
        .unwrap_or(false);
    if is_exe && cfg!(target_os = "linux") {
        LaunchKind::Umu { proton: None }
    } else {
        LaunchKind::Native
    }
}

/// Scan install locations for `.itch/receipt.json.gz` (or the older
/// uncompressed `receipt.json`) records.
pub fn scan_receipts(locations: &[PathBuf]) -> Vec<Game> {
    let mut games = Vec::new();
    for location in locations {
        let Ok(entries) = std::fs::read_dir(location) else {
            continue;
        };
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() || entry.file_name() == "downloads" {
                continue;
            }
            if let Some(game) = read_receipt(&dir) {
                games.push(game);
            }
        }
    }
    games
}

fn read_receipt(install_dir: &Path) -> Option<Game> {
    let gz_path = install_dir.join(".itch/receipt.json.gz");
    let plain_path = install_dir.join(".itch/receipt.json");
    let text = if gz_path.is_file() {
        let file = std::fs::File::open(&gz_path).ok()?;
        let mut decoder = flate2::read::GzDecoder::new(file);
        let mut text = String::new();
        decoder.read_to_string(&mut text).ok()?;
        text
    } else if plain_path.is_file() {
        std::fs::read_to_string(&plain_path).ok()?
    } else {
        return None;
    };
    parse_receipt(&text, install_dir)
}

/// Parse one receipt document. Receipts carry the full game object
/// the API returned at install time.
pub fn parse_receipt(text: &str, install_dir: &Path) -> Option<Game> {
    let receipt: Value = serde_json::from_str(text).ok()?;
    let game_obj = receipt.get("game")?;
    let game_id = game_obj.get("id")?.as_i64()?;
    let title = game_obj
        .get("title")
        .and_then(Value::as_str)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .or_else(|| {
            install_dir
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
        })?;
    let mut game = game_from_api_object(game_obj, game_id, &title);
    game.installed = true;
    game.install_dir = Some(install_dir.to_path_buf());
    game.executable = guess_executable(install_dir);
    game.launch = launch_kind_for(game.executable.as_deref());
    Some(game)
}

fn game_from_api_object(obj: &Value, game_id: i64, title: &str) -> Game {
    let mut game = Game::new(Store::Itch, &game_id.to_string(), title);
    game.cover = obj
        .get("cover_url")
        .and_then(Value::as_str)
        .filter(|c| !c.is_empty())
        .map(str::to_string);
    game.description = obj
        .get("short_text")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    game
}

/// Parse one `profile/owned-keys` response page into owned games.
/// A user can own several keys for one game; duplicates collapse.
pub fn parse_owned_keys(text: &str) -> ConnectorResult<Vec<Game>> {
    let doc: Value = serde_json::from_str(text)
        .map_err(|e| ConnectorError::Parse(format!("itch.io API response is not JSON: {e}")))?;
    if let Some(errors) = doc.get("errors").and_then(Value::as_array) {
        let messages: Vec<String> = errors
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        return Err(ConnectorError::Parse(format!(
            "itch.io API error: {}",
            messages.join(", ")
        )));
    }
    let mut games = Vec::new();
    let mut seen = std::collections::HashSet::new();
    if let Some(keys) = doc.get("owned_keys").and_then(Value::as_array) {
        for key in keys {
            let Some(game_obj) = key.get("game") else {
                continue;
            };
            let Some(game_id) = game_obj
                .get("id")
                .and_then(Value::as_i64)
                .or_else(|| key.get("game_id").and_then(Value::as_i64))
            else {
                continue;
            };
            if !seen.insert(game_id) {
                continue;
            }
            let title = game_obj
                .get("title")
                .and_then(Value::as_str)
                .filter(|t| !t.is_empty())
                .unwrap_or("itch.io game");
            games.push(game_from_api_object(game_obj, game_id, title));
        }
    }
    Ok(games)
}

/// Fetch the full owned library, paging until an empty page (the API
/// warns a short page does not mean the end). The key travels only
/// in the Authorization header to api.itch.io.
pub fn fetch_owned_library(api_key: &str) -> ConnectorResult<Vec<Game>> {
    let mut all: Vec<Game> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for page in 1..=1000 {
        let url = format!("https://api.itch.io/profile/owned-keys?page={page}&per_page=500");
        let mut response = ureq::get(&url)
            .header("Authorization", &format!("Bearer {api_key}"))
            .header("User-Agent", "OmniPlay")
            .call()
            .map_err(|e| ConnectorError::Parse(format!("itch.io API request failed: {e}")))?;
        let text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| ConnectorError::Parse(format!("itch.io API read failed: {e}")))?;
        let games = parse_owned_keys(&text)?;
        if games.is_empty() {
            break;
        }
        for game in games {
            if seen.insert(game.id.clone()) {
                all.push(game);
            }
        }
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "omniplay-itch-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Build a fake itch app directory: butler.db with one cave in a
    /// custom location, plus a receipt-only install in `apps/`.
    fn fake_app_dir() -> PathBuf {
        let base = temp_dir("app");
        let app_dir = base.join("itch");
        let custom_loc = base.join("Games");
        let cave_dir = custom_loc.join("pikuniku");
        std::fs::create_dir_all(&cave_dir).unwrap();
        std::fs::write(cave_dir.join("Pikuniku.exe"), b"MZ").unwrap();

        let receipt_dir = app_dir.join("apps/x-moon");
        std::fs::create_dir_all(receipt_dir.join(".itch")).unwrap();
        let receipt = serde_json::json!({
            "game": {"id": 3, "title": "X-Moon",
                     "cover_url": "https://img.itch.zone/x-moon.png",
                     "short_text": "A tiny moon game"},
            "upload": {"id": 42}
        });
        let mut encoder = flate2::write::GzEncoder::new(
            std::fs::File::create(receipt_dir.join(".itch/receipt.json.gz")).unwrap(),
            flate2::Compression::default(),
        );
        encoder.write_all(receipt.to_string().as_bytes()).unwrap();
        encoder.finish().unwrap();

        std::fs::create_dir_all(app_dir.join("db")).unwrap();
        let conn = rusqlite::Connection::open(app_dir.join("db/butler.db")).unwrap();
        conn.execute_batch(
            "CREATE TABLE install_locations (id TEXT, path TEXT);
             CREATE TABLE games (id INTEGER, title TEXT, cover_url TEXT, short_text TEXT);
             CREATE TABLE caves (id TEXT, game_id INTEGER, seconds_run INTEGER,
                                 verdict TEXT, install_location_id TEXT,
                                 install_folder_name TEXT, custom_install_folder TEXT);",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO install_locations VALUES ('appdata', NULL), ('loc1', ?1)",
            [custom_loc.to_string_lossy().to_string()],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO games VALUES (341190, 'Pikuniku', 'https://img.itch.zone/piku.jpg', 'Whimsical adventure')",
            [],
        )
        .unwrap();
        let verdict = serde_json::json!({
            "candidates": [
                {"path": "index.html", "flavor": "html"},
                {"path": "Pikuniku.exe", "flavor": "windows"}
            ]
        });
        conn.execute(
            "INSERT INTO caves VALUES ('cave1', 341190, 3660, ?1, 'loc1', 'pikuniku', NULL)",
            [verdict.to_string()],
        )
        .unwrap();
        app_dir
    }

    #[test]
    fn scans_database_and_receipts() {
        let app_dir = fake_app_dir();
        let connector = ItchConnector::new(vec![app_dir.clone()], None);
        let games = connector.scan().unwrap();
        assert_eq!(games.len(), 2);

        let piku = games.iter().find(|g| g.title == "Pikuniku").unwrap();
        assert_eq!(piku.id, "itch:341190");
        assert!(piku.installed);
        assert_eq!(piku.playtime_minutes, Some(61));
        assert_eq!(
            piku.cover.as_deref(),
            Some("https://img.itch.zone/piku.jpg")
        );
        assert!(piku.executable.as_ref().unwrap().ends_with("Pikuniku.exe"));
        #[cfg(target_os = "linux")]
        assert_eq!(piku.launch, LaunchKind::Umu { proton: None });

        let moon = games.iter().find(|g| g.title == "X-Moon").unwrap();
        assert_eq!(moon.id, "itch:3");
        assert!(moon.installed);
        assert_eq!(moon.description.as_deref(), Some("A tiny moon game"));
        std::fs::remove_dir_all(app_dir.parent().unwrap()).ok();
    }

    #[test]
    fn missing_app_and_key_is_not_found() {
        let connector = ItchConnector::new(vec![], None);
        assert!(matches!(connector.scan(), Err(ConnectorError::NotFound(_))));
    }

    #[test]
    fn verdict_prefers_native_candidate() {
        let verdict = r#"{"candidates":[
            {"path":"game.exe","flavor":"windows"},
            {"path":"game","flavor":"linux"},
            {"path":"Game.app","flavor":"app-macos"}
        ]}"#;
        let picked = pick_verdict_executable(verdict, Path::new("/games/x")).unwrap();
        #[cfg(target_os = "linux")]
        assert!(picked.ends_with("game"));
        #[cfg(target_os = "windows")]
        assert!(picked.ends_with("game.exe"));
        #[cfg(target_os = "macos")]
        assert!(picked.ends_with("Game.app"));
    }

    #[test]
    fn owned_keys_parse_and_dedupe() {
        // Shape from the official API documentation sample.
        let text = r#"{"page":1,"per_page":50,"owned_keys":[
            {"id":35859665,"game_id":341190,"game":{"id":341190,
             "title":"Pikuniku","cover_url":"https://img.itch.zone/p.jpg",
             "short_text":"Whimsical","classification":"game"}},
            {"id":35859666,"game_id":341190,"game":{"id":341190,
             "title":"Pikuniku"}}
        ]}"#;
        let games = parse_owned_keys(text).unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].id, "itch:341190");
        assert!(!games[0].installed);
        assert_eq!(games[0].description.as_deref(), Some("Whimsical"));
    }

    #[test]
    fn owned_keys_api_error_is_reported() {
        let err = parse_owned_keys(r#"{"errors":["invalid api key"]}"#).unwrap_err();
        assert!(err.to_string().contains("invalid api key"));
    }
}
