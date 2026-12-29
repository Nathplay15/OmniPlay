//! Play session history and playtime statistics.
//!
//! Every game session OmniPlay observes is appended to `sessions.json`
//! in the config directory: game id, store, title, start, end and
//! duration. Lifetime totals reported by a store (Steam
//! `playtime_forever` from the Web API, itch) and the older per-game
//! totals from `playtime.json` are kept as undated *baselines*, so they
//! count toward totals without being counted twice once OmniPlay
//! records the same play as sessions.
//!
//! Aggregation (per-day buckets, streaks, monthly recap) uses the local
//! time zone, and a session that crosses midnight is split across the
//! days it covers.
//!
//! Other components that detect play on their own (for example a Steam
//! process watcher) can call [`record_session`] directly.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Mutex;

/// Current on-disk format version.
pub const FORMAT_VERSION: u32 = 1;
/// Sessions shorter than this are ignored (failed or aborted launches).
pub const MIN_SESSION_SECS: u64 = 30;

static FILE_LOCK: Mutex<()> = Mutex::new(());

/// One recorded play session. Timestamps are Unix seconds (UTC).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaySession {
    pub game_id: String,
    #[serde(default)]
    pub store: String,
    #[serde(default)]
    pub title: String,
    pub start: u64,
    pub end: u64,
    /// Seconds played. Defaults to `end - start` when missing.
    #[serde(default)]
    pub duration_secs: u64,
}

/// Undated lifetime playtime known before (or outside) session tracking.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Baseline {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub store: String,
    /// Minutes reported by the store (Steam Web API, itch...).
    #[serde(default)]
    pub store_minutes: u64,
    /// Minutes from the legacy `playtime.json` totals at migration time.
    #[serde(default)]
    pub legacy_minutes: u64,
    /// Sessions that ended at or before this time are assumed to be
    /// included in the baseline already.
    #[serde(default)]
    pub as_of: u64,
}

impl Baseline {
    fn minutes(&self) -> u64 {
        self.store_minutes.max(self.legacy_minutes)
    }
}

/// Persistent session history (`sessions.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionLog {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub sessions: Vec<PlaySession>,
    #[serde(default)]
    pub baselines: BTreeMap<String, Baseline>,
    /// True once legacy `playtime.json` totals were imported.
    #[serde(default)]
    pub legacy_imported: bool,
    #[serde(skip)]
    pub path: PathBuf,
}

fn default_version() -> u32 {
    FORMAT_VERSION
}

impl Default for SessionLog {
    fn default() -> Self {
        SessionLog {
            version: FORMAT_VERSION,
            sessions: Vec::new(),
            baselines: BTreeMap::new(),
            legacy_imported: false,
            path: PathBuf::new(),
        }
    }
}

/// Which games a profile is allowed to see in its statistics.
fn game_visible(profile: &crate::users::UserProfile, game_id: &str) -> bool {
    !profile.hidden.iter().any(|h| h == game_id)
        && crate::users::check_game_content(profile, game_id, None).is_ok()
}

/// Store id from a game id such as "steam:570" or "manual:recomp:x".
pub fn store_of(game_id: &str) -> String {
    game_id.split(':').next().unwrap_or("").to_string()
}

pub fn sessions_path() -> PathBuf {
    crate::config_dir().join("sessions.json")
}

impl SessionLog {
    /// Remove games hidden or blocked for this profile from this in-memory
    /// log. The stored history is left unchanged.
    pub fn retain_visible_for(&mut self, profile: &crate::users::UserProfile) {
        self.sessions.retain(|s| game_visible(profile, &s.game_id));
        self.baselines.retain(|id, _| game_visible(profile, id));
    }

    /// Load the log. A missing or unreadable file yields an empty log;
    /// a bare JSON array is accepted as a plain session list.
    pub fn load(path: PathBuf) -> Self {
        let mut log = match std::fs::read_to_string(&path) {
            Ok(text) => parse_log(&text),
            Err(_) => SessionLog::default(),
        };
        log.path = path;
        log
    }

    /// Load the default log and import legacy totals once.
    pub fn load_default() -> Self {
        let mut log = SessionLog::load(sessions_path());
        if !log.legacy_imported {
            let legacy =
                crate::playtime::PlaytimeStore::load(crate::config_dir().join("playtime.json"));
            log.import_legacy(&legacy.records, now_unix());
            let _ = log.save();
        }
        log
    }

    pub fn save(&self) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".into());
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &self.path)
    }

    /// Import totals from the legacy playtime store as baselines.
    pub fn import_legacy(
        &mut self,
        records: &HashMap<String, crate::playtime::PlayRecord>,
        now: u64,
    ) {
        for (id, rec) in records {
            if rec.total_minutes == 0 {
                continue;
            }
            let base = self.baselines.entry(id.clone()).or_default();
            base.legacy_minutes = base.legacy_minutes.max(rec.total_minutes);
            if base.store.is_empty() {
                base.store = store_of(id);
            }
            if base.as_of == 0 {
                base.as_of = now;
            }
        }
        self.legacy_imported = true;
    }

    /// Append a session. Returns false when it was ignored: too short,
    /// invalid range, or overlapping an already recorded session of the
    /// same game (duplicate report from two trackers).
    pub fn add_session(
        &mut self,
        game_id: &str,
        store: &str,
        title: &str,
        start: u64,
        end: u64,
    ) -> bool {
        if game_id.is_empty() || end <= start || end - start < MIN_SESSION_SECS {
            return false;
        }
        let duplicate = self.sessions.iter().any(|s| {
            if s.game_id != game_id {
                return false;
            }
            let overlap = s.end.min(end).saturating_sub(s.start.max(start));
            let shorter = (s.end - s.start).min(end - start);
            overlap * 2 > shorter
        });
        if duplicate {
            return false;
        }
        let store = if store.is_empty() {
            store_of(game_id)
        } else {
            store.to_string()
        };
        self.sessions.push(PlaySession {
            game_id: game_id.to_string(),
            store,
            title: title.to_string(),
            start,
            end,
            duration_secs: end - start,
        });
        self.sessions.sort_by_key(|s| s.start);
        true
    }

    /// Use a store-reported lifetime total as the baseline for a game.
    ///
    /// The baseline never drops. Sessions recorded after the baseline
    /// was taken are added on top of it; when the store total grows
    /// later it already includes those sessions, so the store value is
    /// compared against baseline + sessions since the baseline.
    pub fn set_store_baseline(
        &mut self,
        game_id: &str,
        store: &str,
        title: &str,
        store_minutes: u64,
        now: u64,
    ) {
        if store_minutes == 0 {
            return;
        }
        let existed = self.baselines.get(game_id).is_some_and(|b| b.minutes() > 0);
        let after = if existed {
            self.session_minutes_after_baseline(game_id)
        } else {
            0
        };
        let entry = self.baselines.entry(game_id.to_string()).or_default();
        if entry.title.is_empty() {
            entry.title = title.to_string();
        }
        if entry.store.is_empty() {
            entry.store = store.to_string();
        }
        if !existed {
            // First import: the store total covers everything played so
            // far, including sessions recorded before this point.
            entry.as_of = now;
            entry.store_minutes = store_minutes;
            return;
        }
        let known = entry.minutes() + after;
        if store_minutes > known {
            entry.store_minutes = store_minutes
                .saturating_sub(after)
                .max(entry.legacy_minutes);
        }
    }

    fn baseline_as_of(&self, game_id: &str) -> Option<u64> {
        self.baselines
            .get(game_id)
            .filter(|b| b.minutes() > 0)
            .map(|b| b.as_of)
    }

    fn session_minutes_after_baseline(&self, game_id: &str) -> u64 {
        let as_of = self.baseline_as_of(game_id);
        self.sessions
            .iter()
            .filter(|s| s.game_id == game_id && as_of.is_none_or(|t| s.end > t))
            .map(session_duration)
            .sum::<u64>()
            / 60
    }

    /// Lifetime minutes for one game: baseline plus later sessions.
    pub fn game_minutes(&self, game_id: &str) -> u64 {
        let base = self
            .baselines
            .get(game_id)
            .map(|b| b.minutes())
            .unwrap_or(0);
        base + self.session_minutes_after_baseline(game_id)
    }

    /// Lifetime minutes for every game that has any playtime.
    pub fn all_game_minutes(&self) -> HashMap<String, u64> {
        let mut ids: Vec<&str> = self.baselines.keys().map(String::as_str).collect();
        ids.extend(self.sessions.iter().map(|s| s.game_id.as_str()));
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter()
            .map(|id| (id.to_string(), self.game_minutes(id)))
            .filter(|(_, m)| *m > 0)
            .collect()
    }
}

fn session_duration(s: &PlaySession) -> u64 {
    let span = s.end.saturating_sub(s.start);
    if s.duration_secs > 0 {
        s.duration_secs.min(span)
    } else {
        span
    }
}

fn parse_log(text: &str) -> SessionLog {
    if let Ok(log) = serde_json::from_str::<SessionLog>(text) {
        return log;
    }
    if let Ok(sessions) = serde_json::from_str::<Vec<PlaySession>>(text) {
        return SessionLog {
            sessions,
            ..SessionLog::default()
        };
    }
    SessionLog::default()
}

pub fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Record a finished play session in the default log.
///
/// `start` and `end` are Unix seconds. Returns `Ok(true)` when the
/// session was stored, `Ok(false)` when it was ignored (shorter than
/// 30 seconds or a duplicate of an existing session).
pub fn record_session(
    game_id: &str,
    store: &str,
    title: &str,
    start: u64,
    end: u64,
) -> std::io::Result<bool> {
    let _guard = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut log = SessionLog::load_default();
    let added = log.add_session(game_id, store, title, start, end);
    if added {
        log.save()?;
    }
    Ok(added)
}

/// Record a session given the game and its start/end times.
pub fn record_game_session(
    game: &crate::model::Game,
    start: u64,
    end: u64,
) -> std::io::Result<bool> {
    record_session(&game.id, game.store.id(), &game.title, start, end)
}

// ---- Local time ------------------------------------------------------

/// Converts Unix seconds to a local calendar day.
pub trait LocalClock {
    /// Days since 1970-01-01 in local time, and seconds since local midnight.
    fn local_day(&self, unix: u64) -> (i64, u32);
}

/// The operating system's local time zone, DST included.
pub struct SystemClock;

#[repr(C)]
struct Tm {
    tm_sec: i32,
    tm_min: i32,
    tm_hour: i32,
    tm_mday: i32,
    tm_mon: i32,
    tm_year: i32,
    tm_wday: i32,
    tm_yday: i32,
    tm_isdst: i32,
    // glibc and macOS append tm_gmtoff and tm_zone; keep room for them.
    _extra: [usize; 4],
}

#[cfg(unix)]
extern "C" {
    fn localtime_r(time: *const i64, result: *mut Tm) -> *mut Tm;
}

#[cfg(windows)]
extern "C" {
    fn _localtime64_s(result: *mut Tm, time: *const i64) -> i32;
}

fn local_tm(unix: u64) -> Option<(i32, i32, i32, i32, i32, i32)> {
    let t: i64 = unix as i64;
    let mut tm = Tm {
        tm_sec: 0,
        tm_min: 0,
        tm_hour: 0,
        tm_mday: 1,
        tm_mon: 0,
        tm_year: 70,
        tm_wday: 0,
        tm_yday: 0,
        tm_isdst: 0,
        _extra: [0; 4],
    };
    #[cfg(unix)]
    let ok = unsafe { !localtime_r(&t, &mut tm).is_null() };
    #[cfg(windows)]
    let ok = unsafe { _localtime64_s(&mut tm, &t) == 0 };
    #[cfg(not(any(unix, windows)))]
    let ok = false;
    if !ok {
        return None;
    }
    Some((
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec,
    ))
}

/// Days since the Unix epoch for a civil date (proleptic Gregorian).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Civil date (year, month, day) from days since the Unix epoch.
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

impl LocalClock for SystemClock {
    fn local_day(&self, unix: u64) -> (i64, u32) {
        match local_tm(unix) {
            Some((y, m, d, hh, mm, ss)) => (
                days_from_civil(y as i64, m as u32, d as u32),
                (hh * 3600 + mm * 60 + ss) as u32,
            ),
            None => ((unix / 86_400) as i64, (unix % 86_400) as u32),
        }
    }
}

/// Fixed offset from UTC, for tests and previews.
pub struct FixedOffset {
    pub seconds: i64,
}

impl LocalClock for FixedOffset {
    fn local_day(&self, unix: u64) -> (i64, u32) {
        let local = unix as i64 + self.seconds;
        (local.div_euclid(86_400), local.rem_euclid(86_400) as u32)
    }
}

fn date_string(day: i64) -> String {
    let (y, m, d) = civil_from_days(day);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn month_name(month: u32) -> &'static str {
    const NAMES: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    NAMES
        .get(month.saturating_sub(1) as usize)
        .copied()
        .unwrap_or("")
}

// ---- Aggregation -----------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameTotal {
    pub game_id: String,
    pub title: String,
    pub store: String,
    pub seconds: u64,
    pub sessions: u64,
    /// Seconds that come from an undated baseline (store or legacy totals).
    pub baseline_seconds: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayBucket {
    /// Local date, YYYY-MM-DD.
    pub date: String,
    pub seconds: u64,
    pub sessions: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonthlyRecap {
    pub year: i64,
    pub month: u32,
    /// English month name, e.g. "December".
    pub label: String,
    pub seconds: u64,
    pub sessions: u64,
    pub days_played: u32,
    pub top_games: Vec<GameTotal>,
    /// Games whose first recorded session falls in this month.
    pub new_games: Vec<GameTotal>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaytimeStats {
    pub total_seconds: u64,
    pub total_sessions: u64,
    pub games_played: u64,
    /// Seconds recorded as sessions (dated), excluding baselines.
    pub tracked_seconds: u64,
    /// Seconds that come from undated baselines.
    pub baseline_seconds: u64,
    /// Per-game lifetime totals, most played first.
    pub games: Vec<GameTotal>,
    pub most_played: Option<GameTotal>,
    /// Last 7 local days, oldest first, today last.
    pub days_7: Vec<DayBucket>,
    /// Last 30 local days, oldest first, today last.
    pub days_30: Vec<DayBucket>,
    pub current_streak_days: u32,
    pub longest_streak_days: u32,
    pub month: MonthlyRecap,
}

/// Split a session into (local day, seconds) pieces at local midnights.
pub fn split_by_local_day(clock: &dyn LocalClock, start: u64, end: u64) -> Vec<(i64, u64)> {
    let mut out = Vec::new();
    let mut cursor = start;
    let mut guard = 0;
    while cursor < end && guard < 4000 {
        guard += 1;
        let (day, secs_into_day) = clock.local_day(cursor);
        // Estimate the next local midnight, then correct for DST shifts.
        let mut next = cursor + (86_400 - secs_into_day as u64).max(1);
        let mut steps = 0;
        while clock.local_day(next - 1).0 != day && next > cursor + 1 && steps < 6 {
            next -= 3600;
            steps += 1;
        }
        steps = 0;
        while clock.local_day(next).0 == day && steps < 6 {
            next += 3600;
            steps += 1;
        }
        // `next` is now inside the following day (or past it); walk back
        // to the first second of the following day.
        if clock.local_day(next).0 != day {
            let mut lo = cursor;
            let mut hi = next;
            while hi - lo > 1 {
                let mid = lo + (hi - lo) / 2;
                if clock.local_day(mid).0 == day {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            next = hi;
        }
        let piece_end = next.min(end);
        if piece_end <= cursor {
            break;
        }
        out.push((day, piece_end - cursor));
        cursor = piece_end;
    }
    out
}

#[derive(Default)]
struct GameAcc {
    title: String,
    store: String,
    seconds: u64,
    sessions: u64,
    baseline_seconds: u64,
}

fn to_total(id: &str, g: &GameAcc) -> GameTotal {
    GameTotal {
        game_id: id.to_string(),
        title: if g.title.is_empty() {
            id.to_string()
        } else {
            g.title.clone()
        },
        store: if g.store.is_empty() {
            store_of(id)
        } else {
            g.store.clone()
        },
        seconds: g.seconds,
        sessions: g.sessions,
        baseline_seconds: g.baseline_seconds,
    }
}

fn sort_totals(list: &mut [GameTotal]) {
    list.sort_by(|a, b| b.seconds.cmp(&a.seconds).then(a.title.cmp(&b.title)));
}

/// Compute the statistics shown on the Stats page.
pub fn compute_stats(log: &SessionLog, clock: &dyn LocalClock, now: u64) -> PlaytimeStats {
    let mut games: BTreeMap<String, GameAcc> = BTreeMap::new();
    let mut baseline_seconds = 0;
    for (id, base) in &log.baselines {
        if base.minutes() == 0 {
            continue;
        }
        let secs = base.minutes() * 60;
        baseline_seconds += secs;
        let acc = games.entry(id.clone()).or_default();
        if acc.title.is_empty() {
            acc.title = base.title.clone();
        }
        if acc.store.is_empty() {
            acc.store = base.store.clone();
        }
        acc.seconds += secs;
        acc.baseline_seconds += secs;
    }

    let mut per_day: BTreeMap<i64, (u64, u64)> = BTreeMap::new();
    let mut tracked_seconds = 0;
    let mut total_sessions = 0;
    let (today, _) = clock.local_day(now);
    let (year, month, _) = civil_from_days(today);
    let mut month_seconds = 0;
    let mut month_sessions = 0;
    let mut month_days: BTreeSet<i64> = BTreeSet::new();
    let mut month_games: BTreeMap<String, GameAcc> = BTreeMap::new();
    let mut first_session: HashMap<String, u64> = HashMap::new();

    for s in &log.sessions {
        if s.end <= s.start {
            continue;
        }
        let duration = session_duration(s);
        let first = first_session.entry(s.game_id.clone()).or_insert(s.start);
        *first = (*first).min(s.start);

        let acc = games.entry(s.game_id.clone()).or_default();
        if !s.title.is_empty() {
            acc.title = s.title.clone();
        }
        if acc.store.is_empty() {
            acc.store = if s.store.is_empty() {
                store_of(&s.game_id)
            } else {
                s.store.clone()
            };
        }

        // Charts, streaks and the monthly recap include every session;
        // lifetime totals skip sessions already covered by a baseline.
        let counted = log
            .baseline_as_of(&s.game_id)
            .is_none_or(|as_of| s.end > as_of);
        if counted {
            acc.seconds += duration;
            acc.sessions += 1;
            tracked_seconds += duration;
            total_sessions += 1;
        }

        for (i, (day, secs)) in split_by_local_day(clock, s.start, s.start + duration)
            .into_iter()
            .enumerate()
        {
            let entry = per_day.entry(day).or_insert((0, 0));
            entry.0 += secs;
            if i == 0 {
                entry.1 += 1;
            }
            let (y, m, _) = civil_from_days(day);
            if y == year && m == month {
                month_seconds += secs;
                month_days.insert(day);
                if i == 0 {
                    month_sessions += 1;
                }
                let mg = month_games.entry(s.game_id.clone()).or_default();
                mg.seconds += secs;
                if i == 0 {
                    mg.sessions += 1;
                }
                if !s.title.is_empty() {
                    mg.title = s.title.clone();
                }
                if mg.store.is_empty() {
                    mg.store = s.store.clone();
                }
            }
        }
    }

    let mut game_list: Vec<GameTotal> = games
        .iter()
        .filter(|(_, g)| g.seconds > 0)
        .map(|(id, g)| to_total(id, g))
        .collect();
    sort_totals(&mut game_list);

    let buckets = |n: i64| -> Vec<DayBucket> {
        ((today - n + 1)..=today)
            .map(|day| {
                let (secs, count) = per_day.get(&day).copied().unwrap_or((0, 0));
                DayBucket {
                    date: date_string(day),
                    seconds: secs,
                    sessions: count,
                }
            })
            .collect()
    };

    let played_days: Vec<i64> = per_day
        .iter()
        .filter(|(_, (secs, _))| *secs > 0)
        .map(|(d, _)| *d)
        .collect();
    let mut longest = 0;
    let mut run = 0;
    let mut prev: Option<i64> = None;
    for day in &played_days {
        run = match prev {
            Some(p) if *day == p + 1 => run + 1,
            _ => 1,
        };
        longest = longest.max(run);
        prev = Some(*day);
    }
    let played: BTreeSet<i64> = played_days.iter().copied().collect();
    let mut current = 0;
    let mut cursor = if played.contains(&today) {
        today
    } else {
        today - 1
    };
    while played.contains(&cursor) {
        current += 1;
        cursor -= 1;
    }

    let mut month_list: Vec<GameTotal> =
        month_games.iter().map(|(id, g)| to_total(id, g)).collect();
    sort_totals(&mut month_list);
    let new_games: Vec<GameTotal> = month_list
        .iter()
        .filter(|g| {
            if log.baseline_as_of(&g.game_id).is_some() {
                return false;
            }
            first_session
                .get(&g.game_id)
                .map(|start| {
                    let (d, _) = clock.local_day(*start);
                    let (y, m, _) = civil_from_days(d);
                    y == year && m == month
                })
                .unwrap_or(false)
        })
        .cloned()
        .collect();
    let mut top_games = month_list;
    top_games.truncate(3);

    PlaytimeStats {
        total_seconds: baseline_seconds + tracked_seconds,
        total_sessions,
        games_played: game_list.len() as u64,
        tracked_seconds,
        baseline_seconds,
        most_played: game_list.first().cloned(),
        games: game_list,
        days_7: buckets(7),
        days_30: buckets(30),
        current_streak_days: current,
        longest_streak_days: longest,
        month: MonthlyRecap {
            year,
            month,
            label: month_name(month).to_string(),
            seconds: month_seconds,
            sessions: month_sessions,
            days_played: month_days.len() as u32,
            top_games,
            new_games,
        },
    }
}

/// Sync store-reported playtime from a scanned library into the log and
/// return lifetime minutes per game id, for display on cards.
///
/// `games` must carry the playtime as reported by the store, before any
/// local totals are merged in.
pub fn sync_library(games: &[crate::model::Game]) -> HashMap<String, u64> {
    let _guard = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut log = SessionLog::load_default();
    let now = now_unix();
    let before = serde_json::to_string(&(&log.baselines, log.legacy_imported)).unwrap_or_default();
    for game in games {
        if matches!(
            game.store,
            crate::model::Store::Steam | crate::model::Store::Itch
        ) {
            if let Some(minutes) = game.playtime_minutes {
                log.set_store_baseline(&game.id, game.store.id(), &game.title, minutes, now);
            }
        }
        if let Some(base) = log.baselines.get_mut(&game.id) {
            if base.title != game.title {
                base.title = game.title.clone();
            }
        }
    }
    let after = serde_json::to_string(&(&log.baselines, log.legacy_imported)).unwrap_or_default();
    if after != before {
        let _ = log.save();
    }
    log.all_game_minutes()
}

/// Snapshot for the Stats page, with library titles filled in.
pub fn stats_snapshot(games: &[crate::model::Game]) -> PlaytimeStats {
    let log = {
        let _guard = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        SessionLog::load_default()
    };
    stats_from_log(log, games)
}

/// Snapshot limited to the games visible to the active profile. Filtering
/// happens before aggregation so charts, totals and the monthly recap do
/// not reveal hidden or blocked games either.
pub fn stats_snapshot_active_profile(games: &[crate::model::Game]) -> PlaytimeStats {
    let mut log = {
        let _guard = FILE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        SessionLog::load_default()
    };
    let profiles = crate::users::ProfileStore::load();
    log.retain_visible_for(profiles.active());
    stats_from_log(log, games)
}

fn stats_from_log(log: SessionLog, games: &[crate::model::Game]) -> PlaytimeStats {
    let mut stats = compute_stats(&log, &SystemClock, now_unix());
    let titles: HashMap<&str, (&str, &str)> = games
        .iter()
        .map(|g| (g.id.as_str(), (g.title.as_str(), g.store.id())))
        .collect();
    let fill = |g: &mut GameTotal| {
        if let Some((title, store)) = titles.get(g.game_id.as_str()) {
            g.title = title.to_string();
            g.store = store.to_string();
        }
    };
    for g in &mut stats.games {
        fill(g);
    }
    if let Some(g) = &mut stats.most_played {
        fill(g);
    }
    for g in stats
        .month
        .top_games
        .iter_mut()
        .chain(stats.month.new_games.iter_mut())
    {
        fill(g);
    }
    stats
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = 86_400;
    // 2026-12-29 00:00 UTC.
    fn utc_midnight(y: i64, m: u32, d: u32) -> u64 {
        (days_from_civil(y, m, d) as u64) * DAY
    }

    #[test]
    fn civil_roundtrip() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(
            civil_from_days(days_from_civil(2026, 12, 29)),
            (2026, 12, 29)
        );
        assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29));
    }

    #[test]
    fn local_day_boundary_depends_on_offset() {
        // 23:30 UTC on Dec 28 is already Dec 29 in UTC+2.
        let ts = utc_midnight(2026, 12, 28) + 23 * 3600 + 1800;
        let utc = FixedOffset { seconds: 0 };
        let paris = FixedOffset { seconds: 2 * 3600 };
        assert_eq!(civil_from_days(utc.local_day(ts).0), (2026, 12, 28));
        assert_eq!(civil_from_days(paris.local_day(ts).0), (2026, 12, 29));
        let la = FixedOffset { seconds: -8 * 3600 };
        let ts2 = utc_midnight(2026, 12, 29) + 3 * 3600;
        assert_eq!(civil_from_days(la.local_day(ts2).0), (2026, 12, 28));
    }

    #[test]
    fn session_crossing_midnight_is_split() {
        let paris = FixedOffset { seconds: 3600 };
        // 23:00 to 01:00 local (UTC+1): one hour each day.
        let start = utc_midnight(2026, 12, 28) + 22 * 3600;
        let end = start + 2 * 3600;
        let pieces = split_by_local_day(&paris, start, end);
        assert_eq!(pieces.len(), 2);
        assert_eq!(civil_from_days(pieces[0].0), (2026, 12, 28));
        assert_eq!(pieces[0].1, 3600);
        assert_eq!(civil_from_days(pieces[1].0), (2026, 12, 29));
        assert_eq!(pieces[1].1, 3600);

        // Same session in UTC stays on Dec 28 (22:00-00:00 UTC).
        let utc = FixedOffset { seconds: 0 };
        let pieces = split_by_local_day(&utc, start, end);
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].1, 7200);
    }

    #[test]
    fn multi_day_session_split() {
        let utc = FixedOffset { seconds: 0 };
        let start = utc_midnight(2026, 12, 1) + 12 * 3600;
        let pieces = split_by_local_day(&utc, start, start + 3 * DAY);
        assert_eq!(pieces.len(), 4);
        assert_eq!(pieces.iter().map(|p| p.1).sum::<u64>(), 3 * DAY);
    }

    #[test]
    fn daily_buckets_streaks_and_month() {
        let utc = FixedOffset { seconds: 0 };
        let mut log = SessionLog::default();
        // Dec 26, 27, 28 played; session from 23:30 Dec 28 to 00:30 Dec 29.
        for d in [26, 27] {
            let s = utc_midnight(2026, 12, d) + 20 * 3600;
            assert!(log.add_session("steam:1", "steam", "Hades", s, s + 3600));
        }
        let s = utc_midnight(2026, 12, 28) + 23 * 3600 + 1800;
        assert!(log.add_session("epic:hob", "epic", "Hob", s, s + 3600));
        let now = utc_midnight(2026, 12, 29) + 12 * 3600;
        let stats = compute_stats(&log, &utc, now);
        assert_eq!(stats.days_7.len(), 7);
        assert_eq!(stats.days_30.len(), 30);
        assert_eq!(stats.days_7.last().unwrap().date, "2026-12-29");
        assert_eq!(stats.days_7.last().unwrap().seconds, 1800);
        assert_eq!(stats.days_7[5].date, "2026-12-28");
        assert_eq!(stats.days_7[5].seconds, 1800);
        assert_eq!(stats.current_streak_days, 4);
        assert_eq!(stats.longest_streak_days, 4);
        assert_eq!(stats.month.label, "December");
        assert_eq!(stats.month.seconds, 3 * 3600);
        assert_eq!(stats.month.new_games.len(), 2);
        assert_eq!(stats.total_seconds, 3 * 3600);
        assert_eq!(stats.most_played.as_ref().unwrap().game_id, "steam:1");
    }

    #[test]
    fn streak_breaks_and_yesterday_counts() {
        let utc = FixedOffset { seconds: 0 };
        let mut log = SessionLog::default();
        for d in [20, 21, 22, 25] {
            let s = utc_midnight(2026, 12, d) + 10 * 3600;
            log.add_session("gog:1", "gog", "Game", s, s + 600);
        }
        // Today (26) not played yet, yesterday was: streak is 1.
        let stats = compute_stats(&log, &utc, utc_midnight(2026, 12, 26) + 3600);
        assert_eq!(stats.current_streak_days, 1);
        assert_eq!(stats.longest_streak_days, 3);
        // Two days later the streak is over.
        let stats = compute_stats(&log, &utc, utc_midnight(2026, 12, 28) + 3600);
        assert_eq!(stats.current_streak_days, 0);
    }

    #[test]
    fn short_and_duplicate_sessions_are_ignored() {
        let mut log = SessionLog::default();
        assert!(!log.add_session("steam:1", "steam", "A", 1000, 1010));
        assert!(log.add_session("steam:1", "steam", "A", 1000, 2000));
        assert!(!log.add_session("steam:1", "steam", "A", 1100, 1900));
        assert!(log.add_session("steam:2", "steam", "B", 1100, 1900));
        assert_eq!(log.sessions.len(), 2);
    }

    #[test]
    fn steam_baseline_is_not_double_counted() {
        let mut log = SessionLog::default();
        // Played 1 hour through OmniPlay before the import.
        log.add_session("steam:1", "steam", "Hades", 10_000, 13_600);
        // Steam reports 10 hours lifetime.
        log.set_store_baseline("steam:1", "steam", "Hades", 600, 20_000);
        assert_eq!(log.game_minutes("steam:1"), 600);
        // One more hour after the import.
        log.add_session("steam:1", "steam", "Hades", 30_000, 33_600);
        assert_eq!(log.game_minutes("steam:1"), 660);
        // Next scan: Steam now reports 11 hours, which includes that hour.
        log.set_store_baseline("steam:1", "steam", "Hades", 660, 40_000);
        assert_eq!(log.game_minutes("steam:1"), 660);
        // Played elsewhere: Steam grows by 30 minutes.
        log.set_store_baseline("steam:1", "steam", "Hades", 690, 50_000);
        assert_eq!(log.game_minutes("steam:1"), 690);
    }

    #[test]
    fn legacy_totals_migrate_once() {
        let mut records = HashMap::new();
        records.insert(
            "epic:hob".to_string(),
            crate::playtime::PlayRecord {
                total_minutes: 90,
                last_played: 5,
                launches: 2,
            },
        );
        let mut log = SessionLog::default();
        log.import_legacy(&records, 100_000);
        assert_eq!(log.game_minutes("epic:hob"), 90);
        log.add_session("epic:hob", "epic", "Hob", 100_100, 100_100 + 1800);
        assert_eq!(log.game_minutes("epic:hob"), 120);
    }

    #[test]
    fn format_is_migration_safe() {
        let bare = r#"[{"game_id":"steam:1","start":100,"end":400}]"#;
        let log = parse_log(bare);
        assert_eq!(log.sessions.len(), 1);
        assert_eq!(log.version, FORMAT_VERSION);
        let partial =
            r#"{"sessions":[{"game_id":"gog:2","start":100,"end":400}],"future_field":1}"#;
        let log = parse_log(partial);
        assert_eq!(log.sessions[0].game_id, "gog:2");
        assert!(parse_log("not json").sessions.is_empty());
    }

    #[test]
    fn system_clock_returns_plausible_day() {
        let (day, secs) = SystemClock.local_day(utc_midnight(2026, 12, 29) + 12 * 3600);
        let utc_day = days_from_civil(2026, 12, 29);
        assert!((day - utc_day).abs() <= 1);
        assert!(secs < 86_400);
    }
    #[test]
    fn profile_filter_removes_hidden_and_blocked_games() {
        let mut log = SessionLog::default();
        let start = utc_midnight(2026, 12, 29);
        assert!(log.add_session("manual:a", "", "Allowed", start, start + 600));
        assert!(log.add_session("manual:b", "", "Blocked", start, start + 1200));
        assert!(log.add_session("manual:c", "", "Hidden", start, start + 1800));
        log.set_store_baseline("steam:9", "steam", "Blocked baseline", 100, start);

        let mut profile = crate::users::UserProfile {
            is_admin: false,
            hidden: vec!["manual:c".into()],
            ..Default::default()
        };
        profile.parental.child = true;
        profile.parental.access_mode = crate::users::AccessMode::AllowList;
        profile.parental.allowed_games = vec!["manual:a".into(), "manual:c".into()];

        let mut admin_log = log.clone();
        admin_log.retain_visible_for(&crate::users::UserProfile::default_admin());
        assert_eq!(admin_log.sessions.len(), 3);
        assert_eq!(admin_log.baselines.len(), 1);

        log.retain_visible_for(&profile);
        let stats = compute_stats(&log, &FixedOffset { seconds: 0 }, start + 3600);
        assert_eq!(stats.games.len(), 1);
        assert_eq!(stats.games[0].game_id, "manual:a");
        assert_eq!(stats.total_seconds, 600);
        assert_eq!(stats.month.seconds, 600);
    }
}
