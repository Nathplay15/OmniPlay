//! Detect-only stores: EA app, Ubisoft Connect, Xbox, Battle.net.
//!
//! None of these expose a usable public library API, so OmniPlay does
//! the honest thing (the same approach as Playnite): detect games
//! already installed on this machine and launch them through, or
//! alongside, the official client. No account scraping, no pretending.

use crate::connector::{Connector, ConnectorResult};
use crate::model::{Game, LaunchKind, Store};
use std::path::PathBuf;

/// One detect-only store and where its games usually live.
pub struct DetectConnector {
    pub store: Store,
    /// Directories whose immediate subfolders are installed games.
    pub game_dirs: Vec<PathBuf>,
    /// Official client executable, when known, for hand-off launches.
    pub client: Option<PathBuf>,
}

impl DetectConnector {
    /// Default scan locations per store and platform. Users can add
    /// more folders in settings; these are just the common defaults.
    pub fn defaults(store: Store) -> Self {
        Self::defaults_for(store, std::env::consts::OS)
    }

    /// Default locations for an explicit operating system.
    pub fn defaults_for(store: Store, os: &str) -> Self {
        if !crate::platform::store_supported(store, os) {
            return DetectConnector {
                store,
                game_dirs: Vec::new(),
                client: None,
            };
        }
        let (dirs, client): (Vec<&str>, Option<&str>) = match store {
            Store::Ea => (
                vec![
                    r"C:\Program Files\EA Games",
                    r"C:\Program Files (x86)\Origin Games",
                ],
                Some(r"C:\Program Files\Electronic Arts\EA Desktop\EA Desktop\EALauncher.exe"),
            ),
            Store::Ubisoft => (
                vec![r"C:\Program Files (x86)\Ubisoft\Ubisoft Game Launcher\games"],
                Some(r"C:\Program Files (x86)\Ubisoft\Ubisoft Game Launcher\UbisoftConnect.exe"),
            ),
            Store::Xbox => (
                // Xbox app / Game Pass installs land here on Windows.
                vec![r"C:\XboxGames", r"D:\XboxGames"],
                None,
            ),
            Store::BattleNet => (
                vec![r"C:\Program Files (x86)\Battle.net\Games"],
                Some(r"C:\Program Files (x86)\Battle.net\Battle.net.exe"),
            ),
            _ => (vec![], None),
        };
        DetectConnector {
            store,
            game_dirs: dirs.into_iter().map(PathBuf::from).collect(),
            client: client.map(PathBuf::from),
        }
    }
}

impl DetectConnector {
    /// Scan the store on an explicit operating system. Unsupported
    /// stores return immediately without touching the filesystem.
    pub fn scan_for(&self, os: &str) -> ConnectorResult<Vec<Game>> {
        if !crate::platform::store_supported(self.store, os) {
            return Ok(Vec::new());
        }
        let mut games = Vec::new();
        for dir in &self.game_dirs {
            let entries = match std::fs::read_dir(dir) {
                Ok(entries) => entries,
                Err(_) => continue,
            };
            for entry in entries.flatten() {
                if !entry.path().is_dir() {
                    continue;
                }
                let title = entry.file_name().to_string_lossy().to_string();
                let mut game = Game::new(self.store, &title, &title);
                game.installed = true;
                game.install_dir = Some(entry.path());
                // Launch hands off to the official client when we know
                // it; otherwise the user picks the executable once and
                // it becomes a manual-style native launch.
                game.launch = match &self.client {
                    Some(client) if client.exists() => LaunchKind::Native,
                    _ => LaunchKind::Native,
                };
                game.executable = self.client.clone().filter(|c| c.exists());
                games.push(game);
            }
        }
        games.sort_by_key(|a| a.title.to_lowercase());
        Ok(games)
    }
}

impl Connector for DetectConnector {
    fn store(&self) -> Store {
        self.store
    }

    fn scan(&self) -> ConnectorResult<Vec<Game>> {
        self.scan_for(std::env::consts::OS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_installed_game_folders() {
        let base = std::env::temp_dir().join(format!("omniplay-detect-{}", std::process::id()));
        std::fs::create_dir_all(base.join("Some Game")).unwrap();
        std::fs::create_dir_all(base.join("Other Game")).unwrap();
        let connector = DetectConnector {
            store: Store::Ubisoft,
            game_dirs: vec![base.clone()],
            client: None,
        };
        let games = connector.scan().unwrap();
        assert_eq!(games.len(), 2);
        assert!(games
            .iter()
            .all(|g| g.installed && g.store == Store::Ubisoft));
        std::fs::remove_dir_all(&base).ok();
    }
}
