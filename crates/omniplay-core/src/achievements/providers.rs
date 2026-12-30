//! Non-Steam achievement providers: GOG Galaxy, Epic Games (via Legendary
//! metadata/auth), and RetroAchievements (for emulated ROMs).
//!
//! All providers reuse `GameAchievement` / `GameAchievementsSummary` and the
//! shared `AchievementsCache`, degrade gracefully when offline or when a store
//! restricts API access, and never log API keys or bearer tokens.

use crate::achievements::{AchievementsCache, GameAchievement, GameAchievementsSummary};
use crate::backends::BackendConnector;
use crate::config::AppConfig;
use crate::model::{Game, Store};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const HTTP_TIMEOUT_SECS: u64 = 10;
/// RetroAchievements asks clients to cache per-system game/hash lists aggressively.
pub const RA_GAMELIST_TTL_SECS: u64 = 7 * 24 * 3600;
/// Max cartridge ROM size we read into memory for RetroAchievements MD5 hashing (64 MiB).
const MAX_CARTRIDGE_HASH_BYTES: u64 = 64 * 1024 * 1024;

// ---- HTTP abstraction for clean mocking in tests ----------------------

pub trait HttpFetcher {
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Option<String>;
    fn post_json(&self, url: &str, headers: &[(&str, &str)], body: &str) -> Option<String>;
}

pub struct UreqFetcher {
    agent: ureq::Agent,
}

impl UreqFetcher {
    pub fn new() -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(HTTP_TIMEOUT_SECS)))
            .build()
            .new_agent();
        Self { agent }
    }
}

impl Default for UreqFetcher {
    fn default() -> Self {
        Self::new()
    }
}

impl HttpFetcher for UreqFetcher {
    fn get(&self, url: &str, headers: &[(&str, &str)]) -> Option<String> {
        let mut req = self.agent.get(url).header("User-Agent", "OmniPlay/0.13");
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let mut resp = req.call().ok()?;
        resp.body_mut().read_to_string().ok()
    }

    fn post_json(&self, url: &str, headers: &[(&str, &str)], body: &str) -> Option<String> {
        let mut req = self
            .agent
            .post(url)
            .header("User-Agent", "OmniPlay/0.13")
            .header("Content-Type", "application/json");
        for (k, v) in headers {
            req = req.header(*k, *v);
        }
        let mut resp = req.send(body).ok()?;
        resp.body_mut().read_to_string().ok()
    }
}

// ---- Shared helpers ---------------------------------------------------

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub(crate) fn sort_achievements(achievements: &mut [GameAchievement]) {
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
}

fn percent_of(unlocked: usize, total: usize) -> u8 {
    (unlocked * 100).checked_div(total).unwrap_or(0).min(100) as u8
}

fn stale_cached(cache: &AchievementsCache, game_id: &str) -> Option<GameAchievementsSummary> {
    let stale = cache.entries.get(game_id)?;
    let mut cached = stale.clone();
    cached.source = "cache".to_string();
    Some(cached)
}

fn url_encode_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Parse UTC timestamps in ISO-8601 (`2024-05-10T18:22:30Z`, `+00:00`, fractional
/// seconds) or SQL UTC (`2024-05-10 18:22:30`) into Unix seconds.
pub fn parse_timestamp_utc(raw: &str) -> u64 {
    let s = raw.trim();
    if s.len() < 19 {
        return 0;
    }
    let bytes = s.as_bytes();
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || (bytes[10] != b'T' && bytes[10] != b't' && bytes[10] != b' ')
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return 0;
    }
    let Ok(year) = s[0..4].parse::<i64>() else {
        return 0;
    };
    let Ok(month) = s[5..7].parse::<u32>() else {
        return 0;
    };
    let Ok(day) = s[8..10].parse::<u32>() else {
        return 0;
    };
    let Ok(hour) = s[11..13].parse::<u64>() else {
        return 0;
    };
    let Ok(min) = s[14..16].parse::<u64>() else {
        return 0;
    };
    let Ok(sec) = s[17..19].parse::<u64>() else {
        return 0;
    };
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) || hour > 23 || min > 59 || sec > 60 {
        return 0;
    }
    // Howard Hinnant's days_from_civil algorithm (proleptic Gregorian).
    let y = year - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = (y - era * 400) as u64;
    let m = month as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + (day as u64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + (doe as i64) - 719_468;
    if days < 0 {
        return 0;
    }
    (days as u64) * 86_400 + hour * 3600 + min * 60 + sec
}

/// Pure-Rust RFC 1321 MD5 returning a 32-char lowercase hex digest.
/// Used exclusively for RetroAchievements ROM file matching (non-cryptographic).
pub fn md5_hex(input: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];

    let mut a0: u32 = 0x6745_2301;
    let mut b0: u32 = 0xefcd_ab89;
    let mut c0: u32 = 0x98ba_dcfe;
    let mut d0: u32 = 0x1032_5476;

    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut msg = input.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    for chunk in msg.as_chunks::<64>().0 {
        let mut m = [0u32; 16];
        for (i, word) in m.iter_mut().enumerate() {
            let off = i * 4;
            *word =
                u32::from_le_bytes([chunk[off], chunk[off + 1], chunk[off + 2], chunk[off + 3]]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(S[i]));
            a = temp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut digest = [0u8; 16];
    digest[0..4].copy_from_slice(&a0.to_le_bytes());
    digest[4..8].copy_from_slice(&b0.to_le_bytes());
    digest[8..12].copy_from_slice(&c0.to_le_bytes());
    digest[12..16].copy_from_slice(&d0.to_le_bytes());
    let mut hex = String::with_capacity(32);
    for byte in digest {
        hex.push_str(&format!("{byte:02x}"));
    }
    hex
}

// =======================================================================
// 1. RetroAchievements (Emulated ROMs)
// =======================================================================

/// Map OmniPlay's `rom_library::system_id` to RetroAchievements console IDs.
/// Returns `None` for systems RetroAchievements does not track (Wii, Wii U, Switch).
pub fn ra_console_id_for_system(system_id: &str) -> Option<u32> {
    match system_id {
        "genesis" => Some(1),
        "n64" => Some(2),
        "snes" => Some(3),
        "gb" => Some(4),
        "gba" => Some(5),
        "gbc" => Some(6),
        "nes" => Some(7),
        "ps1" => Some(12),
        "gc" => Some(16),
        "nds" => Some(18),
        "ps2" => Some(21),
        "arcade" => Some(27),
        "dreamcast" => Some(40),
        "psp" => Some(41),
        "3ds" => Some(62),
        _ => None,
    }
}

/// Compute a RetroAchievements-compatible MD5 hash for cartridge ROM formats
/// (NES, SNES, GB, GBC, GBA, Genesis, N64).
///
/// Disc-based and arcade systems (PS1, PS2, PSP, GameCube, Dreamcast, NDS, 3DS,
/// Arcade) use format-specific executable/filesystem hashing in `rcheevos`, so
/// this function returns `None` for them and the caller falls back to normalized
/// title matching against the cached console game list.
pub fn compute_ra_rom_hash(rom_path: &Path, system_id: &str) -> Option<String> {
    if !matches!(
        system_id,
        "nes" | "snes" | "gb" | "gbc" | "gba" | "genesis" | "n64"
    ) {
        return None;
    }
    let meta = std::fs::metadata(rom_path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_CARTRIDGE_HASH_BYTES {
        return None;
    }
    let data = std::fs::read(rom_path).ok()?;
    Some(compute_ra_rom_hash_bytes(&data, system_id))
}

/// Pure byte-slice variant of `compute_ra_rom_hash` for deterministic testing.
pub fn compute_ra_rom_hash_bytes(data: &[u8], system_id: &str) -> String {
    match system_id {
        "nes" => {
            // Strip 16-byte iNES header ("NES\x1a") per rcheevos rules.
            let slice = if data.len() > 16 && &data[..4] == b"NES" {
                &data[16..]
            } else {
                data
            };
            md5_hex(slice)
        }
        "snes" => {
            // Strip 512-byte SMC/SWC copier header when present.
            let slice = if data.len() > 512 && data.len() % 1024 == 512 {
                &data[512..]
            } else {
                data
            };
            md5_hex(slice)
        }
        "n64" => {
            // Normalize .v64 (16-bit byte-swapped) or .n64 (32-bit LE word-swapped)
            // to big-endian .z64 before hashing.
            if data.len() >= 4 && data[0..4] == [0x37, 0x80, 0x40, 0x12] {
                let mut normalized = data.to_vec();
                for pair in normalized.as_chunks_mut::<2>().0 {
                    pair.swap(0, 1);
                }
                md5_hex(&normalized)
            } else if data.len() >= 4 && data[0..4] == [0x40, 0x12, 0x37, 0x80] {
                let mut normalized = data.to_vec();
                for quad in normalized.as_chunks_mut::<4>().0 {
                    quad.reverse();
                }
                md5_hex(&normalized)
            } else {
                md5_hex(data)
            }
        }
        _ => md5_hex(data),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RaGameListEntry {
    pub id: u64,
    pub title: String,
    pub hashes: Vec<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct RaGameListDiskCache {
    fetched_at: u64,
    entries: Vec<RaGameListEntry>,
}

pub fn parse_ra_game_list(json_text: &str) -> Vec<RaGameListEntry> {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(json_text) else {
        return Vec::new();
    };
    let Some(arr) = val.as_array() else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| {
            let id = item.get("ID").and_then(|v| v.as_u64())?;
            let title = item.get("Title").and_then(|v| v.as_str())?.to_string();
            let hashes = item
                .get("Hashes")
                .and_then(|v| v.as_array())
                .map(|list| {
                    list.iter()
                        .filter_map(|h| h.as_str().map(|s| s.trim().to_ascii_lowercase()))
                        .filter(|s| !s.is_empty())
                        .collect()
                })
                .unwrap_or_default();
            Some(RaGameListEntry { id, title, hashes })
        })
        .collect()
}

/// Normalize a game title for fallback matching: drop parenthesized/bracketed
/// region/revision tags like `(USA)`, `(Rev 1)`, `[!]`, and compare lowercase
/// alphanumeric tokens.
pub fn normalize_title(title: &str) -> String {
    let mut cleaned = String::with_capacity(title.len());
    let mut paren_depth: u32 = 0;
    let mut bracket_depth: u32 = 0;
    for ch in title.chars() {
        match ch {
            '(' => paren_depth += 1,
            ')' => paren_depth = paren_depth.saturating_sub(1),
            '[' => bracket_depth += 1,
            ']' => bracket_depth = bracket_depth.saturating_sub(1),
            _ if paren_depth == 0 && bracket_depth == 0 => cleaned.push(ch),
            _ => {}
        }
    }
    let mut tokens = Vec::new();
    let mut cur = String::new();
    for ch in cleaned.chars() {
        if ch.is_ascii_alphanumeric() {
            cur.push(ch.to_ascii_lowercase());
        } else if !cur.is_empty() {
            tokens.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    tokens.join(" ")
}

/// Match a ROM against a RetroAchievements console game list: exact MD5 hash
/// match first, falling back to normalized title match.
pub fn match_ra_game(
    entries: &[RaGameListEntry],
    rom_hash: Option<&str>,
    game_title: &str,
) -> Option<(u64, &'static str)> {
    if let Some(hash) = rom_hash {
        let needle = hash.trim().to_ascii_lowercase();
        if let Some(hit) = entries
            .iter()
            .find(|e| e.hashes.iter().any(|h| h == &needle))
        {
            return Some((hit.id, "hash"));
        }
    }
    let norm = normalize_title(game_title);
    if norm.is_empty() {
        return None;
    }
    entries
        .iter()
        .find(|e| normalize_title(&e.title) == norm)
        .map(|e| (e.id, "title"))
}

pub fn parse_ra_game_progress(
    game_id: &str,
    json_text: &str,
    fetched_at: u64,
) -> Result<GameAchievementsSummary, String> {
    let val: serde_json::Value = serde_json::from_str(json_text)
        .map_err(|e| format!("Invalid RetroAchievements JSON: {e}"))?;

    let players = val
        .get("NumDistinctPlayersCasual")
        .and_then(|v| v.as_u64())
        .or_else(|| {
            val.get("NumDistinctPlayersHardcore")
                .and_then(|v| v.as_u64())
        })
        .unwrap_or(0);

    let mut achievements = Vec::new();
    if let Some(obj) = val.get("Achievements").and_then(|v| v.as_object()) {
        for (key, item) in obj {
            let id = item
                .get("ID")
                .and_then(|v| {
                    v.as_u64()
                        .map(|n| n.to_string())
                        .or_else(|| v.as_str().map(str::to_string))
                })
                .unwrap_or_else(|| key.clone());
            let name = item
                .get("Title")
                .and_then(|v| v.as_str())
                .unwrap_or(&id)
                .to_string();
            let description = item
                .get("Description")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let date_hc = item.get("DateEarnedHardcore").and_then(|v| v.as_str());
            let date_soft = item.get("DateEarned").and_then(|v| v.as_str());
            let unlocked = date_hc.is_some() || date_soft.is_some();
            let unlock_time = date_hc.or(date_soft).map(parse_timestamp_utc).unwrap_or(0);
            let badge = item.get("BadgeName").and_then(|v| v.as_str()).filter(|s| {
                !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            });
            let icon = badge.map(|b| format!("https://media.retroachievements.org/Badge/{b}.png"));
            let icon_gray =
                badge.map(|b| format!("https://media.retroachievements.org/Badge/{b}_lock.png"));
            let global_percent = if players > 0 {
                item.get("NumAwarded")
                    .and_then(|v| v.as_u64())
                    .map(|awarded| {
                        ((awarded as f64 / players as f64) * 100.0).clamp(0.0, 100.0) as f32
                    })
            } else {
                None
            };
            achievements.push(GameAchievement {
                id,
                name,
                description,
                unlocked,
                unlock_time,
                icon,
                icon_gray,
                global_percent,
            });
        }
    }

    sort_achievements(&mut achievements);
    let total = achievements.len();
    let unlocked = achievements.iter().filter(|a| a.unlocked).count();
    let percent = percent_of(unlocked, total);

    Ok(GameAchievementsSummary {
        game_id: game_id.to_string(),
        store: Store::Emulation,
        unlocked,
        total,
        percent,
        achievements,
        source: "retroachievements_api".to_string(),
        message: if total == 0 {
            Some("This game has no RetroAchievements set yet.".to_string())
        } else {
            None
        },
        fetched_at,
    })
}

fn ra_gamelist_cache_path(cache_dir: &Path, console_id: u32) -> PathBuf {
    cache_dir.join(format!("ra_gamelist_{console_id}.json"))
}

fn load_or_fetch_ra_game_list(
    console_id: u32,
    api_key: &str,
    cache_dir: &Path,
    force_refresh: bool,
    now: u64,
    fetcher: &dyn HttpFetcher,
) -> Option<Vec<RaGameListEntry>> {
    let path = ra_gamelist_cache_path(cache_dir, console_id);
    let disk: Option<RaGameListDiskCache> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    if !force_refresh {
        if let Some(ref cached) = disk {
            if now.saturating_sub(cached.fetched_at) <= RA_GAMELIST_TTL_SECS
                && !cached.entries.is_empty()
            {
                return Some(cached.entries.clone());
            }
        }
    }
    let url = format!(
        "https://retroachievements.org/API/API_GetGameList.php?y={}&i={console_id}&h=1&f=1",
        url_encode_component(api_key)
    );
    if let Some(body) = fetcher.get(&url, &[]) {
        let entries = parse_ra_game_list(&body);
        if !entries.is_empty() {
            let record = RaGameListDiskCache {
                fetched_at: now,
                entries: entries.clone(),
            };
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Ok(json) = serde_json::to_string(&record) {
                let _ = std::fs::write(&path, json);
            }
            return Some(entries);
        }
    }
    disk.map(|d| d.entries).filter(|e| !e.is_empty())
}

pub fn fetch_retroachievements_with_fetcher(
    game: &Game,
    cfg: &AppConfig,
    force_refresh: bool,
    cache_path: &Path,
    fetcher: &dyn HttpFetcher,
) -> GameAchievementsSummary {
    let now = now_unix();
    let mut cache = AchievementsCache::load(cache_path.to_path_buf());
    if !force_refresh {
        if let Some(hit) = cache.get_fresh(&game.id, now) {
            let mut cached = hit.clone();
            cached.source = "cache".to_string();
            return cached;
        }
    }

    let (Some(username), Some(api_key)) = (
        cfg.retroachievements_username(),
        cfg.retroachievements_api_key(),
    ) else {
        if let Some(cached) = stale_cached(&cache, &game.id) {
            return cached;
        }
        return GameAchievementsSummary::unavailable(
            &game.id,
            Store::Emulation,
            "Configure your RetroAchievements username and Web API key in Settings → Library to view emulated game achievements.",
        );
    };

    let system_id = game.categories.first().map(String::as_str).unwrap_or("");
    let Some(console_id) = ra_console_id_for_system(system_id) else {
        return GameAchievementsSummary::unavailable(
            &game.id,
            Store::Emulation,
            "RetroAchievements does not currently support this console.",
        );
    };

    let cache_dir = cache_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(crate::config_dir);

    let Some(entries) = load_or_fetch_ra_game_list(
        console_id,
        &api_key,
        &cache_dir,
        force_refresh,
        now,
        fetcher,
    ) else {
        if let Some(cached) = stale_cached(&cache, &game.id) {
            return cached;
        }
        return GameAchievementsSummary::unavailable(
            &game.id,
            Store::Emulation,
            "Could not reach RetroAchievements (offline, invalid API key, or timed out).",
        );
    };

    let rom_hash = game
        .executable
        .as_deref()
        .and_then(|p| compute_ra_rom_hash(p, system_id));

    let Some((ra_game_id, match_method)) =
        match_ra_game(&entries, rom_hash.as_deref(), &game.title)
    else {
        return GameAchievementsSummary::unavailable(
            &game.id,
            Store::Emulation,
            "No matching RetroAchievements set found for this ROM (check ROM hash or title).",
        );
    };

    let url = format!(
        "https://retroachievements.org/API/API_GetGameInfoAndUserProgress.php?y={}&u={}&g={ra_game_id}",
        url_encode_component(&api_key),
        url_encode_component(&username)
    );
    let Some(body) = fetcher.get(&url, &[]) else {
        if let Some(cached) = stale_cached(&cache, &game.id) {
            return cached;
        }
        return GameAchievementsSummary::unavailable(
            &game.id,
            Store::Emulation,
            "Could not reach RetroAchievements (offline or timed out).",
        );
    };

    match parse_ra_game_progress(&game.id, &body, now) {
        Ok(mut summary) => {
            if match_method == "title" && summary.total > 0 && summary.message.is_none() {
                summary.message = Some(
                    "Matched on RetroAchievements by title (exact ROM hash unavailable for this format)."
                        .to_string(),
                );
            }
            if summary.source == "retroachievements_api" {
                cache.entries.insert(game.id.clone(), summary.clone());
                let _ = cache.save();
            }
            summary
        }
        Err(_) => {
            if let Some(cached) = stale_cached(&cache, &game.id) {
                return cached;
            }
            GameAchievementsSummary::unavailable(
                &game.id,
                Store::Emulation,
                "Could not parse RetroAchievements response.",
            )
        }
    }
}

// =======================================================================
// 2. GOG Galaxy Achievements
// =======================================================================

#[derive(Clone, PartialEq, Eq)]
pub struct GogCredentials {
    pub access_token: String,
    pub user_id: String,
}

impl std::fmt::Debug for GogCredentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GogCredentials")
            .field("access_token", &"[redacted]")
            .field("user_id", &self.user_id)
            .finish()
    }
}

/// Extract the GOG Galaxy `clientId` from an installed game's `goggame-<id>.info`
/// manifest when available.
pub fn find_local_gog_client_id(install_dir: &Path, store_id: &str) -> Option<String> {
    let direct = install_dir.join(format!("goggame-{store_id}.info"));
    if let Some(cid) = read_gog_info_client_id(&direct) {
        return Some(cid);
    }
    let entries = std::fs::read_dir(install_dir).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("goggame-") && name.ends_with(".info") {
            if let Some(cid) = read_gog_info_client_id(&entry.path()) {
                return Some(cid);
            }
        }
    }
    None
}

fn read_gog_info_client_id(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let val: serde_json::Value = serde_json::from_str(&text).ok()?;
    val.get("clientId")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn resolve_gog_credentials(fetcher: &dyn HttpFetcher) -> Option<GogCredentials> {
    let backend = BackendConnector::gog();
    let out = backend.cmd(&["auth"]).run().ok()?;
    let val: serde_json::Value = serde_json::from_str(out.trim()).ok()?;
    let access_token = val
        .get("access_token")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();

    let user_id = val
        .get("user_id")
        .and_then(|v| {
            v.as_str()
                .map(str::to_string)
                .or_else(|| v.as_u64().map(|n| n.to_string()))
        })
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let auth_header = format!("Bearer {access_token}");
            let body = fetcher.get(
                "https://embed.gog.com/userData.json",
                &[("Authorization", &auth_header)],
            )?;
            let u: serde_json::Value = serde_json::from_str(&body).ok()?;
            u.get("userId")
                .and_then(|v| {
                    v.as_str()
                        .map(str::to_string)
                        .or_else(|| v.as_u64().map(|n| n.to_string()))
                })
                .filter(|s| !s.is_empty())
        })?;

    Some(GogCredentials {
        access_token,
        user_id,
    })
}

pub fn parse_gog_achievements(
    game_id: &str,
    json_text: &str,
    fetched_at: u64,
) -> Result<GameAchievementsSummary, String> {
    let val: serde_json::Value = serde_json::from_str(json_text)
        .map_err(|e| format!("Invalid GOG achievements JSON: {e}"))?;
    let items = val
        .get("items")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Missing items array in GOG achievements response".to_string())?;

    let mut achievements: Vec<GameAchievement> = items
        .iter()
        .filter_map(|item| {
            let id = item
                .get("achievement_key")
                .or_else(|| item.get("achievement_id"))
                .and_then(|v| {
                    v.as_str()
                        .map(str::to_string)
                        .or_else(|| v.as_u64().map(|n| n.to_string()))
                })?;
            let name = item
                .get("name")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(&id)
                .to_string();
            let description = item
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let date_unlocked = item
                .get("date_unlocked")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty());
            let unlocked = date_unlocked.is_some();
            let unlock_time = date_unlocked.map(parse_timestamp_utc).unwrap_or(0);
            let icon = item
                .get("image_url_unlocked")
                .and_then(|v| v.as_str())
                .filter(|s| s.starts_with("https://") || s.starts_with("http://"))
                .map(str::to_string);
            let icon_gray = item
                .get("image_url_locked")
                .and_then(|v| v.as_str())
                .filter(|s| s.starts_with("https://") || s.starts_with("http://"))
                .map(str::to_string);
            let global_percent = item
                .get("rarity")
                .and_then(|v| {
                    v.as_f64()
                        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
                })
                .map(|p| (p as f32).clamp(0.0, 100.0));
            Some(GameAchievement {
                id,
                name,
                description,
                unlocked,
                unlock_time,
                icon,
                icon_gray,
                global_percent,
            })
        })
        .collect();

    sort_achievements(&mut achievements);
    let total = achievements.len();
    let unlocked = achievements.iter().filter(|a| a.unlocked).count();
    let percent = percent_of(unlocked, total);

    Ok(GameAchievementsSummary {
        game_id: game_id.to_string(),
        store: Store::Gog,
        unlocked,
        total,
        percent,
        achievements,
        source: "gog_api".to_string(),
        message: if total == 0 {
            Some("This GOG title has no Galaxy achievements.".to_string())
        } else {
            None
        },
        fetched_at,
    })
}

pub fn fetch_gog_achievements_with_fetcher(
    game: &Game,
    creds: Option<GogCredentials>,
    force_refresh: bool,
    cache_path: &Path,
    fetcher: &dyn HttpFetcher,
) -> GameAchievementsSummary {
    let store_id = game.store_id.as_deref().unwrap_or("").trim();
    if store_id.is_empty() {
        return GameAchievementsSummary::unavailable(
            &game.id,
            Store::Gog,
            "Missing GOG product ID for achievements lookup.",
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

    let Some(creds) = creds else {
        if let Some(cached) = stale_cached(&cache, &game.id) {
            return cached;
        }
        return GameAchievementsSummary::unavailable(
            &game.id,
            Store::Gog,
            "Sign in to GOG in Stores & accounts to view GOG achievements.",
        );
    };

    let client_id = game
        .install_dir
        .as_deref()
        .and_then(|dir| find_local_gog_client_id(dir, store_id))
        .unwrap_or_else(|| store_id.to_string());

    let auth_header = format!("Bearer {}", creds.access_token);
    let url = format!(
        "https://gameplay.gog.com/clients/{}/users/{}/achievements?locale=en-US",
        url_encode_component(&client_id),
        url_encode_component(&creds.user_id)
    );

    let Some(body) = fetcher.get(&url, &[("Authorization", &auth_header)]) else {
        if let Some(cached) = stale_cached(&cache, &game.id) {
            return cached;
        }
        return GameAchievementsSummary::unavailable(
            &game.id,
            Store::Gog,
            "GOG achievements unavailable (offline, game has no Galaxy achievements, or requires installing the game first to resolve its Galaxy client ID).",
        );
    };

    match parse_gog_achievements(&game.id, &body, now) {
        Ok(summary) => {
            if summary.source == "gog_api" {
                cache.entries.insert(game.id.clone(), summary.clone());
                let _ = cache.save();
            }
            summary
        }
        Err(_) => {
            if let Some(cached) = stale_cached(&cache, &game.id) {
                return cached;
            }
            GameAchievementsSummary::unavailable(
                &game.id,
                Store::Gog,
                "Could not parse GOG achievements response.",
            )
        }
    }
}

pub fn fetch_gog_achievements(
    game: &Game,
    force_refresh: bool,
    cache_path: &Path,
) -> GameAchievementsSummary {
    let fetcher = UreqFetcher::new();
    let creds = resolve_gog_credentials(&fetcher);
    fetch_gog_achievements_with_fetcher(game, creds, force_refresh, cache_path, &fetcher)
}

// =======================================================================
// 3. Epic Games Achievements (Legendary metadata + Epic GraphQL)
// =======================================================================

#[derive(Clone, PartialEq, Eq)]
pub struct EpicCredentials {
    pub access_token: String,
    pub account_id: String,
}

impl std::fmt::Debug for EpicCredentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EpicCredentials")
            .field("access_token", &"[redacted]")
            .field("account_id", &self.account_id)
            .finish()
    }
}

/// Read Legendary's `user.json` for the signed-in Epic account id and token.
pub fn read_legendary_credentials(legendary_dir: &Path) -> Option<EpicCredentials> {
    let text = std::fs::read_to_string(legendary_dir.join("user.json")).ok()?;
    let val: serde_json::Value = serde_json::from_str(&text).ok()?;
    let access_token = val
        .get("access_token")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();
    let account_id = val
        .get("account_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();
    Some(EpicCredentials {
        access_token,
        account_id,
    })
}

/// Resolve an Epic game's `sandboxId` (Epic namespace) from Legendary's local
/// metadata cache (`metadata/<app_name>.json`).
pub fn read_legendary_sandbox_id(legendary_dir: &Path, app_name: &str) -> Option<String> {
    if app_name.is_empty()
        || app_name.contains('/')
        || app_name.contains('\\')
        || app_name.contains("..")
    {
        return None;
    }
    let meta_path = legendary_dir
        .join("metadata")
        .join(format!("{app_name}.json"));
    let text = std::fs::read_to_string(meta_path).ok()?;
    let val: serde_json::Value = serde_json::from_str(&text).ok()?;
    val.pointer("/metadata/namespace")
        .or_else(|| val.get("namespace"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub fn parse_epic_achievements(
    game_id: &str,
    schema_json: &str,
    player_json: Option<&str>,
    fetched_at: u64,
) -> Result<GameAchievementsSummary, String> {
    let schema_val: serde_json::Value = serde_json::from_str(schema_json)
        .map_err(|e| format!("Invalid Epic achievements JSON: {e}"))?;
    let raw_list = schema_val
        .pointer("/data/Achievement/productAchievementsRecordBySandbox/achievements")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Missing achievements array in Epic GraphQL response".to_string())?;

    let mut player_unlocks: HashMap<String, (bool, u64)> = HashMap::new();
    let mut has_player_data = false;
    if let Some(pjson) = player_json {
        if let Ok(pval) = serde_json::from_str::<serde_json::Value>(pjson) {
            if let Some(plist) = pval
                .pointer(
                    "/data/PlayerProfile/playerProfile/productAchievements/data/playerAchievements",
                )
                .and_then(|v| v.as_array())
            {
                has_player_data = true;
                for item in plist {
                    let pa = item.get("playerAchievement").unwrap_or(item);
                    let Some(name) = pa.get("achievementName").and_then(|v| v.as_str()) else {
                        continue;
                    };
                    let unlocked = pa
                        .get("unlocked")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    let unlock_time = pa
                        .get("unlockDate")
                        .and_then(|v| v.as_str())
                        .map(parse_timestamp_utc)
                        .unwrap_or(0);
                    player_unlocks.insert(name.to_string(), (unlocked, unlock_time));
                }
            }
        }
    }

    let mut achievements: Vec<GameAchievement> = raw_list
        .iter()
        .filter_map(|entry| {
            let ach = entry.get("achievement").unwrap_or(entry);
            let id = ach.get("name").and_then(|v| v.as_str())?.to_string();
            let (unlocked, unlock_time) = player_unlocks.get(&id).copied().unwrap_or((false, 0));
            let display_name = if unlocked {
                ach.get("unlockedDisplayName")
                    .or_else(|| ach.get("lockedDisplayName"))
            } else {
                ach.get("lockedDisplayName")
                    .or_else(|| ach.get("unlockedDisplayName"))
            }
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&id)
            .to_string();
            let description = if unlocked {
                ach.get("unlockedDescription")
                    .or_else(|| ach.get("lockedDescription"))
            } else {
                ach.get("lockedDescription")
                    .or_else(|| ach.get("unlockedDescription"))
            }
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
            let icon = ach
                .get("unlockedIconLink")
                .and_then(|v| v.as_str())
                .filter(|s| s.starts_with("https://") || s.starts_with("http://"))
                .map(str::to_string);
            let icon_gray = ach
                .get("lockedIconLink")
                .and_then(|v| v.as_str())
                .filter(|s| s.starts_with("https://") || s.starts_with("http://"))
                .map(str::to_string);
            let global_percent = ach
                .pointer("/rarity/percent")
                .and_then(|v| v.as_f64())
                .map(|p| (p as f32).clamp(0.0, 100.0));
            Some(GameAchievement {
                id,
                name: display_name,
                description,
                unlocked,
                unlock_time,
                icon,
                icon_gray,
                global_percent,
            })
        })
        .collect();

    sort_achievements(&mut achievements);
    let total = achievements.len();
    let unlocked = achievements.iter().filter(|a| a.unlocked).count();
    let percent = percent_of(unlocked, total);

    let message = if total == 0 {
        Some("This Epic Games title has no Epic achievements.".to_string())
    } else if !has_player_data {
        Some(
            "Showing Epic achievement catalog only: Epic's player-progress API restricts third-party launcher tokens."
                .to_string(),
        )
    } else {
        None
    };

    Ok(GameAchievementsSummary {
        game_id: game_id.to_string(),
        store: Store::Epic,
        unlocked,
        total,
        percent,
        achievements,
        source: "epic_api".to_string(),
        message,
        fetched_at,
    })
}

const EPIC_GRAPHQL_URL: &str = "https://launcher.store.epicgames.com/graphql";

const EPIC_SCHEMA_QUERY: &str = r#"query Achievement($sandboxId: String!, $locale: String!) {
  Achievement {
    productAchievementsRecordBySandbox(sandboxId: $sandboxId, locale: $locale) {
      achievements {
        achievement {
          name
          unlockedDisplayName
          unlockedDescription
          unlockedIconLink
          lockedDisplayName
          lockedDescription
          lockedIconLink
          rarity { percent }
        }
      }
    }
  }
}"#;

const EPIC_PLAYER_QUERY: &str = r#"query PlayerProfileAchievements($epicAccountId: String!, $sandboxId: String!) {
  PlayerProfile {
    playerProfile(epicAccountId: $epicAccountId) {
      productAchievements(sandboxId: $sandboxId) {
        data {
          playerAchievements {
            playerAchievement {
              achievementName
              unlocked
              unlockDate
            }
          }
        }
      }
    }
  }
}"#;

pub fn fetch_epic_achievements_with_fetcher(
    game: &Game,
    legendary_dir: &Path,
    force_refresh: bool,
    cache_path: &Path,
    fetcher: &dyn HttpFetcher,
) -> GameAchievementsSummary {
    let app_name = game.store_id.as_deref().unwrap_or("").trim();
    if app_name.is_empty() {
        return GameAchievementsSummary::unavailable(
            &game.id,
            Store::Epic,
            "Missing Epic app name for achievements lookup.",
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

    let Some(creds) = read_legendary_credentials(legendary_dir) else {
        if let Some(cached) = stale_cached(&cache, &game.id) {
            return cached;
        }
        return GameAchievementsSummary::unavailable(
            &game.id,
            Store::Epic,
            "Sign in to Epic Games in Stores & accounts to check Epic achievements.",
        );
    };

    let Some(sandbox_id) = read_legendary_sandbox_id(legendary_dir, app_name) else {
        if let Some(cached) = stale_cached(&cache, &game.id) {
            return cached;
        }
        return GameAchievementsSummary::unavailable(
            &game.id,
            Store::Epic,
            "Epic sandbox ID not found in Legendary metadata. Rescan your Epic library first.",
        );
    };

    let auth_header = format!("Bearer {}", creds.access_token);
    let schema_body = serde_json::json!({
        "query": EPIC_SCHEMA_QUERY,
        "variables": { "sandboxId": sandbox_id, "locale": "en-US" }
    })
    .to_string();

    let Some(schema_json) = fetcher.post_json(
        EPIC_GRAPHQL_URL,
        &[("Authorization", &auth_header)],
        &schema_body,
    ) else {
        if let Some(cached) = stale_cached(&cache, &game.id) {
            return cached;
        }
        return GameAchievementsSummary::unavailable(
            &game.id,
            Store::Epic,
            "Epic Games does not offer a public achievements API and its GraphQL endpoint could not be reached (offline or blocked by Epic).",
        );
    };

    let player_body = serde_json::json!({
        "query": EPIC_PLAYER_QUERY,
        "variables": { "epicAccountId": creds.account_id, "sandboxId": sandbox_id }
    })
    .to_string();
    let player_json = fetcher.post_json(
        EPIC_GRAPHQL_URL,
        &[("Authorization", &auth_header)],
        &player_body,
    );

    match parse_epic_achievements(&game.id, &schema_json, player_json.as_deref(), now) {
        Ok(summary) => {
            if summary.source == "epic_api" {
                cache.entries.insert(game.id.clone(), summary.clone());
                let _ = cache.save();
            }
            summary
        }
        Err(_) => {
            if let Some(cached) = stale_cached(&cache, &game.id) {
                return cached;
            }
            GameAchievementsSummary::unavailable(
                &game.id,
                Store::Epic,
                "This Epic Games title has no accessible Epic achievement data.",
            )
        }
    }
}

pub fn fetch_epic_achievements(
    game: &Game,
    force_refresh: bool,
    cache_path: &Path,
) -> GameAchievementsSummary {
    let fetcher = UreqFetcher::new();
    let legendary_dir = BackendConnector::epic().legendary_dir();
    fetch_epic_achievements_with_fetcher(game, &legendary_dir, force_refresh, cache_path, &fetcher)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct MockFetcher {
        get_responses: HashMap<String, String>,
        post_responses: RefCell<Vec<Option<String>>>,
    }

    impl MockFetcher {
        fn new() -> Self {
            Self {
                get_responses: HashMap::new(),
                post_responses: RefCell::new(Vec::new()),
            }
        }

        fn with_get(mut self, needle: &str, body: &str) -> Self {
            self.get_responses
                .insert(needle.to_string(), body.to_string());
            self
        }

        fn with_posts(self, responses: Vec<Option<&str>>) -> Self {
            *self.post_responses.borrow_mut() = responses
                .into_iter()
                .map(|r| r.map(str::to_string))
                .collect();
            self
        }
    }

    impl HttpFetcher for MockFetcher {
        fn get(&self, url: &str, _headers: &[(&str, &str)]) -> Option<String> {
            self.get_responses
                .iter()
                .find(|(k, _)| url.contains(k.as_str()))
                .map(|(_, v)| v.clone())
        }

        fn post_json(&self, _url: &str, _headers: &[(&str, &str)], _body: &str) -> Option<String> {
            let mut list = self.post_responses.borrow_mut();
            if list.is_empty() {
                None
            } else {
                list.remove(0)
            }
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("omniplay-ach-prov-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn md5_matches_rfc1321_vectors() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"a"), "0cc175b9c0f1b6a831c399e269772661");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            md5_hex(b"message digest"),
            "f96b697d7cb7938d525a2f31aaf161d0"
        );
    }

    #[test]
    fn parses_iso_and_sql_utc_timestamps() {
        assert_eq!(parse_timestamp_utc("1970-01-01T00:00:00Z"), 0);
        assert_eq!(
            parse_timestamp_utc("2024-05-10T18:22:30+00:00"),
            1_715_365_350
        );
        assert_eq!(parse_timestamp_utc("2024-05-10 18:22:30"), 1_715_365_350);
        assert_eq!(parse_timestamp_utc("invalid"), 0);
    }

    #[test]
    fn ra_rom_hashing_strips_headers_and_normalizes_n64() {
        // NES: 16-byte iNES header stripped
        let mut ines = vec![b'N', b'E', b'S', 0x1a];
        ines.extend_from_slice(&[0u8; 12]);
        ines.extend_from_slice(b"PRG_DATA");
        assert_eq!(
            compute_ra_rom_hash_bytes(&ines, "nes"),
            md5_hex(b"PRG_DATA")
        );

        // SNES: 512-byte copier header stripped when len % 1024 == 512
        let mut smc = vec![0u8; 512];
        smc.extend_from_slice(&vec![0x42u8; 1024]);
        assert_eq!(
            compute_ra_rom_hash_bytes(&smc, "snes"),
            md5_hex(&vec![0x42u8; 1024])
        );

        // N64: .z64, .v64, .n64 all normalize to identical big-endian hash
        let z64 = [0x80, 0x37, 0x12, 0x40, 0x11, 0x22, 0x33, 0x44];
        let v64 = [0x37, 0x80, 0x40, 0x12, 0x22, 0x11, 0x44, 0x33];
        let n64 = [0x40, 0x12, 0x37, 0x80, 0x44, 0x33, 0x22, 0x11];
        let expected = md5_hex(&z64);
        assert_eq!(compute_ra_rom_hash_bytes(&z64, "n64"), expected);
        assert_eq!(compute_ra_rom_hash_bytes(&v64, "n64"), expected);
        assert_eq!(compute_ra_rom_hash_bytes(&n64, "n64"), expected);
    }

    #[test]
    fn retroachievements_hash_match_and_progress_parsing() {
        let dir = temp_dir("ra-hash");
        let rom_path = dir.join("Super Mario World (USA).sfc");
        let rom_bytes = vec![0xAAu8; 1024];
        std::fs::write(&rom_path, &rom_bytes).unwrap();
        let expected_hash = md5_hex(&rom_bytes);

        let mut game = Game::new(Store::Emulation, "snes-smw", "Super Mario World (USA)");
        game.executable = Some(rom_path);
        game.categories = vec!["snes".to_string(), "SNES".to_string()];

        let gamelist_json = format!(
            r#"[{{"ID": 228, "Title": "Super Mario World", "Hashes": ["{expected_hash}"]}}]"#
        );
        let progress_json = r#"{
            "ID": 228,
            "Title": "Super Mario World",
            "NumDistinctPlayersCasual": 1000,
            "Achievements": {
                "10": {
                    "ID": 10,
                    "Title": "First Yoshi",
                    "Description": "Rescue Yoshi on Yoshi's Island 2.",
                    "BadgeName": "12345",
                    "NumAwarded": 850,
                    "DateEarned": "2024-05-10 18:22:30",
                    "DateEarnedHardcore": null
                },
                "11": {
                    "ID": 11,
                    "Title": "96 Exits",
                    "Description": "Find every exit.",
                    "BadgeName": "67890",
                    "NumAwarded": 50,
                    "DateEarned": null,
                    "DateEarnedHardcore": null
                }
            }
        }"#;

        let fetcher = MockFetcher::new()
            .with_get("API_GetGameList.php", &gamelist_json)
            .with_get("API_GetGameInfoAndUserProgress.php", progress_json);

        let cfg = AppConfig {
            retroachievements_username: Some("Nathplay15".into()),
            retroachievements_api_key: Some("RA_TEST_KEY".into()),
            ..Default::default()
        };
        let cache_path = dir.join("achievements_cache.json");
        let summary =
            fetch_retroachievements_with_fetcher(&game, &cfg, false, &cache_path, &fetcher);

        assert_eq!(summary.source, "retroachievements_api");
        assert_eq!(summary.unlocked, 1);
        assert_eq!(summary.total, 2);
        assert_eq!(summary.percent, 50);
        assert_eq!(summary.message, None);
        assert_eq!(summary.achievements[0].name, "First Yoshi");
        assert!(summary.achievements[0].unlocked);
        assert_eq!(summary.achievements[0].unlock_time, 1_715_365_350);
        assert_eq!(summary.achievements[0].global_percent, Some(85.0));
        assert_eq!(
            summary.achievements[0].icon.as_deref(),
            Some("https://media.retroachievements.org/Badge/12345.png")
        );

        // Offline refresh falls back to cached entry gracefully.
        let offline = MockFetcher::new();
        let cached = fetch_retroachievements_with_fetcher(&game, &cfg, true, &cache_path, &offline);
        assert_eq!(cached.source, "cache");
        assert_eq!(cached.unlocked, 1);
    }

    #[test]
    fn retroachievements_unsupported_console_degrades_gracefully() {
        let dir = temp_dir("ra-switch");
        let mut game = Game::new(Store::Emulation, "switch-zelda", "Breath of the Wild");
        game.categories = vec!["switch".to_string()];
        let cfg = AppConfig {
            retroachievements_username: Some("user".into()),
            retroachievements_api_key: Some("key".into()),
            ..Default::default()
        };
        let summary = fetch_retroachievements_with_fetcher(
            &game,
            &cfg,
            false,
            &dir.join("cache.json"),
            &MockFetcher::new(),
        );
        assert_eq!(summary.source, "unavailable");
        assert!(summary
            .message
            .unwrap()
            .contains("does not currently support"));
    }

    #[test]
    fn gog_achievements_parses_and_reads_local_client_id() {
        let dir = temp_dir("gog");
        let install_dir = dir.join("Witcher3");
        std::fs::create_dir_all(&install_dir).unwrap();
        std::fs::write(
            install_dir.join("goggame-1207658924.info"),
            r#"{"clientId": "49730562135943666", "gameId": "1207658924"}"#,
        )
        .unwrap();
        assert_eq!(
            find_local_gog_client_id(&install_dir, "1207658924").as_deref(),
            Some("49730562135943666")
        );

        let mut game = Game::new(Store::Gog, "1207658924", "The Witcher 3");
        game.install_dir = Some(install_dir);

        let gog_json = r#"{
            "items": [
                {
                    "achievement_key": "ACH_LILAC",
                    "name": "Lilac and Gooseberries",
                    "description": "Find Yennefer of Vengerberg.",
                    "date_unlocked": "2024-05-10T18:22:30+00:00",
                    "image_url_unlocked": "https://images.gog.com/lilac_on.png",
                    "image_url_locked": "https://images.gog.com/lilac_off.png",
                    "rarity": 68.4
                },
                {
                    "achievement_key": "ACH_DEATHMARCH",
                    "name": "Walked the Path",
                    "description": "Finish the game on Death March.",
                    "date_unlocked": null,
                    "image_url_unlocked": "https://images.gog.com/dm_on.png",
                    "image_url_locked": "https://images.gog.com/dm_off.png",
                    "rarity": 4.2
                }
            ]
        }"#;

        let fetcher = MockFetcher::new()
            .with_get("clients/49730562135943666/users/999/achievements", gog_json);
        let creds = Some(GogCredentials {
            access_token: "TOKEN".into(),
            user_id: "999".into(),
        });
        let cache_path = dir.join("cache.json");
        let summary =
            fetch_gog_achievements_with_fetcher(&game, creds.clone(), false, &cache_path, &fetcher);

        assert_eq!(summary.source, "gog_api");
        assert_eq!(summary.unlocked, 1);
        assert_eq!(summary.total, 2);
        assert_eq!(summary.percent, 50);
        assert_eq!(summary.achievements[0].name, "Lilac and Gooseberries");
        assert_eq!(summary.achievements[0].unlock_time, 1_715_365_350);
        assert_eq!(summary.achievements[0].global_percent, Some(68.4));

        // Offline fallback returns cached entry.
        let offline = fetch_gog_achievements_with_fetcher(
            &game,
            creds,
            true,
            &cache_path,
            &MockFetcher::new(),
        );
        assert_eq!(offline.source, "cache");
        assert_eq!(offline.unlocked, 1);
    }

    #[test]
    fn epic_achievements_merges_schema_and_player_progress_and_handles_catalog_only() {
        let dir = temp_dir("epic");
        let leg = dir.join("legendary");
        std::fs::create_dir_all(leg.join("metadata")).unwrap();
        std::fs::write(
            leg.join("user.json"),
            r#"{"access_token": "EPIC_TOK", "account_id": "acc123"}"#,
        )
        .unwrap();
        std::fs::write(
            leg.join("metadata/HadesApp.json"),
            r#"{"metadata": {"namespace": "sandbox-hades"}}"#,
        )
        .unwrap();

        let schema_json = r#"{
            "data": {
                "Achievement": {
                    "productAchievementsRecordBySandbox": {
                        "achievements": [
                            {
                                "achievement": {
                                    "name": "ACH_ESCAPE",
                                    "unlockedDisplayName": "Is There No Escape?",
                                    "unlockedDescription": "Clear Tartarus.",
                                    "unlockedIconLink": "https://cdn.epicgames.com/esc_on.png",
                                    "lockedDisplayName": "Is There No Escape?",
                                    "lockedDescription": "Clear Tartarus.",
                                    "lockedIconLink": "https://cdn.epicgames.com/esc_off.png",
                                    "rarity": { "percent": 54.0 }
                                }
                            }
                        ]
                    }
                }
            }
        }"#;
        let player_json = r#"{
            "data": {
                "PlayerProfile": {
                    "playerProfile": {
                        "productAchievements": {
                            "data": {
                                "playerAchievements": [
                                    {
                                        "playerAchievement": {
                                            "achievementName": "ACH_ESCAPE",
                                            "unlocked": true,
                                            "unlockDate": "2024-05-10T18:22:30.000Z"
                                        }
                                    }
                                ]
                            }
                        }
                    }
                }
            }
        }"#;

        let game = Game::new(Store::Epic, "HadesApp", "Hades");
        let cache_path = dir.join("cache.json");
        let fetcher = MockFetcher::new().with_posts(vec![Some(schema_json), Some(player_json)]);
        let summary =
            fetch_epic_achievements_with_fetcher(&game, &leg, false, &cache_path, &fetcher);

        assert_eq!(summary.source, "epic_api");
        assert_eq!(summary.unlocked, 1);
        assert_eq!(summary.total, 1);
        assert_eq!(summary.percent, 100);
        assert_eq!(summary.message, None);
        assert_eq!(summary.achievements[0].unlock_time, 1_715_365_350);

        // When player GraphQL is blocked (returns None), degrades honestly to catalog-only.
        let catalog_only_fetcher = MockFetcher::new().with_posts(vec![Some(schema_json), None]);
        let catalog = fetch_epic_achievements_with_fetcher(
            &game,
            &leg,
            true,
            &cache_path,
            &catalog_only_fetcher,
        );
        assert_eq!(catalog.source, "epic_api");
        assert_eq!(catalog.total, 1);
        assert_eq!(catalog.unlocked, 0);
        assert!(catalog.message.unwrap().contains("catalog only"));
    }

    #[test]
    fn retroachievements_disc_game_falls_back_to_title_match() {
        let dir = temp_dir("ra-ps1-title");
        let mut game = Game::new(
            Store::Emulation,
            "ps1-mgs",
            "Metal Gear Solid (USA) (Disc 1)",
        );
        game.categories = vec!["ps1".to_string(), "PS1".to_string()];

        let gamelist_json =
            r#"[{"ID": 11244, "Title": "Metal Gear Solid", "Hashes": ["abcdef123456"]}]"#;
        let progress_json = r#"{
            "ID": 11244,
            "Title": "Metal Gear Solid",
            "NumDistinctPlayersCasual": 500,
            "Achievements": {
                "1": {
                    "ID": 1,
                    "Title": "Shadow Moses",
                    "Description": "Reach the heliport.",
                    "BadgeName": "99999",
                    "NumAwarded": 400,
                    "DateEarned": null,
                    "DateEarnedHardcore": "2024-05-10 18:22:30"
                }
            }
        }"#;
        let fetcher = MockFetcher::new()
            .with_get("API_GetGameList.php", gamelist_json)
            .with_get("API_GetGameInfoAndUserProgress.php", progress_json);
        let cfg = AppConfig {
            retroachievements_username: Some("player".into()),
            retroachievements_api_key: Some("secret".into()),
            ..Default::default()
        };
        let summary = fetch_retroachievements_with_fetcher(
            &game,
            &cfg,
            false,
            &dir.join("cache.json"),
            &fetcher,
        );
        assert_eq!(summary.source, "retroachievements_api");
        assert_eq!(summary.unlocked, 1);
        assert!(summary.message.unwrap().contains("by title"));
    }

    #[test]
    fn missing_credentials_degrade_gracefully_across_providers() {
        let dir = temp_dir("missing-creds");
        let cache = dir.join("cache.json");
        let fetcher = MockFetcher::new();

        // RetroAchievements without credentials
        let mut emu = Game::new(Store::Emulation, "snes-1", "Chrono Trigger");
        emu.categories = vec!["snes".to_string()];
        let ra = fetch_retroachievements_with_fetcher(
            &emu,
            &AppConfig::default(),
            false,
            &cache,
            &fetcher,
        );
        assert_eq!(ra.source, "unavailable");
        assert!(ra.message.unwrap().contains("RetroAchievements"));

        // GOG without credentials
        let gog_game = Game::new(Store::Gog, "1207658924", "The Witcher 3");
        let gog = fetch_gog_achievements_with_fetcher(&gog_game, None, false, &cache, &fetcher);
        assert_eq!(gog.source, "unavailable");
        assert!(gog.message.unwrap().contains("Sign in to GOG"));

        // Epic without Legendary user.json
        let epic_game = Game::new(Store::Epic, "HadesApp", "Hades");
        let epic = fetch_epic_achievements_with_fetcher(&epic_game, &dir, false, &cache, &fetcher);
        assert_eq!(epic.source, "unavailable");
        assert!(epic.message.unwrap().contains("Sign in to Epic"));
    }
}
