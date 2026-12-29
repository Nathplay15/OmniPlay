//! Unified library model shared by every connector and front end.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// A game store or source OmniPlay can aggregate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Store {
    Steam,
    Epic,
    Gog,
    Amazon,
    Itch,
    Ea,
    Ubisoft,
    Xbox,
    BattleNet,
    /// A game or application added by hand by the user: DRM-free titles,
    /// recompiled games, emulators, tools, anything executable.
    Manual,
    /// A ROM from the user's own ROM folders, launched with an installed emulator.
    Emulation,
}

impl Store {
    /// Stable short id used by the UI and file names.
    pub fn id(self) -> &'static str {
        match self {
            Store::Steam => "steam",
            Store::Epic => "epic",
            Store::Gog => "gog",
            Store::Amazon => "amazon",
            Store::Itch => "itch",
            Store::Ea => "ea",
            Store::Ubisoft => "ubisoft",
            Store::Xbox => "xbox",
            Store::BattleNet => "battlenet",
            Store::Manual => "manual",
            Store::Emulation => "emulation",
        }
    }

    pub fn from_id(id: &str) -> Option<Store> {
        crate::stores::ALL_STORES
            .iter()
            .copied()
            .find(|s| s.id() == id)
    }

    pub fn label(self) -> &'static str {
        match self {
            Store::Steam => "Steam",
            Store::Epic => "Epic Games",
            Store::Gog => "GOG",
            Store::Amazon => "Amazon Prime Gaming",
            Store::Itch => "itch.io",
            Store::Ea => "EA app",
            Store::Ubisoft => "Ubisoft Connect",
            Store::Xbox => "Xbox",
            Store::BattleNet => "Battle.net",
            Store::Manual => "Manual",
            Store::Emulation => "Emulation",
        }
    }

    /// How deep the integration with this store can honestly go.
    ///
    /// `Full` connectors talk to the store (library, install, update).
    /// `DetectOnly` stores expose no usable public API, so OmniPlay can
    /// only detect locally installed games and hand off to the official
    /// client. This is documented in docs/services.md.
    pub fn integration(self) -> Integration {
        match self {
            Store::Steam
            | Store::Epic
            | Store::Gog
            | Store::Amazon
            | Store::Itch
            | Store::Manual
            | Store::Emulation => Integration::Full,
            Store::Ea | Store::Ubisoft | Store::Xbox | Store::BattleNet => Integration::DetectOnly,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Integration {
    Full,
    DetectOnly,
}

/// How a game is started on the current platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "kind")]
pub enum LaunchKind {
    /// Run the executable directly (native game, or Windows/macOS).
    Native,
    /// Hand off to a store client URI, e.g. `steam://rungameid/<id>`.
    StoreUri { uri: String },
    /// Run a backend tool command, e.g. `legendary launch <app>`.
    Command { program: String, args: Vec<String> },
    /// Run a Windows executable through a Proton build on Linux.
    /// `proton` is the name of a detected build (see proton.rs);
    /// `None` means "use the default Proton".
    Proton { proton: Option<String> },
    /// Run a Windows executable through umu-launcher on Linux, which
    /// applies the Steam Runtime and per-game fixes outside Steam.
    Umu { proton: Option<String> },
    /// Run a Windows executable through Wine (Linux or macOS).
    Wine { prefix: Option<PathBuf> },
    /// Run through a macOS compatibility layer (CrossOver bottle,
    /// Game Porting Toolkit / Sikarugir wrapper). See docs/macos.md.
    MacCompat { wrapper: Option<PathBuf> },
}

/// One entry of the unified library.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Game {
    /// Stable id, unique across stores: `<store>:<store-id>`.
    pub id: String,
    pub title: String,
    pub store: Store,
    /// Id inside the originating store, when it has one.
    pub store_id: Option<String>,
    pub installed: bool,
    pub install_dir: Option<PathBuf>,
    pub executable: Option<PathBuf>,
    pub launch: LaunchKind,
    /// Cover art: local file or https URL, when known.
    pub cover: Option<String>,
    pub description: Option<String>,
    pub genres: Vec<String>,
    /// Free-form user categories, Playnite-style.
    pub categories: Vec<String>,
    pub favorite: bool,
    /// Total play time in minutes, when the store reports it.
    pub playtime_minutes: Option<u64>,
    /// Wide capsule art (≈16:9), used for library tiles.
    #[serde(default)]
    pub banner: Option<String>,
    /// Large background art for the hero / detail page.
    #[serde(default)]
    pub hero: Option<String>,
    #[serde(default)]
    pub developer: Option<String>,
    /// Short honest note shown on the game page, e.g. "Requires the
    /// EA app" for third-party-managed Epic titles.
    #[serde(default)]
    pub note: Option<String>,
    /// Installed size in bytes, when the engine reports it.
    #[serde(default)]
    pub install_size: Option<u64>,
    /// Unix time of the last launch from OmniPlay.
    #[serde(default)]
    pub last_played: Option<u64>,
}

impl Game {
    pub fn new(store: Store, store_id: &str, title: &str) -> Self {
        let prefix = store.id();
        Game {
            id: format!("{prefix}:{store_id}"),
            title: title.to_string(),
            store,
            store_id: Some(store_id.to_string()),
            installed: false,
            install_dir: None,
            executable: None,
            launch: LaunchKind::Native,
            cover: None,
            description: None,
            genres: Vec::new(),
            categories: Vec::new(),
            favorite: false,
            playtime_minutes: None,
            banner: None,
            hero: None,
            developer: None,
            note: None,
            install_size: None,
            last_played: None,
        }
    }
}

/// The merged library presented by the Big Screen interface.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Library {
    pub games: Vec<Game>,
}

impl Library {
    /// Merge connector results, de-duplicating by id. Later entries win
    /// for the same id so a fresh scan can refresh stale data.
    pub fn merge(&mut self, games: impl IntoIterator<Item = Game>) {
        for game in games {
            if let Some(existing) = self.games.iter_mut().find(|g| g.id == game.id) {
                *existing = game;
            } else {
                self.games.push(game);
            }
        }
        self.games.sort_by_key(|a| a.title.to_lowercase());
    }

    pub fn installed(&self) -> impl Iterator<Item = &Game> {
        self.games.iter().filter(|g| g.installed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_dedupes_and_sorts() {
        let mut lib = Library::default();
        lib.merge([
            Game::new(Store::Steam, "570", "Dota 2"),
            Game::new(Store::Gog, "1", "Alpha"),
        ]);
        let mut updated = Game::new(Store::Steam, "570", "Dota 2");
        updated.installed = true;
        lib.merge([updated]);
        assert_eq!(lib.games.len(), 2);
        assert_eq!(lib.games[0].title, "Alpha");
        assert!(lib.games[1].installed);
    }

    #[test]
    fn detect_only_stores_are_honest() {
        assert_eq!(Store::Ea.integration(), Integration::DetectOnly);
        assert_eq!(Store::Steam.integration(), Integration::Full);
    }
}
