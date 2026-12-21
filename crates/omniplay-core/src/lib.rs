//! OmniPlay core: unified game library, store connectors, Proton
//! management and launch profiles. Front ends (Tauri Big Screen UI,
//! CLI) build on this crate; it has no GUI dependencies.

pub mod backends;
pub mod connector;
pub mod detect;
pub mod launch;
pub mod manual;
pub mod model;
pub mod proton;
pub mod steam;
pub mod vdf;

use connector::Connector;
use model::{Library, Store};
use std::path::PathBuf;

/// Where OmniPlay keeps its own data (manual entries, settings,
/// Proton prefixes). Follows each platform's convention.
pub fn config_dir() -> PathBuf {
    if let Some(home) = steam::home_dir() {
        #[cfg(target_os = "macos")]
        return home.join("Library/Application Support/OmniPlay");
        #[cfg(target_os = "windows")]
        return home.join("AppData/Roaming/OmniPlay");
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        return home.join(".config/omniplay");
    }
    PathBuf::from(".omniplay")
}

/// Run every connector that can scan without an account session and
/// merge the results. Connector failures are collected, not fatal:
/// one missing store must never blank the whole library.
pub fn scan_all() -> (Library, Vec<(Store, String)>) {
    let mut library = Library::default();
    let mut errors = Vec::new();

    let steam = steam::SteamConnector::new(steam::SteamConnector::detect_roots());
    let manual = manual::ManualStore::new(config_dir().join("manual.json"));
    let connectors: Vec<Box<dyn Connector>> = vec![
        Box::new(steam),
        Box::new(manual),
        Box::new(detect::DetectConnector::defaults(Store::Ea)),
        Box::new(detect::DetectConnector::defaults(Store::Ubisoft)),
        Box::new(detect::DetectConnector::defaults(Store::Xbox)),
        Box::new(detect::DetectConnector::defaults(Store::BattleNet)),
    ];
    for connector in connectors {
        match connector.scan() {
            Ok(games) => library.merge(games),
            Err(e) => errors.push((connector.store(), e.to_string())),
        }
    }
    (library, errors)
}
