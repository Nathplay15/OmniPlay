//! HowLongToBeat time-to-beat lookup with persistent local caching
//! and graceful offline fallback.
//!
//! Uses HowLongToBeat's public web search init/POST endpoints with a
//! short timeout, caches results in `<config_dir>/hltb_cache.json` for
//! 14 days, and returns `Ok(None)` cleanly when offline, rate-limited,
//! or unmatched so Game Detail never breaks.

use crate::stats::title_key;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const CACHE_TTL_SECS: u64 = 14 * 86_400;
const HTTP_TIMEOUT_SECS: u64 = 10;
const DEFAULT_SEARCH_PATH: &str = "/api/search/site";
const USER_AGENT: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HltbEntry {
    pub game_id: u64,
    pub game_name: String,
    pub main_seconds: u64,
    pub plus_seconds: u64,
    pub complete_seconds: u64,
    pub all_styles_seconds: u64,
    pub url: String,
    pub fetched_at: u64,
}

impl HltbEntry {
    pub fn has_times(&self) -> bool {
        self.main_seconds > 0
            || self.plus_seconds > 0
            || self.complete_seconds > 0
            || self.all_styles_seconds > 0
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct HltbCache {
    pub entries: HashMap<String, HltbEntry>,
    #[serde(skip)]
    pub path: PathBuf,
}

impl HltbCache {
    pub fn default_path() -> PathBuf {
        crate::config_dir().join("hltb_cache.json")
    }

    pub fn load_default() -> Self {
        Self::load(Self::default_path())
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

    pub fn get(&self, title: &str) -> Option<&HltbEntry> {
        let key = title_key(&clean_search_title(title));
        self.entries.get(&key)
    }

    pub fn get_fresh(&self, title: &str, now_unix: u64) -> Option<&HltbEntry> {
        let entry = self.get(title)?;
        if now_unix.saturating_sub(entry.fetched_at) <= CACHE_TTL_SECS {
            Some(entry)
        } else {
            None
        }
    }

    pub fn put(&mut self, title: &str, entry: HltbEntry) {
        let key = title_key(&clean_search_title(title));
        if !key.is_empty() {
            self.entries.insert(key, entry);
        }
    }
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Strip trademark symbols and noisy parenthetical edition/year suffixes
/// before querying HowLongToBeat.
pub fn clean_search_title(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut paren_depth: usize = 0;
    for ch in title.chars() {
        match ch {
            '™' | '®' | '©' => continue,
            '(' => paren_depth += 1,
            ')' => paren_depth = paren_depth.saturating_sub(1),
            _ if paren_depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Format completion seconds into a concise human-readable duration.
pub fn format_hours(seconds: u64) -> String {
    if seconds == 0 {
        return "—".to_string();
    }
    if seconds < 3600 {
        let mins = (seconds / 60).max(1);
        return format!("{mins}m");
    }
    let half_hours = ((seconds as f64 / 1800.0).round() as u64).max(2);
    if half_hours % 2 == 0 {
        format!("{}h", half_hours / 2)
    } else {
        format!("{}.5h", half_hours / 2)
    }
}

/// Build a public search URL for fallback "View on HowLongToBeat" links.
pub fn search_page_url(title: &str) -> String {
    let cleaned = clean_search_title(title);
    let encoded: String = cleaned
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            b' ' => "%20".to_string(),
            _ => format!("%{:02X}", b),
        })
        .collect();
    format!("https://howlongtobeat.com/?q={encoded}")
}

fn token_set(s: &str) -> HashSet<String> {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

fn similarity_score(query: &str, candidate: &str) -> f64 {
    let q_clean = clean_search_title(query);
    let c_clean = clean_search_title(candidate);
    let q_key = title_key(&q_clean);
    let c_key = title_key(&c_clean);
    if q_key.is_empty() || c_key.is_empty() {
        return 0.0;
    }
    if q_key == c_key {
        return 1.0;
    }
    let q_tokens = token_set(&q_clean);
    let c_tokens = token_set(&c_clean);
    let inter = q_tokens.intersection(&c_tokens).count() as f64;
    let union = q_tokens.union(&c_tokens).count().max(1) as f64;
    let jaccard = inter / union;
    if c_key.contains(&q_key) || q_key.contains(&c_key) {
        (jaccard + 0.25).min(0.95)
    } else {
        jaccard
    }
}

/// Parse HowLongToBeat search JSON and return the best matching game.
pub fn parse_search_response(
    json_text: &str,
    query_title: &str,
    fetched_at: u64,
) -> Option<HltbEntry> {
    let value: serde_json::Value = serde_json::from_str(json_text).ok()?;
    let data = value.get("data")?.as_array()?;
    let mut best: Option<(f64, HltbEntry)> = None;

    for item in data {
        let Some(game_id) = item.get("game_id").and_then(|v| v.as_u64()) else {
            continue;
        };
        let Some(game_name) = item.get("game_name").and_then(|v| v.as_str()) else {
            continue;
        };
        let score = similarity_score(query_title, game_name);
        if score < 0.4 {
            continue;
        }
        let main_seconds = item.get("comp_main").and_then(|v| v.as_u64()).unwrap_or(0);
        let plus_seconds = item.get("comp_plus").and_then(|v| v.as_u64()).unwrap_or(0);
        let complete_seconds = item.get("comp_100").and_then(|v| v.as_u64()).unwrap_or(0);
        let all_styles_seconds = item.get("comp_all").and_then(|v| v.as_u64()).unwrap_or(0);
        let entry = HltbEntry {
            game_id,
            game_name: game_name.to_string(),
            main_seconds,
            plus_seconds,
            complete_seconds,
            all_styles_seconds,
            url: format!("https://howlongtobeat.com/game/{game_id}"),
            fetched_at,
        };
        // Slightly prefer entries that actually have completion data when scores tie.
        let adjusted = score + if entry.has_times() { 0.02 } else { 0.0 };
        if best.as_ref().is_none_or(|(b, _)| adjusted > *b) {
            best = Some((adjusted, entry));
        }
    }

    best.map(|(_, e)| e)
}

/// Fallback helper to discover a rotated `/api/...` POST search path from
/// a HowLongToBeat frontend JS chunk if `/api/search/site` returns 404.
pub fn extract_search_endpoint(script_js: &str) -> Option<String> {
    let mut rest = script_js;
    while let Some(pos) = rest.find("/api/") {
        let after = &rest[pos..];
        let end = after
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '/' && c != '_' && c != '-')
            .unwrap_or(after.len());
        let candidate = &after[..end];
        let window_end = (end + 160).min(after.len());
        let window = &after[..window_end];
        if candidate.len() > 5
            && !candidate.starts_with("/api/user")
            && !candidate.starts_with("/api/logout")
            && !candidate.starts_with("/api/error")
            && window.contains("POST")
        {
            return Some(candidate.to_string());
        }
        rest = &rest[pos + 5..];
    }
    None
}

fn search_payload(cleaned_title: &str) -> serde_json::Value {
    let terms: Vec<&str> = cleaned_title.split_whitespace().collect();
    serde_json::json!({
        "searchType": "games",
        "searchTerms": terms,
        "searchPage": 1,
        "size": 10,
        "searchOptions": {
            "games": {
                "userId": 0,
                "platform": "",
                "sortCategory": "popular",
                "rangeCategory": "main",
                "rangeTime": { "min": null, "max": null },
                "gameplay": { "perspective": "", "flow": "", "genre": "", "difficulty": "" },
                "year": "",
                "modifier": ""
            },
            "users": { "sortCategory": "postcount" },
            "lists": { "sortCategory": "follows" },
            "filter": "",
            "sort": 0,
            "randomizer": 0
        },
        "useCache": true
    })
}

fn request_token(agent: &ureq::Agent, search_path: &str, now_ms: u128) -> Option<String> {
    let init_url = format!("https://howlongtobeat.com{search_path}/init?t={now_ms}");
    let mut resp = agent
        .get(&init_url)
        .header("User-Agent", USER_AGENT)
        .header("Referer", "https://howlongtobeat.com/")
        .header("Accept", "application/json")
        .call()
        .ok()?;
    let body = resp.body_mut().read_to_string().ok()?;
    let json: serde_json::Value = serde_json::from_str(&body).ok()?;
    json.get("token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// Fetch HowLongToBeat time-to-beat data for `title`, using the persistent
/// local cache first unless `force_refresh` is true.
///
/// Degrades gracefully: if offline, blocked, or unmatched, returns any
/// stale cached entry or `Ok(None)` instead of failing the UI.
pub fn fetch_hltb_with_cache(
    title: &str,
    force_refresh: bool,
    cache_path: &Path,
) -> Option<HltbEntry> {
    let cleaned = clean_search_title(title);
    if cleaned.is_empty() {
        return None;
    }
    let now = now_unix();
    let mut cache = HltbCache::load(cache_path.to_path_buf());
    if !force_refresh {
        if let Some(hit) = cache.get_fresh(&cleaned, now) {
            return Some(hit.clone());
        }
    }

    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(HTTP_TIMEOUT_SECS)))
        .build()
        .new_agent();

    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);

    let token = match request_token(&agent, DEFAULT_SEARCH_PATH, now_ms) {
        Some(t) => t,
        None => return cache.get(&cleaned).cloned(),
    };

    let url = format!("https://howlongtobeat.com{DEFAULT_SEARCH_PATH}");
    let payload = search_payload(&cleaned);
    let resp = agent
        .post(&url)
        .header("User-Agent", USER_AGENT)
        .header("Referer", "https://howlongtobeat.com/")
        .header("Origin", "https://howlongtobeat.com")
        .header("Accept", "application/json")
        .header("Content-Type", "application/json")
        .header("x-auth-token", &token)
        .send(payload.to_string());

    let Ok(mut resp) = resp else {
        return cache.get(&cleaned).cloned();
    };
    let Ok(text) = resp.body_mut().read_to_string() else {
        return cache.get(&cleaned).cloned();
    };

    if let Some(entry) = parse_search_response(&text, &cleaned, now) {
        cache.put(&cleaned, entry.clone());
        let _ = cache.save();
        Some(entry)
    } else {
        cache.get(&cleaned).cloned()
    }
}

pub fn fetch_hltb(title: &str, force_refresh: bool) -> Option<HltbEntry> {
    fetch_hltb_with_cache(title, force_refresh, &HltbCache::default_path())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_trademarks_and_parentheticals() {
        assert_eq!(clean_search_title("Hades™ (2020)  ®"), "Hades");
        assert_eq!(
            clean_search_title("The Witcher® 3: Wild Hunt"),
            "The Witcher 3: Wild Hunt"
        );
    }

    #[test]
    fn formats_hours_cleanly() {
        assert_eq!(format_hours(0), "—");
        assert_eq!(format_hours(1800), "30m");
        assert_eq!(format_hours(3600 * 22 + 1800), "22.5h");
        assert_eq!(format_hours(3600 * 48), "48h");
    }

    #[test]
    fn parses_best_match_from_hltb_json() {
        let json = r#"{
            "count": 2,
            "data": [
                {
                    "game_id": 99999,
                    "game_name": "Hades II",
                    "comp_main": 72000,
                    "comp_plus": 144000,
                    "comp_100": 288000,
                    "comp_all": 120000
                },
                {
                    "game_id": 62941,
                    "game_name": "Hades",
                    "comp_main": 81000,
                    "comp_plus": 172800,
                    "comp_100": 338400,
                    "comp_all": 162000
                }
            ]
        }"#;
        let entry = parse_search_response(json, "Hades", 1_700_000_000).unwrap();
        assert_eq!(entry.game_id, 62941);
        assert_eq!(entry.game_name, "Hades");
        assert_eq!(entry.main_seconds, 81000);
        assert_eq!(entry.complete_seconds, 338400);
        assert_eq!(entry.url, "https://howlongtobeat.com/game/62941");
    }

    #[test]
    fn rejects_unrelated_matches() {
        let json =
            r#"{"data":[{"game_id":1,"game_name":"Completely Different Game","comp_main":3600}]}"#;
        assert!(parse_search_response(json, "Hollow Knight", 100).is_none());
    }

    #[test]
    fn extracts_search_endpoint_from_bundle() {
        let js = r#"fetch("/api/user"); fetch("/api/search/site",{method:"POST",headers:{}})"#;
        assert_eq!(
            extract_search_endpoint(js).as_deref(),
            Some("/api/search/site")
        );
    }

    #[test]
    fn cache_round_trips_and_respects_ttl() {
        let dir = std::env::temp_dir().join(format!("omniplay-hltb-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("hltb_cache.json");
        let mut cache = HltbCache::load(path.clone());
        let entry = HltbEntry {
            game_id: 62941,
            game_name: "Hades".into(),
            main_seconds: 81000,
            plus_seconds: 172800,
            complete_seconds: 338400,
            all_styles_seconds: 162000,
            url: "https://howlongtobeat.com/game/62941".into(),
            fetched_at: 1_000_000,
        };
        cache.put("Hades™", entry.clone());
        cache.save().unwrap();

        let loaded = HltbCache::load(path);
        assert_eq!(loaded.get_fresh("Hades", 1_000_100), Some(&entry));
        assert!(loaded
            .get_fresh("Hades", 1_000_000 + CACHE_TTL_SECS + 1)
            .is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
