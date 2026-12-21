//! Steam connector: local scan of installed games.
//!
//! Reads `libraryfolders.vdf` to find every Steam library, then each
//! `steamapps/appmanifest_*.acf` for the installed titles. No account
//! login is needed for the local scan; launching hands off to Steam via
//! its `steam://rungameid/<appid>` URI so Steam keeps handling Proton,
//! cloud saves and updates for its own games. Owned-but-not-installed
//! games need the Steam Web API with a user key (roadmap).

use crate::connector::{Connector, ConnectorError, ConnectorResult};
use crate::model::{Game, LaunchKind, Store};
use crate::vdf;
use std::path::{Path, PathBuf};

pub struct SteamConnector {
    /// Steam root directories to inspect (usually one).
    pub roots: Vec<PathBuf>,
}

impl SteamConnector {
    pub fn new(roots: Vec<PathBuf>) -> Self {
        SteamConnector { roots }
    }

    /// Well-known Steam locations per platform, filtered to those that
    /// exist. Handhelds (Steam Deck, ROG Xbox Ally X under Linux or
    /// Windows) use the same layouts.
    pub fn detect_roots() -> Vec<PathBuf> {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Some(home) = home_dir() {
            // Linux, native and Flatpak installs.
            candidates.push(home.join(".steam/steam"));
            candidates.push(home.join(".local/share/Steam"));
            candidates.push(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
            // macOS.
            candidates.push(home.join("Library/Application Support/Steam"));
        }
        // Windows default install locations.
        candidates.push(PathBuf::from(r"C:\Program Files (x86)\Steam"));
        candidates.push(PathBuf::from(r"C:\Program Files\Steam"));
        candidates.retain(|p| p.is_dir());
        // ~/.steam/steam is usually a symlink to ~/.local/share/Steam:
        // canonicalize so the same library is never scanned twice.
        let mut seen = Vec::new();
        candidates.retain(|p| {
            let real = std::fs::canonicalize(p).unwrap_or_else(|_| p.clone());
            if seen.contains(&real) {
                false
            } else {
                seen.push(real);
                true
            }
        });
        candidates
    }

    /// Every library folder declared by a Steam root, including itself.
    pub fn library_folders(root: &Path) -> Vec<PathBuf> {
        let mut folders = vec![root.to_path_buf()];
        let vdf_path = root.join("steamapps/libraryfolders.vdf");
        if let Ok(text) = std::fs::read_to_string(&vdf_path) {
            if let Some(doc) = vdf::parse(&text) {
                if let Some(libraries) = doc.get("libraryfolders").and_then(|v| v.as_map()) {
                    for entry in libraries.values() {
                        if let Some(path) = entry.get("path").and_then(|v| v.as_str()) {
                            let path = PathBuf::from(path);
                            if !folders.contains(&path) {
                                folders.push(path);
                            }
                        }
                    }
                }
            }
        }
        folders
    }

    fn scan_library(library: &Path) -> Vec<Game> {
        let steamapps = library.join("steamapps");
        let mut games = Vec::new();
        let entries = match std::fs::read_dir(&steamapps) {
            Ok(entries) => entries,
            Err(_) => return games,
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !name.starts_with("appmanifest_") || !name.ends_with(".acf") {
                continue;
            }
            let text = match std::fs::read_to_string(entry.path()) {
                Ok(text) => text,
                Err(_) => continue,
            };
            if let Some(game) = parse_appmanifest(&text, &steamapps) {
                games.push(game);
            }
        }
        games
    }
}

/// Parse one `appmanifest_*.acf` document into a library entry.
pub fn parse_appmanifest(text: &str, steamapps: &Path) -> Option<Game> {
    let doc = vdf::parse(text)?;
    let app = doc.get("AppState")?;
    let appid = app.get("appid")?.as_str()?.to_string();
    let name = app.get("name")?.as_str()?.to_string();
    // Proton builds, runtimes and redistributables appear as apps too;
    // keep them out of the game library.
    let lower = name.to_lowercase();
    if lower.starts_with("proton")
        || lower.starts_with("steam linux runtime")
        || lower.starts_with("steamworks common")
    {
        return None;
    }
    let mut game = Game::new(Store::Steam, &appid, &name);
    game.installed = true;
    if let Some(dir) = app.get("installdir").and_then(|v| v.as_str()) {
        game.install_dir = Some(steamapps.join("common").join(dir));
    }
    game.launch = LaunchKind::StoreUri {
        uri: format!("steam://rungameid/{appid}"),
    };
    // Steam serves cover art from a predictable CDN path.
    apply_art(&mut game, &appid);
    Some(game)
}

/// Steam serves every app's art from predictable CDN paths.
pub fn apply_art(game: &mut Game, appid: &str) {
    let base = format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}");
    game.cover = Some(format!("{base}/library_600x900.jpg"));
    game.banner = Some(format!("{base}/header.jpg"));
    game.hero = Some(format!("{base}/library_hero.jpg"));
}

/// SteamID64 of the account most recently signed in to the local
/// Steam client (`config/loginusers.vdf`), so the owned-games lookup
/// only needs the user's Web API key.
pub fn detect_steam_id(roots: &[PathBuf]) -> Option<String> {
    for root in roots {
        let Ok(text) = std::fs::read_to_string(root.join("config/loginusers.vdf")) else {
            continue;
        };
        if let Some(id) = parse_login_users(&text) {
            return Some(id);
        }
    }
    None
}

pub fn parse_login_users(text: &str) -> Option<String> {
    let doc = vdf::parse(text)?;
    let users = doc.get("users")?.as_map()?;
    let mut first = None;
    for (id, user) in users {
        if first.is_none() {
            first = Some(id.clone());
        }
        let recent = user
            .get("MostRecent")
            .or_else(|| user.get("mostrecent"))
            .and_then(|v| v.as_str());
        if recent == Some("1") {
            return Some(id.clone());
        }
    }
    first
}

impl Connector for SteamConnector {
    fn store(&self) -> Store {
        Store::Steam
    }

    fn scan(&self) -> ConnectorResult<Vec<Game>> {
        if self.roots.is_empty() {
            return Err(ConnectorError::NotFound(
                "no Steam installation detected".to_string(),
            ));
        }
        let mut games = Vec::new();
        for root in &self.roots {
            for library in Self::library_folders(root) {
                games.extend(Self::scan_library(&library));
            }
        }
        games.sort_by_key(|a| a.title.to_lowercase());
        games.dedup_by(|a, b| a.id == b.id);
        Ok(games)
    }
}

/// Small home-dir helper so the core needs no extra dependency.
pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appmanifest_becomes_a_game() {
        let text = r#""AppState" { "appid" "570" "name" "Dota 2" "installdir" "dota 2 beta" }"#;
        let game = parse_appmanifest(text, Path::new("/lib/steamapps")).unwrap();
        assert_eq!(game.id, "steam:570");
        assert!(game.installed);
        assert_eq!(
            game.install_dir,
            Some(PathBuf::from("/lib/steamapps/common/dota 2 beta"))
        );
    }

    #[test]
    fn login_users_pick_most_recent() {
        let text = r#""users"
{
    "76561190000000001" { "AccountName" "a" "MostRecent" "0" }
    "76561190000000002" { "AccountName" "b" "MostRecent" "1" }
}"#;
        assert_eq!(
            parse_login_users(text).as_deref(),
            Some("76561190000000002")
        );
    }

    #[test]
    fn proton_apps_are_not_games() {
        let text = r#""AppState" { "appid" "1493710" "name" "Proton Experimental" "installdir" "Proton - Experimental" }"#;
        assert!(parse_appmanifest(text, Path::new("/lib/steamapps")).is_none());
    }

    #[test]
    fn scans_a_fake_steam_library() {
        let base = std::env::temp_dir().join(format!("omniplay-test-{}", std::process::id()));
        let steamapps = base.join("steamapps");
        std::fs::create_dir_all(&steamapps).unwrap();
        std::fs::write(
            steamapps.join("libraryfolders.vdf"),
            format!(
                r#""libraryfolders" {{ "0" {{ "path" "{}" }} }}"#,
                // VDF escapes backslashes, like real Windows Steam files.
                base.display().to_string().replace('\\', "\\\\")
            ),
        )
        .unwrap();
        std::fs::write(
            steamapps.join("appmanifest_570.acf"),
            r#""AppState" { "appid" "570" "name" "Dota 2" "installdir" "dota 2 beta" }"#,
        )
        .unwrap();
        let connector = SteamConnector::new(vec![base.clone()]);
        let games = connector.scan().unwrap();
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].title, "Dota 2");
        std::fs::remove_dir_all(&base).ok();
    }
}
