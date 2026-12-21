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
        candidates.dedup();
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
    game.cover = Some(format!(
        "https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}/library_600x900.jpg"
    ));
    Some(game)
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
