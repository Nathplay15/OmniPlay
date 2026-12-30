//! OmniPlay Tauri shell: exposes the Rust core to the Big Screen UI.
//!
//! Store sign-in happens inside a dedicated Tauri webview window
//! (no external terminal popups), downloads stream live progress
//! events directly into the UI, and per-game launch options / app
//! configuration are persisted in Rust so they actually take effect.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod steam_session;

use omniplay_core::achievements::{self, GameAchievementsSummary};
use omniplay_core::artwork::{self, ArtworkCandidate, ArtworkStore, GameArtwork};
use omniplay_core::backends::{self, BackendConnector, Compat, NileLogin};
use omniplay_core::config::{AppConfig, GameOptions, GameOptionsStore};
use omniplay_core::controllers::{ControllerPreset, ControllerProfile};
use omniplay_core::emulators::{self, EmulatorInfo, RomEntry, System};
use omniplay_core::gaming_mode::{self, GamingModeHandle, SystemStatus};
use omniplay_core::handheld::{self, HandheldReadings, PerfSettings};
use omniplay_core::hltb::{self, HltbEntry};
use omniplay_core::launch_log;
use omniplay_core::manual::{ManualEntry, ManualStore};
use omniplay_core::metadata::ProtonDbRating;
use omniplay_core::model::{Game, LaunchKind, Library, Store};
use omniplay_core::playtime::PlaytimeStore;
use omniplay_core::recomp::{self, RecompEntry, RecompProject, RecompStore};
use omniplay_core::screenshots::{self, ScreenshotEntry};
use omniplay_core::shuffle;
use omniplay_core::stores::StoreStatus;
use omniplay_core::streaming;
use omniplay_core::updates::{Channel, Decision};
use omniplay_core::wine_compat;
use omniplay_core::{
    backend_install, epic_launch, geproton, launch, launch_status, metadata, proton, runners,
    scan_all_with_refresh, steam, steam_client, stores, updates,
};
use serde::Serialize;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::net::UdpSocket;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
mod cloud_saves_cmd;
mod collections_cmd;
mod handheld_hw_sys;
mod handheld_sys;
mod profiles_cmd;
mod streaming_cmd;

use tauri::{Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_updater::UpdaterExt;

#[derive(Clone, Serialize)]
struct RunningGame {
    id: String,
    title: String,
    pid: u32,
    started_at: u64,
    /// Launch session token stamped on the game's environment, used to
    /// find and close processes that outlive a forking launcher.
    #[serde(skip)]
    session: String,
}

struct AppState {
    library: Mutex<Library>,
    pending_nile: Mutex<Option<NileLogin>>,
    /// Active download child processes keyed by game id -> child PID.
    downloads: Mutex<HashMap<String, u32>>,
    cancelled: Mutex<HashMap<String, bool>>,
    gaming_mode: Mutex<GamingModeHandle>,
    running_game: Mutex<Option<RunningGame>>,
    /// Set when the user closes the running game from the App Switcher,
    /// so the resulting non-zero exit is not reported as a failed launch.
    stop_requested: Mutex<Option<String>>,
    steam_lifecycle: Mutex<steam_client::SteamLifecycle>,
    boot_args: omniplay_core::handheld::BootArgs,
    handheld_profile: omniplay_core::handheld::HandheldProfile,
}

fn record_running_game(
    app: &tauri::AppHandle,
    state: &State<'_, AppState>,
    id: &str,
    title: &str,
    pid: u32,
    session: &str,
) {
    if let Ok(mut stop) = state.stop_requested.lock() {
        *stop = None;
    }
    let info = RunningGame {
        id: id.to_string(),
        title: title.to_string(),
        pid,
        started_at: now_unix(),
        session: session.to_string(),
    };
    steam_session::clear_displayed();
    if let Ok(mut rg) = state.running_game.lock() {
        *rg = Some(info.clone());
    }
    let _ = app.emit("game-started", info);
}

impl Default for AppState {
    fn default() -> Self {
        AppState {
            library: Mutex::new(Library::default()),
            pending_nile: Mutex::new(None),
            downloads: Mutex::new(HashMap::new()),
            cancelled: Mutex::new(HashMap::new()),
            gaming_mode: Mutex::new(GamingModeHandle::default()),
            running_game: Mutex::new(None),
            stop_requested: Mutex::new(None),
            steam_lifecycle: Mutex::new(steam_client::SteamLifecycle::new(
                steam_client::detect_steam_client().is_some(),
            )),
            boot_args: omniplay_core::handheld::parse_boot_args(std::env::args()),
            handheld_profile: {
                let hp = omniplay_core::handheld::detect_current_handheld();
                handheld_hw_sys::recover_on_startup(&hp);
                hp
            },
        }
    }
}

#[cfg(unix)]
fn is_executable_file(path: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable_file(path: &std::path::Path) -> bool {
    path.is_file()
        && path
            .extension()
            .map(|e| {
                e.eq_ignore_ascii_case("exe")
                    || e.eq_ignore_ascii_case("bat")
                    || e.eq_ignore_ascii_case("cmd")
                    || e.eq_ignore_ascii_case("com")
            })
            .unwrap_or(false)
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Serialize)]
struct ScanReport {
    games: Vec<Game>,
    errors: Vec<String>,
    stores: Vec<StoreStatus>,
    os: &'static str,
}

#[tauri::command]
async fn scan_library(state: State<'_, AppState>) -> Result<Library, String> {
    let (library, _errors) = tauri::async_runtime::spawn_blocking(|| scan_all_with_refresh(false))
        .await
        .map_err(|e| e.to_string())?;
    if let Ok(mut guard) = state.library.lock() {
        *guard = Library {
            games: library.games.clone(),
        };
    }
    let mut library = library;
    profiles_cmd::filter_games_for_active(&mut library.games);
    Ok(library)
}

#[tauri::command]
async fn scan_report(
    state: State<'_, AppState>,
    extra_folders: Option<Vec<String>>,
    refresh: Option<bool>,
) -> Result<ScanReport, String> {
    let refresh = refresh.unwrap_or(false);
    let report = tauri::async_runtime::spawn_blocking(move || {
        let (mut library, errors) = scan_all_with_refresh(refresh);
        let cfg = AppConfig::load();
        let mut folders = cfg.extra_folders;
        for f in extra_folders.unwrap_or_default() {
            if !folders.contains(&f) {
                folders.push(f);
            }
        }
        for folder in folders {
            let Ok(entries) = std::fs::read_dir(&folder) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                let is_exe = path.extension().map(|e| e == "exe").unwrap_or(false)
                    || is_executable_file(&path);
                if !is_exe {
                    continue;
                }
                let title = path
                    .file_stem()
                    .map(|t| t.to_string_lossy().to_string())
                    .unwrap_or_default();
                if title.is_empty() || library.games.iter().any(|g| g.title == title) {
                    continue;
                }
                let mut game =
                    Game::new(Store::Manual, &format!("folder:{}", path.display()), &title);
                game.installed = true;
                game.executable = Some(path);
                library.games.push(game);
            }
        }
        let store_list = stores::store_statuses(&library, &errors);
        let err_strings = errors
            .iter()
            .map(|(store, e)| format!("{}: {e}", store.label()))
            .collect();
        (library, store_list, err_strings)
    })
    .await
    .map_err(|e| e.to_string())?;

    let (library, store_list, err_strings) = report;
    if let Ok(mut guard) = state.library.lock() {
        *guard = Library {
            games: library.games.clone(),
        };
    }
    let mut games = library.games;
    profiles_cmd::filter_games_for_active(&mut games);
    Ok(ScanReport {
        games,
        errors: err_strings,
        stores: store_list,
        os: std::env::consts::OS,
    })
}

// ---- App config & per-game options ---------------------------------

#[tauri::command]
fn get_config() -> AppConfig {
    AppConfig::load().redacted_for_ui()
}

#[tauri::command]
fn save_config(mut config: AppConfig) -> Result<AppConfig, String> {
    profiles_cmd::check_settings_allowed()?;
    config.preserve_credentials(&AppConfig::load());
    config.save().map_err(|e| e.to_string())?;
    Ok(config.redacted_for_ui())
}

#[tauri::command]
fn save_store_key(store: String, key: String, steam_id: Option<String>) -> Result<String, String> {
    profiles_cmd::check_settings_allowed()?;
    let mut cfg = AppConfig::load();
    let trimmed = key.trim().to_string();
    let opt = (!trimmed.is_empty()).then_some(trimmed);
    match store.as_str() {
        "steam" => {
            cfg.steam_api_key = opt.clone();
            if let Some(id) = steam_id {
                let id = id.trim().to_string();
                cfg.steam_id = (!id.is_empty()).then_some(id);
            }
            cfg.save().map_err(|e| e.to_string())?;
            if opt.is_some() {
                Ok("Steam Web API key saved. Rescanning library…".into())
            } else {
                Ok("Steam Web API key cleared.".into())
            }
        }
        "itch" => {
            cfg.itch_api_key = opt.clone();
            cfg.save().map_err(|e| e.to_string())?;
            if opt.is_some() {
                Ok("itch.io API key saved. Rescanning library…".into())
            } else {
                Ok("itch.io API key cleared.".into())
            }
        }
        _ => Err(format!("{store} does not use an API key.")),
    }
}

#[tauri::command]
fn get_game_options(id: String) -> GameOptions {
    GameOptionsStore::load().get(&id)
}

#[tauri::command]
fn save_game_options(id: String, mut options: GameOptions) -> Result<String, String> {
    profiles_cmd::check_settings_allowed()?;
    if let Some(profile) = options.controller_profile.as_mut() {
        profile.game_id = id.clone();
        *profile = profile.sanitized();
    }
    let mut store = GameOptionsStore::load();
    store.set(&id, options).map_err(|e| e.to_string())?;
    Ok("Game options saved.".into())
}

#[tauri::command]
fn controller_presets() -> Vec<ControllerPreset> {
    ControllerProfile::presets()
}

#[tauri::command]
fn controller_preset_profile(game_id: String, preset_id: String) -> Option<ControllerProfile> {
    ControllerProfile::from_preset(&game_id, &preset_id)
}

#[tauri::command]
fn get_default_controller_profile() -> Option<ControllerProfile> {
    AppConfig::load().default_controller_profile
}

#[tauri::command]
fn save_default_controller_profile(
    profile: Option<ControllerProfile>,
) -> Result<Option<ControllerProfile>, String> {
    let mut cfg = AppConfig::load();
    let cleaned = profile
        .map(|mut p| {
            p.game_id = "default".to_string();
            p.sanitized()
        })
        .filter(|p| !p.is_identity());
    cfg.default_controller_profile = cleaned.clone();
    cfg.save().map_err(|e| e.to_string())?;
    Ok(cleaned)
}

// ---- Manual games --------------------------------------------------

#[tauri::command]
fn add_manual_game(title: String, executable: String, profile: String) -> Result<String, String> {
    profiles_cmd::check_settings_allowed()?;
    let title = title.trim().to_string();
    let executable = executable.trim().to_string();
    if title.is_empty() || executable.is_empty() {
        return Err("Give the game a title and the path to its executable.".to_string());
    }
    let path = PathBuf::from(&executable);
    if !path.exists() {
        return Err(format!("No file at {executable} — check the path."));
    }
    let store = ManualStore::new(omniplay_core::config_dir().join("manual.json"));
    store
        .add(ManualEntry {
            title: title.clone(),
            executable: path,
            arguments: vec![],
            working_dir: None,
            cover: None,
            description: None,
            categories: vec![],
            profile: if profile.is_empty() {
                "native".to_string()
            } else {
                profile
            },
            proton: None,
        })
        .map_err(|e| e.to_string())?;
    Ok(format!("{title} added to your library."))
}

#[tauri::command]
fn remove_manual_game(title: String) -> Result<String, String> {
    profiles_cmd::check_settings_allowed()?;
    let store = ManualStore::new(omniplay_core::config_dir().join("manual.json"));
    let mut entries = store.load().map_err(|e| e.to_string())?;
    let before = entries.len();
    entries.retain(|e| e.title != title);
    if entries.len() == before {
        return Err(format!("Manual game '{title}' not found."));
    }
    store.save(&entries).map_err(|e| e.to_string())?;
    Ok(format!("{title} removed from your library."))
}

// ---- In-app store connection (auto engine install + WebView login) -

#[derive(Serialize, Clone)]
struct BackendProgress {
    store: String,
    downloaded: u64,
    total: u64,
}

#[derive(Serialize, Clone)]
struct StoreAuthEvent {
    store: String,
    /// "installing-engine" | "opening" | "finishing" | "connected" | "error"
    status: String,
    username: Option<String>,
    message: String,
}

#[tauri::command]
async fn install_backend(app: tauri::AppHandle, store: String) -> Result<String, String> {
    profiles_cmd::check_settings_allowed()?;
    let spec = backend_install::spec_for_id(&store)
        .ok_or_else(|| format!("{store} has no downloadable backend engine"))?;
    let store_id = store.clone();
    let path = tauri::async_runtime::spawn_blocking(move || {
        let mut last_percent = u64::MAX;
        backend_install::install_backend(spec.store, &mut |downloaded, total| {
            let percent = (downloaded * 100).checked_div(total).unwrap_or(0);
            if percent != last_percent {
                last_percent = percent;
                let _ = app.emit(
                    "backend-progress",
                    BackendProgress {
                        store: store_id.clone(),
                        downloaded,
                        total,
                    },
                );
            }
        })
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())?;
    Ok(format!(
        "{} engine installed ({}).",
        spec.tool,
        path.display()
    ))
}

/// One-click store connect: installs the engine if needed, then opens
/// an in-app sign-in window that automatically captures the OAuth code
/// and completes login — no terminal, no copy-pasting.
#[tauri::command]
async fn store_connect(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    store: String,
) -> Result<String, String> {
    profiles_cmd::check_store_allowed()?;
    let connector = BackendConnector::for_id(&store)
        .ok_or_else(|| format!("{store} does not support in-app sign-in."))?;
    let store_enum = connector.store;

    // 1. Ensure engine binary is installed.
    if connector.tool_path().is_none() {
        let _ = app.emit(
            "store-auth",
            StoreAuthEvent {
                store: store.clone(),
                status: "installing-engine".into(),
                username: None,
                message: format!("Installing {} engine…", connector.tool),
            },
        );
        install_backend(app.clone(), store.clone()).await?;
    }

    // 2. Determine login URL (Amazon needs PKCE data from Nile).
    let login_url_str = if store_enum == Store::Amazon {
        let conn = connector.clone();
        let nile = tauri::async_runtime::spawn_blocking(move || conn.nile_begin_login())
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let url = nile.url.clone();
        if let Ok(mut guard) = state.pending_nile.lock() {
            *guard = Some(nile);
        }
        url
    } else {
        connector
            .login_url()
            .ok_or_else(|| format!("No sign-in URL for {store}"))?
            .to_string()
    };

    let parsed_url = tauri::Url::parse(&login_url_str).map_err(|e| e.to_string())?;

    // 3. Close any previous sign-in window.
    if let Some(existing) = app.get_webview_window("store-login") {
        let _ = existing.close();
    }

    let _ = app.emit(
        "store-auth",
        StoreAuthEvent {
            store: store.clone(),
            status: "opening".into(),
            username: None,
            message: format!("Opening {} sign-in…", store_enum.label()),
        },
    );

    let app_handle = app.clone();
    let store_id = store.clone();
    let handled = Arc::new(AtomicBool::new(false));
    let mut builder =
        WebviewWindowBuilder::new(&app, "store-login", WebviewUrl::External(parsed_url))
            .title(format!("Sign in to {} — OmniPlay", store_enum.label()))
            .inner_size(520.0, 720.0)
            .resizable(true)
            .center()
            .focused(true);

    if store_enum == Store::Epic {
        builder = builder.initialization_script(backends::EPIC_LOGIN_SCRIPT);
    }

    builder
        .on_navigation(move |nav_url| {
            if let Some(code) = backends::extract_login_code(store_enum, nav_url.as_str()) {
                if handled.swap(true, Ordering::SeqCst) {
                    return false;
                }
                let app_for_task = app_handle.clone();
                let store_for_task = store_id.clone();
                let _ = app_for_task.emit(
                    "store-auth",
                    StoreAuthEvent {
                        store: store_for_task.clone(),
                        status: "finishing".into(),
                        username: None,
                        message: format!("Finishing {} sign-in…", store_enum.label()),
                    },
                );
                if let Some(win) = app_for_task.get_webview_window("store-login") {
                    let _ = win.close();
                }
                tauri::async_runtime::spawn(async move {
                    let nile = app_for_task
                        .state::<AppState>()
                        .pending_nile
                        .lock()
                        .ok()
                        .and_then(|mut g| g.take());
                    let conn = BackendConnector::for_store(store_enum).unwrap();
                    let result = tauri::async_runtime::spawn_blocking(move || {
                        conn.finish_login(&code, nile.as_ref())
                    })
                    .await;
                    match result {
                        Ok(Ok(acc)) => {
                            let label = match &acc.username {
                                Some(u) => format!("Connected to {} as {u}!", store_enum.label()),
                                None => format!("Connected to {}!", store_enum.label()),
                            };
                            let _ = app_for_task.emit(
                                "store-auth",
                                StoreAuthEvent {
                                    store: store_for_task,
                                    status: "connected".into(),
                                    username: acc.username,
                                    message: label,
                                },
                            );
                        }
                        Ok(Err(e)) => {
                            let _ = app_for_task.emit(
                                "store-auth",
                                StoreAuthEvent {
                                    store: store_for_task,
                                    status: "error".into(),
                                    username: None,
                                    message: e.to_string(),
                                },
                            );
                        }
                        Err(e) => {
                            let _ = app_for_task.emit(
                                "store-auth",
                                StoreAuthEvent {
                                    store: store_for_task,
                                    status: "error".into(),
                                    username: None,
                                    message: e.to_string(),
                                },
                            );
                        }
                    }
                });
                return false;
            }
            true
        })
        .build()
        .map_err(|e| format!("Could not open sign-in window: {e}"))?;

    Ok(format!(
        "Sign in to {} in the window that just opened.",
        store_enum.label()
    ))
}

/// Fallback sign-in with an authorization code pasted directly.
#[tauri::command]
async fn store_connect_code(
    state: State<'_, AppState>,
    store: String,
    code: String,
) -> Result<String, String> {
    profiles_cmd::check_store_allowed()?;
    let code = code.trim().to_string();
    if code.is_empty() {
        return Err("Paste the authorization code first.".to_string());
    }
    let connector = BackendConnector::for_id(&store)
        .ok_or_else(|| format!("{store} does not support code sign-in."))?;
    let nile = state.pending_nile.lock().ok().and_then(|mut g| g.take());
    let acc =
        tauri::async_runtime::spawn_blocking(move || connector.finish_login(&code, nile.as_ref()))
            .await
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
    Ok(match acc.username {
        Some(u) => format!("Signed in as {u}."),
        None => "Signed in.".into(),
    })
}

#[tauri::command]
async fn store_disconnect(store: String) -> Result<String, String> {
    profiles_cmd::check_store_allowed()?;
    let connector = BackendConnector::for_id(&store)
        .ok_or_else(|| format!("{store} cannot be disconnected here."))?;
    let label = connector.store.label().to_string();
    tauri::async_runtime::spawn_blocking(move || connector.logout())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    Ok(format!("Disconnected from {label}."))
}

// ---- Invisible Steam & optional SteamCMD ---------------------------

fn emit_steam_status(app: &tauri::AppHandle, state: &AppState) -> steam_client::SteamStatus {
    let cfg = AppConfig::load();
    let status = if let Ok(mut lc) = state.steam_lifecycle.lock() {
        steam_client::current_status(&mut lc, &cfg.steam_background)
    } else {
        let mut lc = steam_client::SteamLifecycle::default();
        steam_client::current_status(&mut lc, &cfg.steam_background)
    };
    let _ = app.emit("steam-status", &status);
    status
}

fn ensure_steam_running_silently(
    app: &tauri::AppHandle,
    state: &AppState,
) -> Result<steam_client::SteamInstallation, String> {
    let install = steam_client::detect_steam_client()
        .ok_or_else(|| steam_client::not_installed_message().to_string())?;
    if steam_client::is_steam_running() {
        emit_steam_status(app, state);
        return Ok(install);
    }
    if let Ok(mut lc) = state.steam_lifecycle.lock() {
        lc.mark_starting();
    }
    emit_steam_status(app, state);

    let cmd = steam_client::silent_start_command_for(std::env::consts::OS, &install);
    let mut proc = std::process::Command::new(&cmd.program);
    proc.args(&cmd.args);
    if let Some(dir) = &cmd.working_dir {
        proc.current_dir(dir);
    }
    proc.spawn()
        .map_err(|e| format!("Could not start Steam silently ({}): {e}", cmd.program))?;

    if steam_client::wait_until_ready(Duration::from_secs(15), Duration::from_millis(300)) {
        if let Ok(mut lc) = state.steam_lifecycle.lock() {
            lc.mark_ready_hidden();
        }
        emit_steam_status(app, state);
        Ok(install)
    } else {
        if let Ok(mut lc) = state.steam_lifecycle.lock() {
            lc.mark_stopped();
        }
        emit_steam_status(app, state);
        Err("Timed out waiting for Steam to start in the background.".into())
    }
}

fn dispatch_steam_uri(
    app: &tauri::AppHandle,
    state: &AppState,
    cfg: &AppConfig,
    action: steam_client::SteamUriAction,
    appid: &str,
) -> Result<(), String> {
    let _op = steam_session::operations();
    let result = dispatch_steam_uri_inner(app, state, cfg, action, appid);
    if result.is_ok() {
        steam_session::note_management(action);
    }
    result
}

fn dispatch_steam_uri_inner(
    app: &tauri::AppHandle,
    state: &AppState,
    cfg: &AppConfig,
    action: steam_client::SteamUriAction,
    appid: &str,
) -> Result<(), String> {
    let uri = steam_client::build_steam_uri(action, appid)
        .ok_or_else(|| format!("Invalid Steam AppID: {appid}"))?;
    let install = steam_client::detect_steam_client()
        .ok_or_else(|| steam_client::not_installed_message().to_string())?;
    if cfg.steam_background.enabled {
        let ready_install = ensure_steam_running_silently(app, state)?;
        let cmd = steam_client::uri_launch_command_for(std::env::consts::OS, &ready_install, &uri)
            .ok_or_else(|| "Refusing to dispatch unsafe Steam URI.".to_string())?;
        let mut proc = std::process::Command::new(&cmd.program);
        proc.args(&cmd.args);
        if let Some(dir) = &cmd.working_dir {
            proc.current_dir(dir);
        }
        proc.spawn()
            .map_err(|e| format!("Could not send command to Steam: {e}"))?;
        Ok(())
    } else {
        let _ = install;
        let command = launch::uri_command_for(&uri, std::env::consts::OS);
        std::process::Command::new(&command.program)
            .args(&command.args)
            .spawn()
            .map_err(|e| format!("Could not open Steam URI: {e}"))?;
        Ok(())
    }
}

fn format_bytes_human(bytes: u64) -> String {
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if bytes as f64 >= GB {
        format!("{:.1} GB", bytes as f64 / GB)
    } else {
        format!("{:.0} MB", bytes as f64 / MB)
    }
}

fn spawn_steam_install_watcher(app: tauri::AppHandle, id: String, title: String, appid: String) {
    if let Ok(mut m) = app.state::<AppState>().downloads.lock() {
        m.insert(id.clone(), 0);
    }
    if let Ok(mut c) = app.state::<AppState>().cancelled.lock() {
        c.remove(&id);
    }
    let _ = app.emit(
        "download-progress",
        DownloadProgressEvent {
            id: id.clone(),
            title: title.clone(),
            store: "steam".into(),
            status: "downloading".into(),
            percent: None,
            eta: None,
            speed: None,
            message: Some("Starting Steam install in background…".into()),
        },
    );

    std::thread::spawn(move || {
        let started = Instant::now();
        let mut saw_manifest = false;
        let mut last_percent: Option<u64> = None;
        let mut last_state: Option<steam::SteamAppState> = None;

        loop {
            std::thread::sleep(Duration::from_millis(1500));
            let is_cancelled = app
                .state::<AppState>()
                .cancelled
                .lock()
                .ok()
                .and_then(|m| m.get(&id).copied())
                .unwrap_or(false);
            if is_cancelled {
                let _ = app.emit(
                    "download-progress",
                    DownloadProgressEvent {
                        id: id.clone(),
                        title: title.clone(),
                        store: "steam".into(),
                        status: "cancelled".into(),
                        percent: None,
                        eta: None,
                        speed: None,
                        message: Some("Stopped tracking Steam download.".into()),
                    },
                );
                break;
            }

            let connector = steam::SteamConnector::new(steam::SteamConnector::detect_roots());
            let progress = connector.app_install_progress(&appid);
            match progress.state {
                steam::SteamAppState::NotInstalled => {
                    if saw_manifest {
                        let _ = app.emit(
                            "download-progress",
                            DownloadProgressEvent {
                                id: id.clone(),
                                title: title.clone(),
                                store: "steam".into(),
                                status: "cancelled".into(),
                                percent: None,
                                eta: None,
                                speed: None,
                                message: Some("Install cancelled in Steam.".into()),
                            },
                        );
                        break;
                    }
                    if started.elapsed() > Duration::from_secs(90) {
                        // Steam may be waiting for a confirmation or login; stop polling quietly.
                        break;
                    }
                }
                steam::SteamAppState::Installed => {
                    let _ = app.emit(
                        "download-progress",
                        DownloadProgressEvent {
                            id: id.clone(),
                            title: title.clone(),
                            store: "steam".into(),
                            status: "done".into(),
                            percent: Some(100.0),
                            eta: None,
                            speed: None,
                            message: Some(format!("{title} installed!")),
                        },
                    );
                    break;
                }
                state_kind => {
                    saw_manifest = true;
                    let rounded = progress.percent.map(|p| (p * 10.0) as u64);
                    if rounded != last_percent || last_state != Some(state_kind) {
                        last_percent = rounded;
                        last_state = Some(state_kind);
                        let msg = match state_kind {
                            steam::SteamAppState::Paused => "Paused in Steam".to_string(),
                            steam::SteamAppState::Staging => {
                                if progress.bytes_to_stage > 0 {
                                    format!(
                                        "Staging files… {} / {}",
                                        format_bytes_human(progress.bytes_staged),
                                        format_bytes_human(progress.bytes_to_stage)
                                    )
                                } else {
                                    "Staging files…".to_string()
                                }
                            }
                            _ => {
                                if progress.bytes_to_download > 0 {
                                    format!(
                                        "Downloading via Steam… {} / {}",
                                        format_bytes_human(progress.bytes_downloaded),
                                        format_bytes_human(progress.bytes_to_download)
                                    )
                                } else {
                                    "Downloading via Steam…".to_string()
                                }
                            }
                        };
                        let _ = app.emit(
                            "download-progress",
                            DownloadProgressEvent {
                                id: id.clone(),
                                title: title.clone(),
                                store: "steam".into(),
                                status: "downloading".into(),
                                percent: progress.percent,
                                eta: None,
                                speed: None,
                                message: Some(msg),
                            },
                        );
                    }
                }
            }
        }

        if let Ok(mut m) = app.state::<AppState>().downloads.lock() {
            m.remove(&id);
        }
    });
}

fn spawn_steamcmd_install(
    app: tauri::AppHandle,
    state: &State<'_, AppState>,
    steamcmd_path: PathBuf,
    cfg: &AppConfig,
    id: String,
    title: String,
    appid: String,
) -> Result<String, String> {
    let connector = steam::SteamConnector::new(steam::SteamConnector::detect_roots());
    let library_root = connector
        .primary_library_folder()
        .unwrap_or_else(|| cfg.install_root().join("steam"));
    let folder_name = steam_client::safe_install_folder_name(&title, &appid);
    let game_install_dir = library_root
        .join("steamapps")
        .join("common")
        .join(&folder_name);
    std::fs::create_dir_all(&game_install_dir).map_err(|e| e.to_string())?;

    let lcmd = steam_client::build_steamcmd_install_command(
        &steamcmd_path,
        &game_install_dir,
        cfg.steam_background.steamcmd_username.as_deref(),
        &appid,
    )
    .ok_or_else(|| {
        "Invalid SteamCMD configuration (check SteamCMD username and Steam AppID).".to_string()
    })?;

    let mut proc = std::process::Command::new(&lcmd.program);
    proc.args(&lcmd.args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    backends::hide_console(&mut proc);
    let mut child = proc
        .spawn()
        .map_err(|e| format!("Could not start SteamCMD ({}): {e}", lcmd.program))?;
    let pid = child.id();

    if let Ok(mut m) = state.downloads.lock() {
        m.insert(id.clone(), pid);
    }
    if let Ok(mut c) = state.cancelled.lock() {
        c.remove(&id);
    }

    let _ = app.emit(
        "download-progress",
        DownloadProgressEvent {
            id: id.clone(),
            title: title.clone(),
            store: "steam".into(),
            status: "downloading".into(),
            percent: Some(0.0),
            eta: None,
            speed: None,
            message: Some("Starting SteamCMD download…".into()),
        },
    );

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let needs_auth = Arc::new(AtomicBool::new(false));
    let last_err = Arc::new(Mutex::new(None::<String>));

    let spawn_reader = |reader: Box<dyn std::io::Read + Send>,
                        app_r: tauri::AppHandle,
                        id_r: String,
                        title_r: String,
                        auth_flag: Arc<AtomicBool>,
                        err_slot: Arc<Mutex<Option<String>>>| {
        std::thread::spawn(move || {
            let buf = BufReader::new(reader);
            for line in buf.lines().map_while(Result::ok) {
                if let Some(ev) = steam_client::parse_steamcmd_progress_line(&line) {
                    match ev {
                        steam_client::SteamCmdLineEvent::Progress { percent, stage } => {
                            let _ = app_r.emit(
                                "download-progress",
                                DownloadProgressEvent {
                                    id: id_r.clone(),
                                    title: title_r.clone(),
                                    store: "steam".into(),
                                    status: "downloading".into(),
                                    percent: Some(percent),
                                    eta: None,
                                    speed: None,
                                    message: Some(format!("SteamCMD: {stage}… {percent:.0}%")),
                                },
                            );
                        }
                        steam_client::SteamCmdLineEvent::NeedsInteractiveAuth => {
                            auth_flag.store(true, Ordering::SeqCst);
                        }
                        steam_client::SteamCmdLineEvent::Error(msg) => {
                            if let Ok(mut g) = err_slot.lock() {
                                *g = Some(msg);
                            }
                        }
                        steam_client::SteamCmdLineEvent::Success => {}
                    }
                }
            }
        });
    };

    if let Some(out) = stdout {
        spawn_reader(
            Box::new(out),
            app.clone(),
            id.clone(),
            title.clone(),
            Arc::clone(&needs_auth),
            Arc::clone(&last_err),
        );
    }
    if let Some(err) = stderr {
        spawn_reader(
            Box::new(err),
            app.clone(),
            id.clone(),
            title.clone(),
            Arc::clone(&needs_auth),
            Arc::clone(&last_err),
        );
    }

    let app_wait = app.clone();
    let id_wait = id.clone();
    let title_wait = title.clone();
    std::thread::spawn(move || {
        let status = child.wait();
        let st = app_wait.state::<AppState>();
        if let Ok(mut m) = st.downloads.lock() {
            m.remove(&id_wait);
        }
        let was_cancelled = st
            .cancelled
            .lock()
            .ok()
            .and_then(|mut m| m.remove(&id_wait))
            .unwrap_or(false);

        let event = if was_cancelled {
            DownloadProgressEvent {
                id: id_wait,
                title: title_wait,
                store: "steam".into(),
                status: "cancelled".into(),
                percent: None,
                eta: None,
                speed: None,
                message: Some("SteamCMD download cancelled.".into()),
            }
        } else if needs_auth.load(Ordering::SeqCst) {
            DownloadProgressEvent {
                id: id_wait,
                title: title_wait,
                store: "steam".into(),
                status: "error".into(),
                percent: None,
                eta: None,
                speed: None,
                message: Some(
                    "SteamCMD needs interactive login / Steam Guard. Open Settings → Steam and click 'Sign in with SteamCMD' once."
                        .into(),
                ),
            }
        } else if matches!(status, Ok(s) if s.success()) {
            let _ = steam_client::sync_steamcmd_manifest(
                &game_install_dir,
                &library_root,
                &appid,
                &folder_name,
            );
            DownloadProgressEvent {
                id: id_wait,
                title: title_wait.clone(),
                store: "steam".into(),
                status: "done".into(),
                percent: Some(100.0),
                eta: None,
                speed: None,
                message: Some(format!("{title_wait} installed via SteamCMD!")),
            }
        } else {
            let err_msg = last_err
                .lock()
                .ok()
                .and_then(|g| g.clone())
                .unwrap_or_else(|| "SteamCMD exited with an error.".to_string());
            DownloadProgressEvent {
                id: id_wait,
                title: title_wait,
                store: "steam".into(),
                status: "error".into(),
                percent: None,
                eta: None,
                speed: None,
                message: Some(err_msg),
            }
        };
        let _ = app_wait.emit("download-progress", event);
    });

    Ok(format!("Downloading {title} via SteamCMD…"))
}

#[tauri::command]
fn steam_status(state: State<'_, AppState>) -> steam_client::SteamStatus {
    let cfg = AppConfig::load();
    if let Ok(mut lc) = state.steam_lifecycle.lock() {
        steam_client::current_status(&mut lc, &cfg.steam_background)
    } else {
        let mut lc = steam_client::SteamLifecycle::default();
        steam_client::current_status(&mut lc, &cfg.steam_background)
    }
}

#[tauri::command]
async fn steam_start_hidden(app: tauri::AppHandle) -> Result<steam_client::SteamStatus, String> {
    let app_clone = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _op = steam_session::operations();
        let st = app_clone.state::<AppState>();
        ensure_steam_running_silently(&app_clone, &st)?;
        Ok(emit_steam_status(&app_clone, &st))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn steam_shutdown(app: tauri::AppHandle) -> Result<steam_client::SteamStatus, String> {
    let app_clone = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _op = steam_session::operations();
        let st = app_clone.state::<AppState>();
        let install = steam_client::detect_steam_client()
            .ok_or_else(|| steam_client::not_installed_message().to_string())?;
        if let Ok(mut lc) = st.steam_lifecycle.lock() {
            lc.mark_stopping();
        }
        emit_steam_status(&app_clone, &st);
        let cmd = steam_client::shutdown_command_for(std::env::consts::OS, &install);
        let mut proc = std::process::Command::new(&cmd.program);
        proc.args(&cmd.args);
        if let Some(dir) = &cmd.working_dir {
            proc.current_dir(dir);
        }
        proc.spawn()
            .map_err(|e| format!("Could not shut down Steam: {e}"))?;
        // Give Steam a moment to begin shutting down.
        std::thread::sleep(Duration::from_millis(800));
        if let Ok(mut lc) = st.steam_lifecycle.lock() {
            lc.mark_stopped();
        }
        Ok(emit_steam_status(&app_clone, &st))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn steam_install_progress(appid: String) -> steam::SteamInstallProgress {
    let connector = steam::SteamConnector::new(steam::SteamConnector::detect_roots());
    connector.app_install_progress(&appid)
}

#[tauri::command]
fn steamcmd_open_login() -> Result<String, String> {
    profiles_cmd::check_store_allowed()?;
    let cfg = AppConfig::load();
    let steamcmd = steam_client::detect_steamcmd(cfg.steam_background.steamcmd_path.as_deref())
        .ok_or_else(|| {
            "SteamCMD was not found on this machine. Install SteamCMD first or set its path in Settings → Steam."
                .to_string()
        })?;
    let cmd = steam_client::build_steamcmd_login_terminal_command_for(
        std::env::consts::OS,
        &steamcmd,
        cfg.steam_background.steamcmd_username.as_deref(),
    )
    .ok_or_else(|| "Invalid SteamCMD username (letters, digits, _, -, ., @ only).".to_string())?;
    std::process::Command::new(&cmd.program)
        .args(&cmd.args)
        .spawn()
        .map_err(|e| {
            format!(
                "Could not open SteamCMD login terminal ({}): {e}",
                cmd.program
            )
        })?;
    Ok("Opened SteamCMD in a terminal. Complete login & Steam Guard there; OmniPlay never stores your password.".into())
}

// ---- In-app downloads / installs / uninstalls ----------------------

#[derive(Serialize, Clone)]
struct DownloadProgressEvent {
    id: String,
    title: String,
    store: String,
    /// "downloading" | "done" | "cancelled" | "error"
    status: String,
    percent: Option<f64>,
    eta: Option<String>,
    speed: Option<String>,
    message: Option<String>,
}

fn find_game_in_state(state: &AppState, id: &str) -> Option<Game> {
    if let Ok(guard) = state.library.lock() {
        if let Some(g) = guard.games.iter().find(|g| g.id == id) {
            return Some(g.clone());
        }
    }
    let (lib, _) = scan_all_with_refresh(false);
    lib.games.into_iter().find(|g| g.id == id)
}

#[tauri::command]
async fn install_game(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<String, String> {
    profiles_cmd::check_launch_allowed(&id)?;
    let game = find_game_in_state(&state, &id).ok_or_else(|| format!("Unknown game: {id}"))?;
    omniplay_core::platform::ensure_local_action(&game, std::env::consts::OS)?;
    let store_id = game
        .store_id
        .clone()
        .ok_or_else(|| format!("{} has no store id to install from.", game.title))?;

    match game.store {
        Store::Steam => {
            if state
                .downloads
                .lock()
                .map(|m| m.contains_key(&id))
                .unwrap_or(false)
            {
                return Ok(format!("{} is already downloading.", game.title));
            }
            let cfg = AppConfig::load();
            if cfg.steam_background.use_steamcmd {
                if let Some(steamcmd_path) =
                    steam_client::detect_steamcmd(cfg.steam_background.steamcmd_path.as_deref())
                {
                    return spawn_steamcmd_install(
                        app,
                        &state,
                        steamcmd_path,
                        &cfg,
                        id,
                        game.title,
                        store_id,
                    );
                }
            }
            let app_clone = app.clone();
            let store_id_clone = store_id.clone();
            tauri::async_runtime::spawn_blocking(move || {
                let st = app_clone.state::<AppState>();
                dispatch_steam_uri(
                    &app_clone,
                    &st,
                    &cfg,
                    steam_client::SteamUriAction::Install,
                    &store_id_clone,
                )
            })
            .await
            .map_err(|e| e.to_string())??;
            spawn_steam_install_watcher(app, id, game.title.clone(), store_id);
            Ok(format!(
                "Steam is installing {} in the background…",
                game.title
            ))
        }
        Store::Epic | Store::Gog | Store::Amazon => {
            if state
                .downloads
                .lock()
                .map(|m| m.contains_key(&id))
                .unwrap_or(false)
            {
                return Ok(format!("{} is already downloading.", game.title));
            }
            let connector = BackendConnector::for_store(game.store).unwrap();
            if connector.tool_path().is_none() {
                return Err("Connect this store first in Stores.".into());
            }
            let root = AppConfig::load().install_root();
            let base = connector.install_base(&root);
            std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
            let bcmd = connector.install_command(&store_id, &root);

            let mut cmd = bcmd.command();
            cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
            let mut child = cmd
                .spawn()
                .map_err(|e| format!("Could not start download for {}: {e}", game.title))?;
            let pid = child.id();

            if let Ok(mut m) = state.downloads.lock() {
                m.insert(id.clone(), pid);
            }
            if let Ok(mut c) = state.cancelled.lock() {
                c.remove(&id);
            }

            let title = game.title.clone();
            let store_str = game.store.id().to_string();
            let _ = app.emit(
                "download-progress",
                DownloadProgressEvent {
                    id: id.clone(),
                    title: title.clone(),
                    store: store_str.clone(),
                    status: "downloading".into(),
                    percent: Some(0.0),
                    eta: None,
                    speed: None,
                    message: Some("Starting download…".into()),
                },
            );

            let stdout = child.stdout.take();
            let stderr = child.stderr.take();
            let last_err = Arc::new(Mutex::new(String::new()));
            let last_pct = Arc::new(Mutex::new(0.0_f64));
            let last_speed = Arc::new(Mutex::new(None::<String>));

            let spawn_reader =
                |reader: Box<dyn std::io::Read + Send>,
                 app_r: tauri::AppHandle,
                 id_r: String,
                 title_r: String,
                 store_r: String,
                 err_buf: Arc<Mutex<String>>,
                 pct_ref: Arc<Mutex<f64>>,
                 spd_ref: Arc<Mutex<Option<String>>>| {
                    std::thread::spawn(move || {
                        let buf = BufReader::new(reader);
                        for line in buf.lines().map_while(Result::ok) {
                            if let Some(p) = backends::parse_progress(&line) {
                                let pct = if let Some(v) = p.percent {
                                    if let Ok(mut g) = pct_ref.lock() {
                                        *g = v;
                                    }
                                    Some(v)
                                } else {
                                    pct_ref.lock().ok().map(|g| *g)
                                };
                                let spd = if let Some(s) = p.speed {
                                    if let Ok(mut g) = spd_ref.lock() {
                                        *g = Some(s.clone());
                                    }
                                    Some(s)
                                } else {
                                    spd_ref.lock().ok().and_then(|g| g.clone())
                                };
                                let _ = app_r.emit(
                                    "download-progress",
                                    DownloadProgressEvent {
                                        id: id_r.clone(),
                                        title: title_r.clone(),
                                        store: store_r.clone(),
                                        status: "downloading".into(),
                                        percent: pct,
                                        eta: p.eta,
                                        speed: spd,
                                        message: None,
                                    },
                                );
                            } else if !line.trim().is_empty() {
                                if let Ok(mut g) = err_buf.lock() {
                                    g.push_str(&line);
                                    g.push('\n');
                                }
                            }
                        }
                    });
                };

            if let Some(out) = stdout {
                spawn_reader(
                    Box::new(out),
                    app.clone(),
                    id.clone(),
                    title.clone(),
                    store_str.clone(),
                    last_err.clone(),
                    last_pct.clone(),
                    last_speed.clone(),
                );
            }
            if let Some(err) = stderr {
                spawn_reader(
                    Box::new(err),
                    app.clone(),
                    id.clone(),
                    title.clone(),
                    store_str.clone(),
                    last_err.clone(),
                    last_pct.clone(),
                    last_speed.clone(),
                );
            }

            let app_wait = app.clone();
            let id_wait = id.clone();
            std::thread::spawn(move || {
                let exit = child.wait();
                let st = app_wait.state::<AppState>();
                if let Ok(mut m) = st.downloads.lock() {
                    m.remove(&id_wait);
                }
                let was_cancelled = st
                    .cancelled
                    .lock()
                    .ok()
                    .and_then(|mut c| c.remove(&id_wait))
                    .unwrap_or(false);

                let event = if was_cancelled {
                    DownloadProgressEvent {
                        id: id_wait,
                        title: title.clone(),
                        store: store_str,
                        status: "cancelled".into(),
                        percent: None,
                        eta: None,
                        speed: None,
                        message: Some(format!("Cancelled {title}.")),
                    }
                } else {
                    match exit {
                        Ok(status) if status.success() => DownloadProgressEvent {
                            id: id_wait,
                            title: title.clone(),
                            store: store_str,
                            status: "done".into(),
                            percent: Some(100.0),
                            eta: None,
                            speed: None,
                            message: Some(format!("{title} is ready to play.")),
                        },
                        _ => {
                            let log = last_err.lock().map(|g| g.clone()).unwrap_or_default();
                            DownloadProgressEvent {
                                id: id_wait,
                                title: title.clone(),
                                store: store_str,
                                status: "error".into(),
                                percent: None,
                                eta: None,
                                speed: None,
                                message: Some(backends::last_error_line(&log)),
                            }
                        }
                    }
                };
                let _ = app_wait.emit("download-progress", event);
            });

            Ok(format!("Downloading {}…", game.title))
        }
        _ => Err(format!(
            "{} installs through its official app; OmniPlay launches it once installed.",
            game.title
        )),
    }
}

#[tauri::command]
fn cancel_download(state: State<'_, AppState>, id: String) -> Result<String, String> {
    let pid = state
        .downloads
        .lock()
        .ok()
        .and_then(|m| m.get(&id).copied())
        .ok_or_else(|| "No active download for this game.".to_string())?;
    if let Ok(mut c) = state.cancelled.lock() {
        c.insert(id.clone(), true);
    }
    if pid == 0 {
        if let Ok(mut m) = state.downloads.lock() {
            m.remove(&id);
        }
        return Ok("Stopped tracking Steam download.".into());
    }
    kill_pid(pid)?;
    Ok("Download cancelled.".into())
}

#[cfg(unix)]
fn kill_pid(pid: u32) -> Result<(), String> {
    std::process::Command::new("kill")
        .args(["-TERM", &pid.to_string()])
        .status()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(windows)]
fn kill_pid(pid: u32) -> Result<(), String> {
    let mut cmd = std::process::Command::new("taskkill");
    cmd.args(["/PID", &pid.to_string(), "/T", "/F"]);
    backends::hide_console(&mut cmd);
    cmd.status().map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
async fn uninstall_game(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<String, String> {
    profiles_cmd::check_settings_allowed()?;
    let game = find_game_in_state(&state, &id).ok_or_else(|| format!("Unknown game: {id}"))?;
    match game.store {
        Store::Steam => {
            let store_id = game
                .store_id
                .clone()
                .ok_or_else(|| "Missing Steam app id.".to_string())?;
            let cfg = AppConfig::load();
            let app_clone = app.clone();
            tauri::async_runtime::spawn_blocking(move || {
                let st = app_clone.state::<AppState>();
                dispatch_steam_uri(
                    &app_clone,
                    &st,
                    &cfg,
                    steam_client::SteamUriAction::Uninstall,
                    &store_id,
                )
            })
            .await
            .map_err(|e| e.to_string())??;
            Ok(format!("Steam is uninstalling {}…", game.title))
        }
        Store::Epic | Store::Amazon => {
            let store_id = game
                .store_id
                .clone()
                .ok_or_else(|| "Missing store id.".to_string())?;
            let connector = BackendConnector::for_store(game.store).unwrap();
            let cmd = connector
                .uninstall_command(&store_id)
                .ok_or_else(|| "Uninstall is not supported for this store.".to_string())?;
            let title = game.title.clone();
            tauri::async_runtime::spawn_blocking(move || cmd.run())
                .await
                .map_err(|e| e.to_string())?
                .map_err(|e| e.to_string())?;
            Ok(format!("{title} uninstalled."))
        }
        Store::Gog => {
            let dir = game
                .install_dir
                .clone()
                .ok_or_else(|| "Install directory unknown.".to_string())?;
            let has_marker = std::fs::read_dir(&dir)
                .ok()
                .map(|entries| {
                    entries.flatten().any(|e| {
                        let name = e.file_name().to_string_lossy().to_string();
                        name.starts_with("goggame-") && name.ends_with(".info")
                    })
                })
                .unwrap_or(false);
            if !has_marker {
                return Err("Refusing to remove folder without GOG game metadata.".into());
            }
            let title = game.title.clone();
            tauri::async_runtime::spawn_blocking(move || std::fs::remove_dir_all(&dir))
                .await
                .map_err(|e| e.to_string())?
                .map_err(|e| e.to_string())?;
            Ok(format!("{title} uninstalled."))
        }
        Store::Manual => remove_manual_game(game.title),
        _ => Err(format!(
            "Uninstall {} from its official client.",
            game.title
        )),
    }
}

// ---- Launching, Proton, ProtonDB -----------------------------------

/// Proton builds known to the launcher, plus Proton runners installed
/// by Heroic/Lutris (keyed by their runner id).
fn proton_builds_with_runners(
    roots: &[PathBuf],
    all_runners: &[runners::Runner],
) -> Vec<proton::ProtonBuild> {
    let mut builds = proton::detect_proton_builds(roots);
    for runner in all_runners {
        if runner.kind == runners::RunnerKind::Proton
            && !builds.iter().any(|b| b.path == runner.path)
        {
            builds.push(proton::ProtonBuild {
                name: runner.id.clone(),
                path: runner.path.clone(),
                source: proton::ProtonSource::Custom,
            });
        }
    }
    builds
}

/// Prefix directory used for a game (custom per-game prefix or the
/// default OmniPlay prefix), mirroring the launch path.
fn game_prefix(game: &Game, options: &GameOptions) -> PathBuf {
    if !options.custom_prefix.trim().is_empty() {
        PathBuf::from(options.custom_prefix.trim())
    } else {
        omniplay_core::config_dir()
            .join("prefixes")
            .join(game.id.replace(':', "-"))
    }
}

#[tauri::command]
fn proton_builds() -> Vec<proton::ProtonBuild> {
    let roots = steam::SteamConnector::detect_roots();
    proton::detect_proton_builds(&roots)
}

#[tauri::command]
async fn install_ge_proton() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let roots = steam::SteamConnector::detect_roots();
        let root = runners::legacy_installer_root(&roots);
        let release = geproton::fetch_latest_ge().map_err(|e| e.to_string())?;
        let tag = release.tag.clone();
        geproton::install_ge(&release, &root).map_err(|e| e.to_string())?;
        Ok(format!("{tag} installed!"))
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---- Compatibility tool manager (Linux) ----------------------------

#[tauri::command]
fn runner_inventory() -> runners::RunnerInventory {
    runners::inventory(&steam::SteamConnector::detect_roots())
}

#[tauri::command]
async fn ge_proton_releases() -> Result<Vec<runners::GeRelease>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let roots = steam::SteamConnector::detect_roots();
        let mut releases = runners::fetch_ge_releases(15).map_err(|e| e.to_string())?;
        let installed = runners::detect_runners(&roots);
        for release in &mut releases {
            release.installed = installed.iter().any(|r| r.id == release.tag);
        }
        Ok(releases)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn install_ge_proton_release(app: tauri::AppHandle, tag: String) -> Result<String, String> {
    profiles_cmd::check_settings_allowed()?;
    tauri::async_runtime::spawn_blocking(move || {
        if !cfg!(target_os = "linux") {
            return Err("GE-Proton is only available on Linux.".to_string());
        }
        if !runners::is_safe_release_name(&tag) {
            return Err("Invalid GE-Proton release name.".to_string());
        }
        let roots = steam::SteamConnector::detect_roots();
        let dest = runners::ge_install_dir(&roots);
        let release = runners::fetch_ge_releases(100)
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|r| r.tag == tag)
            .ok_or_else(|| format!("GE-Proton release {tag} not found."))?;
        runners::install_ge_release(&release, &dest, |progress| {
            let _ = app.emit("ge-proton-progress", progress);
        })
        .map_err(|e| e.to_string())?;
        Ok(format!("{} installed in {}.", release.tag, dest.display()))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn remove_ge_proton(name: String) -> Result<String, String> {
    profiles_cmd::check_settings_allowed()?;
    let roots = steam::SteamConnector::detect_roots();
    runners::remove_ge_proton(&name, &roots)?;
    Ok(format!("{name} removed."))
}

fn shader_report_for(state: &AppState, id: &str) -> Result<runners::ShaderCacheReport, String> {
    let game = find_game_in_state(state, id).ok_or_else(|| format!("Unknown game: {id}"))?;
    let options = GameOptionsStore::load().get(id);
    let roots = steam::SteamConnector::detect_roots();
    let appid = if game.store == Store::Steam {
        game.store_id.clone()
    } else {
        None
    };
    Ok(runners::game_shader_caches(
        &game_prefix(&game, &options),
        game.install_dir.as_deref(),
        appid.as_deref(),
        &roots,
    ))
}

#[tauri::command]
fn game_shader_cache(
    state: State<'_, AppState>,
    id: String,
) -> Result<runners::ShaderCacheReport, String> {
    shader_report_for(&state, &id)
}

#[tauri::command]
fn clear_game_shader_cache(
    state: State<'_, AppState>,
    id: String,
) -> Result<runners::ShaderCacheReport, String> {
    profiles_cmd::check_settings_allowed()?;
    let game = find_game_in_state(&state, &id).ok_or_else(|| format!("Unknown game: {id}"))?;
    let options = GameOptionsStore::load().get(&id);
    let roots = steam::SteamConnector::detect_roots();
    let report = shader_report_for(&state, &id)?;
    let mut allowed = vec![game_prefix(&game, &options)];
    allowed.extend(game.install_dir.clone());
    for root in &roots {
        allowed.extend(steam::SteamConnector::library_folders(root));
    }
    let paths: Vec<PathBuf> = report.entries.iter().map(|e| e.path.clone()).collect();
    runners::clear_caches(&paths, &allowed)?;
    shader_report_for(&state, &id)
}

#[tauri::command]
fn shared_shader_caches() -> runners::ShaderCacheReport {
    let entries = steam::home_dir()
        .map(|home| runners::shared_shader_caches(&home))
        .unwrap_or_default();
    let total_bytes = entries.iter().map(|e| e.bytes).sum();
    runners::ShaderCacheReport {
        supported: cfg!(target_os = "linux"),
        entries,
        total_bytes,
    }
}

#[tauri::command]
fn clear_shared_shader_caches() -> Result<runners::ShaderCacheReport, String> {
    profiles_cmd::check_settings_allowed()?;
    let Some(home) = steam::home_dir() else {
        return Err("Home directory not found.".into());
    };
    let entries = runners::shared_shader_caches(&home);
    let paths: Vec<PathBuf> = entries.iter().map(|e| e.path.clone()).collect();
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| home.join(".cache"));
    runners::clear_caches(&paths, &[cache, home.join(".nv")])?;
    Ok(shared_shader_caches())
}

#[tauri::command]
async fn fetch_protondb(appid: u64) -> Result<ProtonDbRating, String> {
    tauri::async_runtime::spawn_blocking(move || metadata::fetch_protondb(appid))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

fn build_linux_compat(
    store: Store,
    wanted_proton: Option<&str>,
    prefix: PathBuf,
    steam_roots: &[PathBuf],
    builds: &[proton::ProtonBuild],
) -> Compat {
    if !cfg!(target_os = "linux") {
        return Compat::None;
    }
    let chosen = proton::pick_proton(builds, wanted_proton);
    if let Some(umu) = backends::find_on_path("umu-run") {
        let store_tag = match store {
            Store::Epic => "egs",
            Store::Gog => "gog",
            Store::Amazon => "amazon",
            _ => "none",
        };
        return Compat::Umu {
            umu,
            proton_dir: chosen.map(|b| b.path.clone()),
            prefix,
            store: store_tag,
        };
    }
    if let Some(build) = chosen {
        return Compat::Proton {
            proton: build.entry_point(),
            steam_root: steam_roots.first().cloned(),
            prefix,
        };
    }
    Compat::Wine { prefix }
}

#[derive(Clone, Serialize)]
struct GameExitedEvent {
    id: String,
    title: String,
    minutes: u64,
    /// Present when the game process exited with an error instead of
    /// closing normally, so the UI surfaces the real cause.
    error: Option<String>,
}

/// Extra tracking for a watched launch.
#[derive(Clone, Debug, Default)]
struct GameTrack {
    /// Launch method, recorded in the launch diagnostics.
    method: Option<String>,
    /// Command line, with secrets redacted, for the diagnostics.
    command_line: Option<String>,
    /// Lowercase executable file name of the game.
    exe_name: Option<String>,
    /// Install directory of the game.
    install_dir: Option<String>,
    /// The spawned process only asks a launcher to start the game and
    /// exits right away (Epic Games Launcher URI).
    handoff: bool,
    /// The game ran with the plain system Wine on Linux.
    system_wine: bool,
    /// A Proton build was installed at launch time.
    proton_installed: bool,
    /// Diagnostic launch (WINEDEBUG module logging, PROTON_LOG).
    diagnostics: bool,
    /// When the launch started, to find Proton logs written by it.
    started_at: Option<SystemTime>,
}

impl GameTrack {
    fn with_system_wine(mut self, system_wine: bool, proton_installed: bool) -> Self {
        self.system_wine = system_wine;
        self.proton_installed = proton_installed;
        self
    }
}

impl GameTrack {
    fn watches_game_process(&self) -> bool {
        self.handoff || self.exe_name.is_some() || self.install_dir.is_some()
    }
}

/// Start capturing a launched game's stdout/stderr into its launch log.
fn start_launch_log(
    game_id: &str,
    title: &str,
    command: &str,
) -> Option<launch_log::LaunchLogSink> {
    launch_log::LaunchLogSink::start(&launch_log::default_logs_root(), game_id, title, command).ok()
}

/// Record a launch that failed before a game process could be watched.
fn record_launch_error(game_id: &str, title: &str, message: &str) {
    launch_log::record_launch_error(&launch_log::default_logs_root(), game_id, title, message);
}

#[allow(clippy::too_many_arguments)]
fn watch_game_child(
    app: tauri::AppHandle,
    mut child: std::process::Child,
    game_id: String,
    title: String,
    auto_gaming_mode: bool,
    session: String,
    track: GameTrack,
    log: Option<launch_log::LaunchLogSink>,
) {
    let started = Instant::now();
    std::thread::spawn(move || {
        let output_buf = Arc::new(Mutex::new(String::new()));
        let log_done = Arc::new(AtomicBool::new(false));
        if let Some(sink) = &log {
            launch_log::flush_periodically(sink.clone(), log_done.clone());
        }
        // Drain stdout and stderr concurrently so a full pipe can never
        // block the game, and keep every line in the per-game launch log.
        // Lossy reads: Wine output may contain non-UTF-8 bytes, and
        // stopping at the first invalid byte would hide later errors.
        let mut readers = Vec::new();
        if let Some(out) = child.stdout.take() {
            let (sink, buf) = (log.clone(), output_buf.clone());
            readers.push(std::thread::spawn(move || {
                launch_log::pump_stream(out, "out", sink, Some(buf));
            }));
        }
        if let Some(err) = child.stderr.take() {
            let (sink, buf) = (log.clone(), output_buf.clone());
            readers.push(std::thread::spawn(move || {
                launch_log::pump_stream(err, "err", sink, Some(buf));
            }));
        }
        let mut status = child.wait();
        for reader in readers {
            let _ = reader.join();
        }

        // Forking launchers (Legendary's `Popen`, some wrappers) exit
        // while the game keeps running in detached processes. Keep the
        // session alive until every process stamped with this launch
        // token has exited, so the App Switcher keeps tracking the game.
        // Give a just-forked child a moment to appear.
        std::thread::sleep(std::time::Duration::from_millis(300));
        loop {
            let alive = launch_status::session_processes(&session);
            if alive.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(700));
        }

        // Launchers that hand off (the Epic Games Launcher URI, a game
        // bootstrapper) exit while the game starts as a separate
        // process. Follow the game process itself instead of the shim.
        let mut game_seen = false;
        if track.watches_game_process() {
            let deadline = Instant::now() + epic_launch::HANDOFF_GRACE;
            loop {
                let alive = epic_launch::game_processes(
                    track.exe_name.as_deref(),
                    track.install_dir.as_deref(),
                );
                if !alive.is_empty() {
                    game_seen = true;
                    std::thread::sleep(std::time::Duration::from_millis(1000));
                    continue;
                }
                if game_seen || !track.handoff || Instant::now() >= deadline {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(1000));
            }
        }
        let output = output_buf.lock().map(|b| b.clone()).unwrap_or_default();
        let elapsed = started.elapsed();
        let elapsed_secs = elapsed.as_secs();
        let minutes = if elapsed_secs >= 30 {
            elapsed_secs.div_ceil(60)
        } else {
            0
        };

        let st = app.state::<AppState>();
        handheld_hw_sys::restore_game_tdp_on_exit(&st.handheld_profile, &game_id);
        let stopped_by_user = st
            .stop_requested
            .lock()
            .ok()
            .map(|mut s| {
                let hit = s.as_deref() == Some(game_id.as_str());
                if hit {
                    *s = None;
                }
                hit
            })
            .unwrap_or(false);

        let (success, code) = match &mut status {
            Ok(s) => (s.success(), s.code()),
            Err(_) => (false, None),
        };
        let exit_code = code
            .map(|c| c.to_string())
            .unwrap_or_else(|| "signal".into());
        let mut verdict =
            launch_status::classify_exit(code, success, elapsed, &output, stopped_by_user);
        if track.handoff && !stopped_by_user {
            // The shim's own exit code says nothing about the game.
            verdict = if game_seen {
                launch_status::ExitVerdict::Closed
            } else {
                launch_status::ExitVerdict::Failed(format!(
                    "the game process did not start within {} s after {}",
                    epic_launch::HANDOFF_GRACE.as_secs(),
                    track.method.as_deref().unwrap_or("the launcher request")
                ))
            };
        } else if game_seen && elapsed >= launch_status::STARTUP_WINDOW {
            verdict = launch_status::ExitVerdict::Closed;
        }
        if let launch_status::ExitVerdict::Failed(detail) = &mut verdict {
            if let Some(code) = code {
                if let Some(explanation) =
                    epic_launch::explain_exit_code(code, std::env::consts::OS)
                {
                    if !detail.contains(&explanation) {
                        detail.push_str(" (");
                        detail.push_str(&explanation);
                        detail.push(')');
                    }
                }
            }
        }
        if cfg!(target_os = "linux")
            && (track.diagnostics
                || matches!(&verdict, launch_status::ExitVerdict::Failed(_)) && code == Some(53))
        {
            let mut text = output.clone();
            if let Some(since) = track.started_at {
                text.push('\n');
                text.push_str(&wine_compat::recent_proton_logs(since));
            }
            let dlls = wine_compat::missing_dlls(&text);
            let invalid = wine_compat::reports_invalid_prefix(&output);
            if let launch_status::ExitVerdict::Failed(detail) = &mut verdict {
                if !dlls.is_empty() {
                    detail.push_str(&format!(" Missing DLL: {}.", dlls.join(", ")));
                }
                if code == Some(53) || invalid {
                    detail.push_str(
                        " Try 'Launch with diagnostics' to identify the missing DLL, install the game's prerequisites or Visual C++ runtime into the prefix, or reset the Wine prefix in Game settings.",
                    );
                }
            }
            if let Some(sink) = &log {
                if dlls.is_empty() {
                    if track.diagnostics {
                        sink.note("Diagnostics: no missing DLL was reported by Wine/Proton");
                    }
                } else {
                    sink.note(&format!("Missing DLL: {}", dlls.join(", ")));
                }
                if invalid {
                    sink.note("Proton reported an invalid prefix version: the prefix was prepared by a different Wine/Proton build. Resetting the Wine prefix (Game settings) recreates it.");
                }
            }
        }
        if let launch_status::ExitVerdict::Failed(detail) = &mut verdict {
            launch_status::add_system_wine_hint(
                detail,
                std::env::consts::OS,
                track.system_wine,
                track.proton_installed,
            );
        }
        if track.method.is_some() {
            let mut lines = vec![
                format!("method: {}", track.method.as_deref().unwrap_or("unknown")),
                format!("command: {}", track.command_line.as_deref().unwrap_or("")),
                format!(
                    "exit code: {}",
                    code.map(|c| c.to_string())
                        .unwrap_or_else(|| "signal".into())
                ),
                format!("runtime: {} s", elapsed.as_secs()),
                format!("game process observed: {game_seen}"),
            ];
            if let Some(code) = code {
                if let Some(explanation) =
                    epic_launch::explain_exit_code(code, std::env::consts::OS)
                {
                    lines.push(format!("exit code meaning: {explanation}"));
                }
            }
            lines.push(format!("verdict: {verdict:?}"));
            lines.push("output:".into());
            lines.extend(output.lines().map(str::to_string));
            epic_launch::append_diagnostic(&game_id, &lines);
        }
        let failed = matches!(verdict, launch_status::ExitVerdict::Failed(_));
        let error = match verdict {
            launch_status::ExitVerdict::Failed(detail) => Some(detail),
            launch_status::ExitVerdict::Closed => None,
        };
        log_done.store(true, Ordering::Relaxed);
        if let Some(sink) = &log {
            if let Some(method) = track.method.as_deref() {
                sink.note(&format!("Launch method: {method}"));
            }
            if track.method.is_some() {
                sink.note(&format!("Game process observed: {game_seen}"));
            }
            if let Some(code) = code {
                if let Some(explanation) =
                    epic_launch::explain_exit_code(code, std::env::consts::OS)
                {
                    sink.note(&format!("Exit code meaning: {explanation}"));
                }
            }
            sink.note(&format!(
                "Process exited with code {exit_code} after {elapsed_secs}s"
            ));
            match &error {
                Some(detail) => sink.finish("failed", Some(detail)),
                None => sink.finish("ok", None),
            }
        }

        if !failed && minutes > 0 {
            let mut pt = PlaytimeStore::load(omniplay_core::config_dir().join("playtime.json"));
            pt.record_session(&game_id, minutes, now_unix());
            let _ = pt.save();
        }
        // Session history for the Stats page (any exit after 30 seconds).
        let ended = now_unix();
        let _ = omniplay_core::sessions::record_session(
            &game_id,
            "",
            &title,
            ended.saturating_sub(elapsed_secs),
            ended,
        );
        if let Ok(mut rg) = st.running_game.lock() {
            if rg.as_ref().is_some_and(|g| g.id == game_id) {
                *rg = None;
            }
        }
        if auto_gaming_mode {
            if let Ok(mut gm) = st.gaming_mode.lock() {
                if gm.active {
                    gm.deactivate();
                }
            }
            let _ = app.emit("gaming-mode", false);
        }
        let post_exit_id = game_id.clone();
        let _ = app.emit(
            "game-exited",
            GameExitedEvent {
                id: game_id,
                title,
                minutes,
                error,
            },
        );
        cloud_saves_cmd::spawn_post_exit_sync(app, post_exit_id, failed);
    });
}

#[tauri::command]
async fn launch_game(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    id: String,
    skip_cloud_sync: Option<bool>,
    diagnostics: Option<bool>,
) -> Result<String, String> {
    let diagnostics = diagnostics.unwrap_or(false) && cfg!(target_os = "linux");
    profiles_cmd::check_launch_allowed(&id)?;
    let mut game = find_game_in_state(&state, &id).ok_or_else(|| format!("Unknown game: {id}"))?;
    if let Err(msg) = omniplay_core::platform::ensure_local_action(&game, std::env::consts::OS) {
        record_launch_error(&game.id, &game.title, &msg);
        return Err(msg);
    }
    let cfg = AppConfig::load();

    // ROM library entries start their configured emulator directly, with
    // the same session tracking and exit-error reporting as other games.
    if game.store == Store::Emulation {
        let (_, launch) = omniplay_core::rom_library::launch_for_game(&game.id)?;
        let mut pt = PlaytimeStore::load(omniplay_core::config_dir().join("playtime.json"));
        pt.record_launch(&game.id, now_unix());
        let _ = pt.save();
        let session = launch_status::new_session_token(&game.id);
        let child = std::process::Command::new(&launch.program)
            .args(&launch.args)
            .env(launch_status::SESSION_ENV, &session)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| {
                let msg = format!("Could not start {} ({}): {e}", game.title, launch.program);
                record_launch_error(&game.id, &game.title, &msg);
                msg
            })?;
        let command_line = format!("{} {}", launch.program, launch.args.join(" "));
        let log = start_launch_log(&game.id, &game.title, &command_line);
        record_running_game(&app, &state, &game.id, &game.title, child.id(), &session);
        profiles_cmd::begin_session(&app, &game.id, true);
        watch_game_child(
            app,
            child,
            game.id.clone(),
            game.title.clone(),
            false,
            session,
            GameTrack::default(),
            log,
        );
        return Ok(format!("Launching {} with {}", game.title, launch.emulator));
    }
    let options = GameOptionsStore::load()
        .get(&id)
        .with_default_controller(cfg.default_controller_profile.as_ref());
    handheld_hw_sys::apply_game_tdp_on_launch(
        &state.handheld_profile,
        &game.id,
        options.tdp_watts,
        options.perf_profile.as_deref(),
    );
    let roots = steam::SteamConnector::detect_roots();
    let all_runners = runners::detect_runners(&roots);
    let builds = proton_builds_with_runners(&roots, &all_runners);
    let chosen_runner = runners::effective_runner(
        &all_runners,
        options.proton.as_deref(),
        cfg.default_proton.as_deref(),
    );
    let wine_runner: Option<PathBuf> = chosen_runner
        .filter(|r| r.kind == runners::RunnerKind::Wine)
        .map(|r| r.path.clone());
    let chosen_proton: Option<String> = chosen_runner
        .filter(|r| r.kind == runners::RunnerKind::Proton)
        .map(|r| r.id.clone());
    let wanted_owned = chosen_proton.or_else(|| {
        // Keep the previous behaviour when the stored name is not a
        // detected runner (e.g. removed build): fall back to automatic.
        options
            .proton
            .clone()
            .filter(|s| !s.is_empty() && !s.starts_with(runners::WINE_ID_PREFIX))
            .or_else(|| {
                cfg.default_proton
                    .clone()
                    .filter(|s| !s.starts_with(runners::WINE_ID_PREFIX))
            })
    });
    let wanted_proton = wanted_owned.as_deref();
    let compat_dir = if !options.custom_prefix.trim().is_empty() {
        PathBuf::from(options.custom_prefix.trim())
    } else {
        omniplay_core::config_dir()
            .join("prefixes")
            .join(game.id.replace(':', "-"))
    };

    // EA app, Ubisoft Connect, Battle.net and Rockstar stay available
    // outside Windows, but only through a compatibility runner.
    let mut launcher_args = Vec::new();
    let mut inferred_launcher_prefix = None;
    if !cfg!(target_os = "windows") {
        let custom = (!options.custom_prefix.trim().is_empty())
            .then(|| PathBuf::from(options.custom_prefix.trim()));
        let prepared = omniplay_core::platform::prepare_windows_launcher(
            &game,
            std::env::consts::OS,
            &builds,
            wanted_proton,
            wine_runner.is_some() || backends::find_on_path("wine").is_some(),
            custom.as_deref(),
        )
        .inspect_err(|msg| {
            record_launch_error(&game.id, &game.title, msg);
        })?;
        if prepared != game {
            if let LaunchKind::Command { args, .. } = &game.launch {
                launcher_args = args.clone();
            }
            if custom.is_none() {
                inferred_launcher_prefix = prepared.executable.as_ref().and_then(|e| {
                    omniplay_core::platform::prefix_for_executable(&e.to_string_lossy())
                });
            }
            game = prepared;
        }
    }
    let compat_dir = match inferred_launcher_prefix {
        Some(prefix)
            if prefix.file_name().is_some_and(|n| n == "pfx")
                && matches!(
                    game.launch,
                    LaunchKind::Proton { .. } | LaunchKind::Umu { .. }
                ) =>
        {
            prefix.parent().map(Path::to_path_buf).unwrap_or(prefix)
        }
        Some(prefix) if matches!(game.launch, LaunchKind::Wine { .. }) => prefix,
        _ => compat_dir,
    };

    // Always ensure the Proton/Wine prefix directory exists on Linux
    // before spawning, otherwise Proton crashes immediately.
    if cfg!(target_os = "linux") {
        let _ = std::fs::create_dir_all(&compat_dir);
    }

    // Record launch time immediately.
    let mut pt = PlaytimeStore::load(omniplay_core::config_dir().join("playtime.json"));
    pt.record_launch(&game.id, now_unix());
    let _ = pt.save();

    // Steam games: use Invisible Steam (background client) when enabled so
    // DRM/Steamworks games work without popping up the Steam UI.
    if game.store == Store::Steam && matches!(game.launch, LaunchKind::StoreUri { .. }) {
        let store_id = game
            .store_id
            .clone()
            .ok_or_else(|| format!("{} has no Steam AppID.", game.title))?;
        let app_clone = app.clone();
        let cfg_clone = cfg.clone();
        let tracked_game = game.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let st = app_clone.state::<AppState>();
            let token = steam_session::begin(&app_clone, &tracked_game);
            let result = dispatch_steam_uri(
                &app_clone,
                &st,
                &cfg_clone,
                steam_client::SteamUriAction::RunGame,
                &store_id,
            );
            if result.is_err() {
                steam_session::cancel(token);
            }
            result
        })
        .await
        .map_err(|e| e.to_string())??;
        return Ok(if cfg.steam_background.enabled {
            format!("Launching {} (Steam running in background)…", game.title)
        } else {
            format!("Launching {}…", game.title)
        });
    }

    if !skip_cloud_sync.unwrap_or(false) && matches!(game.store, Store::Epic | Store::Gog) {
        cloud_saves_cmd::sync_before_launch_async(&app, &game, options.offline).await?;
    }

    if let Some(connector) = BackendConnector::for_store(game.store) {
        // Epic on Windows can also start through the Epic Games Launcher
        // when Legendary is not installed.
        let epic_via_egl = game.store == Store::Epic
            && std::env::consts::OS == "windows"
            && epic_launch::egl_installed();
        if connector.tool_path().is_some() || epic_via_egl {
            let mut compat = build_linux_compat(
                game.store,
                wanted_proton,
                compat_dir.clone(),
                &roots,
                &builds,
            );
            if cfg!(target_os = "linux") && wine_runner.is_some() {
                compat = Compat::Wine {
                    prefix: compat_dir.clone(),
                };
            }
            let wine_program = wine_runner
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "wine".to_string());
            let backend_system_wine = cfg!(target_os = "linux")
                && matches!(compat, Compat::Wine { .. })
                && wine_runner.as_ref().is_none_or(|_| {
                    chosen_runner.is_some_and(|r| r.source == runners::RunnerSource::System)
                });
            let proton_installed = !builds.is_empty();
            if matches!(compat, Compat::Wine { .. })
                && wine_runner.is_none()
                && backends::find_on_path("wine").is_none()
            {
                let msg = "No Proton or Wine installation found on this Linux machine. Install GE-Proton in Settings → Proton first.";
                record_launch_error(&game.id, &game.title, msg);
                return Err(msg.into());
            }

            // Epic Games: ask Legendary for exact launch parameters (`--json`)
            // and spawn the real game executable directly. Legendary's own
            // `launch` subcommand fires `subprocess.Popen(..., shell=True)` and
            // exits immediately, which broke Windows GUI launches and session tracking.
            if game.store == Store::Epic {
                if let Some(store_id) = game.store_id.as_deref() {
                    let method = epic_launch::choose_method(
                        std::env::consts::OS,
                        epic_launch::egl_installed(),
                        true,
                    )
                    .unwrap_or(epic_launch::EpicLaunchMethod::LegendaryDirect);

                    // Windows with the Epic Games Launcher installed: let
                    // the launcher start the game, as the store does. The
                    // URI shim exits immediately, so the session follows
                    // the game process.
                    if method == epic_launch::EpicLaunchMethod::EpicGamesLauncherUri {
                        if let Some(uri) = epic_launch::egl_launch_uri(store_id) {
                            let (program, args) = epic_launch::egl_uri_command(&uri);
                            let mut proc = std::process::Command::new(&program);
                            proc.args(&args);
                            backends::hide_console(&mut proc);
                            let session = launch_status::new_session_token(&game.id);
                            let child = proc.spawn().map_err(|e| {
                                format!(
                                    "Could not ask the Epic Games Launcher to start {}: {e}",
                                    game.title
                                )
                            })?;
                            let install_dir = game
                                .install_dir
                                .as_ref()
                                .map(|d| d.to_string_lossy().to_string());
                            let exe_name = game
                                .executable
                                .as_deref()
                                .and_then(epic_launch::exe_file_name);
                            epic_launch::append_diagnostic(
                                &game.id,
                                &[
                                    format!("method: {}", method.label()),
                                    format!("command: {program} {uri}"),
                                    format!(
                                        "install dir: {}",
                                        install_dir.as_deref().unwrap_or("unknown")
                                    ),
                                ],
                            );
                            record_running_game(
                                &app,
                                &state,
                                &game.id,
                                &game.title,
                                child.id(),
                                &session,
                            );
                            watch_game_child(
                                app,
                                child,
                                game.id.clone(),
                                game.title.clone(),
                                false,
                                session,
                                GameTrack {
                                    method: Some(method.label().to_string()),
                                    command_line: Some(format!("{program} {uri}")),
                                    exe_name,
                                    install_dir,
                                    handoff: true,
                                    ..GameTrack::default()
                                },
                                start_launch_log(
                                    &game.id,
                                    &game.title,
                                    &format!("{program} {uri}"),
                                ),
                            );
                            return Ok(format!(
                                "Launching {} through the Epic Games Launcher…",
                                game.title
                            ));
                        }
                    }

                    let plan = connector
                        .legendary_launch_plan(store_id, options.offline)
                        .map_err(|e| format!("Could not prepare {}: {e}", game.title))?;
                    if !plan.executable.is_file() {
                        let msg =
                            format!("Game executable not found: {}", plan.executable.display());
                        epic_launch::append_diagnostic(
                            &game.id,
                            &[format!("method: {}", method.label()), msg.clone()],
                        );
                        record_launch_error(&game.id, &game.title, &msg);
                        return Err(msg);
                    }
                    let (mut compat_wrapper, mut compat_env) = compat.wrapper_and_env(&game.id);
                    let runner_stamp = compat_runner_stamp(&compat, &wine_program);
                    if cfg!(target_os = "linux") && !matches!(compat, Compat::None) {
                        prepare_epic_prefix(
                            &app,
                            &game.id,
                            &game.title,
                            store_id,
                            &compat_dir,
                            &compat,
                            &compat_wrapper,
                            &compat_env,
                            &wine_program,
                            runner_stamp.as_ref(),
                        );
                        if let Some(store_id) = game.store_id.as_deref() {
                            apply_umu_game_id(&compat, store_id, &mut compat_env);
                        }
                        let _ = &mut compat_wrapper;
                    }
                    let mut prefix_cmd: Vec<String> = options.wrappers();
                    if let Compat::Wine { prefix } = &compat {
                        prefix_cmd.push(wine_program.clone());
                        let _ = prefix;
                    } else {
                        prefix_cmd.extend(compat_wrapper);
                    }
                    let (program, mut full_args) = if prefix_cmd.is_empty() {
                        (plan.executable.display().to_string(), Vec::new())
                    } else {
                        let first = prefix_cmd.remove(0);
                        prefix_cmd.push(plan.executable.display().to_string());
                        (first, prefix_cmd)
                    };
                    full_args.extend(plan.args);
                    full_args.extend(options.arg_list());

                    let mut auto_gm = false;
                    if cfg.gaming_mode.auto_on_launch {
                        if let Ok(mut gm) = state.gaming_mode.lock() {
                            if !gm.active {
                                gm.activate(&cfg.gaming_mode);
                                auto_gm = true;
                                let _ = app.emit("gaming-mode", true);
                            }
                        }
                    }

                    let mut proc = std::process::Command::new(&program);
                    proc.args(&full_args);
                    if plan.working_dir.exists() {
                        proc.current_dir(&plan.working_dir);
                    }
                    if let Compat::Wine { prefix } = &compat {
                        proc.env("WINEPREFIX", prefix);
                    }
                    for (k, v) in compat_env {
                        proc.env(k, v);
                    }
                    for (k, v) in plan.env {
                        proc.env(k, v);
                    }
                    for (k, v) in options.env_pairs() {
                        proc.env(k, v);
                    }
                    if diagnostics {
                        apply_diagnostics_env(&mut proc);
                    }
                    proc.stdout(Stdio::piped()).stderr(Stdio::piped());
                    let session = launch_status::new_session_token(&game.id);
                    proc.env(launch_status::SESSION_ENV, &session);
                    let command_line = epic_launch::redact_command_line(&format!(
                        "{program} {}",
                        full_args.join(" ")
                    ));
                    let child = proc.spawn().map_err(|e| {
                        let mut msg = format!("Could not start {} ({program}): {e}", game.title);
                        launch_status::add_system_wine_hint(
                            &mut msg,
                            std::env::consts::OS,
                            backend_system_wine,
                            proton_installed,
                        );
                        record_launch_error(&game.id, &game.title, &msg);
                        msg
                    })?;
                    let log = start_launch_log(&game.id, &game.title, &command_line);
                    let exe_name = epic_launch::exe_file_name(&plan.executable);
                    let install_dir = plan
                        .executable
                        .parent()
                        .map(|d| d.to_string_lossy().to_string())
                        .or_else(|| {
                            game.install_dir
                                .as_ref()
                                .map(|d| d.to_string_lossy().to_string())
                        });
                    epic_launch::append_diagnostic(
                        &game.id,
                        &[
                            format!("method: {}", method.label()),
                            format!("command: {command_line}"),
                            format!("executable: {}", plan.executable.display()),
                            format!("working dir: {}", plan.working_dir.display()),
                        ],
                    );
                    record_running_game(&app, &state, &game.id, &game.title, child.id(), &session);
                    watch_game_child(
                        app,
                        child,
                        game.id.clone(),
                        game.title.clone(),
                        auto_gm,
                        session,
                        GameTrack {
                            method: Some(method.label().to_string()),
                            command_line: Some(command_line),
                            exe_name,
                            // Only watch by executable name: the parent
                            // directory of a nested executable is fine,
                            // but matching the whole install dir could
                            // pick up unrelated helpers.
                            install_dir: game
                                .install_dir
                                .as_ref()
                                .map(|d| d.to_string_lossy().to_string())
                                .or(install_dir),
                            handoff: false,
                            system_wine: backend_system_wine,
                            proton_installed,
                            diagnostics,
                            started_at: Some(SystemTime::now()),
                        },
                        log,
                    );
                    return Ok(format!("Launching {}…", game.title));
                }
            }

            if let Some(mut bcmd) = connector.launch_command(&game, &compat, &options) {
                if wine_runner.is_some() {
                    if let Some(i) = bcmd.args.iter().position(|a| a == "--wine") {
                        if let Some(arg) = bcmd.args.get_mut(i + 1) {
                            *arg = wine_program.clone();
                        }
                    }
                }
                let mut auto_gm = false;
                if cfg.gaming_mode.auto_on_launch {
                    if let Ok(mut gm) = state.gaming_mode.lock() {
                        if !gm.active {
                            gm.activate(&cfg.gaming_mode);
                            auto_gm = true;
                            let _ = app.emit("gaming-mode", true);
                        }
                    }
                }
                // Native Linux GOG games do not pass a Wine prefix.
                let backend_system_wine = backend_system_wine
                    && bcmd
                        .args
                        .iter()
                        .take_while(|a| a.as_str() != "--wrapper")
                        .any(|a| a == "--wine-prefix");
                let mut proc = bcmd.command_visible();
                proc.stdout(Stdio::piped()).stderr(Stdio::piped());
                let session = launch_status::new_session_token(&game.id);
                proc.env(launch_status::SESSION_ENV, &session);
                let child = proc.spawn().map_err(|e| {
                    let mut msg =
                        format!("Could not start {} ({}): {e}", game.title, bcmd.display());
                    launch_status::add_system_wine_hint(
                        &mut msg,
                        std::env::consts::OS,
                        backend_system_wine,
                        proton_installed,
                    );
                    record_launch_error(&game.id, &game.title, &msg);
                    msg
                })?;
                let log = start_launch_log(&game.id, &game.title, &bcmd.display());
                record_running_game(&app, &state, &game.id, &game.title, child.id(), &session);
                watch_game_child(
                    app,
                    child,
                    game.id.clone(),
                    game.title.clone(),
                    auto_gm,
                    session,
                    GameTrack::default().with_system_wine(backend_system_wine, proton_installed),
                    log,
                );
                return Ok(format!("Launching {}…", game.title));
            }
        }
    }

    // Apply the chosen runner for Proton/umu/Wine games.
    if wine_runner.is_some()
        && matches!(
            game.launch,
            LaunchKind::Proton { .. } | LaunchKind::Umu { .. } | LaunchKind::Wine { .. }
        )
    {
        game.launch = LaunchKind::Wine {
            prefix: Some(compat_dir.clone()),
        };
    } else if let Some(p) = wanted_owned
        .as_deref()
        .filter(|_| chosen_runner.is_some_and(|r| r.kind == runners::RunnerKind::Proton))
    {
        match &mut game.launch {
            LaunchKind::Proton { proton } | LaunchKind::Umu { proton } => {
                *proton = Some(p.to_string());
            }
            LaunchKind::Wine { .. } if cfg!(target_os = "linux") => {
                // Proton uses the per-game prefix directory through
                // STEAM_COMPAT_DATA_PATH, passed below.
                game.launch = LaunchKind::Proton {
                    proton: Some(p.to_string()),
                };
            }
            _ => {}
        }
    }
    if chosen_runner.is_none() {
        launch::prefer_proton_for_store_game(&mut game, std::env::consts::OS, &builds);
    }
    if let Some(p) = wanted_proton {
        match &mut game.launch {
            LaunchKind::Proton { proton } | LaunchKind::Umu { proton } => {
                *proton = Some(p.to_string());
            }
            _ => {}
        }
    }

    let mut command = launch::build_command(
        &game,
        &builds,
        proton::umu_available(),
        Some(compat_dir.clone()),
    )
    .ok_or_else(|| {
        let msg = format!(
            "OmniPlay does not know how to launch {} on this platform yet.",
            game.title
        );
        record_launch_error(&game.id, &game.title, &msg);
        msg
    })?;
    if let Some(wine) = &wine_runner {
        if command.program == "wine" {
            command.program = wine.display().to_string();
        }
    }

    let system_wine = cfg!(target_os = "linux")
        && matches!(game.launch, LaunchKind::Wine { .. })
        && wine_runner.as_ref().map_or(command.program == "wine", |_| {
            chosen_runner.is_some_and(|r| r.source == runners::RunnerSource::System)
        });
    let proton_installed = !builds.is_empty();

    let is_uri = matches!(game.launch, LaunchKind::StoreUri { .. });
    if !is_uri {
        command.args.extend(launcher_args);
        command.apply_options(&options);
    }

    let mut cmd = std::process::Command::new(&command.program);
    cmd.args(&command.args);
    if let Some(dir) = &command.working_dir {
        cmd.current_dir(dir);
    }
    for (key, value) in &command.env {
        cmd.env(key, value);
    }
    if !is_uri {
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    }
    if diagnostics && !is_uri {
        apply_diagnostics_env(&mut cmd);
    }
    let session = launch_status::new_session_token(&game.id);
    cmd.env(launch_status::SESSION_ENV, &session);
    let child = cmd.spawn().map_err(|e| {
        let mut msg = format!(
            "Could not start {} ({} {}): {e}",
            game.title,
            command.program,
            command.args.join(" ")
        );
        launch_status::add_system_wine_hint(
            &mut msg,
            std::env::consts::OS,
            system_wine,
            proton_installed,
        );
        record_launch_error(&game.id, &game.title, &msg);
        msg
    })?;
    if !is_uri {
        let mut auto_gm = false;
        if cfg.gaming_mode.auto_on_launch {
            if let Ok(mut gm) = state.gaming_mode.lock() {
                if !gm.active {
                    gm.activate(&cfg.gaming_mode);
                    auto_gm = true;
                    let _ = app.emit("gaming-mode", true);
                }
            }
        }
        record_running_game(&app, &state, &game.id, &game.title, child.id(), &session);
        let command_line = format!("{} {}", command.program, command.args.join(" "));
        let log = start_launch_log(&game.id, &game.title, &command_line);
        watch_game_child(
            app,
            child,
            game.id.clone(),
            game.title.clone(),
            auto_gm,
            session,
            GameTrack {
                diagnostics,
                started_at: Some(SystemTime::now()),
                ..GameTrack::default().with_system_wine(system_wine, proton_installed)
            },
            log,
        );
    }
    Ok(format!("Launching {}…", game.title))
}

// ---- Launch logs ----------------------------------------------------

#[tauri::command]
fn list_launch_logs(id: String) -> Result<Vec<launch_log::LaunchLogSession>, String> {
    if id.trim().is_empty() {
        return Err("Missing game id.".into());
    }
    Ok(launch_log::list_sessions(
        &launch_log::default_logs_root(),
        &id,
    ))
}

#[tauri::command]
fn read_launch_log(
    id: String,
    session: Option<String>,
) -> Result<launch_log::LaunchLogView, String> {
    launch_log::read_log(
        &launch_log::default_logs_root(),
        &id,
        session.as_deref().filter(|s| !s.is_empty()),
    )
}

#[tauri::command]
fn clear_launch_logs(id: String) -> Result<String, String> {
    let removed = launch_log::clear_logs(&launch_log::default_logs_root(), &id)?;
    Ok(format!(
        "Cleared {removed} launch log{}.",
        if removed == 1 { "" } else { "s" }
    ))
}

// ---- Native OS file / folder / image pickers -----------------------

#[derive(Serialize)]
struct PickedExecutable {
    path: String,
    suggested_title: String,
    suggested_profile: String,
}

#[tauri::command]
async fn pick_executable(app: tauri::AppHandle) -> Result<Option<PickedExecutable>, String> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("Choose game executable")
            .blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;

    let Some(file_path) = picked else {
        return Ok(None);
    };
    let path_buf = file_path
        .into_path()
        .map_err(|e| format!("Invalid file path: {e}"))?;
    let suggested_title = path_buf
        .file_stem()
        .map(|s| s.to_string_lossy().replace(['_', '-'], " "))
        .unwrap_or_default();
    let ext = path_buf
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    let suggested_profile = if cfg!(target_os = "linux") && ext == "exe" {
        if proton::umu_available() {
            "umu"
        } else {
            "proton"
        }
    } else if cfg!(target_os = "macos") && ext == "exe" {
        "mac-compat"
    } else {
        "native"
    };
    Ok(Some(PickedExecutable {
        path: path_buf.display().to_string(),
        suggested_title,
        suggested_profile: suggested_profile.to_string(),
    }))
}

#[tauri::command]
async fn pick_folder(
    app: tauri::AppHandle,
    title: Option<String>,
) -> Result<Option<String>, String> {
    let label = title.unwrap_or_else(|| "Choose folder".to_string());
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog().file().set_title(&label).blocking_pick_folder()
    })
    .await
    .map_err(|e| e.to_string())?;

    match picked {
        Some(fp) => {
            let p = fp
                .into_path()
                .map_err(|e| format!("Invalid folder path: {e}"))?;
            Ok(Some(p.display().to_string()))
        }
        None => Ok(None),
    }
}

#[tauri::command]
async fn pick_image(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("Choose cover or hero image")
            .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
            .blocking_pick_file()
    })
    .await
    .map_err(|e| e.to_string())?;

    match picked {
        Some(fp) => {
            let p = fp
                .into_path()
                .map_err(|e| format!("Invalid image path: {e}"))?;
            Ok(Some(p.display().to_string()))
        }
        None => Ok(None),
    }
}

// ---- Artwork search, overrides & local import ----------------------

#[tauri::command]
async fn search_artwork(title: String) -> Result<Vec<ArtworkCandidate>, String> {
    let sgdb = AppConfig::load().steamgriddb_api_key;
    tauri::async_runtime::spawn_blocking(move || artwork::search_artwork(&title, sgdb.as_deref()))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_game_artwork(
    id: String,
    cover: Option<String>,
    banner: Option<String>,
    hero: Option<String>,
) -> Result<String, String> {
    let mut store = ArtworkStore::load();
    store
        .set(
            &id,
            GameArtwork {
                cover,
                banner,
                hero,
            },
        )
        .map_err(|e| e.to_string())?;
    Ok("Artwork updated!".into())
}

#[tauri::command]
fn import_local_artwork(id: String, path: String) -> Result<String, String> {
    let copied =
        artwork::import_local_art(&id, Path::new(&path), "custom").map_err(|e| e.to_string())?;
    let url = format!("file://{}", copied.display());
    let mut store = ArtworkStore::load();
    store
        .set(
            &id,
            GameArtwork {
                cover: Some(url.clone()),
                banner: Some(url.clone()),
                hero: Some(url),
            },
        )
        .map_err(|e| e.to_string())?;
    Ok("Custom artwork imported!".into())
}

#[derive(Clone, Serialize)]
struct ArtworkUpdatedEvent {
    id: String,
    cover: Option<String>,
    banner: Option<String>,
    hero: Option<String>,
}

/// Automatically fetches real HD covers, banners, and heroes in the
/// background for games missing artwork, persisting to `artwork.json`
/// and streaming `artwork-updated` events live to the UI.
#[tauri::command]
async fn auto_fetch_artwork(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    max_games: Option<usize>,
) -> Result<String, String> {
    let limit = max_games.unwrap_or(28).clamp(1, 100);
    let sgdb = AppConfig::load().steamgriddb_api_key;
    let existing_store = ArtworkStore::load();
    let targets: Vec<(String, String)> = {
        let guard = state.library.lock().map_err(|e| e.to_string())?;
        guard
            .games
            .iter()
            .filter(|g| {
                let missing_art = g.cover.is_none() || g.hero.is_none() || g.banner.is_none();
                missing_art
                    && g.store != Store::Emulation
                    && !existing_store.entries.contains_key(&g.id)
            })
            .take(limit)
            .map(|g| (g.id.clone(), g.title.clone()))
            .collect()
    };

    if targets.is_empty() {
        return Ok("All games already have HD artwork.".into());
    }

    let app_clone = app.clone();
    let fetched = tauri::async_runtime::spawn_blocking(move || {
        let mut store = ArtworkStore::load();
        let mut count = 0usize;
        for (id, title) in targets {
            if let Ok(cands) = artwork::search_artwork(&title, sgdb.as_deref()) {
                if let Some(best) = cands.into_iter().next() {
                    let art = GameArtwork {
                        cover: best.cover.clone(),
                        banner: best.banner.clone(),
                        hero: best.hero.clone(),
                    };
                    if store.set(&id, art).is_ok() {
                        count += 1;
                        let _ = app_clone.emit(
                            "artwork-updated",
                            ArtworkUpdatedEvent {
                                id,
                                cover: best.cover,
                                banner: best.banner,
                                hero: best.hero,
                            },
                        );
                    }
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(220));
        }
        count
    })
    .await
    .map_err(|e| e.to_string())?;

    if fetched == 0 {
        Ok("No new HD covers found in this batch.".into())
    } else {
        Ok(format!("Fetched HD artwork for {fetched} game(s)."))
    }
}

// ---- Gaming Mode & live telemetry ----------------------------------

#[tauri::command]
fn gaming_mode_status(state: State<'_, AppState>) -> SystemStatus {
    let active = state.gaming_mode.lock().map(|g| g.active).unwrap_or(false);
    let running = state
        .running_game
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|r| r.title.clone()));
    let install_root = AppConfig::load().install_root();
    gaming_mode::collect_system_status(active, running, &install_root)
}

#[tauri::command]
fn get_running_game(state: State<'_, AppState>) -> Option<RunningGame> {
    state.running_game.lock().ok().and_then(|g| g.clone())
}

#[tauri::command]
fn stop_running_game(state: State<'_, AppState>) -> Result<String, String> {
    let running = state
        .running_game
        .lock()
        .map_err(|e| e.to_string())?
        .clone()
        .ok_or_else(|| "No game is currently running.".to_string())?;
    if let Some(result) = steam_session::stop(&running) {
        return result;
    }
    if running.pid == 0 {
        return Err(format!(
            "Could not find the process for {}. Close the game directly.",
            running.title
        ));
    }
    if let Ok(mut stop) = state.stop_requested.lock() {
        *stop = Some(running.id.clone());
    }
    // Processes detached by Wine/Proton or a forking launcher carry the
    // session token; close them too, since the launcher PID may be gone.
    let detached = launch_status::terminate_session(&running.session);
    #[cfg(unix)]
    {
        let status = std::process::Command::new("kill")
            .args(["-TERM", &running.pid.to_string()])
            .status()
            .map_err(|e| format!("Could not close {}: {e}", running.title))?;
        if !status.success() && detached == 0 {
            return Err(format!(
                "Could not close {} (process may have already exited).",
                running.title
            ));
        }
    }
    #[cfg(windows)]
    {
        let mut cmd = std::process::Command::new("taskkill");
        cmd.args(["/PID", &running.pid.to_string(), "/T", "/F"]);
        backends::hide_console(&mut cmd);
        let status = cmd
            .status()
            .map_err(|e| format!("Could not close {}: {e}", running.title))?;
        if !status.success() && detached == 0 {
            return Err(format!(
                "Could not close {} (process may have already exited).",
                running.title
            ));
        }
    }
    Ok(format!("Closing {}…", running.title))
}

#[tauri::command]
fn handheld_recommendation(
    state: State<'_, AppState>,
    travel_mode: bool,
    heavy_game: bool,
) -> PerfSettings {
    let status = gaming_mode_status(state);
    let readings = HandheldReadings {
        battery_percent: status.battery_percent.unwrap_or(100),
        charging: status.battery_charging.unwrap_or(true),
        cpu_temp_c: 65.0,
        gpu_temp_c: 65.0,
        minutes_left: None,
    };
    handheld::recommend_perf(&readings, travel_mode, heavy_game)
}

#[tauri::command]
fn pick_random_game(
    state: State<'_, AppState>,
    minutes_available: u32,
) -> Result<Option<Game>, String> {
    let guard = state.library.lock().map_err(|e| e.to_string())?;
    let seed = now_unix() ^ (guard.games.len() as u64).wrapping_mul(0x9E37_79B9);
    let hltb_cache = hltb::HltbCache::load_default();
    let playable: Vec<Game> = guard
        .games
        .iter()
        .filter(|g| {
            omniplay_core::platform::local_launch_allowed(g, std::env::consts::OS)
                || omniplay_core::platform::xbox_cloud_url(g).is_some()
        })
        .cloned()
        .collect();
    let picked = shuffle::pick_for_time(
        &playable,
        minutes_available,
        |g| {
            hltb_cache
                .get(&g.title)
                .and_then(|e| (e.main_seconds > 0).then_some((e.main_seconds / 60) as u32))
        },
        seed,
    )
    .cloned();
    Ok(picked)
}

#[tauri::command]
fn gaming_mode_toggle(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<String, String> {
    profiles_cmd::check_settings_allowed()?;
    let cfg = AppConfig::load().gaming_mode;
    let mut guard = state.gaming_mode.lock().map_err(|e| e.to_string())?;
    let actions = if enabled {
        guard.activate(&cfg)
    } else {
        guard.deactivate()
    };
    let _ = app.emit("gaming-mode", enabled);
    if enabled {
        if actions.is_empty() {
            Ok("Gaming Mode enabled.".into())
        } else {
            Ok(format!("Gaming Mode ON: {}", actions.join(" · ")))
        }
    } else {
        Ok("Gaming Mode OFF — background state restored.".into())
    }
}

// ---- Emulators, Storage cleanup, Save Sync, Streaming/WoL, Shortcuts

/// Whether a Console Hub entry should use the previous launcher, which
/// supports systems and file formats outside the unified ROM library.
fn uses_legacy_rom_launcher(rom: Option<&omniplay_core::rom_library::RomFile>) -> bool {
    rom.is_none_or(|r| !omniplay_core::rom_library::LIBRARY_SYSTEMS.contains(&r.system))
}

fn legacy_roms(folders: &[String]) -> Vec<RomEntry> {
    let mut roms = Vec::new();
    for folder in folders {
        roms.extend(emulators::scan_rom_folder(Path::new(folder)));
    }
    roms
}

#[tauri::command]
async fn scan_emulators() -> Result<Vec<RomEntry>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        use omniplay_core::rom_library as lib;
        let folders = AppConfig::load().rom_folders;
        let scanned = lib::scan_folders(&folders);
        let profiles = omniplay_core::users::ProfileStore::load();
        let legacy = legacy_roms(&folders);

        let mut entries: Vec<(String, RomEntry)> = Vec::new();
        for rom in &scanned {
            if uses_legacy_rom_launcher(Some(rom))
                && legacy.iter().any(|l| Path::new(&l.path) == rom.path)
            {
                continue;
            }
            let save_states = (0..10)
                .filter(|slot| {
                    rom.path.with_extension(format!("state{slot}")).is_file()
                        || rom.path.with_extension(format!("state.{slot}")).is_file()
                })
                .count();
            entries.push((
                rom.id.clone(),
                RomEntry {
                    title: rom.title.clone(),
                    system: rom.system,
                    path: rom.path.to_string_lossy().into_owned(),
                    cover: rom
                        .local_cover
                        .as_ref()
                        .map(|p| p.to_string_lossy().into_owned()),
                    save_states: save_states as u8,
                },
            ));
        }
        for old in legacy {
            let path = Path::new(&old.path);
            let found = scanned.iter().find(|r| r.path == path);
            if uses_legacy_rom_launcher(found) && lib::is_safe_rom_path(path, &folders) {
                let id = found
                    .map(|r| r.id.clone())
                    .unwrap_or_else(|| lib::rom_id(old.system, path));
                if !entries.iter().any(|(existing, _)| existing == &id) {
                    entries.push((id, old));
                }
            }
        }
        let blocked =
            profiles.hidden_or_blocked_for_active(entries.iter().map(|(id, _)| (id.clone(), None)));
        let mut roms: Vec<RomEntry> = entries
            .into_iter()
            .filter(|(id, _)| !blocked.contains(id))
            .map(|(_, rom)| rom)
            .collect();
        roms.sort_by_key(|r| r.title.to_lowercase());
        roms
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn detect_emulators() -> Vec<EmulatorInfo> {
    emulators::detect_emulators()
}

#[tauri::command]
fn launch_rom(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    path: String,
    system: System,
) -> Result<String, String> {
    use omniplay_core::rom_library as roms;
    let _ = system;
    let folders = AppConfig::load().rom_folders;
    if !roms::is_safe_rom_path(Path::new(&path), &folders) {
        return Err("This ROM is not inside a configured ROM folder.".into());
    }
    let found = roms::scan_folders(&folders)
        .into_iter()
        .find(|r| r.path == Path::new(&path));
    let legacy = if uses_legacy_rom_launcher(found.as_ref()) {
        let chosen = found.as_ref().is_some_and(|r| {
            roms::EmulationSettings::load()
                .choice_for(&r.id, r.system)
                .is_some()
        });
        if chosen {
            None
        } else {
            legacy_roms(&folders).into_iter().find(|r| r.path == path)
        }
    } else {
        None
    };

    let (id, title, program, args, label) = if let Some(old) = legacy {
        let id = found
            .as_ref()
            .map(|r| r.id.clone())
            .unwrap_or_else(|| roms::rom_id(old.system, Path::new(&old.path)));
        profiles_cmd::check_launch_allowed(&id)?;
        let emus = emulators::detect_emulators();
        let (program, args) =
            emulators::build_rom_launch_command(&old, &emus).ok_or_else(|| {
                format!(
                "No installed emulator found for {} on PATH. Install an emulator (e.g. {}) first.",
                old.system.label(),
                old.system.suggested_core().unwrap_or("RetroArch")
            )
            })?;
        (id, old.title, program, args, old.system.label())
    } else {
        let rom = found.ok_or_else(|| format!("ROM not found: {path}"))?;
        profiles_cmd::check_launch_allowed(&rom.id)?;
        let (_, launch) = roms::launch_for_game(&rom.id)?;
        (
            rom.id,
            rom.title,
            launch.program,
            launch.args,
            rom.system.label(),
        )
    };
    let session = launch_status::new_session_token(&id);
    let child = std::process::Command::new(&program)
        .args(&args)
        .env(launch_status::SESSION_ENV, &session)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            let msg = format!("Could not start {program}: {e}");
            record_launch_error(&id, &title, &msg);
            msg
        })?;
    let command_line = format!("{} {}", program, args.join(" "));
    let log = start_launch_log(&id, &title, &command_line);
    record_running_game(&app, &state, &id, &title, child.id(), &session);
    profiles_cmd::begin_session(&app, &id, true);
    watch_game_child(
        app,
        child,
        id,
        title.clone(),
        false,
        session,
        GameTrack::default(),
        log,
    );
    Ok(format!("Launching {title} ({label})…"))
}

#[tauri::command]
fn emulation_overview() -> omniplay_core::rom_library::EmulationOverview {
    omniplay_core::rom_library::overview()
}

#[tauri::command]
fn emulation_game_options(
    id: String,
) -> Result<omniplay_core::rom_library::GameEmulatorOptions, String> {
    omniplay_core::rom_library::game_options(&id)
}

/// Set the default emulator/core for a system. An empty `emulator`
/// restores automatic selection.
#[tauri::command]
fn set_system_emulator(
    system: String,
    emulator: String,
    core: Option<String>,
) -> Result<String, String> {
    use omniplay_core::rom_library as roms;
    profiles_cmd::check_settings_allowed()?;
    let system =
        roms::system_from_id(&system).ok_or_else(|| format!("Unknown system: {system}"))?;
    let mut settings = roms::EmulationSettings::load();
    let key = roms::system_id(system).to_string();
    if emulator.trim().is_empty() {
        settings.system_defaults.remove(&key);
    } else {
        settings.system_defaults.insert(
            key,
            roms::EmulatorChoice {
                emulator: emulator.trim().to_string(),
                core: core.filter(|c| !c.trim().is_empty()),
            },
        );
    }
    settings.save().map_err(|e| e.to_string())?;
    Ok("Emulator preference saved.".into())
}

/// Set a per-game emulator override. An empty `emulator` clears it.
#[tauri::command]
fn set_game_emulator(id: String, emulator: String, core: Option<String>) -> Result<String, String> {
    use omniplay_core::rom_library as roms;
    profiles_cmd::check_settings_allowed()?;
    if roms::find_rom(&id).is_none() {
        return Err("Unknown ROM.".into());
    }
    let mut settings = roms::EmulationSettings::load();
    if emulator.trim().is_empty() {
        settings.game_overrides.remove(&id);
    } else {
        settings.game_overrides.insert(
            id,
            roms::EmulatorChoice {
                emulator: emulator.trim().to_string(),
                core: core.filter(|c| !c.trim().is_empty()),
            },
        );
    }
    settings.save().map_err(|e| e.to_string())?;
    Ok("Emulator override saved.".into())
}

#[derive(Clone, Serialize)]
struct RomArtworkEvent {
    id: String,
    cover: String,
}

/// Download missing ROM box art from libretro-thumbnails into the
/// local cache, streaming `artwork-updated` events to the UI.
#[tauri::command]
async fn fetch_rom_artwork(
    app: tauri::AppHandle,
    max_roms: Option<usize>,
) -> Result<usize, String> {
    use omniplay_core::rom_library as roms;
    tauri::async_runtime::spawn_blocking(move || {
        let settings = roms::EmulationSettings::load();
        if settings.artwork_disabled {
            return 0;
        }
        let folders = AppConfig::load().rom_folders;
        let cache = roms::artwork_cache_dir();
        let limit = max_roms.unwrap_or(60).clamp(1, 500);
        let mut fetched = 0;
        for rom in roms::scan_folders(&folders) {
            if fetched >= limit {
                break;
            }
            if rom.local_cover.is_some() || roms::cached_artwork(&cache, &rom).is_some() {
                continue;
            }
            if let Some(path) = roms::fetch_artwork(&cache, &rom) {
                fetched += 1;
                let _ = app.emit(
                    "artwork-updated",
                    RomArtworkEvent {
                        id: rom.id.clone(),
                        cover: roms::file_url(&path),
                    },
                );
            }
        }
        fetched
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_recomp() -> Vec<RecompEntry> {
    RecompStore::default_store().load().unwrap_or_default()
}

#[tauri::command]
fn recomp_catalog() -> Vec<RecompProject> {
    recomp::KNOWN_RECOMP_PROJECTS.to_vec()
}

#[tauri::command]
fn add_recomp(title: String, platform: String, executable: String) -> Result<String, String> {
    let exec_path = PathBuf::from(executable.trim());
    if !exec_path.exists() {
        return Err(format!("No executable found at {}", exec_path.display()));
    }
    let known = recomp::identify_recomp(&exec_path);
    let final_title = if title.trim().is_empty() {
        known.map(|k| k.name.to_string()).unwrap_or_else(|| {
            exec_path
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "Recomp Game".into())
        })
    } else {
        title.trim().to_string()
    };
    let final_platform = if platform.trim().is_empty() {
        known
            .map(|k| k.platform.to_string())
            .unwrap_or_else(|| "Recomp".to_string())
    } else {
        platform.trim().to_string()
    };
    let id = known
        .map(|k| k.id.to_string())
        .unwrap_or_else(|| final_title.to_lowercase().replace(' ', "-"));
    RecompStore::default_store()
        .add(RecompEntry {
            id,
            title: final_title.clone(),
            platform: final_platform,
            executable: exec_path,
            arguments: vec![],
            cover: None,
        })
        .map_err(|e| e.to_string())?;
    Ok(format!("{final_title} added to Recomp Launcher & Library."))
}

#[tauri::command]
fn remove_recomp(id: String) -> Result<String, String> {
    RecompStore::default_store()
        .remove(&id)
        .map_err(|e| e.to_string())?;
    Ok("Removed from Recomp Launcher.".into())
}

#[tauri::command]
async fn scan_recomp_folder(folder: String) -> Result<String, String> {
    let found = tauri::async_runtime::spawn_blocking(move || {
        recomp::scan_recomp_folder(Path::new(&folder))
    })
    .await
    .map_err(|e| e.to_string())?;
    let store = RecompStore::default_store();
    let mut count = 0usize;
    for entry in found {
        if store.add(entry).is_ok() {
            count += 1;
        }
    }
    if count == 0 {
        Ok("No known recomp executables found in that folder — you can still add any build with Browse…".into())
    } else {
        Ok(format!("Found and added {count} recompilation(s)!"))
    }
}

#[derive(Serialize)]
struct StorageGameItem {
    id: String,
    title: String,
    store: String,
    bytes: u64,
}

#[derive(Serialize)]
struct StorageReport {
    total_game_bytes: u64,
    games: Vec<StorageGameItem>,
    orphan_prefixes: usize,
    orphan_prefix_bytes: u64,
    free_disk_gb: Option<f64>,
}

fn dir_size(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in entries.flatten() {
        let p = entry.path();
        if let Ok(meta) = entry.metadata() {
            if meta.is_dir() {
                total = total.saturating_add(dir_size(&p));
            } else {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

#[tauri::command]
async fn storage_report(state: State<'_, AppState>) -> Result<StorageReport, String> {
    let known_games: Vec<Game> = state
        .library
        .lock()
        .map(|g| g.games.clone())
        .unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move || {
        let mut items: Vec<StorageGameItem> = known_games
            .iter()
            .filter(|g| g.installed)
            .map(|g| StorageGameItem {
                id: g.id.clone(),
                title: g.title.clone(),
                store: g.store.id().to_string(),
                bytes: g.install_size.unwrap_or(0),
            })
            .collect();
        items.sort_by_key(|a| std::cmp::Reverse(a.bytes));
        let total_game_bytes: u64 = items.iter().map(|i| i.bytes).sum();

        let prefixes_dir = omniplay_core::config_dir().join("prefixes");
        let known_prefix_names: Vec<String> =
            known_games.iter().map(|g| g.id.replace(':', "-")).collect();
        let mut orphan_prefixes = 0usize;
        let mut orphan_prefix_bytes = 0u64;
        if let Ok(entries) = std::fs::read_dir(&prefixes_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                if !known_prefix_names.contains(&name) {
                    orphan_prefixes += 1;
                    orphan_prefix_bytes = orphan_prefix_bytes.saturating_add(dir_size(&p));
                }
            }
        }
        let status =
            gaming_mode::collect_system_status(false, None, &AppConfig::load().install_root());
        StorageReport {
            total_game_bytes,
            games: items,
            orphan_prefixes,
            orphan_prefix_bytes,
            free_disk_gb: status.free_disk_gb,
        }
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn clean_orphan_prefixes(state: State<'_, AppState>) -> Result<String, String> {
    let known_prefix_names: Vec<String> = state
        .library
        .lock()
        .map(|g| g.games.iter().map(|x| x.id.replace(':', "-")).collect())
        .unwrap_or_default();
    tauri::async_runtime::spawn_blocking(move || {
        let prefixes_dir = omniplay_core::config_dir().join("prefixes");
        let mut removed = 0usize;
        let mut freed = 0u64;
        if let Ok(entries) = std::fs::read_dir(&prefixes_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if !p.is_dir() {
                    continue;
                }
                let name = entry.file_name().to_string_lossy().to_string();
                if !known_prefix_names.contains(&name) {
                    freed = freed.saturating_add(dir_size(&p));
                    if std::fs::remove_dir_all(&p).is_ok() {
                        removed += 1;
                    }
                }
            }
        }
        let mb = freed / (1024 * 1024);
        Ok(format!(
            "Cleaned {removed} orphan Proton prefix(es), freed {mb} MB."
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<usize> {
    std::fs::create_dir_all(dst)?;
    let mut count = 0;
    for entry in std::fs::read_dir(src)?.flatten() {
        let path = entry.path();
        // Do not follow symlinks: a link inside a save folder could
        // otherwise pull unrelated files (or loop) into the backup.
        if entry.file_type().map(|t| t.is_symlink()).unwrap_or(true) {
            continue;
        }
        let target = dst.join(entry.file_name());
        if path.is_dir() {
            count += copy_dir_recursive(&path, &target)?;
        } else {
            std::fs::copy(&path, &target)?;
            count += 1;
        }
    }
    Ok(count)
}

#[tauri::command]
async fn backup_saves(source_dir: String, label: String) -> Result<String, String> {
    let dest_root = AppConfig::load()
        .save_sync_dir
        .ok_or_else(|| "Set a Save Sync destination folder first.".to_string())?;
    let safe_label = label
        .trim()
        .replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
    // `.` and `..` would escape the Save Sync folder.
    let safe_label = if safe_label.is_empty() || safe_label.chars().all(|c| c == '.') {
        "snapshot".to_string()
    } else {
        safe_label
    };
    let target = dest_root.join(safe_label).join(now_unix().to_string());
    let src = PathBuf::from(source_dir.trim());
    if !src.is_dir() {
        return Err("Choose an existing save folder to back up.".into());
    }
    let count = tauri::async_runtime::spawn_blocking(move || copy_dir_recursive(&src, &target))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("Save backup failed: {e}"))?;
    Ok(format!("Backed up {count} save file(s) to Save Sync."))
}

#[tauri::command]
fn wol_wake(mac: String) -> Result<String, String> {
    let packet = streaming::wake_on_lan_packet(mac.trim())
        .ok_or_else(|| "Invalid MAC address (use AA:BB:CC:DD:EE:FF).".to_string())?;
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    socket.set_broadcast(true).map_err(|e| e.to_string())?;
    socket
        .send_to(&packet, "255.255.255.255:9")
        .map_err(|e| e.to_string())?;
    Ok(format!("Wake-on-LAN packet sent to {mac}."))
}

/// A Moonlight host is an IPv4/IPv6 address or DNS name, optionally
/// followed by `:port`. Anything else (leading `-`, spaces, shell
/// metacharacters) is refused so it can never be read as an option.
fn is_safe_stream_host(host: &str) -> bool {
    if host.is_empty() || host.len() > 255 || host.starts_with('-') {
        return false;
    }
    let bare = host
        .strip_prefix('[')
        .and_then(|h| h.split_once(']'))
        .map(|(inner, rest)| {
            if rest.is_empty() || rest.starts_with(':') {
                Some(inner)
            } else {
                None
            }
        })
        .unwrap_or(Some(host));
    let Some(bare) = bare else {
        return false;
    };
    if bare.is_empty() {
        return false;
    }
    host.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']' | '_'))
        && bare.chars().any(|c| c.is_ascii_alphanumeric())
}

#[cfg(test)]
mod security_tests {
    use super::is_safe_stream_host;

    #[test]
    fn stream_host_validation() {
        for ok in [
            "192.168.1.20",
            "gaming-pc",
            "pc.local",
            "pc.local:47989",
            "[fe80::1]",
            "[fe80::1]:47989",
        ] {
            assert!(is_safe_stream_host(ok), "{ok}");
        }
        for bad in [
            "",
            "-pair",
            "--help",
            "pc; rm -rf ~",
            "pc && calc",
            "pc name",
            "$(id)",
            "[]",
        ] {
            assert!(!is_safe_stream_host(bad), "{bad}");
        }
    }
}

#[tauri::command]
fn launch_moonlight(host: String) -> Result<String, String> {
    let host = streaming::validate_host_address(&host)?;
    if !is_safe_stream_host(&host) {
        return Err("Invalid host: use an IP address or host name, optionally with a port.".into());
    }
    let det = streaming::detect_moonlight();
    let Some(program) = det.command else {
        return Err(format!(
            "Moonlight is not installed. Download Moonlight Qt from {}",
            det.download_url
        ));
    };
    let mut args = det.prefix_args;
    args.extend(["stream".to_string(), host.clone(), "Desktop".to_string()]);
    std::process::Command::new(program)
        .args(&args)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(format!("Starting Moonlight stream to {host}…"))
}

#[tauri::command]
fn import_os_shortcuts() -> Result<String, String> {
    let store = ManualStore::new(omniplay_core::config_dir().join("manual.json"));
    let existing = store.load().unwrap_or_default();
    #[allow(unused_mut)]
    let mut added = 0usize;

    #[cfg(target_os = "linux")]
    if let Some(home) = steam::home_dir() {
        let apps_dir = home.join(".local/share/applications");
        if let Ok(entries) = std::fs::read_dir(apps_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(&path) else {
                    continue;
                };
                if !text.contains("Categories=") || !text.contains("Game") {
                    continue;
                }
                let name = text
                    .lines()
                    .find_map(|l| l.strip_prefix("Name="))
                    .map(str::trim)
                    .unwrap_or("");
                let exec = text
                    .lines()
                    .find_map(|l| l.strip_prefix("Exec="))
                    .and_then(|l| l.split_whitespace().next())
                    .map(|s| s.trim_matches('"'))
                    .unwrap_or("");
                if name.is_empty()
                    || exec.is_empty()
                    || name.eq_ignore_ascii_case("OmniPlay")
                    || existing.iter().any(|e| e.title == name)
                {
                    continue;
                }
                let exec_path = PathBuf::from(exec);
                if !exec_path.exists() {
                    continue;
                }
                if store
                    .add(ManualEntry {
                        title: name.to_string(),
                        executable: exec_path,
                        arguments: vec![],
                        working_dir: None,
                        cover: None,
                        description: None,
                        categories: vec!["Imported".into()],
                        profile: "native".into(),
                        proton: None,
                    })
                    .is_ok()
                {
                    added += 1;
                }
            }
        }
    }

    let _ = (&store, &existing);
    if added == 0 {
        Ok("No new game shortcuts found to import.".into())
    } else {
        Ok(format!(
            "Imported {added} game shortcut(s) into your library."
        ))
    }
}

// ---- Updates, autostart, window controls ---------------------------

#[tauri::command]
fn app_version(app: tauri::AppHandle) -> String {
    app.package_info().version.to_string()
}

#[tauri::command]
async fn check_update(app: tauri::AppHandle, channel: String) -> Result<Decision, String> {
    let current = app.package_info().version.to_string();
    let channel = Channel::parse(&channel);
    tauri::async_runtime::spawn_blocking(move || updates::check(&current, channel))
        .await
        .map_err(|e| e.to_string())?
}

#[derive(Clone, Serialize)]
struct UpdateProgress {
    downloaded: u64,
    total: Option<u64>,
    finished: bool,
}

#[tauri::command]
async fn install_update(app: tauri::AppHandle, channel: String) -> Result<(), String> {
    let decision = check_update(app.clone(), channel).await?;
    let manifest_url = match decision {
        Decision::UpdateAvailable { manifest_url, .. } => manifest_url,
        Decision::UpToDate { .. } => return Err("OmniPlay is already up to date.".to_string()),
        Decision::ManualOnly { release_url, .. } => {
            return Err(format!(
                "This release has no signed updater manifest; download it manually: {release_url}"
            ))
        }
    };
    let endpoint = tauri::Url::parse(&manifest_url).map_err(|e| e.to_string())?;
    let updater = app
        .updater_builder()
        .endpoints(vec![endpoint])
        .map_err(|e| e.to_string())?
        .build()
        .map_err(|e| e.to_string())?;
    let update = updater
        .check()
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "The updater found nothing newer to install.".to_string())?;

    let mut downloaded: u64 = 0;
    let progress_app = app.clone();
    let finished_app = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                let _ = progress_app.emit(
                    "update-progress",
                    UpdateProgress {
                        downloaded,
                        total,
                        finished: false,
                    },
                );
            },
            move || {
                let _ = finished_app.emit(
                    "update-progress",
                    UpdateProgress {
                        downloaded: 0,
                        total: None,
                        finished: true,
                    },
                );
            },
        )
        .await
        .map_err(|e| e.to_string())?;
    app.restart();
}

#[tauri::command]
async fn handheld_quick_status() -> Result<handheld_sys::QuickSystemStatus, String> {
    tauri::async_runtime::spawn_blocking(handheld_sys::quick_status)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn handheld_set_brightness(percent: u8) -> Result<u8, String> {
    tauri::async_runtime::spawn_blocking(move || handheld_sys::set_brightness(percent))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn handheld_set_volume(percent: u8, muted: Option<bool>) -> Result<u8, String> {
    tauri::async_runtime::spawn_blocking(move || handheld_sys::set_volume(percent, muted))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn handheld_set_power_mode(mode: String) -> Result<String, String> {
    let parsed = omniplay_core::handheld::parse_power_mode(&mode)
        .ok_or_else(|| format!("Unsupported power mode: {mode}"))?;
    tauri::async_runtime::spawn_blocking(move || handheld_sys::set_power_mode(parsed))
        .await
        .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct HandheldScreenshot {
    path: String,
    gallery_error: Option<String>,
}

#[tauri::command]
async fn handheld_take_screenshot(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
) -> Result<HandheldScreenshot, String> {
    let game_id = state
        .running_game
        .lock()
        .map_err(|e| e.to_string())?
        .as_ref()
        .map(|g| g.id.clone());
    tauri::async_runtime::spawn_blocking(move || {
        static CAPTURE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _capture = CAPTURE
            .try_lock()
            .map_err(|_| "A screenshot is already being taken.".to_string())?;

        struct RestoreWindow {
            window: tauri::WebviewWindow,
            fullscreen: bool,
            always_on_top: bool,
        }
        impl Drop for RestoreWindow {
            fn drop(&mut self) {
                let _ = self.window.unminimize();
                let _ = self.window.show();
                if self.fullscreen && !self.window.is_fullscreen().unwrap_or(false) {
                    let _ = self.window.set_fullscreen(true);
                }
                if self.always_on_top {
                    let _ = self.window.set_always_on_top(true);
                }
                let _ = self.window.set_focus();
            }
        }

        let restore = if game_id.is_some() {
            app.get_webview_window("main")
                .filter(|w| w.is_visible().unwrap_or(true) && !w.is_minimized().unwrap_or(false))
                .map(|window| RestoreWindow {
                    fullscreen: window.is_fullscreen().unwrap_or(false),
                    always_on_top: window.is_always_on_top().unwrap_or(false),
                    window,
                })
        } else {
            None
        };
        if let Some(r) = &restore {
            let _ = r.window.set_always_on_top(false);
            r.window.minimize().map_err(|e| e.to_string())?;
            // Give the window manager time to reveal and repaint the game.
            std::thread::sleep(std::time::Duration::from_millis(500));
        }

        let result = handheld_sys::take_screenshot();
        drop(restore);
        let path = result?;
        let gallery_error = game_id.and_then(|id| {
            screenshots::add_capture_to_gallery(&id, Path::new(&path), &omniplay_core::config_dir())
                .err()
                .map(|e| e.to_string())
        });
        Ok(HandheldScreenshot {
            path,
            gallery_error,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn handheld_bring_to_front(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_always_on_top(true);
        let _ = win.set_focus();
    }
    Ok(())
}

#[tauri::command]
fn handheld_resume_game(app: tauri::AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_always_on_top(false);
        let _ = win.minimize();
    }
    Ok(())
}

#[tauri::command]
fn get_boot_flags(state: State<'_, AppState>) -> omniplay_core::handheld::BootArgs {
    state.boot_args.clone()
}

#[tauri::command]
fn detect_handheld_device(state: State<'_, AppState>) -> omniplay_core::handheld::HandheldProfile {
    state.handheld_profile.clone()
}

#[tauri::command]
fn autostart_status(app: tauri::AppHandle) -> Result<bool, String> {
    app.autolaunch().is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
fn autostart_set(app: tauri::AppHandle, enabled: bool) -> Result<bool, String> {
    profiles_cmd::check_settings_allowed()?;
    let manager = app.autolaunch();
    if enabled {
        manager.enable().map_err(|e| e.to_string())?;
    } else {
        manager.disable().map_err(|e| e.to_string())?;
    }
    manager.is_enabled().map_err(|e| e.to_string())
}

fn main_window(app: &tauri::AppHandle) -> Result<tauri::WebviewWindow, String> {
    app.get_webview_window("main")
        .ok_or_else(|| "main window not found".to_string())
}

#[tauri::command]
fn window_close(app: tauri::AppHandle) -> Result<(), String> {
    let cfg = AppConfig::load();
    let should_stop = app
        .state::<AppState>()
        .steam_lifecycle
        .lock()
        .map(|lc| lc.should_shutdown_after_session(&cfg.steam_background))
        .unwrap_or(false);
    if should_stop {
        if let Some(install) = steam_client::detect_steam_client() {
            let cmd = steam_client::shutdown_command_for(std::env::consts::OS, &install);
            let mut proc = std::process::Command::new(&cmd.program);
            proc.args(&cmd.args);
            let _ = proc.spawn();
        }
    }
    main_window(&app)?.close().map_err(|e| e.to_string())
}

#[tauri::command]
fn window_minimize(app: tauri::AppHandle) -> Result<(), String> {
    main_window(&app)?.minimize().map_err(|e| e.to_string())
}

#[tauri::command]
fn window_toggle_fullscreen(app: tauri::AppHandle) -> Result<bool, String> {
    let window = main_window(&app)?;
    let next = !window.is_fullscreen().map_err(|e| e.to_string())?;
    window.set_fullscreen(next).map_err(|e| e.to_string())?;
    Ok(next)
}

#[tauri::command]
fn window_set_fullscreen(app: tauri::AppHandle, fullscreen: bool) -> Result<bool, String> {
    let window = main_window(&app)?;
    window
        .set_fullscreen(fullscreen)
        .map_err(|e| e.to_string())?;
    Ok(fullscreen)
}

#[tauri::command]
fn window_is_fullscreen(app: tauri::AppHandle) -> Result<bool, String> {
    main_window(&app)?
        .is_fullscreen()
        .map_err(|e| e.to_string())
}

// ---- Xbox Cloud Gaming (Game Pass), Free Games & Console Power -----

#[derive(Serialize)]
struct XboxEcosystemStatus {
    xodus_installed: bool,
    openxcloud_installed: bool,
    greenlight_installed: bool,
}

#[tauri::command]
fn detect_xbox_ecosystem() -> XboxEcosystemStatus {
    XboxEcosystemStatus {
        xodus_installed: backends::find_on_path("xodus-cli").is_some()
            || backends::find_on_path("xodus-service").is_some()
            || backends::find_on_path("xodus").is_some(),
        openxcloud_installed: backends::find_on_path("openxcloud").is_some(),
        greenlight_installed: backends::find_on_path("greenlight").is_some(),
    }
}

#[tauri::command]
async fn launch_xbox_cloud(app: tauri::AppHandle, url: Option<String>) -> Result<String, String> {
    profiles_cmd::check_store_allowed()?;
    let target = url
        .as_deref()
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .unwrap_or("https://www.xbox.com/play");
    let parsed = tauri::Url::parse(target).map_err(|e| e.to_string())?;
    let valid_host = parsed.scheme() == "https" && parsed.host_str() == Some("www.xbox.com");
    let valid_path = parsed.path() == "/play" || parsed.path().starts_with("/play/");
    if !valid_host || !valid_path {
        return Err("Refusing to open non-Xbox Cloud Gaming URL.".into());
    }
    if let Some(existing) = app.get_webview_window("xbox-cloud") {
        let _ = existing.close();
    }
    WebviewWindowBuilder::new(&app, "xbox-cloud", WebviewUrl::External(parsed))
        .title("Xbox Cloud Gaming — OmniPlay")
        .inner_size(1280.0, 800.0)
        .resizable(true)
        .center()
        .focused(true)
        .build()
        .map_err(|e| format!("Could not open Xbox Cloud Gaming: {e}"))?;
    Ok("Xbox Cloud Gaming opened!".into())
}

#[tauri::command]
async fn playtime_stats(
    state: State<'_, AppState>,
) -> Result<omniplay_core::sessions::PlaytimeStats, String> {
    let games = state
        .library
        .lock()
        .map_err(|_| "Library is busy".to_string())?
        .games
        .clone();
    tauri::async_runtime::spawn_blocking(move || {
        omniplay_core::sessions::stats_snapshot_active_profile(&games)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
async fn fetch_game_hltb(
    title: String,
    force_refresh: Option<bool>,
) -> Result<Option<HltbEntry>, String> {
    let force = force_refresh.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || hltb::fetch_hltb(&title, force))
        .await
        .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, serde::Serialize)]
struct RetroAchievementsStatus {
    configured: bool,
    username: String,
}

#[tauri::command]
fn get_retroachievements_status() -> RetroAchievementsStatus {
    let cfg = AppConfig::load();
    let username = cfg.retroachievements_username().unwrap_or_default();
    let configured = !username.is_empty() && cfg.retroachievements_api_key().is_some();
    RetroAchievementsStatus {
        configured,
        username,
    }
}

#[tauri::command]
fn save_retroachievements_credentials(
    username: String,
    api_key: String,
    clear: Option<bool>,
) -> Result<RetroAchievementsStatus, String> {
    profiles_cmd::check_settings_allowed()?;
    let mut cfg = AppConfig::load();
    if clear.unwrap_or(false) {
        cfg.retroachievements_username = None;
        cfg.retroachievements_api_key = None;
    } else {
        let u = username.trim().to_string();
        let k = api_key.trim().to_string();
        cfg.retroachievements_username = (!u.is_empty()).then_some(u);
        if !k.is_empty() {
            cfg.retroachievements_api_key = Some(k);
        }
    }
    cfg.save().map_err(|e| e.to_string())?;
    let username = cfg.retroachievements_username().unwrap_or_default();
    let configured = !username.is_empty() && cfg.retroachievements_api_key().is_some();
    Ok(RetroAchievementsStatus {
        configured,
        username,
    })
}

#[tauri::command]
async fn fetch_game_achievements(
    state: State<'_, AppState>,
    id: String,
    force_refresh: Option<bool>,
) -> Result<GameAchievementsSummary, String> {
    let game = {
        let guard = state.library.lock().map_err(|e| e.to_string())?;
        guard
            .games
            .iter()
            .find(|g| g.id == id)
            .cloned()
            .ok_or_else(|| format!("Game not found: {id}"))?
    };
    let force = force_refresh.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || achievements::fetch_achievements(&game, force))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn list_game_screenshots(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<ScreenshotEntry>, String> {
    let game = {
        let guard = state.library.lock().map_err(|e| e.to_string())?;
        guard
            .games
            .iter()
            .find(|g| g.id == id)
            .cloned()
            .ok_or_else(|| format!("Game not found: {id}"))?
    };
    tauri::async_runtime::spawn_blocking(move || {
        let steam_roots = steam::SteamConnector::detect_roots();
        let config_dir = omniplay_core::config_dir();
        screenshots::collect_screenshots(&game, &steam_roots, &config_dir)
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn import_game_screenshot(id: String, path: String) -> Result<ScreenshotEntry, String> {
    let config_dir = omniplay_core::config_dir();
    screenshots::import_screenshot(&id, Path::new(&path), &config_dir).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct FreeGameOffer {
    title: String,
    store: String,
    image: Option<String>,
    url: String,
    end_date: Option<String>,
    active_now: bool,
}

#[tauri::command]
async fn fetch_free_games() -> Result<Vec<FreeGameOffer>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let endpoint =
            "https://store-site-backend-static.ak.epicgames.com/freeGamesPromotions?locale=en-US";
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(std::time::Duration::from_secs(12)))
            .build()
            .new_agent();
        let mut resp = agent
            .get(endpoint)
            .header("User-Agent", "OmniPlay/0.13")
            .call()
            .map_err(|e| format!("Could not reach Epic Free Games API: {e}"))?;
        let text = resp
            .body_mut()
            .read_to_string()
            .map_err(|e| e.to_string())?;
        let json: serde_json::Value =
            serde_json::from_str(&text).map_err(|e| format!("Invalid free games JSON: {e}"))?;
        let elements = json
            .pointer("/data/Catalog/searchStore/elements")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        let mut offers = Vec::new();
        for el in elements {
            let title = el
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if title.is_empty() {
                continue;
            }
            let current_promo = el.pointer("/promotions/promotionalOffers/0/promotionalOffers/0");
            let upcoming_promo =
                el.pointer("/promotions/upcomingPromotionalOffers/0/promotionalOffers/0");
            let is_free_now = current_promo
                .and_then(|p| p.pointer("/discountSetting/discountPercentage"))
                .and_then(|v| v.as_u64())
                == Some(0);
            let is_free_soon = upcoming_promo
                .and_then(|p| p.pointer("/discountSetting/discountPercentage"))
                .and_then(|v| v.as_u64())
                == Some(0);
            if !is_free_now && !is_free_soon {
                continue;
            }
            let end_date = if is_free_now {
                current_promo
                    .and_then(|p| p.get("endDate"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.chars().take(10).collect())
            } else {
                upcoming_promo
                    .and_then(|p| p.get("startDate"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.chars().take(10).collect())
            };
            let image = el
                .get("keyImages")
                .and_then(|v| v.as_array())
                .and_then(|arr| {
                    arr.iter()
                        .find(|img| {
                            matches!(
                                img.get("type").and_then(|t| t.as_str()),
                                Some("OfferImageWide" | "Thumbnail" | "DieselStoreFrontWide")
                            )
                        })
                        .or_else(|| arr.first())
                })
                .and_then(|img| img.get("url"))
                .and_then(|u| u.as_str())
                .map(str::to_string);
            let slug = el
                .get("productSlug")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    el.pointer("/catalogNs/mappings/0/pageSlug")
                        .and_then(|v| v.as_str())
                })
                .unwrap_or("");
            let url = if slug.is_empty() {
                "https://store.epicgames.com/free-games".to_string()
            } else {
                format!("https://store.epicgames.com/p/{slug}")
            };
            offers.push(FreeGameOffer {
                title,
                store: "Epic Games".into(),
                image,
                url,
                end_date,
                active_now: is_free_now,
            });
        }
        Ok(offers)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn system_power_action(action: String) -> Result<String, String> {
    let act = action.trim().to_ascii_lowercase();
    match act.as_str() {
        "sleep" => {
            #[cfg(target_os = "windows")]
            {
                let mut cmd = std::process::Command::new("rundll32.exe");
                cmd.args(["powrprof.dll,SetSuspendState", "0,1,0"]);
                backends::hide_console(&mut cmd);
                cmd.spawn().map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("systemctl")
                    .arg("suspend")
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "macos")]
            {
                std::process::Command::new("pmset")
                    .arg("sleepnow")
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
            Ok("Putting system to sleep…".into())
        }
        "restart" => {
            #[cfg(target_os = "windows")]
            {
                let mut cmd = std::process::Command::new("shutdown");
                cmd.args(["/r", "/t", "3"]);
                backends::hide_console(&mut cmd);
                cmd.spawn().map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("systemctl")
                    .arg("reboot")
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "macos")]
            {
                std::process::Command::new("osascript")
                    .args(["-e", "tell app \"System Events\" to restart"])
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
            Ok("Restarting system…".into())
        }
        "shutdown" => {
            #[cfg(target_os = "windows")]
            {
                let mut cmd = std::process::Command::new("shutdown");
                cmd.args(["/s", "/t", "3"]);
                backends::hide_console(&mut cmd);
                cmd.spawn().map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "linux")]
            {
                std::process::Command::new("systemctl")
                    .arg("poweroff")
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
            #[cfg(target_os = "macos")]
            {
                std::process::Command::new("osascript")
                    .args(["-e", "tell app \"System Events\" to shut down"])
                    .spawn()
                    .map_err(|e| e.to_string())?;
            }
            Ok("Shutting down system…".into())
        }
        _ => Err("Unknown power action.".into()),
    }
}

#[tauri::command]
fn open_external_url(url: String) -> Result<String, String> {
    profiles_cmd::check_store_allowed()?;
    if !launch::is_safe_uri(&url) {
        return Err("Refusing to open unsafe URL.".into());
    }
    let command = launch::uri_command_for(&url, std::env::consts::OS);
    std::process::Command::new(&command.program)
        .args(&command.args)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok("Opened in browser.".into())
}

fn main() {
    tauri::Builder::default()
        .manage(AppState::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .args(["--big-picture"])
                .build(),
        )
        .setup(|app| {
            let boot = app.state::<AppState>().boot_args.clone();
            if boot.big_picture && !boot.windowed {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.set_fullscreen(true);
                    let _ = win.set_focus();
                }
            }
            let cfg = AppConfig::load();
            if cfg.steam_background.enabled && cfg.steam_background.start_on_launch {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    let st = handle.state::<AppState>();
                    let _ = ensure_steam_running_silently(&handle, &st);
                });
            }
            profiles_cmd::spawn_time_guard(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            cloud_saves_cmd::cloud_saves_status,
            cloud_saves_cmd::cloud_saves_set_enabled,
            cloud_saves_cmd::cloud_saves_set_path,
            cloud_saves_cmd::cloud_saves_sync,
            cloud_saves_cmd::cloud_saves_restore_backup,
            collections_cmd::collections_list,
            collections_cmd::collections_create,
            collections_cmd::collections_update,
            collections_cmd::collections_delete,
            collections_cmd::collections_move,
            profiles_cmd::profiles_snapshot,
            profiles_cmd::profiles_switch,
            profiles_cmd::profiles_create,
            profiles_cmd::profiles_update,
            profiles_cmd::profiles_delete,
            profiles_cmd::profiles_set_parental,
            profiles_cmd::profiles_set_admin_pin,
            profiles_cmd::profiles_verify_admin_pin,
            profiles_cmd::profiles_save_prefs,
            profiles_cmd::profiles_blocked_games,
            profiles_cmd::profiles_time_status,
            profiles_cmd::profiles_check_game,
            profiles_cmd::profiles_session_started,
            profiles_cmd::profiles_session_ended,
            scan_library,
            scan_report,
            get_config,
            save_config,
            save_store_key,
            get_game_options,
            save_game_options,
            controller_presets,
            controller_preset_profile,
            get_default_controller_profile,
            save_default_controller_profile,
            store_connect,
            store_connect_code,
            store_disconnect,
            install_backend,
            steam_status,
            steam_start_hidden,
            steam_shutdown,
            steam_install_progress,
            steamcmd_open_login,
            install_game,
            cancel_download,
            uninstall_game,
            add_manual_game,
            remove_manual_game,
            proton_builds,
            install_ge_proton,
            runner_inventory,
            ge_proton_releases,
            install_ge_proton_release,
            remove_ge_proton,
            game_shader_cache,
            clear_game_shader_cache,
            shared_shader_caches,
            clear_shared_shader_caches,
            fetch_protondb,
            launch_game,
            pick_executable,
            pick_folder,
            pick_image,
            search_artwork,
            set_game_artwork,
            import_local_artwork,
            auto_fetch_artwork,
            gaming_mode_status,
            gaming_mode_toggle,
            get_running_game,
            stop_running_game,
            handheld_recommendation,
            pick_random_game,
            scan_emulators,
            detect_emulators,
            launch_rom,
            emulation_overview,
            emulation_game_options,
            set_system_emulator,
            set_game_emulator,
            fetch_rom_artwork,
            list_recomp,
            recomp_catalog,
            add_recomp,
            remove_recomp,
            scan_recomp_folder,
            storage_report,
            clean_orphan_prefixes,
            wine_prefix_status,
            reset_wine_prefix,
            install_prefix_runtimes,
            backup_saves,
            wol_wake,
            launch_moonlight,
            streaming_cmd::streaming_overview,
            streaming_cmd::streaming_generate_pin,
            streaming_cmd::streaming_save_host,
            streaming_cmd::streaming_delete_host,
            streaming_cmd::streaming_pair_host,
            streaming_cmd::streaming_list_apps,
            streaming_cmd::streaming_launch,
            streaming_cmd::streaming_wake_host,
            streaming_cmd::streaming_sunshine_preview,
            streaming_cmd::streaming_sunshine_export,
            streaming_cmd::streaming_sunshine_clean,
            import_os_shortcuts,
            detect_xbox_ecosystem,
            launch_xbox_cloud,
            playtime_stats,
            fetch_game_hltb,
            fetch_game_achievements,
            get_retroachievements_status,
            save_retroachievements_credentials,
            list_game_screenshots,
            import_game_screenshot,
            fetch_free_games,
            system_power_action,
            open_external_url,
            app_version,
            check_update,
            install_update,
            handheld_quick_status,
            handheld_set_brightness,
            handheld_set_volume,
            handheld_set_power_mode,
            handheld_hw_sys::handheld_hw_status,
            handheld_hw_sys::handheld_set_hw_config,
            handheld_hw_sys::handheld_set_tdp,
            handheld_hw_sys::handheld_restore_tdp,
            handheld_take_screenshot,
            handheld_bring_to_front,
            handheld_resume_game,
            get_boot_flags,
            detect_handheld_device,
            autostart_status,
            autostart_set,
            window_close,
            window_minimize,
            window_toggle_fullscreen,
            window_set_fullscreen,
            window_is_fullscreen,
            list_launch_logs,
            read_launch_log,
            clear_launch_logs
        ])
        .build(tauri::generate_context!())
        .expect("error while building OmniPlay")
        .run(|app_handle, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                let st = app_handle.state::<AppState>();
                handheld_hw_sys::restore_on_app_exit(&st.handheld_profile);
            }
        });
}

// ---- Wine/Proton prefix health and Epic prerequisites --------------

/// Describe the runner behind a compatibility layer, for prefix stamps.
fn compat_runner_stamp(compat: &Compat, wine_program: &str) -> Option<wine_compat::RunnerStamp> {
    match compat {
        Compat::None => None,
        Compat::Wine { .. } => Some(wine_compat::RunnerStamp {
            kind: "wine".into(),
            runner: wine_program.to_string(),
        }),
        Compat::Proton { proton, .. } => Some(wine_compat::RunnerStamp {
            kind: "proton".into(),
            runner: proton
                .parent()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| proton.display().to_string()),
        }),
        Compat::Umu { proton_dir, .. } => Some(wine_compat::RunnerStamp {
            kind: "proton".into(),
            runner: proton_dir
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "GE-Proton".to_string()),
        }),
    }
}

/// Environment that makes Wine/Proton report missing modules.
fn apply_diagnostics_env(cmd: &mut std::process::Command) {
    cmd.env("WINEDEBUG", "warn+module,err+module,+loaddll");
    cmd.env("PROTON_LOG", "1");
}

/// Pass the umu id of an Epic game so protonfixes can apply game fixes.
fn apply_umu_game_id(compat: &Compat, store_id: &str, env: &mut [(String, String)]) {
    if !matches!(compat, Compat::Umu { .. }) {
        return;
    }
    if let Some(id) = wine_compat::umu_id_for_epic(store_id) {
        for (k, v) in env.iter_mut() {
            if k == "GAMEID" {
                *v = id.clone();
            }
        }
    }
}

#[derive(Clone, Serialize)]
struct PrefixNotice {
    id: String,
    title: String,
    kind: String,
    message: String,
}

fn emit_prefix_notice(app: &tauri::AppHandle, id: &str, title: &str, kind: &str, message: &str) {
    let _ = app.emit(
        "prefix-notice",
        PrefixNotice {
            id: id.to_string(),
            title: title.to_string(),
            kind: kind.to_string(),
            message: message.to_string(),
        },
    );
}

/// Run a Windows program inside the game's prefix with the same
/// compatibility layer as the game, and wait for it.
#[allow(clippy::too_many_arguments)]
fn run_in_prefix(
    compat: &Compat,
    wrapper: &[String],
    env: &[(String, String)],
    wine_program: &str,
    exe: &Path,
    args: &[String],
    timeout: Duration,
) -> Result<(Option<i32>, String), String> {
    let mut cmd = if let Compat::Wine { prefix } = compat {
        let mut c = std::process::Command::new(wine_program);
        c.arg(exe);
        c.env("WINEPREFIX", prefix);
        c
    } else {
        let mut words = wrapper.to_vec();
        if words.is_empty() {
            return Err("No Proton or Wine runner available".into());
        }
        let program = words.remove(0);
        let mut c = std::process::Command::new(program);
        c.args(&words);
        c.arg(exe);
        c
    };
    cmd.args(args);
    for (k, v) in env {
        cmd.env(k, v);
    }
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    backends::hide_console(&mut cmd);
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let out = Arc::new(Mutex::new(String::new()));
    let mut readers = Vec::new();
    for stream in [
        child
            .stdout
            .take()
            .map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
        child
            .stderr
            .take()
            .map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
    ]
    .into_iter()
    .flatten()
    {
        let out = out.clone();
        readers.push(std::thread::spawn(move || {
            use std::io::Read;
            let mut s = stream;
            let mut buf = Vec::new();
            let _ = s.read_to_end(&mut buf);
            if let Ok(mut o) = out.lock() {
                o.push_str(&String::from_utf8_lossy(&buf));
            }
        }));
    }
    let deadline = Instant::now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Ok(st.code()),
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                break Err("timed out".to_string());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(500)),
            Err(e) => break Err(e.to_string()),
        }
    };
    for r in readers {
        let _ = r.join();
    }
    let text = out.lock().map(|o| o.clone()).unwrap_or_default();
    status.map(|code| (code, text))
}

/// Before an Epic game starts on Linux: warn about a prefix prepared
/// by another runner, install the game's prerequisites once per
/// prefix, and stamp the prefix with the runner used.
#[allow(clippy::too_many_arguments)]
fn prepare_epic_prefix(
    app: &tauri::AppHandle,
    game_id: &str,
    title: &str,
    store_id: &str,
    prefix: &Path,
    compat: &Compat,
    wrapper: &[String],
    env: &[(String, String)],
    wine_program: &str,
    stamp: Option<&wine_compat::RunnerStamp>,
) {
    if let Some(stamp) = stamp {
        let status = wine_compat::inspect_prefix(
            prefix,
            &stamp.kind,
            &stamp.runner,
            &wine_compat::backups_root(),
            game_id,
        );
        if status.mismatch {
            let reason = status.reason.unwrap_or_default();
            epic_launch::append_diagnostic(game_id, &[format!("prefix warning: {reason}")]);
            emit_prefix_notice(app, game_id, title, "mismatch", &reason);
        }
    }

    if let Some((prereq, install_dir)) = wine_compat::find_prerequisite(store_id) {
        if wine_compat::is_supported_prerequisite(&prereq)
            && !wine_compat::prerequisite_done(prefix, store_id, &prereq)
        {
            let installer = wine_compat::prerequisite_installer(&install_dir, &prereq);
            if !installer.is_file() {
                let msg = format!("Prerequisite installer not found: {}", installer.display());
                epic_launch::append_diagnostic(game_id, std::slice::from_ref(&msg));
                emit_prefix_notice(app, game_id, title, "prereq-failed", &msg);
            } else {
                emit_prefix_notice(
                    app,
                    game_id,
                    title,
                    "prereq-start",
                    &format!("Installing prerequisites: {}", prereq.name),
                );
                let args = wine_compat::installer_args(&prereq);
                epic_launch::append_diagnostic(
                    game_id,
                    &[format!(
                        "prerequisites: running {} {}",
                        installer.display(),
                        args.join(" ")
                    )],
                );
                let result = run_in_prefix(
                    compat,
                    wrapper,
                    env,
                    wine_program,
                    &installer,
                    &args,
                    Duration::from_secs(15 * 60),
                );
                match result {
                    Ok((code, output)) if wine_compat::installer_succeeded(code) => {
                        let _ = wine_compat::mark_prerequisite_done(prefix, store_id, &prereq);
                        epic_launch::append_diagnostic(
                            game_id,
                            &[format!("prerequisites: {} installed", prereq.name)],
                        );
                        emit_prefix_notice(
                            app,
                            game_id,
                            title,
                            "prereq-done",
                            &format!("Prerequisites installed: {}", prereq.name),
                        );
                        let _ = output;
                    }
                    Ok((code, output)) => {
                        let tail: Vec<&str> = output.lines().rev().take(8).collect();
                        let msg = format!(
                            "Prerequisite installer {} failed (exit code {})",
                            prereq.name,
                            code.map(|c| c.to_string())
                                .unwrap_or_else(|| "signal".into())
                        );
                        let mut lines = vec![format!("prerequisites: {msg}")];
                        lines.extend(tail.into_iter().rev().map(str::to_string));
                        epic_launch::append_diagnostic(game_id, &lines);
                        emit_prefix_notice(app, game_id, title, "prereq-failed", &msg);
                    }
                    Err(e) => {
                        let msg =
                            format!("Prerequisite installer {} could not run: {e}", prereq.name);
                        epic_launch::append_diagnostic(game_id, &[format!("prerequisites: {msg}")]);
                        emit_prefix_notice(app, game_id, title, "prereq-failed", &msg);
                    }
                }
            }
        }
    }

    if let Some(stamp) = stamp {
        wine_compat::write_runner_stamp(prefix, stamp);
    }
}

/// Prefix of a library game, with the runner that would launch it.
type PrefixRunner = (
    Game,
    PathBuf,
    Option<wine_compat::RunnerStamp>,
    Compat,
    Vec<String>,
    Vec<(String, String)>,
    String,
);

fn game_prefix_and_runner(state: &AppState, id: &str) -> Result<PrefixRunner, String> {
    let game = find_game_in_state(state, id).ok_or_else(|| format!("Unknown game: {id}"))?;
    let cfg = AppConfig::load();
    let options = GameOptionsStore::load()
        .get(id)
        .with_default_controller(cfg.default_controller_profile.as_ref());
    let roots = steam::SteamConnector::detect_roots();
    let all_runners = runners::detect_runners(&roots);
    let builds = proton_builds_with_runners(&roots, &all_runners);
    let chosen_runner = runners::effective_runner(
        &all_runners,
        options.proton.as_deref(),
        cfg.default_proton.as_deref(),
    );
    let wine_runner = chosen_runner
        .as_ref()
        .filter(|r| r.kind == runners::RunnerKind::Wine)
        .map(|r| r.path.display().to_string());
    let chosen_proton = chosen_runner
        .as_ref()
        .filter(|r| r.kind == runners::RunnerKind::Proton)
        .map(|r| r.id.clone());
    let wanted = chosen_proton.or_else(|| {
        options
            .proton
            .clone()
            .filter(|s| !s.is_empty() && !s.starts_with(runners::WINE_ID_PREFIX))
            .or_else(|| {
                cfg.default_proton
                    .clone()
                    .filter(|s| !s.starts_with(runners::WINE_ID_PREFIX))
            })
    });
    let prefix = game_prefix(&game, &options);
    let mut compat = build_linux_compat(
        game.store,
        wanted.as_deref(),
        prefix.clone(),
        &roots,
        &builds,
    );
    if cfg!(target_os = "linux") && wine_runner.is_some() {
        compat = Compat::Wine {
            prefix: prefix.clone(),
        };
    }
    let wine_program = wine_runner.unwrap_or_else(|| "wine".to_string());
    let (wrapper, env) = compat.wrapper_and_env(&game.id);
    let stamp = compat_runner_stamp(&compat, &wine_program);
    Ok((game, prefix, stamp, compat, wrapper, env, wine_program))
}

#[derive(Serialize)]
struct PrefixInfo {
    #[serde(flatten)]
    status: wine_compat::PrefixStatus,
    supported: bool,
    prerequisite: Option<String>,
    prerequisite_done: bool,
    winetricks: bool,
}

#[tauri::command]
fn wine_prefix_status(state: State<'_, AppState>, id: String) -> Result<PrefixInfo, String> {
    let (game, prefix, stamp, ..) = game_prefix_and_runner(&state, &id)?;
    let supported = cfg!(target_os = "linux") && stamp.is_some();
    let status = match &stamp {
        Some(s) if supported => wine_compat::inspect_prefix(
            &prefix,
            &s.kind,
            &s.runner,
            &wine_compat::backups_root(),
            &game.id,
        ),
        _ => wine_compat::PrefixStatus {
            prefix: prefix.display().to_string(),
            ..Default::default()
        },
    };
    let prereq = game
        .store_id
        .as_deref()
        .filter(|_| game.store == Store::Epic)
        .and_then(wine_compat::find_prerequisite);
    let done = prereq
        .as_ref()
        .map(|(p, _)| {
            wine_compat::prerequisite_done(&prefix, game.store_id.as_deref().unwrap_or(""), p)
        })
        .unwrap_or(false);
    Ok(PrefixInfo {
        status,
        supported,
        prerequisite: prereq.map(|(p, _)| p.name),
        prerequisite_done: done,
        winetricks: backends::find_on_path("winetricks").is_some()
            || backends::find_on_path("protontricks").is_some(),
    })
}

#[tauri::command]
async fn reset_wine_prefix(state: State<'_, AppState>, id: String) -> Result<String, String> {
    if !cfg!(target_os = "linux") {
        return Err("Wine prefixes are only used on Linux.".into());
    }
    let (game, prefix, ..) = game_prefix_and_runner(&state, &id)?;
    if state
        .running_game
        .lock()
        .map(|r| r.as_ref().is_some_and(|g| g.id == game.id))
        .unwrap_or(false)
    {
        return Err("Close the game before resetting its prefix.".into());
    }
    let backup = wine_compat::reset_prefix(&prefix, &wine_compat::backups_root(), &game.id)
        .map_err(|e| format!("Could not reset the prefix: {e}"))?;
    epic_launch::append_diagnostic(
        &game.id,
        &[format!("prefix reset; backup: {}", backup.display())],
    );
    Ok(backup.display().to_string())
}

/// Install common runtimes (Visual C++ 2015-2022, both architectures)
/// into the game prefix with winetricks, or protontricks-style through
/// the prefix's Wine.
#[tauri::command]
async fn install_prefix_runtimes(state: State<'_, AppState>, id: String) -> Result<String, String> {
    if !cfg!(target_os = "linux") {
        return Err("This action is only available on Linux.".into());
    }
    let (game, prefix, _, compat, _, _, wine_program) = game_prefix_and_runner(&state, &id)?;
    tauri::async_runtime::spawn_blocking(move || {
        std::fs::create_dir_all(&prefix).ok();
        let wine_prefix = match &compat {
            Compat::Wine { .. } => prefix.clone(),
            _ => prefix.join("pfx"),
        };
        let mut cmd;
        if let Some(wt) = backends::find_on_path("winetricks") {
            cmd = std::process::Command::new(wt);
            cmd.env("WINEPREFIX", &wine_prefix);
            // Use the Wine bundled with the Proton build when possible.
            if let Compat::Proton { proton, .. } = &compat {
                if let Some(dir) = proton.parent() {
                    for sub in ["files/bin/wine", "dist/bin/wine"] {
                        let w = dir.join(sub);
                        if w.is_file() {
                            cmd.env("WINE", &w);
                            if let Some(ws) = w.parent().map(|b| b.join("wineserver")) {
                                if ws.is_file() {
                                    cmd.env("WINESERVER", ws);
                                }
                            }
                            break;
                        }
                    }
                }
            } else if wine_program != "wine" {
                cmd.env("WINE", &wine_program);
            }
        } else {
            return Err(
                "winetricks is not installed. Install it (Debian: sudo apt install winetricks) and try again."
                    .to_string(),
            );
        }
        cmd.args(["-q", "vcrun2022"]);
        cmd.stdin(Stdio::null());
        backends::hide_console(&mut cmd);
        let out = cmd.output().map_err(|e| e.to_string())?;
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        let tail: Vec<&str> = text.lines().rev().take(6).collect();
        epic_launch::append_diagnostic(
            &game.id,
            &std::iter::once(format!(
                "winetricks vcrun2022 exit: {}",
                out.status.code().map(|c| c.to_string()).unwrap_or_default()
            ))
            .chain(tail.into_iter().rev().map(str::to_string))
            .collect::<Vec<_>>(),
        );
        if out.status.success() {
            Ok("Visual C++ 2015-2022 runtime installed in the prefix.".to_string())
        } else {
            Err(format!(
                "winetricks failed (exit code {}). See the launch log.",
                out.status.code().map(|c| c.to_string()).unwrap_or_else(|| "signal".into())
            ))
        }
    })
    .await
    .map_err(|e| e.to_string())?
}
