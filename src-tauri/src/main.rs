//! OmniPlay Tauri shell: exposes the Rust core to the Big Screen UI.
//!
//! Store sign-in happens inside a dedicated Tauri webview window
//! (no external terminal popups), downloads stream live progress
//! events directly into the UI, and per-game launch options / app
//! configuration are persisted in Rust so they actually take effect.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use omniplay_core::backends::{self, BackendConnector, Compat, NileLogin};
use omniplay_core::config::{AppConfig, GameOptions, GameOptionsStore};
use omniplay_core::manual::{ManualEntry, ManualStore};
use omniplay_core::metadata::ProtonDbRating;
use omniplay_core::model::{Game, LaunchKind, Library, Store};
use omniplay_core::playtime::PlaytimeStore;
use omniplay_core::stores::StoreStatus;
use omniplay_core::updates::{Channel, Decision};
use omniplay_core::{
    backend_install, geproton, launch, metadata, proton, scan_all_with_refresh, steam, stores,
    updates,
};
use serde::Serialize;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_updater::UpdaterExt;

struct AppState {
    library: Mutex<Library>,
    pending_nile: Mutex<Option<NileLogin>>,
    /// Active download child processes keyed by game id -> child PID.
    downloads: Mutex<HashMap<String, u32>>,
    cancelled: Mutex<HashMap<String, bool>>,
}

impl Default for AppState {
    fn default() -> Self {
        AppState {
            library: Mutex::new(Library::default()),
            pending_nile: Mutex::new(None),
            downloads: Mutex::new(HashMap::new()),
            cancelled: Mutex::new(HashMap::new()),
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
    Ok(ScanReport {
        games: library.games,
        errors: err_strings,
        stores: store_list,
    })
}

// ---- App config & per-game options ---------------------------------

#[tauri::command]
fn get_config() -> AppConfig {
    AppConfig::load()
}

#[tauri::command]
fn save_config(config: AppConfig) -> Result<AppConfig, String> {
    config.save().map_err(|e| e.to_string())?;
    Ok(config)
}

#[tauri::command]
fn save_store_key(store: String, key: String, steam_id: Option<String>) -> Result<String, String> {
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
fn save_game_options(id: String, options: GameOptions) -> Result<String, String> {
    let mut store = GameOptionsStore::load();
    store.set(&id, options).map_err(|e| e.to_string())?;
    Ok("Game options saved.".into())
}

// ---- Manual games --------------------------------------------------

#[tauri::command]
fn add_manual_game(title: String, executable: String, profile: String) -> Result<String, String> {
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
    let connector = BackendConnector::for_id(&store)
        .ok_or_else(|| format!("{store} cannot be disconnected here."))?;
    let label = connector.store.label().to_string();
    tauri::async_runtime::spawn_blocking(move || connector.logout())
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())?;
    Ok(format!("Disconnected from {label}."))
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
    let game = find_game_in_state(&state, &id).ok_or_else(|| format!("Unknown game: {id}"))?;
    let store_id = game
        .store_id
        .clone()
        .ok_or_else(|| format!("{} has no store id to install from.", game.title))?;

    match game.store {
        Store::Steam => {
            let uri = format!("steam://install/{store_id}");
            let command = launch::uri_command_for(&uri, std::env::consts::OS);
            std::process::Command::new(&command.program)
                .args(&command.args)
                .spawn()
                .map_err(|e| format!("Could not ask Steam to install {}: {e}", game.title))?;
            Ok(format!("Steam is installing {}…", game.title))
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
        c.insert(id, true);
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
async fn uninstall_game(state: State<'_, AppState>, id: String) -> Result<String, String> {
    let game = find_game_in_state(&state, &id).ok_or_else(|| format!("Unknown game: {id}"))?;
    match game.store {
        Store::Steam => {
            let store_id = game
                .store_id
                .as_deref()
                .ok_or_else(|| "Missing Steam app id.".to_string())?;
            let uri = format!("steam://uninstall/{store_id}");
            let command = launch::uri_command_for(&uri, std::env::consts::OS);
            std::process::Command::new(&command.program)
                .args(&command.args)
                .spawn()
                .map_err(|e| e.to_string())?;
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

#[tauri::command]
fn proton_builds() -> Vec<proton::ProtonBuild> {
    let roots = steam::SteamConnector::detect_roots();
    proton::detect_proton_builds(&roots)
}

#[tauri::command]
async fn install_ge_proton() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let roots = steam::SteamConnector::detect_roots();
        let root = roots
            .first()
            .cloned()
            .unwrap_or_else(|| omniplay_core::config_dir().join("steam"));
        let release = geproton::fetch_latest_ge().map_err(|e| e.to_string())?;
        let tag = release.tag.clone();
        geproton::install_ge(&release, &root).map_err(|e| e.to_string())?;
        Ok(format!("{tag} installed!"))
    })
    .await
    .map_err(|e| e.to_string())?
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

#[tauri::command]
fn launch_game(state: State<'_, AppState>, id: String) -> Result<String, String> {
    let mut game = find_game_in_state(&state, &id).ok_or_else(|| format!("Unknown game: {id}"))?;
    let cfg = AppConfig::load();
    let options = GameOptionsStore::load().get(&id);
    let roots = steam::SteamConnector::detect_roots();
    let builds = proton::detect_proton_builds(&roots);
    let wanted_proton = options
        .proton
        .as_deref()
        .filter(|s| !s.is_empty())
        .or(cfg.default_proton.as_deref());
    let compat_dir = omniplay_core::config_dir()
        .join("prefixes")
        .join(game.id.replace(':', "-"));

    // Record launch time immediately.
    let mut pt = PlaytimeStore::load(omniplay_core::config_dir().join("playtime.json"));
    pt.record_launch(&game.id, now_unix());
    let _ = pt.save();

    if let Some(connector) = BackendConnector::for_store(game.store) {
        if connector.tool_path().is_some() {
            let compat = build_linux_compat(
                game.store,
                wanted_proton,
                compat_dir.clone(),
                &roots,
                &builds,
            );
            if let Some(bcmd) = connector.launch_command(&game, &compat, &options) {
                bcmd.command().spawn().map_err(|e| {
                    format!("Could not start {} ({}): {e}", game.title, bcmd.display())
                })?;
                return Ok(format!("Launching {}…", game.title));
            }
        }
    }

    // Apply per-game Proton override for Proton/umu games.
    if let Some(p) = wanted_proton {
        match &mut game.launch {
            LaunchKind::Proton { proton } | LaunchKind::Umu { proton } => {
                *proton = Some(p.to_string());
            }
            _ => {}
        }
    }

    let mut command =
        launch::build_command(&game, &builds, proton::umu_available(), Some(compat_dir))
            .ok_or_else(|| {
                format!(
                    "OmniPlay does not know how to launch {} on this platform yet.",
                    game.title
                )
            })?;

    if !matches!(game.launch, LaunchKind::StoreUri { .. }) {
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
    cmd.spawn().map_err(|e| {
        format!(
            "Could not start {} ({} {}): {e}",
            game.title,
            command.program,
            command.args.join(" ")
        )
    })?;
    Ok(format!("Launching {}…", game.title))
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
fn autostart_status(app: tauri::AppHandle) -> Result<bool, String> {
    app.autolaunch().is_enabled().map_err(|e| e.to_string())
}

#[tauri::command]
fn autostart_set(app: tauri::AppHandle, enabled: bool) -> Result<bool, String> {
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

fn main() {
    tauri::Builder::default()
        .manage(AppState::default())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .args(["--big-screen"])
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            scan_library,
            scan_report,
            get_config,
            save_config,
            save_store_key,
            get_game_options,
            save_game_options,
            store_connect,
            store_connect_code,
            store_disconnect,
            install_backend,
            install_game,
            cancel_download,
            uninstall_game,
            add_manual_game,
            remove_manual_game,
            proton_builds,
            install_ge_proton,
            fetch_protondb,
            launch_game,
            app_version,
            check_update,
            install_update,
            autostart_status,
            autostart_set,
            window_close,
            window_minimize,
            window_toggle_fullscreen,
            window_set_fullscreen,
            window_is_fullscreen
        ])
        .run(tauri::generate_context!())
        .expect("error while running OmniPlay");
}
