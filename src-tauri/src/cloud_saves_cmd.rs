//! Tauri commands and launch/exit lifecycle hooks for Epic & GOG cloud saves.

use omniplay_core::cloud_saves::{
    self, CloudConflict, CloudSaveInfo, CloudSaveStore, CloudSyncOutcome, CloudSyncStatus,
    ConflictResolution, SyncPhase,
};
use omniplay_core::config::GameOptionsStore;
use omniplay_core::model::{Game, Store};
use omniplay_core::users::ProfileStore;
use serde::Serialize;
use std::path::PathBuf;
use tauri::{Emitter, Manager, State};

/// Prefix returned in `launch_game` errors when a pre-launch cloud save
/// conflict pauses launch so the UI can open the resolution dialog instead
/// of showing a generic launch failure toast.
pub const CONFLICT_ERR_PREFIX: &str = "CLOUD_SAVE_CONFLICT:";

#[derive(Clone, Serialize)]
pub struct CloudSavesUpdatedEvent {
    pub id: String,
    pub title: String,
    pub phase: String,
    pub status: CloudSyncStatus,
    pub message: String,
    pub error: Option<String>,
}

#[derive(Clone, Serialize)]
pub struct CloudSavesConflictEvent {
    pub id: String,
    pub title: String,
    pub phase: String,
    pub conflict: CloudConflict,
}

#[derive(Serialize)]
pub struct CloudSyncResponse {
    pub outcome: CloudSyncOutcome,
    pub info: CloudSaveInfo,
}

fn ensure_can_edit() -> Result<(), String> {
    let profiles = ProfileStore::load();
    let profile = profiles.active();
    if profile.is_restricted() && profile.parental.block_settings {
        return Err("Parental controls block settings on this profile.".to_string());
    }
    Ok(())
}

fn find_game(state: &crate::AppState, id: &str) -> Result<Game, String> {
    state
        .library
        .lock()
        .map_err(|_| "Library lock poisoned".to_string())?
        .games
        .iter()
        .find(|g| g.id == id)
        .cloned()
        .ok_or_else(|| format!("Unknown game: {id}"))
}

pub fn compat_dir_for_game(game: &Game) -> PathBuf {
    let options = GameOptionsStore::load().get(&game.id);
    if !options.custom_prefix.trim().is_empty() {
        PathBuf::from(options.custom_prefix.trim())
    } else {
        omniplay_core::config_dir()
            .join("prefixes")
            .join(game.id.replace(':', "-"))
    }
}

fn parse_resolution(raw: Option<&str>) -> Result<Option<ConflictResolution>, String> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some("keep_local") => Ok(Some(ConflictResolution::KeepLocal)),
        Some("use_cloud") => Ok(Some(ConflictResolution::UseCloud)),
        Some("skip") => Ok(Some(ConflictResolution::Skip)),
        Some(other) => Err(format!("Unknown conflict resolution: {other}")),
    }
}

fn emit_outcome(app: &tauri::AppHandle, game: &Game, phase: &str, outcome: &CloudSyncOutcome) {
    match outcome {
        CloudSyncOutcome::Synced { message, .. } => {
            let _ = app.emit(
                "cloud-saves-updated",
                CloudSavesUpdatedEvent {
                    id: game.id.clone(),
                    title: game.title.clone(),
                    phase: phase.to_string(),
                    status: CloudSyncStatus::Synced,
                    message: message.clone(),
                    error: None,
                },
            );
        }
        CloudSyncOutcome::UpToDate { message } => {
            let _ = app.emit(
                "cloud-saves-updated",
                CloudSavesUpdatedEvent {
                    id: game.id.clone(),
                    title: game.title.clone(),
                    phase: phase.to_string(),
                    status: CloudSyncStatus::Synced,
                    message: message.clone(),
                    error: None,
                },
            );
        }
        CloudSyncOutcome::Skipped { .. } => {}
        CloudSyncOutcome::Conflict { conflict } => {
            let _ = app.emit(
                "cloud-saves-conflict",
                CloudSavesConflictEvent {
                    id: game.id.clone(),
                    title: game.title.clone(),
                    phase: phase.to_string(),
                    conflict: conflict.clone(),
                },
            );
        }
        CloudSyncOutcome::Error { message } => {
            let _ = app.emit(
                "cloud-saves-updated",
                CloudSavesUpdatedEvent {
                    id: game.id.clone(),
                    title: game.title.clone(),
                    phase: phase.to_string(),
                    status: CloudSyncStatus::Error,
                    message: message.clone(),
                    error: Some(message.clone()),
                },
            );
        }
    }
}

/// Pre-launch cloud save sync for Epic and GOG games.
///
/// - On a conflict, emits `cloud-saves-conflict` and returns `Err` with
///   `CONFLICT_ERR_PREFIX` so launch pauses until the user chooses.
/// - On a non-conflict error (e.g., offline), emits `cloud-saves-updated`
///   with the error and returns `Ok(())` so the user can still play.
pub async fn sync_before_launch_async(
    app: &tauri::AppHandle,
    game: &Game,
    offline: bool,
) -> Result<(), String> {
    if offline || !matches!(game.store, Store::Epic | Store::Gog) {
        return Ok(());
    }
    let store = CloudSaveStore::load();
    if !store.entry(&game.id).enabled {
        return Ok(());
    }
    let app_clone = app.clone();
    let game_clone = game.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let compat_dir = compat_dir_for_game(&game_clone);
        let outcome = cloud_saves::sync_game_cloud_saves(
            &game_clone,
            SyncPhase::BeforeLaunch,
            None,
            Some(&compat_dir),
        );
        emit_outcome(&app_clone, &game_clone, "before_launch", &outcome);
        match outcome {
            CloudSyncOutcome::Conflict { conflict } => {
                Err(format!("{CONFLICT_ERR_PREFIX}{}", conflict.reason))
            }
            _ => Ok(()),
        }
    })
    .await
    .map_err(|e| format!("Cloud save sync task failed: {e}"))?
}

/// Post-exit cloud save upload in a background thread so `game-exited` is
/// never delayed.
pub fn spawn_post_exit_sync(app: tauri::AppHandle, game_id: String, failed: bool) {
    if failed {
        return;
    }
    std::thread::spawn(move || {
        let st = app.state::<crate::AppState>();
        let Ok(game) = find_game(&st, &game_id) else {
            return;
        };
        if !matches!(game.store, Store::Epic | Store::Gog) {
            return;
        }
        let options = GameOptionsStore::load().get(&game.id);
        if options.offline {
            return;
        }
        let store = CloudSaveStore::load();
        if !store.entry(&game.id).enabled {
            return;
        }
        let compat_dir = compat_dir_for_game(&game);
        let outcome = cloud_saves::sync_game_cloud_saves(
            &game,
            SyncPhase::AfterExit,
            None,
            Some(&compat_dir),
        );
        emit_outcome(&app, &game, "after_exit", &outcome);
    });
}

#[tauri::command]
pub async fn cloud_saves_status(
    state: State<'_, crate::AppState>,
    id: String,
) -> Result<CloudSaveInfo, String> {
    let game = find_game(&state, &id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let store = CloudSaveStore::load();
        let compat_dir = compat_dir_for_game(&game);
        cloud_saves::inspect_game(&game, &store, Some(&compat_dir))
    })
    .await
    .map_err(|e| format!("Cloud save status task failed: {e}"))
}

#[tauri::command]
pub fn cloud_saves_set_enabled(
    state: State<'_, crate::AppState>,
    id: String,
    enabled: bool,
) -> Result<CloudSaveInfo, String> {
    ensure_can_edit()?;
    let game = find_game(&state, &id)?;
    let mut store = CloudSaveStore::load();
    let entry = store.entry_mut(&game.id);
    entry.enabled = enabled;
    if !enabled {
        entry.last_status = CloudSyncStatus::Disabled;
    } else if entry.last_status == CloudSyncStatus::Disabled {
        entry.last_status = if entry.last_sync_unix.is_some() {
            CloudSyncStatus::Synced
        } else {
            CloudSyncStatus::NeverSynced
        };
    }
    store
        .save()
        .map_err(|e| format!("Could not save cloud save settings: {e}"))?;
    let compat_dir = compat_dir_for_game(&game);
    Ok(cloud_saves::inspect_game(&game, &store, Some(&compat_dir)))
}

#[tauri::command]
pub fn cloud_saves_set_path(
    state: State<'_, crate::AppState>,
    id: String,
    custom_path: Option<String>,
    gog_dirname: Option<String>,
) -> Result<CloudSaveInfo, String> {
    ensure_can_edit()?;
    let game = find_game(&state, &id)?;
    let mut store = CloudSaveStore::load();
    let entry = store.entry_mut(&game.id);
    entry.custom_save_path = custom_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    if let Some(dir) = gog_dirname {
        let trimmed = dir.trim();
        entry.gog_dirname = (!trimmed.is_empty()).then(|| trimmed.to_string());
    }
    // Clear stale error when user updates the path.
    entry.last_error = None;
    store
        .save()
        .map_err(|e| format!("Could not save cloud save path: {e}"))?;
    let compat_dir = compat_dir_for_game(&game);
    Ok(cloud_saves::inspect_game(&game, &store, Some(&compat_dir)))
}

#[tauri::command]
pub async fn cloud_saves_sync(
    app: tauri::AppHandle,
    state: State<'_, crate::AppState>,
    id: String,
    resolution: Option<String>,
) -> Result<CloudSyncResponse, String> {
    let game = find_game(&state, &id)?;
    let parsed_resolution = parse_resolution(resolution.as_deref())?;
    let app_clone = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let compat_dir = compat_dir_for_game(&game);
        let outcome = cloud_saves::sync_game_cloud_saves(
            &game,
            SyncPhase::Manual,
            parsed_resolution,
            Some(&compat_dir),
        );
        emit_outcome(&app_clone, &game, "manual", &outcome);
        let store = CloudSaveStore::load();
        let info = cloud_saves::inspect_game(&game, &store, Some(&compat_dir));
        CloudSyncResponse { outcome, info }
    })
    .await
    .map_err(|e| format!("Cloud save sync task failed: {e}"))
}

#[tauri::command]
pub async fn cloud_saves_restore_backup(
    state: State<'_, crate::AppState>,
    id: String,
    backup_id: String,
) -> Result<CloudSaveInfo, String> {
    ensure_can_edit()?;
    let game = find_game(&state, &id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let mut store = CloudSaveStore::load();
        let entry = store.entry(&game.id);
        let backup = entry
            .backups
            .iter()
            .find(|b| b.id == backup_id)
            .cloned()
            .ok_or_else(|| format!("Unknown backup: {backup_id}"))?;
        let target_dir = PathBuf::from(&backup.source_dir);
        let now = cloud_saves::now_unix();
        let safety = cloud_saves::restore_backup(
            &CloudSaveStore::backup_root(),
            &game.id,
            &backup,
            &target_dir,
            now,
        )
        .map_err(|e| format!("Could not restore backup: {e}"))?;

        let snap = cloud_saves::scan_local_dir(&target_dir, now).ok();
        let e = store.entry_mut(&game.id);
        if let Some(rec) = safety {
            e.backups.push(rec);
            cloud_saves::prune_backups(&mut e.backups, cloud_saves::MAX_BACKUPS_PER_GAME);
        }
        e.last_local_snapshot = snap;
        e.pending_conflict = None;
        e.last_error = None;
        store
            .save()
            .map_err(|err| format!("Restored backup but could not update metadata: {err}"))?;
        let compat_dir = compat_dir_for_game(&game);
        Ok(cloud_saves::inspect_game(&game, &store, Some(&compat_dir)))
    })
    .await
    .map_err(|e| format!("Restore backup task failed: {e}"))?
}
