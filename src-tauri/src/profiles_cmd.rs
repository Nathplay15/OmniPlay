//! Tauri commands and runtime enforcement for user profiles and
//! parental controls. The data model and rules live in
//! `omniplay_core::users`.

use omniplay_core::users::{
    self, DenyReason, LocalNow, ParentalControls, ProfileStore, TimeState, TimeStatus, UserProfile,
};
use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{Emitter, Manager};

/// Session currently counted against a profile's daily budget.
struct PlaySession {
    profile_id: String,
    game_id: String,
    /// True when the shell tracks the game process (`running_game`).
    tracked: bool,
    started: Instant,
    last_tick: Instant,
    warned: bool,
}

#[derive(Default)]
struct Runtime {
    session: Option<PlaySession>,
}

static RUNTIME: Mutex<Runtime> = Mutex::new(Runtime { session: None });

/// Serializes persisted PIN guard reads and writes.
static PIN_GUARD: Mutex<()> = Mutex::new(());

#[derive(Serialize)]
pub struct ProfileSummary {
    #[serde(flatten)]
    profile: UserProfile,
    restricted: bool,
}

#[derive(Serialize)]
pub struct ProfilesSnapshot {
    profiles: Vec<ProfileSummary>,
    active_profile_id: String,
    picker_needed: bool,
    has_admin_pin: bool,
    active_restricted: bool,
    time: TimeStatus,
    today: String,
}

fn snapshot(store: &ProfileStore) -> ProfilesSnapshot {
    let now = LocalNow::now();
    ProfilesSnapshot {
        profiles: store
            .profiles
            .iter()
            .map(|p| ProfileSummary {
                profile: p.clone(),
                restricted: p.is_restricted(),
            })
            .collect(),
        active_profile_id: store.active_profile_id.clone(),
        picker_needed: store.picker_needed(),
        has_admin_pin: store.has_admin_pin(),
        active_restricted: store.active().is_restricted(),
        time: store.status_for_active(&now),
        today: now.day,
    }
}

fn locked_message(secs: u64) -> String {
    format!("Too many wrong PINs. Try again in {secs} seconds.")
}

/// Verify the admin PIN with a persisted, increasing lockout after
/// repeated failures (see `omniplay_core::pin_guard`).
fn verify_pin_guarded(store: &mut ProfileStore, pin: Option<&str>) -> Result<(), String> {
    use omniplay_core::pin_guard;
    if store.admin_pin_hash.is_none() {
        return Ok(());
    }
    let _guard = PIN_GUARD.lock().map_err(|e| e.to_string())?;
    let path = pin_guard::state_path();
    let mut state = pin_guard::load(&path);
    let now = pin_guard::now_unix();
    let remaining = state.remaining_lock(now);
    if remaining > 0 {
        return Err(locked_message(remaining));
    }
    if store.check_admin_pin(pin) {
        if state != pin_guard::PinGuardState::default() {
            if let Err(e) = pin_guard::save(&path, &pin_guard::PinGuardState::default()) {
                eprintln!("Could not reset the PIN guard: {e}");
            }
        }
        if let Some(p) = pin {
            if store.upgrade_admin_pin_hash(p) {
                if let Err(e) = store.save() {
                    eprintln!("Could not upgrade the admin PIN hash: {e}");
                }
            }
        }
        return Ok(());
    }
    let locked = state.record_failure(now);
    if let Err(e) = pin_guard::save(&path, &state) {
        eprintln!("Could not persist the PIN guard: {e}");
    }
    if let Some(secs) = locked {
        return Err(locked_message(secs));
    }
    Err(if pin.is_none() {
        "Admin PIN required.".into()
    } else {
        "Wrong admin PIN.".into()
    })
}

/// Admin authorization for editing profiles: from a restricted profile
/// the PIN is required.
fn authorize_edit(store: &mut ProfileStore, pin: Option<&str>) -> Result<(), String> {
    if store.edit_requires_pin() || (store.has_admin_pin() && store.active().is_restricted()) {
        verify_pin_guarded(store, pin)?;
    }
    if store.active().is_restricted() && !store.has_admin_pin() {
        return Err("Parental controls can only be changed from an admin profile.".into());
    }
    Ok(())
}

fn save(store: &ProfileStore) -> Result<(), String> {
    store
        .save()
        .map_err(|e| format!("Could not save profiles: {e}"))
}

#[tauri::command]
pub fn profiles_snapshot() -> ProfilesSnapshot {
    snapshot(&ProfileStore::load())
}

#[tauri::command]
pub fn profiles_switch(id: String, pin: Option<String>) -> Result<ProfilesSnapshot, String> {
    let mut store = ProfileStore::load();
    if store.get(&id).is_none() {
        return Err("Unknown profile.".into());
    }
    if store.switch_requires_pin(&id) {
        verify_pin_guarded(&mut store, pin.as_deref())?;
    }
    flush_session();
    store.switch_to(&id, pin.as_deref())?;
    save(&store)?;
    Ok(snapshot(&store))
}

#[tauri::command]
pub fn profiles_create(
    name: String,
    avatar: String,
    color: String,
    child: bool,
    pin: Option<String>,
) -> Result<ProfilesSnapshot, String> {
    let mut store = ProfileStore::load();
    authorize_edit(&mut store, pin.as_deref())?;
    store.add_profile(&name, &avatar, &color, child)?;
    save(&store)?;
    Ok(snapshot(&store))
}

#[tauri::command]
pub fn profiles_update(
    id: String,
    name: Option<String>,
    avatar: Option<String>,
    color: Option<String>,
    pin: Option<String>,
) -> Result<ProfilesSnapshot, String> {
    let mut store = ProfileStore::load();
    // A restricted profile may still rename itself / change its avatar,
    // but never another profile.
    if store.active().is_restricted() && id != store.active_profile_id {
        authorize_edit(&mut store, pin.as_deref())?;
    }
    store.update_profile(&id, name.as_deref(), avatar.as_deref(), color.as_deref())?;
    save(&store)?;
    Ok(snapshot(&store))
}

#[tauri::command]
pub fn profiles_delete(id: String, pin: Option<String>) -> Result<ProfilesSnapshot, String> {
    let mut store = ProfileStore::load();
    authorize_edit(&mut store, pin.as_deref())?;
    store.delete_profile(&id)?;
    save(&store)?;
    if let Err(e) = crate::collections_cmd::cleanup_profile_collections(&id) {
        eprintln!("Could not remove collections of deleted profile {id}: {e}");
    }
    Ok(snapshot(&store))
}

#[tauri::command]
pub fn profiles_set_parental(
    id: String,
    controls: ParentalControls,
    pin: Option<String>,
) -> Result<ProfilesSnapshot, String> {
    let mut store = ProfileStore::load();
    authorize_edit(&mut store, pin.as_deref())?;
    store.set_parental(&id, controls)?;
    save(&store)?;
    Ok(snapshot(&store))
}

#[tauri::command]
pub fn profiles_set_admin_pin(
    current: Option<String>,
    new_pin: Option<String>,
) -> Result<ProfilesSnapshot, String> {
    let mut store = ProfileStore::load();
    if store.active().is_restricted() {
        return Err("The admin PIN can only be changed from an admin profile.".into());
    }
    if store.admin_pin_hash.is_some() {
        verify_pin_guarded(&mut store, current.as_deref())?;
    }
    store.set_admin_pin(current.as_deref(), new_pin.as_deref())?;
    save(&store)?;
    Ok(snapshot(&store))
}

#[tauri::command]
pub fn profiles_verify_admin_pin(pin: String) -> Result<bool, String> {
    let mut store = ProfileStore::load();
    verify_pin_guarded(&mut store, Some(&pin))?;
    Ok(true)
}

#[tauri::command]
pub fn profiles_save_prefs(
    id: String,
    favorites: Option<Vec<String>>,
    recent: Option<Vec<String>>,
    hidden: Option<Vec<String>>,
    ui_prefs: Option<serde_json::Map<String, serde_json::Value>>,
) -> Result<(), String> {
    let mut store = ProfileStore::load();
    // Profiles only write their own preferences; admins may edit hidden
    // games of any profile.
    if id != store.active_profile_id && store.active().is_restricted() {
        return Err("This profile cannot edit another profile.".into());
    }
    store.set_library_prefs(&id, favorites, recent, hidden, ui_prefs)?;
    save(&store)
}

/// Game ids the active profile must not see (hidden + content rules).
#[tauri::command]
pub fn profiles_blocked_games(state: tauri::State<'_, crate::AppState>) -> Vec<String> {
    let store = ProfileStore::load();
    let games: Vec<(String, Option<u8>)> = state
        .library
        .lock()
        .map(|lib| lib.games.iter().map(|g| (g.id.clone(), None)).collect())
        .unwrap_or_default();
    store.hidden_or_blocked_for_active(games.into_iter())
}

#[tauri::command]
pub fn profiles_time_status() -> TimeStatus {
    ProfileStore::load().status_for_active(&LocalNow::now())
}

/// Check whether the active profile may launch a game. Used by the UI
/// before launching and enforced again inside the launch commands.
#[tauri::command]
pub fn profiles_check_game(id: String) -> Result<(), String> {
    check_launch_allowed(&id)
}

/// Tell the backend that a game whose process is not tracked by the
/// shell (Steam URI, ROM, cloud gaming) started or stopped.
#[tauri::command]
pub fn profiles_session_started(app: tauri::AppHandle, id: String) {
    begin_session(&app, &id, false);
}

#[tauri::command]
pub fn profiles_session_ended() {
    flush_session();
}

// ---- Enforcement helpers used by existing commands -----------------

/// Returns an error message when the active profile may not play `id`.
pub fn check_launch_allowed(id: &str) -> Result<(), String> {
    let store = ProfileStore::load();
    let profile = store.active();
    let now = LocalNow::now();
    let played = users::played_today_seconds(&store.usage, &profile.id, &now.day);
    profile_check(profile, id, &now, played)
}

fn profile_check(
    profile: &UserProfile,
    id: &str,
    now: &LocalNow,
    played: u64,
) -> Result<(), String> {
    users::check_game_access(profile, id, None, now, played)
        .map_err(|reason: DenyReason| format!("Blocked by parental controls: {}", reason.message()))
}

fn active_blocks_stores() -> bool {
    let store = ProfileStore::load();
    let p = store.active();
    p.is_restricted() && p.parental.block_stores
}

fn active_blocks_settings() -> bool {
    let store = ProfileStore::load();
    let p = store.active();
    p.is_restricted() && p.parental.block_settings
}

pub fn check_store_allowed() -> Result<(), String> {
    if active_blocks_stores() {
        Err("Store pages and purchases are blocked by parental controls on this profile.".into())
    } else {
        Ok(())
    }
}

pub fn check_settings_allowed() -> Result<(), String> {
    if active_blocks_settings() {
        Err("Settings are blocked by parental controls on this profile.".into())
    } else {
        Ok(())
    }
}

/// Filter a freshly scanned library for the active profile.
pub fn filter_games_for_active(games: &mut Vec<omniplay_core::model::Game>) {
    let store = ProfileStore::load();
    if store.profiles.len() == 1 && store.active().hidden.is_empty() {
        return;
    }
    let blocked = store.hidden_or_blocked_for_active(games.iter().map(|g| (g.id.clone(), None)));
    if !blocked.is_empty() {
        games.retain(|g| !blocked.contains(&g.id));
    }
}

// ---- Play-time sessions ---------------------------------------------

pub fn begin_session(app: &tauri::AppHandle, game_id: &str, tracked: bool) {
    let store = ProfileStore::load();
    let profile_id = store.active_profile_id.clone();
    let already = RUNTIME
        .lock()
        .ok()
        .and_then(|rt| rt.session.as_ref().map(|s| s.game_id == game_id))
        .unwrap_or(false);
    if already {
        return;
    }
    flush_session();
    if let Ok(mut rt) = RUNTIME.lock() {
        let now = Instant::now();
        rt.session = Some(PlaySession {
            profile_id,
            game_id: game_id.to_string(),
            tracked,
            started: now,
            last_tick: now,
            warned: false,
        });
    }
    let _ = app.emit("profile-session", game_id.to_string());
}

/// Account the elapsed time of the current session and end it.
pub fn flush_session() {
    let ended = {
        let Ok(mut rt) = RUNTIME.lock() else { return };
        rt.session.take()
    };
    if let Some(session) = ended {
        let secs = session.last_tick.elapsed().as_secs();
        if secs > 0 {
            let mut store = ProfileStore::load();
            store.add_usage(&session.profile_id, &LocalNow::now().day, secs);
            let _ = store.save();
        }
    }
}

#[derive(Clone, Serialize)]
struct TimeEvent {
    profile_id: String,
    game_id: String,
    remaining_seconds: Option<u64>,
    message: String,
}

/// Background loop: counts play time for the active session, warns
/// before the daily limit and stops the game when the budget or the
/// allowed window ends.
pub fn spawn_time_guard(app: tauri::AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(10));
        tick(&app);
    });
}

fn tick(app: &tauri::AppHandle) {
    let (profile_id, game_id, tracked, started, already_warned) = {
        let Ok(mut rt) = RUNTIME.lock() else { return };
        if rt.session.is_none() {
            drop(rt);
            let running_id = app
                .state::<crate::AppState>()
                .running_game
                .lock()
                .ok()
                .and_then(|g| g.clone())
                .map(|g| g.id);
            if let Some(id) = running_id {
                begin_session(app, &id, true);
            }
            return;
        }
        let session = rt.session.as_mut().expect("session checked above");
        let secs = session.last_tick.elapsed().as_secs();
        session.last_tick += Duration::from_secs(secs);
        if secs > 0 {
            let mut store = ProfileStore::load();
            let day = LocalNow::now().day;
            store.add_usage(&session.profile_id, &day, secs);
            let _ = store.save();
        }
        (
            session.profile_id.clone(),
            session.game_id.clone(),
            session.tracked,
            session.started,
            session.warned,
        )
    };

    let running_id = app
        .state::<crate::AppState>()
        .running_game
        .lock()
        .ok()
        .and_then(|g| g.clone())
        .map(|g| g.id);
    if tracked {
        let still_running = running_id.as_deref() == Some(game_id.as_str());
        // Give the launch a few seconds to register the process.
        if !still_running && started.elapsed() > Duration::from_secs(20) {
            flush_session();
            return;
        }
    } else if let Some(id) = running_id {
        if id == game_id {
            // The shell tracks this game's process after all.
            if let Ok(mut rt) = RUNTIME.lock() {
                if let Some(s) = rt.session.as_mut() {
                    s.tracked = true;
                }
            }
        } else {
            // A tracked game started meanwhile: follow it instead.
            begin_session(app, &id, true);
            return;
        }
    }

    let store = ProfileStore::load();
    let Some(profile) = store.get(&profile_id) else {
        return;
    };
    if !profile.is_restricted() {
        return;
    }
    let now = LocalNow::now();
    let played = users::played_today_seconds(&store.usage, &profile_id, &now.day);
    let status = users::time_status(&profile.parental, played, now.weekday, now.minute_of_day);
    let stop_reason = if !status.within_window {
        Some("Playing time is over for today (outside the allowed hours).".to_string())
    } else if status.state == TimeState::Exhausted {
        Some("Today's play-time limit has been reached.".to_string())
    } else {
        None
    };
    if let Some(message) = stop_reason {
        let _ = app.emit(
            "profile-time-up",
            TimeEvent {
                profile_id: profile_id.clone(),
                game_id: game_id.clone(),
                remaining_seconds: Some(0),
                message,
            },
        );
        if tracked {
            let _ = crate::stop_running_game(app.state::<crate::AppState>());
        }
        flush_session();
        return;
    }
    if status.state == TimeState::Warning && !already_warned {
        if let Ok(mut rt) = RUNTIME.lock() {
            if let Some(s) = rt.session.as_mut() {
                s.warned = true;
            }
        }
        let minutes = status.remaining_seconds.unwrap_or(0).div_ceil(60);
        let _ = app.emit(
            "profile-time-warning",
            TimeEvent {
                profile_id,
                game_id,
                remaining_seconds: status.remaining_seconds,
                message: format!("{minutes} minute(s) of play time left today."),
            },
        );
    }
}
