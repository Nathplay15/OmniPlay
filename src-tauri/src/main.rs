//! OmniPlay Tauri shell: exposes the Rust core to the Big Screen UI.
//!
//! Commands: `scan_library` (unified library), `launch_game`,
//! `proton_builds` (Linux), `app_version`, `check_update` and
//! `install_update` (signed OTA updates, see docs/updates.md).
//! The UI in ../ui is plain HTML/CSS/JS, no bundler, so the shell
//! stays light on handhelds.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use omniplay_core::model::Library;
use omniplay_core::updates::{Channel, Decision};
use omniplay_core::{launch, proton, scan_all, steam, updates};
use serde::Serialize;
use tauri::Emitter;
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_updater::UpdaterExt;

#[tauri::command]
fn scan_library() -> Library {
    let (library, _errors) = scan_all();
    library
}

#[tauri::command]
fn proton_builds() -> Vec<proton::ProtonBuild> {
    let roots = steam::SteamConnector::detect_roots();
    proton::detect_proton_builds(&roots)
}

#[tauri::command]
fn launch_game(id: String) -> Result<(), String> {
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
        .ok_or_else(|| "no launch command for this game on this platform".to_string())?;
    let mut cmd = std::process::Command::new(&command.program);
    cmd.args(&command.args);
    if let Some(dir) = &command.working_dir {
        cmd.current_dir(dir);
    }
    for (key, value) in &command.env {
        cmd.env(key, value);
    }
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(())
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
            proton_builds,
            launch_game,
            app_version,
            check_update,
            install_update,
            autostart_status,
            autostart_set
        ])
        .run(tauri::generate_context!())
        .expect("error while running OmniPlay");
}
