//! Extra feature wave: couch co-op picker, up-next queue, never
//! launched + Steam refund estimate, wishlist release calendar,
//! price history alerts, graphics settings backup, kids installed
//! filter, Ally<->PC save transfer plan, animated covers, retro UI
//! sounds, per-controller stats, friend challenges on shared
//! libraries, orphan Proton prefix cleanup, Playnite/Heroic import,
//! resume widget data and offline travel mode.
//! Pure tested logic; transports stay in their own modules.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

// --- Couch mode: two controllers pick together -------------------

#[derive(Debug, Clone, PartialEq)]
pub enum CouchVote {
    Accept,
    Veto,
    Skip,
}

/// Both players must accept; one veto removes the game for tonight.
pub fn couch_decision(player1: &CouchVote, player2: &CouchVote) -> &'static str {
    match (player1, player2) {
        (CouchVote::Accept, CouchVote::Accept) => "play",
        (CouchVote::Veto, _) | (_, CouchVote::Veto) => "vetoed",
        _ => "next",
    }
}

pub fn couch_candidates<'a>(local_multiplayer: &[&'a str], vetoed: &HashSet<&str>) -> Vec<&'a str> {
    local_multiplayer
        .iter()
        .copied()
        .filter(|g| !vetoed.contains(g))
        .collect()
}

// --- Up-next queue ------------------------------------------------

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct UpNextQueue {
    pub queue: Vec<String>,
}

impl UpNextQueue {
    pub fn push(&mut self, game_id: &str) {
        if !self.queue.iter().any(|g| g == game_id) {
            self.queue.push(game_id.to_string());
        }
    }
    pub fn pop_next(&mut self) -> Option<String> {
        if self.queue.is_empty() {
            None
        } else {
            Some(self.queue.remove(0))
        }
    }
    pub fn move_to_front(&mut self, game_id: &str) {
        self.queue.retain(|g| g != game_id);
        self.queue.insert(0, game_id.to_string());
    }
}

// --- Never launched + Steam refund estimate -----------------------

/// Steam refunds: under 2 hours played and bought within 14 days.
/// Estimate only; Steam decides.
pub fn steam_refund_estimate(playtime_minutes: u64, days_since_purchase: u64) -> &'static str {
    if playtime_minutes < 120 && days_since_purchase <= 14 {
        "likely eligible (under 2 h, within 14 days)"
    } else if playtime_minutes >= 120 {
        "unlikely: 2 hours or more played"
    } else {
        "unlikely: bought more than 14 days ago"
    }
}

pub fn never_launched<'a>(owned: &[&'a str], launched: &HashSet<&str>) -> Vec<&'a str> {
    owned
        .iter()
        .copied()
        .filter(|g| !launched.contains(g))
        .collect()
}

// --- Wishlist release calendar ------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct ReleaseEntry {
    pub title: String,
    /// Unix timestamp, None = date not announced.
    pub release_unix: Option<u64>,
}

pub fn upcoming_releases(entries: &[ReleaseEntry], now_unix: u64) -> Vec<ReleaseEntry> {
    let mut dated: Vec<ReleaseEntry> = entries
        .iter()
        .filter(|e| e.release_unix.map(|t| t >= now_unix).unwrap_or(false))
        .cloned()
        .collect();
    dated.sort_by_key(|e| e.release_unix);
    dated
}

// --- Price history + lowest alert ---------------------------------

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct PriceHistory {
    /// game id -> (unix, price cents) observations, oldest first.
    pub observations: HashMap<String, Vec<(u64, u64)>>,
}

impl PriceHistory {
    pub fn observe(&mut self, game_id: &str, now_unix: u64, price_cents: u64) -> bool {
        let history = self.observations.entry(game_id.to_string()).or_default();
        let is_lowest = history.iter().all(|(_, p)| price_cents < *p);
        history.push((now_unix, price_cents));
        is_lowest && history.len() > 1
    }
    pub fn lowest(&self, game_id: &str) -> Option<u64> {
        self.observations
            .get(game_id)?
            .iter()
            .map(|(_, p)| *p)
            .min()
    }
}

// --- Graphics settings backup before driver update ----------------

pub fn graphics_backup_name(game_id: &str, driver_version: &str) -> String {
    let safe: String = game_id
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect();
    format!("{safe}-before-driver-{driver_version}.json")
}

pub fn should_restore_graphics(backup_driver: &str, current_driver: &str) -> bool {
    backup_driver != current_driver
}

// --- Kids mode: installed + age-appropriate only ------------------

pub fn kids_visible(installed: bool, age_rating: Option<u8>, max_age: u8) -> bool {
    installed && age_rating.map(|r| r <= max_age).unwrap_or(false)
}

// --- Ally <-> PC save transfer plan --------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum TransferDirection {
    AllyToPc,
    PcToAlly,
}

pub fn transfer_plan(
    direction: &TransferDirection,
    save_files: &[PathBuf],
) -> Vec<(PathBuf, String)> {
    let target = match direction {
        TransferDirection::AllyToPc => "pc",
        TransferDirection::PcToAlly => "ally",
    };
    save_files
        .iter()
        .map(|f| (f.clone(), format!("{target}:{}", f.display())))
        .collect()
}

// --- Animated covers + retro UI sounds -----------------------------

pub fn is_animated_cover(url: &str) -> bool {
    let lower = url.to_lowercase();
    lower.ends_with(".gif") || lower.ends_with(".webp") || lower.ends_with(".webm")
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum UiSound {
    Move,
    Confirm,
    Back,
    Favorite,
}

/// Retro beep recipe: (frequency Hz, duration ms). Played with
/// WebAudio in the UI; no audio files shipped.
pub fn retro_sound(sound: UiSound) -> (u32, u32) {
    match sound {
        UiSound::Move => (660, 40),
        UiSound::Confirm => (880, 90),
        UiSound::Back => (440, 70),
        UiSound::Favorite => (1320, 120),
    }
}

// --- Per-controller stats ------------------------------------------

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ControllerStats {
    pub sessions: HashMap<String, u64>,
    pub minutes: HashMap<String, u64>,
}

impl ControllerStats {
    pub fn record(&mut self, controller: &str, minutes: u64) {
        *self.sessions.entry(controller.to_string()).or_default() += 1;
        *self.minutes.entry(controller.to_string()).or_default() += minutes;
    }
    pub fn favorite(&self) -> Option<String> {
        self.minutes
            .iter()
            .max_by_key(|(_, m)| *m)
            .map(|(c, _)| c.clone())
    }
}

// --- Friend challenges on a shared library -------------------------

pub fn shared_games<'a>(mine: &[&'a str], friend: &[&str]) -> Vec<&'a str> {
    let friend_set: HashSet<&str> = friend.iter().copied().collect();
    mine.iter()
        .copied()
        .filter(|g| friend_set.contains(g))
        .collect()
}

// --- Orphan Proton prefix cleanup ----------------------------------

/// Prefix dirs whose game id is no longer in the library.
pub fn orphan_prefixes(prefix_ids: &[String], library_ids: &HashSet<String>) -> Vec<String> {
    prefix_ids
        .iter()
        .filter(|id| !library_ids.contains(*id))
        .cloned()
        .collect()
}

// --- Playnite / Heroic import --------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedGame {
    pub title: String,
    pub executable: Option<PathBuf>,
    pub source: &'static str,
}

/// Parse a Playnite library export (JSON array of games).
pub fn parse_playnite_export(text: &str) -> Vec<ImportedGame> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    let Some(games) = value.as_array() else {
        return Vec::new();
    };
    games
        .iter()
        .filter_map(|g| {
            let title = g.get("Name").and_then(|v| v.as_str())?.to_string();
            let executable = g
                .get("InstallDirectory")
                .and_then(|v| v.as_str())
                .map(PathBuf::from);
            Some(ImportedGame {
                title,
                executable,
                source: "playnite",
            })
        })
        .collect()
}

/// Parse Heroic's installed-games JSON (per-store files).
pub fn parse_heroic_installed(text: &str) -> Vec<ImportedGame> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(text) else {
        return Vec::new();
    };
    let Some(games) = value.get("installed").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    games
        .iter()
        .filter_map(|g| {
            let title = g.get("title").and_then(|v| v.as_str())?.to_string();
            let executable = g
                .get("install_path")
                .and_then(|v| v.as_str())
                .map(PathBuf::from);
            Some(ImportedGame {
                title,
                executable,
                source: "heroic",
            })
        })
        .collect()
}

// --- Resume widget + offline travel mode ---------------------------

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ResumeWidget {
    pub game_id: String,
    pub title: String,
    pub last_played: u64,
}

pub fn resume_widget(recent: &[(String, String, u64)]) -> Option<ResumeWidget> {
    recent
        .iter()
        .max_by_key(|(_, _, t)| *t)
        .map(|(id, title, t)| ResumeWidget {
            game_id: id.clone(),
            title: title.clone(),
            last_played: *t,
        })
}

/// Offline travel: only installed games that need no store check.
pub fn offline_ready(installed: bool, store: &str, drm_free: bool) -> bool {
    installed && (drm_free || store == "manual" || store == "gog" || store == "itch")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn couch_needs_two_yes() {
        assert_eq!(
            couch_decision(&CouchVote::Accept, &CouchVote::Accept),
            "play"
        );
        assert_eq!(
            couch_decision(&CouchVote::Accept, &CouchVote::Veto),
            "vetoed"
        );
        assert_eq!(couch_decision(&CouchVote::Skip, &CouchVote::Accept), "next");
    }

    #[test]
    fn queue_and_refund() {
        let mut queue = UpNextQueue::default();
        queue.push("a");
        queue.push("b");
        queue.push("a");
        assert_eq!(queue.pop_next().as_deref(), Some("a"));
        assert!(steam_refund_estimate(60, 3).starts_with("likely"));
        assert!(steam_refund_estimate(300, 3).starts_with("unlikely"));
    }

    #[test]
    fn price_lowest_alert() {
        let mut history = PriceHistory::default();
        assert!(!history.observe("g", 1, 2000));
        assert!(history.observe("g", 2, 1500));
        assert!(!history.observe("g", 3, 1800));
        assert_eq!(history.lowest("g"), Some(1500));
    }

    #[test]
    fn kids_offline_and_orphans() {
        assert!(kids_visible(true, Some(7), 12));
        assert!(!kids_visible(true, None, 12));
        assert!(!kids_visible(false, Some(3), 12));
        assert!(offline_ready(true, "gog", false));
        assert!(!offline_ready(true, "steam", false));
        let library: HashSet<String> = ["steam:1".to_string()].into_iter().collect();
        assert_eq!(
            orphan_prefixes(&["steam:1".into(), "epic:9".into()], &library),
            ["epic:9"]
        );
    }

    #[test]
    fn imports_parse() {
        let playnite =
            parse_playnite_export(r#"[{"Name":"Hades","InstallDirectory":"C:\\Games\\Hades"}]"#);
        assert_eq!(playnite[0].title, "Hades");
        let heroic = parse_heroic_installed(
            r#"{"installed":[{"title":"Celeste","install_path":"/games/celeste"}]}"#,
        );
        assert_eq!(heroic[0].source, "heroic");
    }

    #[test]
    fn shared_and_widget() {
        assert_eq!(shared_games(&["a", "b"], &["b", "c"]), ["b"]);
        let widget = resume_widget(&[
            ("steam:1".into(), "Old".into(), 10),
            ("gog:2".into(), "New".into(), 20),
        ])
        .unwrap();
        assert_eq!(widget.title, "New");
        assert!(is_animated_cover("https://x/cover.gif"));
        assert_eq!(retro_sound(UiSound::Confirm), (880, 90));
    }
}
