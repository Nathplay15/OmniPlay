//! Tauri commands for user-defined smart collections.
//!
//! Collections belong to the active profile. Members are always
//! evaluated against the library as the active profile may see it, so
//! child profiles never get games hidden by parental controls. Editing
//! follows the parental "block settings" rule.

use omniplay_core::collections::{
    CollectionRules, PlayContext, UserCollection, UserCollectionStore,
};
use omniplay_core::users::ProfileStore;
use serde::Serialize;
use tauri::Manager;

#[derive(Serialize)]
pub struct CollectionView {
    #[serde(flatten)]
    collection: UserCollection,
    /// Member game ids, in the collection's sort order.
    game_ids: Vec<String>,
}

#[derive(Serialize)]
pub struct CollectionsSnapshot {
    profile_id: String,
    /// True when the active profile may not edit collections.
    read_only: bool,
    collections: Vec<CollectionView>,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Library games visible to the active profile.
fn visible_games(
    state: &crate::AppState,
    profiles: &ProfileStore,
) -> Vec<omniplay_core::model::Game> {
    let mut games = state
        .library
        .lock()
        .map(|lib| lib.games.clone())
        .unwrap_or_default();
    if profiles.profiles.len() > 1 || !profiles.active().hidden.is_empty() {
        let blocked =
            profiles.hidden_or_blocked_for_active(games.iter().map(|g| (g.id.clone(), None)));
        if !blocked.is_empty() {
            games.retain(|g| !blocked.contains(&g.id));
        }
    }
    games
}

fn snapshot(
    state: &crate::AppState,
    favorites: Vec<String>,
    recent: Vec<String>,
    played: Vec<String>,
) -> CollectionsSnapshot {
    let profiles = ProfileStore::load();
    let profile = profiles.active();
    let profile_id = profile.id.clone();
    let read_only = profile.is_restricted() && profile.parental.block_settings;
    let store = UserCollectionStore::load();
    let games = visible_games(state, &profiles);
    let mut favorites = favorites;
    for f in &profile.favorites {
        if !favorites.contains(f) {
            favorites.push(f.clone());
        }
    }
    let ctx = PlayContext {
        favorites,
        recent,
        played,
        now: now_secs(),
    };
    let collections = store
        .list(&profile_id)
        .into_iter()
        .map(|collection| {
            let game_ids = collection.member_ids(&games, &ctx);
            CollectionView {
                collection,
                game_ids,
            }
        })
        .collect();
    CollectionsSnapshot {
        profile_id,
        read_only,
        collections,
    }
}

fn check_edit_allowed() -> Result<String, String> {
    crate::profiles_cmd::check_settings_allowed()?;
    Ok(ProfileStore::load().active().id.clone())
}

fn save(store: &UserCollectionStore) -> Result<(), String> {
    store
        .save()
        .map_err(|e| format!("Could not save collections: {e}"))
}

#[tauri::command]
pub fn collections_list(
    state: tauri::State<'_, crate::AppState>,
    favorites: Option<Vec<String>>,
    recent: Option<Vec<String>>,
    played: Option<Vec<String>>,
) -> CollectionsSnapshot {
    snapshot(
        &state,
        favorites.unwrap_or_default(),
        recent.unwrap_or_default(),
        played.unwrap_or_default(),
    )
}

#[tauri::command]
pub fn collections_create(
    app: tauri::AppHandle,
    name: String,
    rules: CollectionRules,
    pinned: Option<bool>,
    favorites: Option<Vec<String>>,
    recent: Option<Vec<String>>,
    played: Option<Vec<String>>,
) -> Result<CollectionsSnapshot, String> {
    let profile_id = check_edit_allowed()?;
    let mut store = UserCollectionStore::load();
    store.create(&profile_id, &name, rules, pinned.unwrap_or(false))?;
    save(&store)?;
    let state = app.state::<crate::AppState>();
    Ok(snapshot(
        &state,
        favorites.unwrap_or_default(),
        recent.unwrap_or_default(),
        played.unwrap_or_default(),
    ))
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn collections_update(
    app: tauri::AppHandle,
    id: String,
    name: Option<String>,
    rules: Option<CollectionRules>,
    pinned: Option<bool>,
    favorites: Option<Vec<String>>,
    recent: Option<Vec<String>>,
    played: Option<Vec<String>>,
) -> Result<CollectionsSnapshot, String> {
    let profile_id = check_edit_allowed()?;
    let mut store = UserCollectionStore::load();
    store.update(&profile_id, &id, name.as_deref(), rules, pinned)?;
    save(&store)?;
    let state = app.state::<crate::AppState>();
    Ok(snapshot(
        &state,
        favorites.unwrap_or_default(),
        recent.unwrap_or_default(),
        played.unwrap_or_default(),
    ))
}

#[tauri::command]
pub fn collections_delete(
    app: tauri::AppHandle,
    id: String,
    favorites: Option<Vec<String>>,
    recent: Option<Vec<String>>,
    played: Option<Vec<String>>,
) -> Result<CollectionsSnapshot, String> {
    let profile_id = check_edit_allowed()?;
    let mut store = UserCollectionStore::load();
    store.delete(&profile_id, &id)?;
    save(&store)?;
    let state = app.state::<crate::AppState>();
    Ok(snapshot(
        &state,
        favorites.unwrap_or_default(),
        recent.unwrap_or_default(),
        played.unwrap_or_default(),
    ))
}

/// Move a collection one step up (`delta` < 0) or down (`delta` > 0).
#[tauri::command]
pub fn collections_move(
    app: tauri::AppHandle,
    id: String,
    delta: i32,
    favorites: Option<Vec<String>>,
    recent: Option<Vec<String>>,
    played: Option<Vec<String>>,
) -> Result<CollectionsSnapshot, String> {
    let profile_id = check_edit_allowed()?;
    let mut store = UserCollectionStore::load();
    let list = store.list(&profile_id);
    let from = list
        .iter()
        .position(|c| c.id == id)
        .ok_or("Unknown collection.")?;
    let to =
        (from as i64 + i64::from(delta)).clamp(0, list.len().saturating_sub(1) as i64) as usize;
    store.move_to(&profile_id, &id, to)?;
    save(&store)?;
    let state = app.state::<crate::AppState>();
    Ok(snapshot(
        &state,
        favorites.unwrap_or_default(),
        recent.unwrap_or_default(),
        played.unwrap_or_default(),
    ))
}

/// Remove the collections of a profile that no longer exists.
pub fn cleanup_profile_collections(profile_id: &str) -> std::io::Result<bool> {
    UserCollectionStore::remove_profile_from(&UserCollectionStore::path(), profile_id)
}
