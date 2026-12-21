//! OmniPlay Tauri shell: exposes the Rust core to the Big Screen UI.
//!
//! Commands: `scan_library` (unified library), `launch_game`,
//! `proton_builds` (Linux). The UI in ../ui is plain HTML/CSS/JS, no
//! bundler, so the shell stays light on handhelds.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use omniplay_core::model::Library;
use omniplay_core::{launch, proton, scan_all, steam};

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

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            scan_library,
            proton_builds,
            launch_game
        ])
        .run(tauri::generate_context!())
        .expect("error while running OmniPlay");
}
