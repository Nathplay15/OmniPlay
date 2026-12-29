//! Store connection status for the Stores screen: every store the
//! user can add, its honest state on this machine, account status,
//! how many games the last scan found, and what the primary button
//! should do.

use crate::backends::BackendConnector;
use crate::config::AppConfig;
use crate::detect::DetectConnector;
use crate::model::{Integration, Library, Store};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct StoreStatus {
    /// Stable id used by the UI ("steam", "epic", ...).
    pub id: String,
    pub label: String,
    /// "full" or "detect-only".
    pub integration: String,
    /// "connected" | "ready" | "backend-missing" | "not-detected" | "detect-only" | "manual"
    pub state: String,
    /// Plain-language explanation shown under the store name.
    pub detail: String,
    /// Games found for this store in the last scan.
    pub games: usize,
    /// Whether an account / API key is currently signed in.
    pub signed_in: bool,
    /// Display name of the signed-in account, when known.
    pub username: Option<String>,
    /// Whether the store's engine binary is already installed.
    pub engine_installed: bool,
    /// Backend tool name when one is required (legendary/gogdl/nile).
    pub backend_tool: Option<String>,
    /// Upstream URL of the backend tool.
    pub backend_url: Option<String>,
    /// Primary action: "connect" | "disconnect" | "rescan" | "add-manual" | "none"
    pub action: String,
    /// Whether the store accepts an optional API key in-app (Steam, itch.io).
    pub supports_api_key: bool,
    /// Whether an API key is already saved for this store.
    pub has_api_key: bool,
    /// Scan error for this store, when the last scan reported a real problem
    /// (suppressed when the store is simply not signed in yet).
    pub error: Option<String>,
}

pub const ALL_STORES: [Store; 11] = [
    Store::Steam,
    Store::Epic,
    Store::Gog,
    Store::Amazon,
    Store::Itch,
    Store::Ea,
    Store::Ubisoft,
    Store::Xbox,
    Store::BattleNet,
    Store::Manual,
    Store::Emulation,
];

/// Status of every store, given the last scan's library and errors.
pub fn store_statuses(library: &Library, errors: &[(Store, String)]) -> Vec<StoreStatus> {
    let cfg = AppConfig::load();
    ALL_STORES
        .iter()
        .map(|&store| status_for(store, library, errors, &cfg))
        .collect()
}

fn status_for(
    store: Store,
    library: &Library,
    errors: &[(Store, String)],
    cfg: &AppConfig,
) -> StoreStatus {
    let games = library.games.iter().filter(|g| g.store == store).count();
    let raw_error = errors
        .iter()
        .find(|(s, _)| *s == store)
        .map(|(_, e)| e.clone());
    let mut status = StoreStatus {
        id: store.id().to_string(),
        label: store.label().to_string(),
        integration: match store.integration() {
            Integration::Full => "full".to_string(),
            Integration::DetectOnly => "detect-only".to_string(),
        },
        state: "ready".to_string(),
        detail: String::new(),
        games,
        signed_in: false,
        username: None,
        engine_installed: true,
        backend_tool: None,
        backend_url: None,
        action: "rescan".to_string(),
        supports_api_key: false,
        has_api_key: false,
        error: raw_error.clone(),
    };
    match store {
        Store::Steam => {
            status.supports_api_key = true;
            status.has_api_key = cfg.steam_api_key().is_some();
            let detected = !crate::steam::SteamConnector::detect_roots().is_empty();
            if detected {
                status.state = "connected".to_string();
                status.signed_in = true;
                status.detail = if status.has_api_key {
                    "Local Steam library + full owned library synced via your Steam Web API key."
                        .to_string()
                } else {
                    "Installed Steam games are detected automatically. Add a Steam Web API key to also see games you own but haven't installed."
                        .to_string()
                };
            } else if status.has_api_key {
                status.state = "connected".to_string();
                status.signed_in = true;
                status.detail =
                    "Owned Steam library synced via your Steam Web API key.".to_string();
            } else {
                status.state = "not-detected".to_string();
                status.error = None;
                status.detail =
                    "No Steam installation found yet. Install Steam or add a Steam Web API key to see your library."
                        .to_string();
            }
        }
        Store::Epic | Store::Gog | Store::Amazon => {
            let backend = BackendConnector::for_store(store).unwrap();
            let has_tool = backend.tool_path().is_some();
            let account = backend.account();
            status.backend_tool = Some(backend.tool.to_string());
            status.backend_url = Some(backend.upstream.to_string());
            status.engine_installed = has_tool;
            status.signed_in = account.signed_in;
            status.username = account.username;

            if account.signed_in && has_tool {
                status.state = "connected".to_string();
                status.action = "disconnect".to_string();
                status.detail = match &status.username {
                    Some(name) => format!(
                        "Connected as {name}. Games install and launch right inside OmniPlay."
                    ),
                    None => {
                        "Connected. Games install and launch right inside OmniPlay.".to_string()
                    }
                };
            } else if !has_tool {
                status.state = "backend-missing".to_string();
                status.action = "connect".to_string();
                // Not being installed yet is normal, not an error.
                status.error = None;
                status.detail = format!(
                    "One click to connect: OmniPlay automatically installs the {} engine and opens the {} sign-in window.",
                    backend.tool,
                    store.label()
                );
            } else {
                status.state = "ready".to_string();
                status.action = "connect".to_string();
                // Simply not signed in yet is not an error.
                if raw_error
                    .as_deref()
                    .is_some_and(|e| e.contains("not signed in"))
                {
                    status.error = None;
                }
                status.detail = format!(
                    "Sign in to {} directly inside OmniPlay to sync, install and launch your games.",
                    store.label()
                );
            }
        }
        Store::Itch => {
            status.supports_api_key = true;
            status.has_api_key = cfg.itch_api_key().is_some();
            let app_found = !crate::itch::ItchConnector::detect_app_dirs().is_empty();
            if app_found || status.has_api_key {
                status.state = "connected".to_string();
                status.signed_in = status.has_api_key;
                status.detail = if status.has_api_key {
                    "Installed itch.io games and your owned library are synced.".to_string()
                } else {
                    "Installed itch.io games are detected automatically. Add an itch.io API key to also list owned games."
                        .to_string()
                };
            } else {
                status.state = "not-detected".to_string();
                status.error = None;
                status.detail =
                    "Install the itch.io app or paste your itch.io API key to sync your games."
                        .to_string();
            }
        }
        Store::Xbox if !crate::platform::store_supported(store, std::env::consts::OS) => {
            status.label = "Microsoft Store / Xbox".to_string();
            status.state = "unsupported".to_string();
            status.action = "none".to_string();
            status.engine_installed = false;
            status.error = None;
            status.detail = crate::platform::MICROSOFT_STORE_WINDOWS_ONLY.to_string();
        }
        Store::Ea | Store::Ubisoft | Store::Xbox | Store::BattleNet => {
            let detect = DetectConnector::defaults(store);
            let client_found = detect.client.as_ref().is_some_and(|c| c.exists());
            status.state = "detect-only".to_string();
            status.error = None;
            status.detail = if client_found {
                "Client detected. Installed games appear here and launch through the official app."
                    .to_string()
            } else {
                "Installed games are detected automatically once the official client is present."
                    .to_string()
            };
        }
        Store::Emulation => {
            let folders = cfg.rom_folders.len();
            status.state = if status.games > 0 {
                "connected".to_string()
            } else {
                "not-detected".to_string()
            };
            status.error = None;
            status.detail = if folders == 0 {
                "Add a ROM folder in Console Hub > Emulators to list your own ROMs. OmniPlay never downloads ROMs or BIOS files.".to_string()
            } else {
                format!(
                    "{} ROM(s) from {} ROM folder(s), launched with installed emulators.",
                    status.games, folders
                )
            };
        }
        Store::Manual => {
            status.state = "manual".to_string();
            status.action = "add-manual".to_string();
            status.error = None;
            status.detail =
                "Add any executable yourself: DRM-free games, emulators, recompiled titles."
                    .to_string();
        }
    }
    status
}

/// Install command for a not-yet-installed backend game.
pub fn backend_install_command(
    store: Store,
    store_id: &str,
) -> Option<crate::backends::BackendCommand> {
    let backend = BackendConnector::for_store(store)?;
    backend.tool_path()?;
    let root = AppConfig::load().install_root();
    Some(backend.install_command(store_id, &root))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Game;

    #[test]
    fn every_store_is_listed_with_honest_state() {
        let mut library = Library::default();
        library.merge([Game::new(Store::Steam, "570", "Dota 2")]);
        let statuses = store_statuses(&library, &[(Store::Steam, "boom".to_string())]);
        assert_eq!(statuses.len(), 11);
        let ids: Vec<&str> = statuses.iter().map(|s| s.id.as_str()).collect();
        for expected in [
            "steam",
            "epic",
            "gog",
            "amazon",
            "itch",
            "ea",
            "ubisoft",
            "xbox",
            "battlenet",
            "manual",
            "emulation",
        ] {
            assert!(ids.contains(&expected), "missing store {expected}");
        }
        let steam = statuses.iter().find(|s| s.id == "steam").unwrap();
        assert_eq!(steam.games, 1);
        assert!(steam.supports_api_key);
        let epic = statuses.iter().find(|s| s.id == "epic").unwrap();
        assert_eq!(epic.backend_tool.as_deref(), Some("legendary"));
        let manual = statuses.iter().find(|s| s.id == "manual").unwrap();
        assert_eq!(manual.action, "add-manual");
        for status in &statuses {
            assert!(!status.detail.is_empty(), "{} has no detail", status.id);
            assert!(!status.state.is_empty());
        }
    }
}
