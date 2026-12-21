//! Store connection status for the Stores screen: every store the
//! user can add, its honest state on this machine (detected,
//! backend tool missing, detect-only, manual), how many games the
//! last scan found, and what the Connect button should do.

use crate::backends::BackendConnector;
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
    /// "ready" | "backend-missing" | "not-detected" | "detect-only" | "manual"
    pub state: String,
    /// Plain-language explanation shown under the store name.
    pub detail: String,
    /// Games found for this store in the last scan.
    pub games: usize,
    /// Backend tool name when one is required (legendary/gogdl/nile).
    pub backend_tool: Option<String>,
    /// Where to get the backend tool, when missing.
    pub backend_url: Option<String>,
    /// What Connect does: "rescan" | "backend-login" | "install-backend" | "add-manual" | "none"
    pub action: String,
    /// Scan error for this store, when the last scan reported one.
    pub error: Option<String>,
}

fn store_id(store: Store) -> &'static str {
    match store {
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
    }
}

pub const ALL_STORES: [Store; 10] = [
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
];

/// Status of every store, given the last scan's library and errors.
pub fn store_statuses(library: &Library, errors: &[(Store, String)]) -> Vec<StoreStatus> {
    ALL_STORES
        .iter()
        .map(|&store| status_for(store, library, errors))
        .collect()
}

fn status_for(store: Store, library: &Library, errors: &[(Store, String)]) -> StoreStatus {
    let games = library.games.iter().filter(|g| g.store == store).count();
    let error = errors
        .iter()
        .find(|(s, _)| *s == store)
        .map(|(_, e)| e.clone());
    let mut status = StoreStatus {
        id: store_id(store).to_string(),
        label: store.label().to_string(),
        integration: match store.integration() {
            Integration::Full => "full".to_string(),
            Integration::DetectOnly => "detect-only".to_string(),
        },
        state: "ready".to_string(),
        detail: String::new(),
        games,
        backend_tool: None,
        backend_url: None,
        action: "rescan".to_string(),
        error,
    };
    match store {
        Store::Steam => {
            if crate::steam::SteamConnector::detect_roots().is_empty() {
                status.state = "not-detected".to_string();
                status.detail =
                    "No Steam installation found in the usual places. Install Steam, sign in there, then rescan."
                        .to_string();
            } else {
                status.detail =
                    "Installed Steam games are detected locally; Play hands off to Steam."
                        .to_string();
            }
        }
        Store::Epic | Store::Gog | Store::Amazon => {
            let backend = match store {
                Store::Epic => BackendConnector::epic(),
                Store::Gog => BackendConnector::gog(),
                _ => BackendConnector::amazon(),
            };
            status.backend_tool = Some(backend.tool.to_string());
            status.backend_url = Some(backend.upstream.to_string());
            if backend.tool_path().is_none() {
                status.state = "backend-missing".to_string();
                status.action = "install-backend".to_string();
                status.detail = format!(
                    "One click: OmniPlay downloads the free {} engine (the same backend Heroic uses, from {}) into its own folder, verifies it, then opens sign-in. Nothing to install by hand.",
                    backend.tool, backend.upstream
                );
            } else {
                status.action = "backend-login".to_string();
                status.detail = format!(
                    "{} is installed. Connect opens its sign-in; your library then appears here.",
                    backend.tool
                );
            }
        }
        Store::Itch => {
            if crate::itch::ItchConnector::detect_app_dirs().is_empty() {
                status.state = "not-detected".to_string();
                status.detail =
                    "itch.io app not detected. Install it and sign in there; installed games then appear here."
                        .to_string();
            } else {
                status.detail =
                    "Installed itch.io games are read from the official app.".to_string();
            }
        }
        Store::Ea | Store::Ubisoft | Store::Xbox | Store::BattleNet => {
            let detect = DetectConnector::defaults(store);
            let client_found = detect.client.as_ref().is_some_and(|c| c.exists());
            status.state = "detect-only".to_string();
            status.detail = if client_found {
                "Official client detected. No public library API exists, so OmniPlay lists games already installed and hands off to the client."
                    .to_string()
            } else {
                "No public library API exists for this store. OmniPlay lists games already installed on this machine; install the official client and games first, then rescan."
                    .to_string()
            };
        }
        Store::Manual => {
            status.state = "manual".to_string();
            status.action = "add-manual".to_string();
            status.detail =
                "Add any executable yourself: DRM-free games, emulators, recompiled titles."
                    .to_string();
        }
    }
    status
}

/// Backend login command for a store id, when Connect should run one.
pub fn backend_login_command(store_id: &str) -> Option<crate::backends::BackendCommand> {
    let backend = match store_id {
        "epic" => BackendConnector::epic(),
        "gog" => BackendConnector::gog(),
        "amazon" => BackendConnector::amazon(),
        _ => return None,
    };
    backend.tool_path()?;
    Some(backend.login_command(None))
}

/// Backend login with an authorization code (GOG's flow: the user
/// signs in in the browser, pastes the code back into OmniPlay).
pub fn backend_login_command_with_code(
    store_id: &str,
    code: &str,
) -> Option<crate::backends::BackendCommand> {
    let backend = match store_id {
        "epic" => BackendConnector::epic(),
        "gog" => BackendConnector::gog(),
        "amazon" => BackendConnector::amazon(),
        _ => return None,
    };
    backend.tool_path()?;
    Some(backend.login_command(Some(code)))
}

/// Install command for a not-yet-installed backend game, so games
/// install from OmniPlay without opening the official client.
pub fn backend_install_command(
    store: Store,
    store_id: &str,
) -> Option<crate::backends::BackendCommand> {
    let backend = match store {
        Store::Epic => BackendConnector::epic(),
        Store::Gog => BackendConnector::gog(),
        Store::Amazon => BackendConnector::amazon(),
        _ => return None,
    };
    backend.tool_path()?;
    let dir = crate::config_dir().join("games").join(store_id);
    Some(backend.install_command(store_id, Some(&dir)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Game;

    #[test]
    fn every_store_is_listed_with_honest_state() {
        let mut library = Library::default();
        library.merge([Game::new(Store::Steam, "570", "Dota 2")]);
        let statuses = store_statuses(&library, &[(Store::Epic, "boom".to_string())]);
        assert_eq!(statuses.len(), 10);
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
        ] {
            assert!(ids.contains(&expected), "missing store {expected}");
        }
        let steam = statuses.iter().find(|s| s.id == "steam").unwrap();
        assert_eq!(steam.games, 1);
        let epic = statuses.iter().find(|s| s.id == "epic").unwrap();
        assert_eq!(epic.error.as_deref(), Some("boom"));
        assert_eq!(epic.backend_tool.as_deref(), Some("legendary"));
        let manual = statuses.iter().find(|s| s.id == "manual").unwrap();
        assert_eq!(manual.action, "add-manual");
        for status in &statuses {
            assert!(!status.detail.is_empty(), "{} has no detail", status.id);
            assert!(!status.state.is_empty());
        }
    }
}
