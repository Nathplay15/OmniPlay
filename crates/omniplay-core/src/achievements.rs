//! Per-game achievements lookup with persistent caching and graceful
//! degradation across stores.
//!
//! Steam games use the official Steam Web API (`ISteamUserStats`) with
//! the user's configured `steam_api_key` and `steam_id`, enriched with
//! schema icons and global unlock percentages. Stores without a public
//! achievement API degrade cleanly without scraping or errors.

pub mod providers;

use crate::config::AppConfig;
use crate::model::{Game, Store};
use crate::stats::{Achievement, StoreStats};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const CACHE_TTL_SECS: u64 = 6 * 3600;
const HTTP_TIMEOUT_SECS: u64 = 10;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameAchievement {
    pub id: String,
    pub name: String,
    pub description: String,
    pub unlocked: bool,
    pub unlock_time: u64,
    pub icon: Option<String>,
    pub icon_gray: Option<String>,
    pub global_percent: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameAchievementsSummary {
    pub game_id: String,
    pub store: Store,
    pub unlocked: usize,
    pub total: usize,
    pub percent: u8,
    pub achievements: Vec<GameAchievement>,
    /// `"steam_api"`, `"gog_api"`, `"epic_api"`, `"retroachievements_api"`, `"cache"`, or `"unavailable"`.
    pub source: String,
    pub message: Option<String>,
    pub fetched_at: u64,
}

impl GameAchievementsSummary {
    pub fn unavailable(game_id: &str, store: Store, message: impl Into<String>) -> Self {
        Self {
            game_id: game_id.to_string(),
            store,
            unlocked: 0,
            total: 0,
            percent: 0,
            achievements: Vec::new(),
            source: "unavailable".to_string(),
            message: Some(message.into()),
            fetched_at: now_unix(),
        }
    }

    /// Convert to `omniplay_core::stats::StoreStats` for cross-store merging.
    pub fn to_store_stats(&self, title: &str, playtime_minutes: u64) -> StoreStats {
        StoreStats {
            store: self.store,
            title: title.to_string(),
            playtime_minutes,
            achievements: self
                .achievements
                .iter()
                .map(|a| Achievement {
                    id: a.id.clone(),
                    title: a.name.clone(),
                    unlocked: a.unlocked,
                })
                .collect(),
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct AchievementsCache {
    pub entries: HashMap<String, GameAchievementsSummary>,
    #[serde(skip)]
    pub path: PathBuf,
}

impl AchievementsCache {
    pub fn default_path() -> PathBuf {
        crate::config_dir().join("achievements_cache.json")
    }

    pub fn load(path: PathBuf) -> Self {
        let entries = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        Self { entries, path }
    }

    pub fn save(&self) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let body = serde_json::to_string_pretty(&self.entries)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(&self.path, body)
    }

    pub fn get_fresh(&self, game_id: &str, now: u64) -> Option<&GameAchievementsSummary> {
        let entry = self.entries.get(game_id)?;
        if now.saturating_sub(entry.fetched_at) <= CACHE_TTL_SECS {
            Some(entry)
        } else {
            None
        }
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone)]
pub struct SchemaEntry {
    pub display_name: String,
    pub description: String,
    pub icon: Option<String>,
    pub icon_gray: Option<String>,
}

pub fn parse_steam_schema(json_text: &str) -> HashMap<String, SchemaEntry> {
    let mut map = HashMap::new();
    let Ok(val) = serde_json::from_str::<serde_json::Value>(json_text) else {
        return map;
    };
    let Some(list) = val
        .pointer("/game/availableGameStats/achievements")
        .and_then(|v| v.as_array())
    else {
        return map;
    };
    for item in list {
        let Some(name) = item.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let display_name = item
            .get("displayName")
            .and_then(|v| v.as_str())
            .unwrap_or(name)
            .to_string();
        let description = item
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let icon = item
            .get("icon")
            .and_then(|v| v.as_str())
            .filter(|s| s.starts_with("https://") || s.starts_with("http://"))
            .map(str::to_string);
        let icon_gray = item
            .get("icongray")
            .and_then(|v| v.as_str())
            .filter(|s| s.starts_with("https://") || s.starts_with("http://"))
            .map(str::to_string);
        map.insert(
            name.to_string(),
            SchemaEntry {
                display_name,
                description,
                icon,
                icon_gray,
            },
        );
    }
    map
}

pub fn parse_steam_global_percentages(json_text: &str) -> HashMap<String, f32> {
    let mut map = HashMap::new();
    let Ok(val) = serde_json::from_str::<serde_json::Value>(json_text) else {
        return map;
    };
    let Some(list) = val
        .pointer("/achievementpercentages/achievements")
        .and_then(|v| v.as_array())
    else {
        return map;
    };
    for item in list {
        let Some(name) = item.get("name").and_then(|v| v.as_str()) else {
            continue;
        };
        let pct = item.get("percent").and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        });
        if let Some(p) = pct {
            map.insert(name.to_string(), (p as f32).clamp(0.0, 100.0));
        }
    }
    map
}

pub fn parse_steam_player_achievements(
    game_id: &str,
    json_text: &str,
    schema: &HashMap<String, SchemaEntry>,
    global_pcts: &HashMap<String, f32>,
    fetched_at: u64,
) -> Result<GameAchievementsSummary, String> {
    let val: serde_json::Value = serde_json::from_str(json_text)
        .map_err(|e| format!("Invalid Steam achievements JSON: {e}"))?;
    let stats = val
        .get("playerstats")
        .ok_or_else(|| "Missing playerstats in Steam response".to_string())?;
    let success = stats
        .get("success")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    if !success {
        let err = stats
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Achievements unavailable for this title.");
        return Ok(GameAchievementsSummary::unavailable(
            game_id,
            Store::Steam,
            err,
        ));
    }

    let raw = stats
        .get("achievements")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    let mut achievements: Vec<GameAchievement> = raw
        .into_iter()
        .filter_map(|item| {
            let id = item.get("apiname").and_then(|v| v.as_str())?.to_string();
            let unlocked = item.get("achieved").and_then(|v| v.as_u64()).unwrap_or(0) != 0;
            let unlock_time = item.get("unlocktime").and_then(|v| v.as_u64()).unwrap_or(0);
            let sch = schema.get(&id);
            let name = item
                .get("name")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .or_else(|| sch.map(|s| s.display_name.clone()))
                .unwrap_or_else(|| id.clone());
            let description = item
                .get("description")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .or_else(|| sch.map(|s| s.description.clone()))
                .unwrap_or_default();
            Some(GameAchievement {
                global_percent: global_pcts.get(&id).copied(),
                icon: sch.and_then(|s| s.icon.clone()),
                icon_gray: sch.and_then(|s| s.icon_gray.clone()),
                id,
                name,
                description,
                unlocked,
                unlock_time,
            })
        })
        .collect();

    // Sort: unlocked first (most recent unlock first), then locked (highest global % first).
    achievements.sort_by(|a, b| {
        b.unlocked
            .cmp(&a.unlocked)
            .then_with(|| b.unlock_time.cmp(&a.unlock_time))
            .then_with(|| {
                let pa = a.global_percent.unwrap_or(-1.0);
                let pb = b.global_percent.unwrap_or(-1.0);
                pb.total_cmp(&pa)
            })
            .then_with(|| a.name.cmp(&b.name))
    });

    let total = achievements.len();
    let unlocked = achievements.iter().filter(|a| a.unlocked).count();
    let percent = (unlocked * 100).checked_div(total).unwrap_or(0).min(100) as u8;

    Ok(GameAchievementsSummary {
        game_id: game_id.to_string(),
        store: Store::Steam,
        unlocked,
        total,
        percent,
        achievements,
        source: "steam_api".to_string(),
        message: if total == 0 {
            Some("This game has no Steam achievements.".to_string())
        } else {
            None
        },
        fetched_at,
    })
}

fn http_get_string(agent: &ureq::Agent, url: &str) -> Option<String> {
    let mut resp = agent
        .get(url)
        .header("User-Agent", "OmniPlay/0.12")
        .call()
        .ok()?;
    resp.body_mut().read_to_string().ok()
}

/// Fetch achievements for a game using official store APIs where available,
/// with local caching and graceful degradation offline or on unsupported stores.
pub fn fetch_achievements_with_cache(
    game: &Game,
    cfg: &AppConfig,
    force_refresh: bool,
    cache_path: &Path,
) -> GameAchievementsSummary {
    match game.store {
        Store::Steam => {}
        Store::Gog => {
            return providers::fetch_gog_achievements(game, force_refresh, cache_path);
        }
        Store::Epic => {
            return providers::fetch_epic_achievements(game, force_refresh, cache_path);
        }
        Store::Emulation => {
            let fetcher = providers::UreqFetcher::new();
            return providers::fetch_retroachievements_with_fetcher(
                game,
                cfg,
                force_refresh,
                cache_path,
                &fetcher,
            );
        }
        _ => {
            return GameAchievementsSummary::unavailable(
                &game.id,
                game.store,
                format!(
                    "Live achievements are available for Steam, GOG, Epic Games, and Emulation via RetroAchievements (no public API for {}).",
                    game.store.label()
                ),
            );
        }
    }

    let appid = game.store_id.as_deref().unwrap_or("").trim();
    if appid.is_empty() || !appid.chars().all(|c| c.is_ascii_digit()) {
        return GameAchievementsSummary::unavailable(
            &game.id,
            Store::Steam,
            "Invalid Steam AppID for achievements lookup.",
        );
    }

    let now = now_unix();
    let mut cache = AchievementsCache::load(cache_path.to_path_buf());
    if !force_refresh {
        if let Some(hit) = cache.get_fresh(&game.id, now) {
            let mut cached = hit.clone();
            cached.source = "cache".to_string();
            return cached;
        }
    }

    let (Some(api_key), Some(steam_id)) = (cfg.steam_api_key(), cfg.steam_id()) else {
        if let Some(stale) = cache.entries.get(&game.id) {
            let mut cached = stale.clone();
            cached.source = "cache".to_string();
            return cached;
        }
        return GameAchievementsSummary::unavailable(
            &game.id,
            Store::Steam,
            "Configure your Steam Web API key in Stores to view Steam achievements.",
        );
    };

    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(HTTP_TIMEOUT_SECS)))
        .build()
        .new_agent();

    let player_url = format!(
        "https://api.steampowered.com/ISteamUserStats/GetPlayerAchievements/v1/?key={api_key}&steamid={steam_id}&appid={appid}&l=english"
    );
    let Some(player_json) = http_get_string(&agent, &player_url) else {
        if let Some(stale) = cache.entries.get(&game.id) {
            let mut cached = stale.clone();
            cached.source = "cache".to_string();
            return cached;
        }
        return GameAchievementsSummary::unavailable(
            &game.id,
            Store::Steam,
            "Could not reach Steam Web API (offline or timed out).",
        );
    };

    let schema_url = format!(
        "https://api.steampowered.com/ISteamUserStats/GetSchemaForGame/v2/?key={api_key}&appid={appid}&l=english"
    );
    let schema = http_get_string(&agent, &schema_url)
        .map(|s| parse_steam_schema(&s))
        .unwrap_or_default();

    let global_url = format!(
        "https://api.steampowered.com/ISteamUserStats/GetGlobalAchievementPercentagesForApp/v2/?gameid={appid}"
    );
    let global_pcts = http_get_string(&agent, &global_url)
        .map(|s| parse_steam_global_percentages(&s))
        .unwrap_or_default();

    match parse_steam_player_achievements(&game.id, &player_json, &schema, &global_pcts, now) {
        Ok(summary) => {
            if summary.source == "steam_api" {
                cache.entries.insert(game.id.clone(), summary.clone());
                let _ = cache.save();
            }
            summary
        }
        Err(_) => {
            if let Some(stale) = cache.entries.get(&game.id) {
                let mut cached = stale.clone();
                cached.source = "cache".to_string();
                return cached;
            }
            GameAchievementsSummary::unavailable(
                &game.id,
                Store::Steam,
                "Could not parse Steam achievements response.",
            )
        }
    }
}

pub fn fetch_achievements(game: &Game, force_refresh: bool) -> GameAchievementsSummary {
    let cfg = AppConfig::load();
    fetch_achievements_with_cache(
        game,
        &cfg,
        force_refresh,
        &AchievementsCache::default_path(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_merges_steam_achievements() {
        let schema_json = r#"{
            "game": {
                "availableGameStats": {
                    "achievements": [
                        {
                            "name": "ACH_WIN",
                            "displayName": "Escaped Tartarus",
                            "description": "Clear the first biome.",
                            "icon": "https://cdn.example/win.jpg",
                            "icongray": "https://cdn.example/win_gray.jpg"
                        },
                        {
                            "name": "ACH_ALL",
                            "displayName": "Master of Arms",
                            "description": "Unlock all weapons.",
                            "icon": "https://cdn.example/all.jpg",
                            "icongray": "https://cdn.example/all_gray.jpg"
                        }
                    ]
                }
            }
        }"#;
        let global_json = r#"{
            "achievementpercentages": {
                "achievements": [
                    { "name": "ACH_WIN", "percent": 62.5 },
                    { "name": "ACH_ALL", "percent": "12.4" }
                ]
            }
        }"#;
        let player_json = r#"{
            "playerstats": {
                "success": true,
                "achievements": [
                    { "apiname": "ACH_ALL", "achieved": 0, "unlocktime": 0 },
                    { "apiname": "ACH_WIN", "achieved": 1, "unlocktime": 1700000500 }
                ]
            }
        }"#;

        let schema = parse_steam_schema(schema_json);
        let pcts = parse_steam_global_percentages(global_json);
        let summary = parse_steam_player_achievements(
            "steam:1145360",
            player_json,
            &schema,
            &pcts,
            1_700_001_000,
        )
        .unwrap();

        assert_eq!(summary.unlocked, 1);
        assert_eq!(summary.total, 2);
        assert_eq!(summary.percent, 50);
        assert_eq!(summary.achievements[0].id, "ACH_WIN");
        assert!(summary.achievements[0].unlocked);
        assert_eq!(summary.achievements[0].name, "Escaped Tartarus");
        assert_eq!(
            summary.achievements[0].icon.as_deref(),
            Some("https://cdn.example/win.jpg")
        );
        assert_eq!(summary.achievements[0].global_percent, Some(62.5));
        assert_eq!(summary.achievements[1].id, "ACH_ALL");
        assert!(!summary.achievements[1].unlocked);
        assert_eq!(summary.achievements[1].global_percent, Some(12.4));

        let store_stats = summary.to_store_stats("Hades", 300);
        assert_eq!(store_stats.achievements.len(), 2);
    }

    #[test]
    fn private_profile_degrades_gracefully() {
        let json = r#"{"playerstats":{"error":"Profile is not public","success":false}}"#;
        let summary = parse_steam_player_achievements(
            "steam:570",
            json,
            &HashMap::new(),
            &HashMap::new(),
            100,
        )
        .unwrap();
        assert_eq!(summary.source, "unavailable");
        assert_eq!(summary.message.as_deref(), Some("Profile is not public"));
    }

    #[test]
    fn unsupported_store_degrades_gracefully() {
        let game = Game::new(Store::Amazon, "hades", "Hades");
        let cfg = AppConfig::default();
        let path = std::env::temp_dir().join("omniplay-ach-nonsteam.json");
        let summary = fetch_achievements_with_cache(&game, &cfg, false, &path);
        assert_eq!(summary.source, "unavailable");
        assert!(summary.message.unwrap().contains("Steam"));
    }

    #[test]
    fn steam_without_api_key_degrades_gracefully() {
        let game = Game::new(Store::Steam, "1145360", "Hades");
        let cfg = AppConfig::default();
        let path =
            std::env::temp_dir().join(format!("omniplay-ach-nokey-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let summary = fetch_achievements_with_cache(&game, &cfg, false, &path);
        assert_eq!(summary.source, "unavailable");
        assert!(summary.message.unwrap().contains("Steam Web API key"));
    }
}
