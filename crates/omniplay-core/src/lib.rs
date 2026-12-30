//! OmniPlay core: unified game library, store connectors, Proton
//! management and launch profiles. Front ends (Tauri Big Screen UI,
//! CLI) build on this crate; it has no GUI dependencies.

pub mod achievements;
pub mod ambience;
pub mod anticheat;
pub mod artwork;
pub mod backend_install;
pub mod backends;
pub mod cleanup;
pub mod cloud_saves;
pub mod collections;
pub mod config;
pub mod connector;
pub mod controllers;
pub mod detect;
pub mod downloads;
pub mod editions;
pub mod emulators;
pub mod epic_launch;
pub mod export;
pub mod extras;
pub mod fixes;
pub mod gamemode;
pub mod gaming_mode;
pub mod geproton;
pub mod graphics;
pub mod guides;
pub mod handheld;
pub mod handheld_hw;
pub mod hltb;
pub mod itch;
pub mod journal;
pub mod lanparty;
pub mod launch;
pub mod launch_log;
pub mod launch_status;
pub mod manual;
pub mod media_extras;
pub mod metadata;
pub mod model;
pub mod mods;
pub mod overlay;
pub mod pin_guard;
pub mod platform;
pub mod playtime;
pub mod profiles;
pub mod proton;
pub mod proton_health;
pub mod recomp;
pub mod rom_library;
pub mod runners;
pub mod savesync;
pub mod screenshots;
pub mod servers;
pub mod sessions;
pub mod shuffle;
pub mod spectator;
pub mod stats;
pub mod steam;
pub mod steam_client;
pub mod steam_owned;
pub mod stores;
pub mod streaming;
pub mod suspend;
pub mod themes;
pub mod transfer;
pub mod updates;
pub mod upscale;
pub mod users;
pub mod vdf;
pub mod wine_compat;
pub mod wishlist;
pub mod wrapped;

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

/// Run every connector and merge the results. Connector failures are
/// collected, not fatal: one missing or signed-out store must never
/// blank the whole library.
pub fn scan_all() -> (Library, Vec<(Store, String)>) {
    scan_all_with_refresh(false)
}

/// Same as `scan_all`, with `refresh = true` bypassing engine caches
/// for Epic, GOG and Amazon.
pub fn scan_all_with_refresh(refresh: bool) -> (Library, Vec<(Store, String)>) {
    let mut library = Library::default();
    let mut errors = Vec::new();
    let cfg = config::AppConfig::load();
    let install_root = cfg.install_root();

    let steam = steam::SteamConnector::new(steam::SteamConnector::detect_roots());
    let manual = manual::ManualStore::new(config_dir().join("manual.json"));
    let itch_connector =
        itch::ItchConnector::new(itch::ItchConnector::detect_app_dirs(), cfg.itch_api_key());

    let mut local_connectors: Vec<Box<dyn Connector>> = vec![
        Box::new(steam),
        Box::new(itch_connector),
        Box::new(manual),
        Box::new(detect::DetectConnector::defaults(Store::Ea)),
        Box::new(detect::DetectConnector::defaults(Store::Ubisoft)),
    ];
    for store in [Store::Xbox, Store::BattleNet] {
        if platform::store_supported(store, std::env::consts::OS) {
            local_connectors.push(Box::new(detect::DetectConnector::defaults(store)));
        }
    }
    for connector in local_connectors {
        match connector.scan() {
            Ok(games) => library.merge(games),
            Err(e) => errors.push((connector.store(), e.to_string())),
        }
    }

    for backend in [
        backends::BackendConnector::epic(),
        backends::BackendConnector::gog(),
        backends::BackendConnector::amazon(),
    ] {
        match backend.library(refresh, &install_root) {
            Ok(games) => library.merge(games),
            Err(e) => errors.push((backend.store, e.to_string())),
        }
    }

    if let (Some(api_key), Some(steam_id)) = (cfg.steam_api_key(), cfg.steam_id()) {
        match steam_owned::fetch_owned_games(&api_key, &steam_id) {
            Ok(games) => {
                for game in games {
                    if let Some(existing) = library.games.iter_mut().find(|g| g.id == game.id) {
                        if existing.playtime_minutes.is_none() {
                            existing.playtime_minutes = game.playtime_minutes;
                        }
                    } else {
                        library.merge([game]);
                    }
                }
            }
            Err(e) => errors.push((Store::Steam, e.to_string())),
        }
    }

    library.merge(rom_library::library_games());

    if let Ok(recomps) = recomp::RecompStore::default_store().load() {
        library.merge(recomps.into_iter().map(|r| r.to_game()));
    }

    // Store-reported lifetime playtime (Steam Web API, itch) becomes a
    // baseline for the session statistics before local totals are merged.
    let session_minutes = sessions::sync_library(&library.games);

    // Merge local playtime / last_played from PlaytimeStore and saved artwork overrides.
    let playtime_store = playtime::PlaytimeStore::load(config_dir().join("playtime.json"));
    let art_store = artwork::ArtworkStore::load();
    for game in &mut library.games {
        if let Some(rec) = playtime_store.records.get(&game.id) {
            if rec.last_played > 0 {
                game.last_played = Some(rec.last_played);
            }
            if game.playtime_minutes.is_none() && rec.total_minutes > 0 {
                game.playtime_minutes = Some(rec.total_minutes);
            }
        }
        if let Some(minutes) = session_minutes.get(&game.id) {
            if *minutes > game.playtime_minutes.unwrap_or(0) {
                game.playtime_minutes = Some(*minutes);
            }
        }
        art_store.apply(game);
    }

    (library, errors)
}
