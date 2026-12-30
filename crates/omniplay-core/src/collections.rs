//! Smart collections: automatic shelves from rules, not folders.
//!
//! "Co-op games under 10 hours", "installed, not played in a year",
//! "handheld-friendly": a collection is a predicate over library
//! metadata, re-evaluated on every scan. Duplicate detection across
//! stores lives here too (same title key, several stores).
//!
//! User-defined smart collections (create, edit, pin, reorder) are
//! stored per profile in `user_collections.json`; see
//! [`UserCollectionStore`].

use crate::model::{Game, Store};
use crate::stats::title_key;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmartCollection {
    pub name: String,
    pub installed_only: bool,
    pub genre: Option<String>,
    pub max_playtime_minutes: Option<u64>,
    pub favorites_only: bool,
}

impl SmartCollection {
    pub fn matches(&self, game: &Game) -> bool {
        if self.installed_only && !game.installed {
            return false;
        }
        if self.favorites_only && !game.favorite {
            return false;
        }
        if let Some(genre) = &self.genre {
            if !game.genres.iter().any(|g| g.eq_ignore_ascii_case(genre)) {
                return false;
            }
        }
        if let Some(max) = self.max_playtime_minutes {
            if game.playtime_minutes.unwrap_or(0) > max {
                return false;
            }
        }
        true
    }

    pub fn members<'a>(&self, games: &'a [Game]) -> Vec<&'a Game> {
        games.iter().filter(|g| self.matches(g)).collect()
    }
}

/// Built-in shelves every library gets.
pub fn builtin_collections() -> Vec<SmartCollection> {
    vec![
        SmartCollection {
            name: "Installed".into(),
            installed_only: true,
            genre: None,
            max_playtime_minutes: None,
            favorites_only: false,
        },
        SmartCollection {
            name: "Favorites".into(),
            installed_only: false,
            genre: None,
            max_playtime_minutes: None,
            favorites_only: true,
        },
        SmartCollection {
            name: "Short sessions".into(),
            installed_only: true,
            genre: None,
            max_playtime_minutes: Some(600),
            favorites_only: false,
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateGroup {
    pub title: String,
    /// Library ids of the same game across stores.
    pub game_ids: Vec<String>,
}

/// Same game owned on several stores. OmniPlay shows one entry and
/// keeps the rest reachable; it never deletes a license.
pub fn find_duplicates(games: &[Game]) -> Vec<DuplicateGroup> {
    let mut groups: Vec<(String, Vec<&Game>)> = Vec::new();
    for game in games {
        let key = title_key(&game.title);
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, items)) => items.push(game),
            None => groups.push((key, vec![game])),
        }
    }
    groups
        .into_iter()
        .filter(|(_, items)| items.len() > 1)
        .map(|(_, items)| DuplicateGroup {
            title: items[0].title.clone(),
            game_ids: items.iter().map(|g| g.id.clone()).collect(),
        })
        .collect()
}

// ---- User-defined smart collections ---------------------------------

/// Maximum collections per profile.
pub const MAX_USER_COLLECTIONS: usize = 40;
/// Maximum length of a collection name, in characters.
pub const MAX_COLLECTION_NAME: usize = 40;
const MAX_RULE_VALUES: usize = 40;
const MAX_RULE_VALUE_LEN: usize = 64;
pub const USER_COLLECTIONS_VERSION: u32 = 1;

/// Installed-state rule.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum InstalledRule {
    #[default]
    Any,
    Installed,
    NotInstalled,
}

/// How the enabled conditions of a rule set combine.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MatchMode {
    /// Every enabled condition must match.
    #[default]
    All,
    /// At least one enabled condition must match.
    Any,
}

/// Order of the games inside a collection.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CollectionSort {
    #[default]
    Title,
    Recent,
    Playtime,
}

/// Dynamic rules of a user collection. Empty lists and `None` values
/// mean "no condition".
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CollectionRules {
    pub mode: MatchMode,
    /// Store ids (`steam`, `epic`, `gog`, `emulation`...).
    pub stores: Vec<String>,
    /// Platforms: emulated system ids (`switch`, `snes`...) or `pc`
    /// for games that are not ROMs.
    pub platforms: Vec<String>,
    /// Genres or user categories, case-insensitive.
    pub tags: Vec<String>,
    pub installed: InstalledRule,
    pub favorites_only: bool,
    pub unplayed_only: bool,
    pub min_playtime_minutes: Option<u64>,
    pub max_playtime_minutes: Option<u64>,
    /// Played within the last N days (or present in the recent list).
    pub played_within_days: Option<u32>,
    pub sort: CollectionSort,
}

fn clean_values(values: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for v in values {
        let v = v.trim().to_lowercase();
        if v.is_empty() || v.chars().count() > MAX_RULE_VALUE_LEN {
            continue;
        }
        if !out.contains(&v) {
            out.push(v);
        }
        if out.len() >= MAX_RULE_VALUES {
            break;
        }
    }
    out
}

impl CollectionRules {
    pub fn sanitized(mut self) -> Self {
        self.stores = clean_values(self.stores);
        self.platforms = clean_values(self.platforms);
        self.tags = clean_values(self.tags);
        self.played_within_days = self
            .played_within_days
            .filter(|d| *d > 0)
            .map(|d| d.min(3650));
        if let (Some(min), Some(max)) = (self.min_playtime_minutes, self.max_playtime_minutes) {
            if min > max {
                self.min_playtime_minutes = Some(max);
                self.max_playtime_minutes = Some(min);
            }
        }
        self
    }

    /// Number of enabled conditions.
    pub fn condition_count(&self) -> usize {
        usize::from(!self.stores.is_empty())
            + usize::from(!self.platforms.is_empty())
            + usize::from(!self.tags.is_empty())
            + usize::from(self.installed != InstalledRule::Any)
            + usize::from(self.favorites_only)
            + usize::from(self.unplayed_only)
            + usize::from(self.min_playtime_minutes.is_some())
            + usize::from(self.max_playtime_minutes.is_some())
            + usize::from(self.played_within_days.is_some())
    }
}

/// A user-defined smart collection.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserCollection {
    pub id: String,
    pub name: String,
    /// Pinned collections appear as shelves on the Home screen.
    pub pinned: bool,
    pub rules: CollectionRules,
}

/// Platform of a game: the emulated system for ROMs (stored as the
/// first category), `pc` otherwise.
pub fn platform_of(game: &Game) -> String {
    if game.store == Store::Emulation {
        game.categories
            .first()
            .map(|s| s.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "emulation".into())
    } else {
        "pc".into()
    }
}

/// Per-profile play data that lives in the UI (favorites and recent
/// games are stored per profile by the profiles module).
#[derive(Debug, Clone, Default)]
pub struct PlayContext {
    /// Game ids marked favorite by the active profile.
    pub favorites: Vec<String>,
    /// Recently played game ids, most recent first.
    pub recent: Vec<String>,
    /// Game ids launched at least once from OmniPlay on this profile.
    pub played: Vec<String>,
    /// Current Unix time in seconds.
    pub now: u64,
}

impl PlayContext {
    fn is_favorite(&self, game: &Game) -> bool {
        game.favorite || self.favorites.iter().any(|f| f == &game.id)
    }

    fn is_played(&self, game: &Game) -> bool {
        game.playtime_minutes.unwrap_or(0) > 0
            || game.last_played.is_some()
            || self.played.iter().any(|p| p == &game.id)
            || self.recent.iter().any(|r| r == &game.id)
    }

    fn recent_rank(&self, game: &Game) -> u64 {
        if let Some(ts) = game.last_played {
            return ts;
        }
        match self.recent.iter().position(|r| r == &game.id) {
            Some(i) => 1_000_000_000_000u64.saturating_sub(i as u64),
            None => 0,
        }
    }

    fn played_recently(&self, game: &Game, days: u32) -> bool {
        let window = u64::from(days) * 86_400;
        if let Some(ts) = game.last_played {
            return self.now.saturating_sub(ts) <= window;
        }
        // No timestamp: a game in the recent list counts as recent.
        self.recent.iter().any(|r| r == &game.id)
    }
}

fn contains_ci(list: &[String], value: &str) -> bool {
    list.iter().any(|v| v.eq_ignore_ascii_case(value))
}

impl CollectionRules {
    /// Evaluate the rules for one game.
    pub fn matches(&self, game: &Game, ctx: &PlayContext) -> bool {
        let mut checks: Vec<bool> = Vec::new();
        if !self.stores.is_empty() {
            checks.push(contains_ci(&self.stores, game.store.id()));
        }
        if !self.platforms.is_empty() {
            checks.push(contains_ci(&self.platforms, &platform_of(game)));
        }
        if !self.tags.is_empty() {
            checks.push(self.tags.iter().any(|tag| {
                game.genres.iter().any(|g| g.eq_ignore_ascii_case(tag))
                    || game.categories.iter().any(|c| c.eq_ignore_ascii_case(tag))
            }));
        }
        match self.installed {
            InstalledRule::Any => {}
            InstalledRule::Installed => checks.push(game.installed),
            InstalledRule::NotInstalled => checks.push(!game.installed),
        }
        if self.favorites_only {
            checks.push(ctx.is_favorite(game));
        }
        if self.unplayed_only {
            checks.push(!ctx.is_played(game));
        }
        let minutes = game.playtime_minutes.unwrap_or(0);
        if let Some(min) = self.min_playtime_minutes {
            checks.push(minutes >= min);
        }
        if let Some(max) = self.max_playtime_minutes {
            checks.push(minutes <= max);
        }
        if let Some(days) = self.played_within_days {
            checks.push(ctx.played_recently(game, days));
        }
        if checks.is_empty() {
            return true;
        }
        match self.mode {
            MatchMode::All => checks.iter().all(|c| *c),
            MatchMode::Any => checks.iter().any(|c| *c),
        }
    }
}

impl UserCollection {
    /// Ids of the games in this collection, in the collection's order.
    /// `games` must already be filtered for the active profile.
    pub fn member_ids(&self, games: &[Game], ctx: &PlayContext) -> Vec<String> {
        let mut members: Vec<&Game> = games
            .iter()
            .filter(|g| self.rules.matches(g, ctx))
            .collect();
        match self.rules.sort {
            CollectionSort::Title => {
                members.sort_by_key(|g| g.title.to_lowercase());
            }
            CollectionSort::Recent => {
                members.sort_by(|a, b| {
                    ctx.recent_rank(b)
                        .cmp(&ctx.recent_rank(a))
                        .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                });
            }
            CollectionSort::Playtime => {
                members.sort_by(|a, b| {
                    b.playtime_minutes
                        .unwrap_or(0)
                        .cmp(&a.playtime_minutes.unwrap_or(0))
                        .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
                });
            }
        }
        members.into_iter().map(|g| g.id.clone()).collect()
    }
}

/// Validate and normalize a collection name.
pub fn clean_collection_name(name: &str) -> Result<String, String> {
    let name: String = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let len = name.chars().count();
    if len == 0 || len > MAX_COLLECTION_NAME {
        return Err(format!(
            "Collection name must be 1 to {MAX_COLLECTION_NAME} characters."
        ));
    }
    Ok(name)
}

/// Collections of every profile, persisted in `user_collections.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserCollectionStore {
    pub version: u32,
    /// Profile id -> collections, in display order.
    pub profiles: HashMap<String, Vec<UserCollection>>,
}

impl Default for UserCollectionStore {
    fn default() -> Self {
        UserCollectionStore {
            version: USER_COLLECTIONS_VERSION,
            profiles: HashMap::new(),
        }
    }
}

impl UserCollectionStore {
    pub fn path() -> PathBuf {
        crate::config_dir().join("user_collections.json")
    }

    pub fn load() -> Self {
        Self::load_from(&Self::path())
    }

    pub fn load_from(path: &Path) -> Self {
        let mut store = match std::fs::read_to_string(path) {
            Ok(text) => serde_json::from_str::<UserCollectionStore>(&text).unwrap_or_else(|_| {
                // Unreadable file: keep it aside instead of overwriting it.
                let _ = std::fs::copy(path, path.with_extension("json.corrupt"));
                UserCollectionStore::default()
            }),
            Err(_) => UserCollectionStore::default(),
        };
        store.normalize();
        store
    }

    fn normalize(&mut self) {
        self.version = USER_COLLECTIONS_VERSION;
        for list in self.profiles.values_mut() {
            let mut seen: Vec<String> = Vec::new();
            list.retain_mut(|c| {
                let Ok(name) = clean_collection_name(&c.name) else {
                    return false;
                };
                c.name = name;
                if c.id.trim().is_empty() || seen.contains(&c.id) {
                    return false;
                }
                seen.push(c.id.clone());
                c.rules = std::mem::take(&mut c.rules).sanitized();
                true
            });
            list.truncate(MAX_USER_COLLECTIONS);
        }
    }

    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&Self::path())
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let payload = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        // Temp file + rename so a crash never truncates the store.
        let tmp = path.with_extension("json.tmp");
        #[cfg(unix)]
        {
            use std::io::Write;
            use std::os::unix::fs::OpenOptionsExt;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&tmp)?;
            file.write_all(payload.as_bytes())?;
        }
        #[cfg(not(unix))]
        {
            std::fs::write(&tmp, payload)?;
        }
        std::fs::rename(&tmp, path)
    }

    /// Remove only the collections belonging to a deleted profile.
    ///
    /// Missing files are left missing, and an unreadable or invalid file
    /// is never overwritten.
    pub fn remove_profile_from(path: &Path, profile_id: &str) -> std::io::Result<bool> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e),
        };
        let mut store: Self = serde_json::from_str(&text).map_err(std::io::Error::other)?;
        if store.profiles.remove(profile_id).is_none() {
            return Ok(false);
        }
        store.save_to(path)?;
        Ok(true)
    }

    pub fn list(&self, profile_id: &str) -> Vec<UserCollection> {
        self.profiles.get(profile_id).cloned().unwrap_or_default()
    }

    fn list_mut(&mut self, profile_id: &str) -> &mut Vec<UserCollection> {
        self.profiles.entry(profile_id.to_string()).or_default()
    }

    fn check_unique_name(
        &self,
        profile_id: &str,
        name: &str,
        except_id: Option<&str>,
    ) -> Result<(), String> {
        let clash = self.profiles.get(profile_id).is_some_and(|list| {
            list.iter()
                .any(|c| c.name.eq_ignore_ascii_case(name) && Some(c.id.as_str()) != except_id)
        });
        if clash {
            Err(format!("A collection named \"{name}\" already exists."))
        } else {
            Ok(())
        }
    }

    fn new_id(&self, profile_id: &str) -> String {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let existing = self.profiles.get(profile_id);
        let mut n = 0u32;
        loop {
            let id = if n == 0 {
                format!("col-{stamp:x}")
            } else {
                format!("col-{stamp:x}-{n}")
            };
            if !existing.is_some_and(|l| l.iter().any(|c| c.id == id)) {
                return id;
            }
            n += 1;
        }
    }

    pub fn create(
        &mut self,
        profile_id: &str,
        name: &str,
        rules: CollectionRules,
        pinned: bool,
    ) -> Result<UserCollection, String> {
        let name = clean_collection_name(name)?;
        if self.list(profile_id).len() >= MAX_USER_COLLECTIONS {
            return Err(format!(
                "At most {MAX_USER_COLLECTIONS} collections are supported per profile."
            ));
        }
        self.check_unique_name(profile_id, &name, None)?;
        let collection = UserCollection {
            id: self.new_id(profile_id),
            name,
            pinned,
            rules: rules.sanitized(),
        };
        self.list_mut(profile_id).push(collection.clone());
        Ok(collection)
    }

    pub fn update(
        &mut self,
        profile_id: &str,
        id: &str,
        name: Option<&str>,
        rules: Option<CollectionRules>,
        pinned: Option<bool>,
    ) -> Result<UserCollection, String> {
        let name = name.map(clean_collection_name).transpose()?;
        if let Some(name) = &name {
            self.check_unique_name(profile_id, name, Some(id))?;
        }
        let c = self
            .list_mut(profile_id)
            .iter_mut()
            .find(|c| c.id == id)
            .ok_or("Unknown collection.")?;
        if let Some(name) = name {
            c.name = name;
        }
        if let Some(rules) = rules {
            c.rules = rules.sanitized();
        }
        if let Some(pinned) = pinned {
            c.pinned = pinned;
        }
        Ok(c.clone())
    }

    pub fn delete(&mut self, profile_id: &str, id: &str) -> Result<(), String> {
        let list = self.list_mut(profile_id);
        let before = list.len();
        list.retain(|c| c.id != id);
        if list.len() == before {
            return Err("Unknown collection.".into());
        }
        Ok(())
    }

    /// Move a collection to `index` in the profile's order.
    pub fn move_to(&mut self, profile_id: &str, id: &str, index: usize) -> Result<(), String> {
        let list = self.list_mut(profile_id);
        let from = list
            .iter()
            .position(|c| c.id == id)
            .ok_or("Unknown collection.")?;
        let item = list.remove(from);
        let to = index.min(list.len());
        list.insert(to, item);
        Ok(())
    }

    /// Reorder by an explicit list of ids. Unknown ids are ignored and
    /// collections missing from `ids` keep their relative order at the end.
    pub fn reorder(&mut self, profile_id: &str, ids: &[String]) -> Result<(), String> {
        let list = self.list_mut(profile_id);
        let mut out: Vec<UserCollection> = Vec::with_capacity(list.len());
        for id in ids {
            if let Some(pos) = list.iter().position(|c| &c.id == id) {
                out.push(list.remove(pos));
            }
        }
        out.append(list);
        *list = out;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smart_collection_rules() {
        let mut game = Game::new(Store::Steam, "1", "Hades");
        game.installed = true;
        game.genres = vec!["Roguelike".into()];
        game.playtime_minutes = Some(300);
        let shelf = SmartCollection {
            name: "Short roguelikes".into(),
            installed_only: true,
            genre: Some("roguelike".into()),
            max_playtime_minutes: Some(600),
            favorites_only: false,
        };
        assert!(shelf.matches(&game));
        game.playtime_minutes = Some(5000);
        assert!(!shelf.matches(&game));
    }

    #[test]
    fn duplicates_across_stores() {
        let games = vec![
            Game::new(Store::Steam, "1", "Hades"),
            Game::new(Store::Gog, "2", "Hades"),
            Game::new(Store::Epic, "3", "Celeste"),
        ];
        let dupes = find_duplicates(&games);
        assert_eq!(dupes.len(), 1);
        assert_eq!(dupes[0].game_ids.len(), 2);
    }

    fn library() -> Vec<Game> {
        let mut hades = Game::new(Store::Steam, "1", "Hades");
        hades.installed = true;
        hades.genres = vec!["Roguelike".into(), "Action".into()];
        hades.playtime_minutes = Some(300);
        hades.last_played = Some(10_000_000);

        let mut celeste = Game::new(Store::Epic, "2", "Celeste");
        celeste.installed = true;
        celeste.genres = vec!["Platformer".into()];

        let mut witcher = Game::new(Store::Gog, "3", "The Witcher 3");
        witcher.playtime_minutes = Some(4000);
        witcher.last_played = Some(10_000_000 - 40 * 86_400);

        let mut zelda = Game::new(Store::Emulation, "4", "Zelda");
        zelda.installed = true;
        zelda.categories = vec!["switch".into(), "SWITCH".into()];

        vec![hades, celeste, witcher, zelda]
    }

    fn ids(c: &UserCollection, games: &[Game], ctx: &PlayContext) -> Vec<String> {
        c.member_ids(games, ctx)
    }

    fn col(rules: CollectionRules) -> UserCollection {
        UserCollection {
            id: "c".into(),
            name: "Test".into(),
            pinned: false,
            rules,
        }
    }

    #[test]
    fn rules_by_store_platform_and_tags() {
        let games = library();
        let ctx = PlayContext::default();
        let steam = col(CollectionRules {
            stores: vec!["Steam".into()],
            ..Default::default()
        });
        assert_eq!(ids(&steam, &games, &ctx), vec!["steam:1"]);

        let switch = col(CollectionRules {
            platforms: vec!["switch".into()],
            ..Default::default()
        });
        assert_eq!(ids(&switch, &games, &ctx), vec!["emulation:4"]);

        let pc = col(CollectionRules {
            platforms: vec!["pc".into()],
            ..Default::default()
        });
        assert_eq!(ids(&pc, &games, &ctx).len(), 3);

        let roguelike = col(CollectionRules {
            tags: vec!["roguelike".into()],
            ..Default::default()
        });
        assert_eq!(ids(&roguelike, &games, &ctx), vec!["steam:1"]);
        // ROM systems are categories, so they also work as tags.
        let tagged = col(CollectionRules {
            tags: vec!["SWITCH".into()],
            ..Default::default()
        });
        assert_eq!(ids(&tagged, &games, &ctx), vec!["emulation:4"]);
    }

    #[test]
    fn rules_installed_playtime_favorites_unplayed_recent() {
        let games = library();
        let ctx = PlayContext {
            favorites: vec!["epic:2".into()],
            recent: vec!["gog:3".into()],
            played: vec![],
            now: 10_000_000 + 3600,
        };
        let installed = col(CollectionRules {
            installed: InstalledRule::Installed,
            ..Default::default()
        });
        assert_eq!(ids(&installed, &games, &ctx).len(), 3);
        let not_installed = col(CollectionRules {
            installed: InstalledRule::NotInstalled,
            ..Default::default()
        });
        assert_eq!(ids(&not_installed, &games, &ctx), vec!["gog:3"]);

        let long = col(CollectionRules {
            min_playtime_minutes: Some(600),
            ..Default::default()
        });
        assert_eq!(ids(&long, &games, &ctx), vec!["gog:3"]);
        let short = col(CollectionRules {
            max_playtime_minutes: Some(600),
            sort: CollectionSort::Playtime,
            ..Default::default()
        });
        // Sorted by playtime, descending.
        assert_eq!(
            ids(&short, &games, &ctx),
            vec!["steam:1", "epic:2", "emulation:4"]
        );

        let favs = col(CollectionRules {
            favorites_only: true,
            ..Default::default()
        });
        assert_eq!(ids(&favs, &games, &ctx), vec!["epic:2"]);

        let unplayed = col(CollectionRules {
            unplayed_only: true,
            ..Default::default()
        });
        assert_eq!(ids(&unplayed, &games, &ctx), vec!["epic:2", "emulation:4"]);

        let week = col(CollectionRules {
            played_within_days: Some(7),
            sort: CollectionSort::Recent,
            ..Default::default()
        });
        // Hades was played an hour ago; Witcher 3 has an old timestamp,
        // which wins over its presence in the recent list.
        assert_eq!(ids(&week, &games, &ctx), vec!["steam:1"]);
        let mut no_stamp = games.clone();
        no_stamp[2].last_played = None;
        assert_eq!(ids(&week, &no_stamp, &ctx), vec!["gog:3", "steam:1"]);
    }

    #[test]
    fn match_all_vs_any_and_empty_rules() {
        let games = library();
        let ctx = PlayContext::default();
        let all = col(CollectionRules {
            stores: vec!["steam".into(), "gog".into()],
            installed: InstalledRule::Installed,
            ..Default::default()
        });
        assert_eq!(ids(&all, &games, &ctx), vec!["steam:1"]);
        let any = col(CollectionRules {
            mode: MatchMode::Any,
            stores: vec!["gog".into()],
            platforms: vec!["switch".into()],
            ..Default::default()
        });
        assert_eq!(ids(&any, &games, &ctx), vec!["gog:3", "emulation:4"]);
        let empty = col(CollectionRules::default());
        assert_eq!(ids(&empty, &games, &ctx).len(), 4);
        assert_eq!(empty.rules.condition_count(), 0);
    }

    #[test]
    fn rules_are_sanitized() {
        let r = CollectionRules {
            stores: vec![" Steam ".into(), "steam".into(), "".into()],
            min_playtime_minutes: Some(100),
            max_playtime_minutes: Some(10),
            played_within_days: Some(0),
            ..Default::default()
        }
        .sanitized();
        assert_eq!(r.stores, vec!["steam"]);
        assert_eq!(r.min_playtime_minutes, Some(10));
        assert_eq!(r.max_playtime_minutes, Some(100));
        assert_eq!(r.played_within_days, None);
    }

    fn temp_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "omniplay-collections-test-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("user_collections.json")
    }

    #[test]
    fn persistence_roundtrip_and_profile_separation() {
        let path = temp_path("roundtrip");
        let mut store = UserCollectionStore::default();
        let a = store
            .create("default", "Couch Co-op", CollectionRules::default(), true)
            .unwrap();
        let b = store
            .create(
                "default",
                "Finish this weekend",
                CollectionRules {
                    max_playtime_minutes: Some(600),
                    ..Default::default()
                },
                false,
            )
            .unwrap();
        store
            .create("kid", "Switch 1", CollectionRules::default(), true)
            .unwrap();
        store.save_to(&path).unwrap();

        let mut loaded = UserCollectionStore::load_from(&path);
        let admin = loaded.list("default");
        assert_eq!(admin.len(), 2);
        assert_eq!(admin[0].id, a.id);
        assert!(admin[0].pinned);
        assert_eq!(admin[1].rules.max_playtime_minutes, Some(600));
        assert_eq!(loaded.list("kid").len(), 1);
        assert!(loaded.list("other").is_empty());

        // Reorder, pin and delete only affect the owning profile.
        loaded.move_to("default", &b.id, 0).unwrap();
        assert_eq!(loaded.list("default")[0].id, b.id);
        loaded
            .update("default", &a.id, Some("Co-op night"), None, Some(false))
            .unwrap();
        loaded.delete("default", &b.id).unwrap();
        loaded.save_to(&path).unwrap();
        let again = UserCollectionStore::load_from(&path);
        let admin = again.list("default");
        assert_eq!(admin.len(), 1);
        assert_eq!(admin[0].name, "Co-op night");
        assert!(!admin[0].pinned);
        assert_eq!(again.list("kid").len(), 1);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn validation_reorder_and_corrupt_file() {
        let mut store = UserCollectionStore::default();
        assert!(store
            .create("p", "   ", CollectionRules::default(), false)
            .is_err());
        let long = "x".repeat(MAX_COLLECTION_NAME + 1);
        assert!(store
            .create("p", &long, CollectionRules::default(), false)
            .is_err());
        let a = store
            .create("p", "One", CollectionRules::default(), false)
            .unwrap();
        assert!(store
            .create("p", "one", CollectionRules::default(), false)
            .is_err());
        let b = store
            .create("p", "Two", CollectionRules::default(), false)
            .unwrap();
        let c = store
            .create("p", "Three", CollectionRules::default(), false)
            .unwrap();
        store
            .reorder("p", &[c.id.clone(), "missing".into(), a.id.clone()])
            .unwrap();
        let order: Vec<String> = store.list("p").into_iter().map(|c| c.id).collect();
        assert_eq!(order, vec![c.id.clone(), a.id.clone(), b.id.clone()]);
        assert!(store.delete("p", "nope").is_err());
        assert!(store.update("q", &a.id, None, None, Some(true)).is_err());

        let path = temp_path("corrupt");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "{not json").unwrap();
        let loaded = UserCollectionStore::load_from(&path);
        assert!(loaded.profiles.is_empty());
        assert!(path.with_extension("json.corrupt").exists());
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn deleting_profile_removes_only_its_collections() {
        let path = temp_path("delete-profile");
        assert!(!UserCollectionStore::remove_profile_from(&path, "kid").unwrap());
        assert!(!path.exists());

        let mut store = UserCollectionStore::default();
        store
            .create("default", "Admin games", CollectionRules::default(), true)
            .unwrap();
        store
            .create("kid", "Kids games", CollectionRules::default(), true)
            .unwrap();
        store.save_to(&path).unwrap();

        assert!(UserCollectionStore::remove_profile_from(&path, "kid").unwrap());
        let loaded = UserCollectionStore::load_from(&path);
        assert!(!loaded.profiles.contains_key("kid"));
        assert_eq!(loaded.list("default"), store.list("default"));
        assert!(!UserCollectionStore::remove_profile_from(&path, "kid").unwrap());

        std::fs::write(&path, "{not json").unwrap();
        assert!(UserCollectionStore::remove_profile_from(&path, "default").is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{not json");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
