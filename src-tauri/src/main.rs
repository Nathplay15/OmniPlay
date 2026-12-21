//! OmniPlay Tauri shell: exposes the Rust core to the Big Screen UI.
//!
//! Commands: `scan_library` (unified library), `launch_game`,
//! `proton_builds` (Linux), `app_version`, `check_update` and
//! `install_update` (signed OTA updates, see docs/updates.md).
//! The UI in ../ui is plain HTML/CSS/JS, no bundler, so the shell
//! stays light on handhelds.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use omniplay_core::manual::{ManualEntry, ManualStore};
use omniplay_core::model::Library;
use omniplay_core::stores::StoreStatus;
use omniplay_core::updates::{Channel, Decision};
use omniplay_core::{backend_install, launch, proton, scan_all, steam, stores, updates};
use serde::Serialize;
use tauri::{Emitter, Manager};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_updater::UpdaterExt;

/// Whether a file in an extra scan folder counts as a launchable
/// game. Unix: regular file with any execute bit. Windows has no
/// execute bit, and executables there are already matched by their
/// `.exe` extension in the caller, so this only checks it is a
/// regular file. Must stay behind `#[cfg]`: the cfg macro form
/// is a runtime check and would still compile the Unix-only
/// `PermissionsExt` import on Windows, breaking that build.
#[cfg(unix)]
fn is_executable_file(path: &std::path::Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

#[cfg(not(unix))]
fn is_executable_file(path: &std::path::Path) -> bool {
    // No execute bit on Windows; `.exe` is matched by extension in
    // the caller, so only regular files qualify here.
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

#[tauri::command]
fn scan_library() -> Library {
    let (library, _errors) = scan_all();
    library
}

#[derive(Serialize)]
struct ScanReport {
    games: Vec<omniplay_core::model::Game>,
    /// Per-store scan problems, shown in the Stores screen instead
    /// of being swallowed.
    errors: Vec<String>,
    stores: Vec<StoreStatus>,
}

/// Library + store states + scan errors in one call, so the UI can
/// show exactly what connected and what did not.
#[tauri::command]
fn scan_report(extra_folders: Option<Vec<String>>) -> ScanReport {
    let (mut library, errors) = scan_all();
    // Extra scan folders from Settings -> Library: executables found
    // there join the library as manual games (one level deep).
    for folder in extra_folders.unwrap_or_default() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_exe =
                path.extension().map(|e| e == "exe").unwrap_or(false) || is_executable_file(&path);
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
            let mut game = omniplay_core::model::Game::new(
                omniplay_core::model::Store::Manual,
                &format!("folder:{}", path.display()),
                &title,
            );
            game.installed = true;
            game.executable = Some(path);
            library.games.push(game);
        }
    }
    ScanReport {
        stores: stores::store_statuses(&library, &errors),
        errors: errors
            .iter()
            .map(|(store, e)| format!("{}: {e}", store.label()))
            .collect(),
        games: library.games,
    }
}

/// Add a manual game (any executable) from the Stores screen.
#[tauri::command]
fn add_manual_game(title: String, executable: String, profile: String) -> Result<String, String> {
    let title = title.trim().to_string();
    let executable = executable.trim().to_string();
    if title.is_empty() || executable.is_empty() {
        return Err("Give the game a title and the path to its executable.".to_string());
    }
    let path = std::path::PathBuf::from(&executable);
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

/// Open a backend tool's sign-in (Legendary/gogdl/Nile) in a
/// terminal, since those flows are interactive. Returns the exact
/// command so the UI can show it when no terminal could be opened.
#[tauri::command]
fn store_connect(store: String) -> Result<String, String> {
    let command = stores::backend_login_command(&store).ok_or_else(|| {
        "This store has no backend sign-in here; use Rescan, or press Install & connect on its store card."
            .to_string()
    })?;
    let display = command.display();
    let spawned = spawn_in_terminal(&command.program, &command.args);
    match spawned {
        Ok(()) => Ok(format!(
            "Sign-in opened in a terminal ({display}). Finish there, then press Rescan."
        )),
        Err(e) => Err(format!(
            "Could not open a terminal ({e}). Run this yourself, then press Rescan: {display}"
        )),
    }
}

/// GOG sign-in with the authorization code pasted into OmniPlay:
/// runs gogdl auth directly, no terminal needed.
#[tauri::command]
async fn store_connect_code(store: String, code: String) -> Result<String, String> {
    let code = code.trim().to_string();
    if code.is_empty() {
        return Err("Paste the authorization code from the GOG sign-in page first.".to_string());
    }
    let command = stores::backend_login_command_with_code(&store, &code).ok_or_else(|| {
        "Install the store engine first (Install & connect), then paste the code.".to_string()
    })?;
    tauri::async_runtime::spawn_blocking(move || command.run().map_err(|e| e.to_string()))
        .await
        .map_err(|e| e.to_string())??;
    Ok("Signed in. Press Rescan to load your library.".to_string())
}

/// Install a game from OmniPlay itself: backend stores download
/// through their engine in a terminal (progress visible there);
/// Steam installs through its own handler. No official client
/// window is opened for Epic/GOG/Amazon.
#[tauri::command]
fn install_game(id: String) -> Result<String, String> {
    let (library, _errors) = scan_all();
    let game = library
        .games
        .iter()
        .find(|g| g.id == id)
        .ok_or_else(|| format!("unknown game: {id}"))?;
    let store_id = game
        .store_id
        .clone()
        .ok_or_else(|| format!("{} has no store id to install from", game.title))?;
    match game.store {
        omniplay_core::model::Store::Steam => {
            let uri = format!("steam://install/{store_id}");
            let command = launch::uri_command_for(&uri, std::env::consts::OS);
            std::process::Command::new(&command.program)
                .args(&command.args)
                .spawn()
                .map_err(|e| format!("Could not ask Steam to install {}: {e}", game.title))?;
            Ok(format!("Steam is installing {}…", game.title))
        }
        omniplay_core::model::Store::Epic
        | omniplay_core::model::Store::Gog
        | omniplay_core::model::Store::Amazon => {
            let command =
                stores::backend_install_command(game.store, &store_id).ok_or_else(|| {
                    "Install the store engine first (Stores → Install & connect).".to_string()
                })?;
            let display = command.display();
            spawn_in_terminal(&command.program, &command.args).map_err(|e| {
                format!("Could not open a terminal ({e}). Run this yourself: {display}")
            })?;
            Ok(format!(
                "Installing {} through its engine — progress in the terminal, then Rescan.",
                game.title
            ))
        }
        _ => Err(format!(
            "{} installs through its official app; OmniPlay launches it once installed.",
            game.title
        )),
    }
}

#[derive(Serialize, Clone)]
struct BackendProgress {
    store: String,
    downloaded: u64,
    total: u64,
}

/// Download the store's backend engine (Legendary/gogdl/Nile)
/// from its official upstream release into OmniPlay's data
/// folder, checksum-verified. Progress is emitted as
/// "backend-progress" events; the UI then opens sign-in.
#[tauri::command]
async fn install_backend(app: tauri::AppHandle, store: String) -> Result<String, String> {
    let spec = backend_install::spec_for_id(&store)
        .ok_or_else(|| format!("{store} has no downloadable backend engine"))?;
    let store_id = store.clone();
    let path = tauri::async_runtime::spawn_blocking(move || {
        let mut last_percent = u64::MAX;
        backend_install::install_backend(spec.store, &mut |downloaded, total| {
            let percent = if total > 0 {
                downloaded * 100 / total
            } else {
                0
            };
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
        "{} engine installed ({}). Opening sign-in…",
        spec.tool,
        path.display()
    ))
}

fn spawn_in_terminal(program: &str, args: &[String]) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let mut cmd = std::process::Command::new("cmd");
        cmd.args(["/C", "start", "", program]).args(args);
        cmd.spawn().map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        let script = format!(
            "tell application \"Terminal\" to do script \"{} {}\"",
            program,
            args.join(" ")
        );
        std::process::Command::new("osascript")
            .args(["-e", &script])
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        for terminal in ["x-terminal-emulator", "gnome-terminal", "konsole", "xterm"] {
            let mut cmd = std::process::Command::new(terminal);
            cmd.arg("-e").arg(program).args(args);
            if cmd.spawn().is_ok() {
                return Ok(());
            }
        }
        Err("no terminal emulator found".to_string())
    }
}

#[tauri::command]
fn proton_builds() -> Vec<proton::ProtonBuild> {
    let roots = steam::SteamConnector::detect_roots();
    proton::detect_proton_builds(&roots)
}

#[tauri::command]
fn launch_game(id: String) -> Result<String, String> {
    let (library, _errors) = scan_all();
    let game = library
        .games
        .iter()
        .find(|g| g.id == id)
        .ok_or_else(|| format!("unknown game: {id}"))?;
    let roots = steam::SteamConnector::detect_roots();
    let builds = proton::detect_proton_builds(&roots);
    let compat = omniplay_core::config_dir()
        .join("prefixes")
        .join(game.id.replace(':', "-"));
    let command = launch::build_command(game, &builds, proton::umu_available(), Some(compat))
        .ok_or_else(|| {
            format!(
                "OmniPlay does not know how to launch {} on this platform yet.",
                game.title
            )
        })?;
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

#[tauri::command]
fn app_version(app: tauri::AppHandle) -> String {
    app.package_info().version.to_string()
}

/// Ask the core whether a newer OmniPlay exists on the chosen
/// channel. Pure decision logic lives in `omniplay_core::updates`;
/// this only adds the running version and keeps the blocking
/// network call off the async runtime.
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

/// Download, signature-verify and install the update the core
/// selected for this channel, then restart. The endpoint is the
/// exact `latest.json` asset of the chosen release (stable or
/// prerelease); the plugin refuses anything whose signature does
/// not match the public key in tauri.conf.json, and the core has
/// already refused downgrades before we get here.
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

/// Whether OmniPlay starts with the system (Windows registry Run
/// key, macOS LaunchAgent, Linux XDG autostart — handled by
/// tauri-plugin-autostart). The window is fullscreen Big Screen
/// either way; the `--big-screen` argument only marks the launch
/// as a boot launch. See docs/windows-xbox.md for the honest
/// limits around replacing the Xbox launcher on ROG Ally.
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

/// Window controls for the Big Screen UI: the launcher is
/// fullscreen by default, so closing/minimizing must be reachable
/// from inside (guide + top bar), not only from the OS.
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
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .args(["--big-screen"])
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            scan_library,
            scan_report,
            store_connect,
            install_backend,
            store_connect_code,
            install_game,
            add_manual_game,
            proton_builds,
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
