//! Multiple user profiles with parental controls.
//!
//! Each person on the machine gets a profile with its own favorites,
//! recent games, hidden games and UI preferences. Store accounts and
//! installs stay shared at machine level. Child profiles can be
//! restricted by an allowed-games list or an age-rating limit, a daily
//! play-time budget, allowed play windows, and blocks on store pages
//! and settings. Leaving a restricted profile or editing the controls
//! requires the admin PIN, stored only as an Argon2id hash.
//!
//! Existing installs migrate transparently: when no `profiles.json`
//! exists yet, a single default admin profile is created and the app
//! behaves exactly as before (no picker, no restrictions).

use argon2::password_hash::{phc::PasswordHash, PasswordHasher, PasswordVerifier};
use argon2::Argon2;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const DEFAULT_PROFILE_ID: &str = "default";
pub const STORE_VERSION: u32 = 1;
/// Warn when this many minutes (or fewer) remain in the daily budget.
pub const DEFAULT_WARN_MINUTES: u32 = 5;
const MAX_PROFILES: usize = 12;

/// Which rule decides the games a child profile may play.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AccessMode {
    /// Every game is allowed (time rules may still apply).
    #[default]
    All,
    /// Only games in `allowed_games`.
    AllowList,
    /// Only games whose age rating is known and <= `max_age_rating`.
    AgeLimit,
}

/// One allowed play window, in local minutes since midnight.
/// `end_minute` may be smaller than `start_minute` for windows that
/// cross midnight (e.g. 22:00 -> 01:00, attributed to the start day).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeWindow {
    /// Days the window starts on, 0 = Sunday .. 6 = Saturday. Empty = every day.
    #[serde(default)]
    pub days: Vec<u8>,
    pub start_minute: u16,
    pub end_minute: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParentalControls {
    pub child: bool,
    pub access_mode: AccessMode,
    pub allowed_games: Vec<String>,
    /// PEGI-style ceiling (3, 7, 12, 16, 18).
    pub max_age_rating: Option<u8>,
    /// Admin-assigned age ratings by game id, used when no store
    /// metadata is available.
    pub ratings: HashMap<String, u8>,
    pub daily_limit_minutes: Option<u32>,
    pub warn_before_minutes: u32,
    pub windows: Vec<TimeWindow>,
    pub block_stores: bool,
    pub block_settings: bool,
}

impl Default for ParentalControls {
    fn default() -> Self {
        ParentalControls {
            child: false,
            access_mode: AccessMode::All,
            allowed_games: Vec::new(),
            max_age_rating: None,
            ratings: HashMap::new(),
            daily_limit_minutes: None,
            warn_before_minutes: DEFAULT_WARN_MINUTES,
            windows: Vec::new(),
            block_stores: false,
            block_settings: false,
        }
    }
}

impl ParentalControls {
    /// Sensible defaults for a new child profile.
    pub fn child_defaults() -> Self {
        ParentalControls {
            child: true,
            block_stores: true,
            block_settings: true,
            ..ParentalControls::default()
        }
    }

    fn sanitized(mut self) -> Self {
        self.warn_before_minutes = self.warn_before_minutes.clamp(1, 60);
        self.daily_limit_minutes = self.daily_limit_minutes.filter(|m| *m > 0);
        self.max_age_rating = self.max_age_rating.map(|r| r.min(21));
        self.windows.retain(|w| {
            w.start_minute < 24 * 60 && w.end_minute <= 24 * 60 && w.start_minute != w.end_minute
        });
        for w in &mut self.windows {
            w.days.retain(|d| *d < 7);
            w.days.sort_unstable();
            w.days.dedup();
        }
        self.allowed_games.sort();
        self.allowed_games.dedup();
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserProfile {
    pub id: String,
    pub name: String,
    /// Emoji or short glyph shown on the avatar.
    pub avatar: String,
    /// CSS color of the avatar background.
    pub color: String,
    pub is_admin: bool,
    pub favorites: Vec<String>,
    pub recent: Vec<String>,
    pub hidden: Vec<String>,
    /// UI-only preferences (theme, tile size, text scale...).
    pub ui_prefs: serde_json::Map<String, serde_json::Value>,
    pub parental: ParentalControls,
}

impl Default for UserProfile {
    fn default() -> Self {
        UserProfile {
            id: String::new(),
            name: String::new(),
            avatar: "🎮".into(),
            color: "#8b5cf6".into(),
            is_admin: false,
            favorites: Vec::new(),
            recent: Vec::new(),
            hidden: Vec::new(),
            ui_prefs: serde_json::Map::new(),
            parental: ParentalControls::default(),
        }
    }
}

impl UserProfile {
    pub fn default_admin() -> Self {
        UserProfile {
            id: DEFAULT_PROFILE_ID.into(),
            name: "Player".into(),
            is_admin: true,
            ..UserProfile::default()
        }
    }

    /// Restricted = child profile with parental controls enabled.
    pub fn is_restricted(&self) -> bool {
        self.parental.child && !self.is_admin
    }
}

/// Daily play time per profile: profile id -> local day -> seconds.
pub type UsageLog = HashMap<String, HashMap<String, u64>>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileStore {
    pub version: u32,
    pub active_profile_id: String,
    /// Argon2id PHC string of the admin PIN. Never the PIN itself.
    pub admin_pin_hash: Option<String>,
    pub profiles: Vec<UserProfile>,
    pub usage: UsageLog,
}

impl Default for ProfileStore {
    fn default() -> Self {
        ProfileStore {
            version: STORE_VERSION,
            active_profile_id: DEFAULT_PROFILE_ID.into(),
            admin_pin_hash: None,
            profiles: vec![UserProfile::default_admin()],
            usage: UsageLog::new(),
        }
    }
}

/// Why a game cannot be played right now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "reason")]
pub enum DenyReason {
    Hidden,
    NotInAllowList,
    AgeRating { rating: Option<u8>, max: u8 },
    DailyLimit { limit_minutes: u32 },
    OutsideWindow,
}

impl DenyReason {
    pub fn message(&self) -> String {
        match self {
            DenyReason::Hidden => "This game is hidden on this profile.".into(),
            DenyReason::NotInAllowList => {
                "This game is not on the list of games allowed for this profile.".into()
            }
            DenyReason::AgeRating {
                rating: Some(rating),
                max,
            } => format!("This game is rated {rating}+, above the limit of {max} for this profile."),
            DenyReason::AgeRating { rating: None, max } => format!(
                "This game has no known age rating, so it is blocked by the {max}+ limit for this profile."
            ),
            DenyReason::DailyLimit { limit_minutes } => {
                format!("Today's play-time limit of {limit_minutes} minutes has been reached.")
            }
            DenyReason::OutsideWindow => "Playing is not allowed at this time.".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TimeState {
    Unlimited,
    Ok,
    Warning,
    Exhausted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeStatus {
    pub state: TimeState,
    pub limit_minutes: Option<u32>,
    pub played_seconds: u64,
    pub remaining_seconds: Option<u64>,
    pub within_window: bool,
}

/// Local wall-clock snapshot used by the time rules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalNow {
    pub day: String,
    /// 0 = Sunday .. 6 = Saturday.
    pub weekday: u8,
    pub minute_of_day: u16,
    pub unix: u64,
}

impl LocalNow {
    pub fn now() -> Self {
        let unix = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        local_now_at(unix)
    }
}

#[cfg(unix)]
fn local_now_at(unix: u64) -> LocalNow {
    let t = unix as libc::time_t;
    // SAFETY: tm is plain data; localtime_r writes into our own tm.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = unsafe { !libc::localtime_r(&t, &mut tm).is_null() };
    if !ok {
        return utc_fallback(unix);
    }
    LocalNow {
        day: format!(
            "{:04}-{:02}-{:02}",
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday
        ),
        weekday: tm.tm_wday.clamp(0, 6) as u8,
        minute_of_day: (tm.tm_hour.clamp(0, 23) * 60 + tm.tm_min.clamp(0, 59)) as u16,
        unix,
    }
}

#[cfg(windows)]
fn local_now_at(unix: u64) -> LocalNow {
    let mut st = windows_sys::Win32::Foundation::SYSTEMTIME {
        wYear: 0,
        wMonth: 0,
        wDayOfWeek: 0,
        wDay: 0,
        wHour: 0,
        wMinute: 0,
        wSecond: 0,
        wMilliseconds: 0,
    };
    // SAFETY: st is a valid, writable SYSTEMTIME.
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st) };
    if st.wYear == 0 {
        return utc_fallback(unix);
    }
    LocalNow {
        day: format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay),
        weekday: (st.wDayOfWeek % 7) as u8,
        minute_of_day: st.wHour.min(23) * 60 + st.wMinute.min(59),
        unix,
    }
}

#[cfg(not(any(unix, windows)))]
fn local_now_at(unix: u64) -> LocalNow {
    utc_fallback(unix)
}

/// UTC fallback for platforms without a local-time call.
#[cfg_attr(all(unix, not(windows)), allow(dead_code))]
fn utc_fallback(unix: u64) -> LocalNow {
    let days = (unix / 86_400) as i64;
    let secs = unix % 86_400;
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    LocalNow {
        day: format!("{y:04}-{m:02}-{d:02}"),
        weekday: ((days + 4).rem_euclid(7)) as u8,
        minute_of_day: (secs / 60) as u16,
        unix,
    }
}

// ---- PIN ------------------------------------------------------------

pub fn validate_pin(pin: &str) -> Result<(), String> {
    if !(4..=8).contains(&pin.len()) || !pin.chars().all(|c| c.is_ascii_digit()) {
        return Err("The PIN must be 4 to 8 digits.".into());
    }
    Ok(())
}

pub fn hash_pin(pin: &str) -> Result<String, String> {
    validate_pin(pin)?;
    Argon2::default()
        .hash_password(pin.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| format!("Could not hash PIN: {e}"))
}

/// Prefix marking a legacy admin PIN stored as a decimal FNV-1a
/// fingerprint (the format of the old per-profile `pin_fingerprint`).
pub const LEGACY_FNV_PREFIX: &str = "fnv1a:";

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && bool::from(subtle::ConstantTimeEq::ct_eq(a, b))
}

/// Legacy fingerprint stored in `hash`, if it is not an Argon2 PHC string.
fn legacy_fingerprint(hash: &str) -> Option<u64> {
    let h = hash.trim();
    if h.starts_with("$argon2") {
        return None;
    }
    let digits = h.strip_prefix(LEGACY_FNV_PREFIX).unwrap_or(h);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse::<u64>().ok()
}

/// True when the stored admin PIN uses a legacy format and should be
/// re-hashed with Argon2id after the next successful check.
pub fn is_legacy_pin_hash(hash: &str) -> bool {
    legacy_fingerprint(hash).is_some()
}

/// Verify a PIN against a stored hash. Argon2's verifier compares
/// digests in constant time. Legacy FNV-1a fingerprints are accepted
/// so older stores keep working until they are upgraded.
pub fn verify_pin(hash: &str, pin: &str) -> bool {
    if let Some(expected) = legacy_fingerprint(hash) {
        let actual = crate::savesync::fingerprint(pin.as_bytes());
        return ct_eq(&expected.to_le_bytes(), &actual.to_le_bytes());
    }
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    let ok = Argon2::default()
        .verify_password(pin.as_bytes(), &parsed)
        .is_ok();
    // Keep the comparison itself constant-time as well.
    ct_eq(&[ok as u8][..], &[1u8][..])
}

impl ProfileStore {
    /// Upgrade a legacy admin PIN hash to Argon2id after `pin` was
    /// verified. Returns true when the store changed.
    pub fn upgrade_admin_pin_hash(&mut self, pin: &str) -> bool {
        let legacy = self
            .admin_pin_hash
            .as_deref()
            .map(is_legacy_pin_hash)
            .unwrap_or(false);
        if !legacy || !self.check_admin_pin(Some(pin)) {
            return false;
        }
        match hash_pin(pin) {
            Ok(hash) => {
                self.admin_pin_hash = Some(hash);
                true
            }
            Err(_) => false,
        }
    }
}

// ---- Time rules -----------------------------------------------------

/// Is `now` inside one of the allowed windows? No windows = always allowed.
pub fn within_windows(windows: &[TimeWindow], weekday: u8, minute: u16) -> bool {
    if windows.is_empty() {
        return true;
    }
    let prev_day = (weekday + 6) % 7;
    windows.iter().any(|w| {
        let on_day = |d: u8| w.days.is_empty() || w.days.contains(&d);
        if w.start_minute < w.end_minute {
            on_day(weekday) && minute >= w.start_minute && minute < w.end_minute
        } else {
            // Crosses midnight.
            (on_day(weekday) && minute >= w.start_minute)
                || (on_day(prev_day) && minute < w.end_minute)
        }
    })
}

pub fn time_status(
    controls: &ParentalControls,
    played_seconds: u64,
    weekday: u8,
    minute: u16,
) -> TimeStatus {
    let within_window = !controls.child || within_windows(&controls.windows, weekday, minute);
    let Some(limit) = controls.daily_limit_minutes.filter(|_| controls.child) else {
        return TimeStatus {
            state: TimeState::Unlimited,
            limit_minutes: None,
            played_seconds,
            remaining_seconds: None,
            within_window,
        };
    };
    let limit_secs = u64::from(limit) * 60;
    let remaining = limit_secs.saturating_sub(played_seconds);
    let state = if remaining == 0 {
        TimeState::Exhausted
    } else if remaining <= u64::from(controls.warn_before_minutes.max(1)) * 60 {
        TimeState::Warning
    } else {
        TimeState::Ok
    };
    TimeStatus {
        state,
        limit_minutes: Some(limit),
        played_seconds,
        remaining_seconds: Some(remaining),
        within_window,
    }
}

/// Daily play time of a profile on a local day, in seconds.
///
/// Hook: when a playtime-stats module with per-day, per-profile totals
/// is available, route this lookup through it. Until then the profiles
/// store keeps its own simple per-day counters.
pub fn played_today_seconds(usage: &UsageLog, profile_id: &str, day: &str) -> u64 {
    usage
        .get(profile_id)
        .and_then(|days| days.get(day))
        .copied()
        .unwrap_or(0)
}

/// Check whether `profile` may see/play `game_id`.
/// `metadata_rating` is the age rating from store metadata, if any.
pub fn check_game_access(
    profile: &UserProfile,
    game_id: &str,
    metadata_rating: Option<u8>,
    now: &LocalNow,
    played_seconds: u64,
) -> Result<(), DenyReason> {
    if profile.hidden.iter().any(|h| h == game_id) {
        return Err(DenyReason::Hidden);
    }
    if !profile.is_restricted() {
        return Ok(());
    }
    let c = &profile.parental;
    check_game_content(profile, game_id, metadata_rating)?;
    if !within_windows(&c.windows, now.weekday, now.minute_of_day) {
        return Err(DenyReason::OutsideWindow);
    }
    if let Some(limit) = c.daily_limit_minutes {
        if played_seconds >= u64::from(limit) * 60 {
            return Err(DenyReason::DailyLimit {
                limit_minutes: limit,
            });
        }
    }
    Ok(())
}

/// Content rules only (allow-list / age limit), independent of time.
pub fn check_game_content(
    profile: &UserProfile,
    game_id: &str,
    metadata_rating: Option<u8>,
) -> Result<(), DenyReason> {
    if !profile.is_restricted() {
        return Ok(());
    }
    let c = &profile.parental;
    match c.access_mode {
        AccessMode::All => Ok(()),
        AccessMode::AllowList => {
            if c.allowed_games.iter().any(|g| g == game_id) {
                Ok(())
            } else {
                Err(DenyReason::NotInAllowList)
            }
        }
        AccessMode::AgeLimit => {
            let Some(max) = c.max_age_rating else {
                return Ok(());
            };
            if c.allowed_games.iter().any(|g| g == game_id) {
                return Ok(());
            }
            let rating = c.ratings.get(game_id).copied().or(metadata_rating);
            match rating {
                Some(r) if r <= max => Ok(()),
                other => Err(DenyReason::AgeRating { rating: other, max }),
            }
        }
    }
}

// ---- Store ----------------------------------------------------------

impl ProfileStore {
    pub fn path() -> PathBuf {
        crate::config_dir().join("profiles.json")
    }

    /// Load the store, migrating installs that predate profiles.
    pub fn load() -> Self {
        Self::load_from(&Self::path())
    }

    pub fn load_from(path: &Path) -> Self {
        let mut store = match std::fs::read_to_string(path) {
            Ok(text) => Self::migrate(&text).unwrap_or_else(|| {
                // Unreadable file: keep it aside instead of overwriting it.
                let backup = path.with_extension("json.corrupt");
                let _ = std::fs::copy(path, backup);
                ProfileStore::default()
            }),
            Err(_) => ProfileStore::default(),
        };
        store.normalize();
        store
    }

    /// Parse current or older layouts. Returns `None` if the text is
    /// not a profile store at all.
    pub fn migrate(text: &str) -> Option<ProfileStore> {
        let value: serde_json::Value = serde_json::from_str(text).ok()?;
        if let Some(list) = value.as_array() {
            // Legacy layout: a bare list of profiles.
            let profiles = list.iter().filter_map(migrate_legacy_profile).collect();
            return Some(ProfileStore {
                profiles,
                ..ProfileStore::default()
            });
        }
        let obj = value.as_object()?;
        if !obj.contains_key("profiles") {
            return None;
        }
        let mut value = value;
        // A legacy fingerprint may have been stored as a JSON number.
        if let Some(fp) = value.get("admin_pin_hash").and_then(|v| v.as_u64()) {
            value["admin_pin_hash"] = serde_json::Value::String(fp.to_string());
        }
        let obj = value.as_object()?;
        let mut store: ProfileStore = serde_json::from_value(value.clone()).ok()?;
        if store.admin_pin_hash.is_none() {
            // Very old layouts kept the admin PIN as a bare fingerprint.
            for key in ["admin_pin_fingerprint", "admin_pin"] {
                if let Some(fp) = obj.get(key).and_then(|v| v.as_u64()) {
                    store.admin_pin_hash = Some(format!("{LEGACY_FNV_PREFIX}{fp}"));
                    break;
                }
            }
        }
        if obj.get("version").is_none() {
            // Version 0: profiles existed but had no admin flag.
            if !store.profiles.iter().any(|p| p.is_admin) {
                let idx = store
                    .profiles
                    .iter()
                    .position(|p| p.id == DEFAULT_PROFILE_ID || !p.parental.child)
                    .unwrap_or(0);
                if let Some(first) = store.profiles.get_mut(idx) {
                    first.is_admin = true;
                }
            }
        }
        Some(store)
    }

    fn normalize(&mut self) {
        self.version = STORE_VERSION;
        self.profiles.retain(|p| !p.id.trim().is_empty());
        let mut seen = Vec::new();
        self.profiles.retain(|p| {
            if seen.contains(&p.id) {
                false
            } else {
                seen.push(p.id.clone());
                true
            }
        });
        if self.profiles.is_empty() {
            self.profiles.push(UserProfile::default_admin());
        }
        if !self.profiles.iter().any(|p| p.is_admin) {
            self.profiles[0].is_admin = true;
        }
        for p in &mut self.profiles {
            if p.is_admin {
                p.parental.child = false;
            }
            p.parental = std::mem::take(&mut p.parental).sanitized();
            if p.name.trim().is_empty() {
                p.name = "Player".into();
            }
        }
        if !self.profiles.iter().any(|p| p.id == self.active_profile_id) {
            self.active_profile_id = self
                .profiles
                .iter()
                .find(|p| p.is_admin)
                .map(|p| p.id.clone())
                .unwrap_or_else(|| DEFAULT_PROFILE_ID.into());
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
        // Write to a temp file then rename so a crash never truncates the store.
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

    pub fn active(&self) -> &UserProfile {
        self.profiles
            .iter()
            .find(|p| p.id == self.active_profile_id)
            .unwrap_or(&self.profiles[0])
    }

    pub fn get(&self, id: &str) -> Option<&UserProfile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut UserProfile> {
        self.profiles.iter_mut().find(|p| p.id == id)
    }

    /// The picker is only shown at startup when there is a choice.
    pub fn picker_needed(&self) -> bool {
        self.profiles.len() > 1
    }

    pub fn has_admin_pin(&self) -> bool {
        self.admin_pin_hash.is_some()
    }

    /// Does switching from the active profile to `target` need the PIN?
    pub fn switch_requires_pin(&self, target: &str) -> bool {
        self.has_admin_pin() && self.active().is_restricted() && target != self.active_profile_id
    }

    /// Does editing profiles / parental controls need the PIN right now?
    pub fn edit_requires_pin(&self) -> bool {
        self.has_admin_pin() && self.active().is_restricted()
    }

    pub fn check_admin_pin(&self, pin: Option<&str>) -> bool {
        match &self.admin_pin_hash {
            None => true,
            Some(hash) => pin.map(|p| verify_pin(hash, p)).unwrap_or(false),
        }
    }

    pub fn set_admin_pin(
        &mut self,
        current: Option<&str>,
        new_pin: Option<&str>,
    ) -> Result<(), String> {
        if self.admin_pin_hash.is_some() && !self.check_admin_pin(current) {
            return Err("Wrong admin PIN.".into());
        }
        if self.active().is_restricted() {
            return Err("Parental controls can only be changed from an admin profile.".into());
        }
        match new_pin.map(str::trim).filter(|p| !p.is_empty()) {
            Some(pin) => self.admin_pin_hash = Some(hash_pin(pin)?),
            None => {
                if self.profiles.iter().any(|p| p.is_restricted()) {
                    return Err(
                        "Remove parental controls from child profiles before clearing the admin PIN."
                            .into(),
                    );
                }
                self.admin_pin_hash = None;
            }
        }
        Ok(())
    }

    pub fn add_profile(
        &mut self,
        name: &str,
        avatar: &str,
        color: &str,
        child: bool,
    ) -> Result<UserProfile, String> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 24 {
            return Err("Profile name must be 1 to 24 characters.".into());
        }
        if self.profiles.len() >= MAX_PROFILES {
            return Err(format!("At most {MAX_PROFILES} profiles are supported."));
        }
        if child && !self.has_admin_pin() {
            return Err("Set an admin PIN before creating a child profile.".into());
        }
        let base: String = name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        let base = base.trim_matches('-').to_string();
        let base = if base.is_empty() {
            "profile".to_string()
        } else {
            base
        };
        let mut id = base.clone();
        let mut n = 2;
        while self.get(&id).is_some() {
            id = format!("{base}-{n}");
            n += 1;
        }
        let profile = UserProfile {
            id,
            name: name.to_string(),
            avatar: clean_avatar(avatar),
            color: clean_color(color),
            is_admin: false,
            parental: if child {
                ParentalControls::child_defaults()
            } else {
                ParentalControls::default()
            },
            ..UserProfile::default()
        };
        self.profiles.push(profile.clone());
        Ok(profile)
    }

    pub fn update_profile(
        &mut self,
        id: &str,
        name: Option<&str>,
        avatar: Option<&str>,
        color: Option<&str>,
    ) -> Result<(), String> {
        let p = self.get_mut(id).ok_or("Unknown profile.")?;
        if let Some(name) = name {
            let name = name.trim();
            if name.is_empty() || name.chars().count() > 24 {
                return Err("Profile name must be 1 to 24 characters.".into());
            }
            p.name = name.to_string();
        }
        if let Some(avatar) = avatar {
            p.avatar = clean_avatar(avatar);
        }
        if let Some(color) = color {
            p.color = clean_color(color);
        }
        Ok(())
    }

    pub fn set_parental(&mut self, id: &str, controls: ParentalControls) -> Result<(), String> {
        let controls = controls.sanitized();
        if controls.child && !self.has_admin_pin() {
            return Err("Set an admin PIN before enabling parental controls.".into());
        }
        let p = self.get_mut(id).ok_or("Unknown profile.")?;
        if p.is_admin && controls.child {
            return Err("The admin profile cannot be a child profile.".into());
        }
        p.parental = controls;
        Ok(())
    }

    pub fn delete_profile(&mut self, id: &str) -> Result<(), String> {
        let p = self.get(id).ok_or("Unknown profile.")?;
        if p.is_admin {
            return Err("The admin profile cannot be deleted.".into());
        }
        if id == self.active_profile_id {
            return Err("Switch to another profile before deleting this one.".into());
        }
        self.profiles.retain(|p| p.id != id);
        self.usage.remove(id);
        Ok(())
    }

    pub fn switch_to(&mut self, target: &str, pin: Option<&str>) -> Result<(), String> {
        if self.get(target).is_none() {
            return Err("Unknown profile.".into());
        }
        if self.switch_requires_pin(target) && !self.check_admin_pin(pin) {
            return Err("Wrong admin PIN.".into());
        }
        self.active_profile_id = target.to_string();
        Ok(())
    }

    /// Save per-profile library preferences.
    pub fn set_library_prefs(
        &mut self,
        id: &str,
        favorites: Option<Vec<String>>,
        recent: Option<Vec<String>>,
        hidden: Option<Vec<String>>,
        ui_prefs: Option<serde_json::Map<String, serde_json::Value>>,
    ) -> Result<(), String> {
        let p = self.get_mut(id).ok_or("Unknown profile.")?;
        if let Some(f) = favorites {
            p.favorites = f;
        }
        if let Some(r) = recent {
            p.recent = r.into_iter().take(40).collect();
        }
        if let Some(h) = hidden {
            p.hidden = h;
        }
        if let Some(u) = ui_prefs {
            p.ui_prefs = u;
        }
        Ok(())
    }

    pub fn add_usage(&mut self, profile_id: &str, day: &str, seconds: u64) {
        if seconds == 0 {
            return;
        }
        let days = self.usage.entry(profile_id.to_string()).or_default();
        *days.entry(day.to_string()).or_default() += seconds;
        // Keep roughly two months of history per profile.
        if days.len() > 62 {
            let mut keys: Vec<String> = days.keys().cloned().collect();
            keys.sort();
            for k in keys.into_iter().take(days.len() - 62) {
                days.remove(&k);
            }
        }
    }

    pub fn status_for_active(&self, now: &LocalNow) -> TimeStatus {
        let p = self.active();
        let played = played_today_seconds(&self.usage, &p.id, &now.day);
        if !p.is_restricted() {
            return TimeStatus {
                state: TimeState::Unlimited,
                limit_minutes: None,
                played_seconds: played,
                remaining_seconds: None,
                within_window: true,
            };
        }
        time_status(&p.parental, played, now.weekday, now.minute_of_day)
    }

    /// Game ids the active profile must not see in its library.
    pub fn hidden_or_blocked_for_active(
        &self,
        games: impl Iterator<Item = (String, Option<u8>)>,
    ) -> Vec<String> {
        let p = self.active();
        games
            .filter(|(id, rating)| {
                p.hidden.iter().any(|h| h == id) || check_game_content(p, id, *rating).is_err()
            })
            .map(|(id, _)| id)
            .collect()
    }
}

fn migrate_legacy_profile(value: &serde_json::Value) -> Option<UserProfile> {
    let obj = value.as_object()?;
    let name = obj.get("name")?.as_str()?.to_string();
    let kids = obj
        .get("is_kids")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let mut p = UserProfile {
        id: name.to_lowercase().replace(' ', "-"),
        name,
        is_admin: !kids,
        ..UserProfile::default()
    };
    if kids {
        p.parental = ParentalControls::child_defaults();
        p.parental.max_age_rating = obj
            .get("max_age_rating")
            .and_then(|v| v.as_u64())
            .map(|v| v as u8);
        if p.parental.max_age_rating.is_some() {
            p.parental.access_mode = AccessMode::AgeLimit;
        }
        p.parental.daily_limit_minutes = obj
            .get("daily_limit_minutes")
            .and_then(|v| v.as_u64())
            .map(|v| v as u32);
    }
    Some(p)
}

fn clean_avatar(avatar: &str) -> String {
    let a: String = avatar.trim().chars().take(4).collect();
    if a.is_empty() || a.contains('<') || a.contains('>') {
        "🎮".into()
    } else {
        a
    }
}

fn clean_color(color: &str) -> String {
    let c = color.trim();
    if c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|ch| ch.is_ascii_hexdigit()) {
        c.to_ascii_lowercase()
    } else {
        "#8b5cf6".into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn now(weekday: u8, minute: u16) -> LocalNow {
        LocalNow {
            day: "2026-12-29".into(),
            weekday,
            minute_of_day: minute,
            unix: 0,
        }
    }

    fn child(mode: AccessMode) -> UserProfile {
        let mut p = UserProfile {
            id: "kid".into(),
            name: "Kid".into(),
            parental: ParentalControls::child_defaults(),
            ..UserProfile::default()
        };
        p.parental.access_mode = mode;
        p
    }

    #[test]
    fn pin_is_hashed_with_argon2_and_verified() {
        let hash = hash_pin("1234").unwrap();
        assert!(hash.starts_with("$argon2id$"));
        assert!(!hash.contains("1234"));
        assert!(verify_pin(&hash, "1234"));
        assert!(!verify_pin(&hash, "1235"));
        assert!(!verify_pin("not-a-hash", "1234"));
        // Legacy fingerprint formats verify and upgrade to Argon2id.
        let fp = crate::savesync::fingerprint(b"1234");
        for legacy in [format!("fnv1a:{fp}"), fp.to_string()] {
            assert!(is_legacy_pin_hash(&legacy));
            assert!(verify_pin(&legacy, "1234"));
            assert!(!verify_pin(&legacy, "9999"));
            let mut store = ProfileStore {
                admin_pin_hash: Some(legacy),
                ..ProfileStore::default()
            };
            assert!(!store.upgrade_admin_pin_hash("9999"));
            assert!(store.upgrade_admin_pin_hash("1234"));
            let upgraded = store.admin_pin_hash.clone().unwrap();
            assert!(upgraded.starts_with("$argon2id$"));
            assert!(store.check_admin_pin(Some("1234")));
            assert!(!store.upgrade_admin_pin_hash("1234"));
        }
        assert!(!is_legacy_pin_hash(&hash));
        let old =
            format!(r#"{{"admin_pin_fingerprint":{fp},"profiles":[{{"id":"dad","name":"Dad"}}]}}"#);
        let store = ProfileStore::migrate(&old).unwrap();
        assert!(store.check_admin_pin(Some("1234")));
        assert!(!store.check_admin_pin(Some("0000")));
        assert_ne!(hash, hash_pin("1234").unwrap(), "salt must be random");
        assert!(hash_pin("12").is_err());
        assert!(hash_pin("12a4").is_err());
    }

    #[test]
    fn allow_list_and_age_limit() {
        let mut kid = child(AccessMode::AllowList);
        kid.parental.allowed_games = vec!["steam:1".into()];
        assert!(check_game_content(&kid, "steam:1", None).is_ok());
        assert_eq!(
            check_game_content(&kid, "steam:2", Some(3)),
            Err(DenyReason::NotInAllowList)
        );

        let mut kid = child(AccessMode::AgeLimit);
        kid.parental.max_age_rating = Some(7);
        assert!(check_game_content(&kid, "a", Some(7)).is_ok());
        assert!(check_game_content(&kid, "b", Some(12)).is_err());
        // Unknown rating fails closed.
        assert_eq!(
            check_game_content(&kid, "c", None),
            Err(DenyReason::AgeRating {
                rating: None,
                max: 7
            })
        );
        // Admin-assigned rating wins, explicit allow overrides.
        kid.parental.ratings.insert("c".into(), 3);
        assert!(check_game_content(&kid, "c", None).is_ok());
        kid.parental.allowed_games.push("b".into());
        assert!(check_game_content(&kid, "b", Some(18)).is_ok());

        // Adult profiles are never restricted by content rules.
        let adult = UserProfile::default_admin();
        assert!(check_game_content(&adult, "x", Some(18)).is_ok());
    }

    #[test]
    fn hidden_games_are_denied_for_everyone() {
        let mut adult = UserProfile::default_admin();
        adult.hidden.push("steam:9".into());
        assert_eq!(
            check_game_access(&adult, "steam:9", None, &now(1, 600), 0),
            Err(DenyReason::Hidden)
        );
    }

    #[test]
    fn daily_limit_states_and_enforcement() {
        let mut kid = child(AccessMode::All);
        kid.parental.daily_limit_minutes = Some(60);
        kid.parental.warn_before_minutes = 5;
        assert_eq!(time_status(&kid.parental, 0, 1, 600).state, TimeState::Ok);
        assert_eq!(
            time_status(&kid.parental, 54 * 60, 1, 600).state,
            TimeState::Ok
        );
        let warn = time_status(&kid.parental, 56 * 60, 1, 600);
        assert_eq!(warn.state, TimeState::Warning);
        assert_eq!(warn.remaining_seconds, Some(4 * 60));
        assert_eq!(
            time_status(&kid.parental, 60 * 60, 1, 600).state,
            TimeState::Exhausted
        );
        assert_eq!(
            check_game_access(&kid, "g", None, &now(1, 600), 3600),
            Err(DenyReason::DailyLimit { limit_minutes: 60 })
        );
        assert!(check_game_access(&kid, "g", None, &now(1, 600), 3599).is_ok());
        // No limit configured.
        kid.parental.daily_limit_minutes = None;
        assert_eq!(
            time_status(&kid.parental, 99999, 1, 600).state,
            TimeState::Unlimited
        );
    }

    #[test]
    fn play_windows() {
        let weekday = TimeWindow {
            days: vec![1, 2, 3, 4, 5],
            start_minute: 16 * 60,
            end_minute: 19 * 60,
        };
        assert!(within_windows(&[], 0, 0));
        assert!(within_windows(std::slice::from_ref(&weekday), 3, 17 * 60));
        assert!(!within_windows(std::slice::from_ref(&weekday), 3, 19 * 60));
        assert!(!within_windows(std::slice::from_ref(&weekday), 6, 17 * 60));
        let overnight = TimeWindow {
            days: vec![5],
            start_minute: 22 * 60,
            end_minute: 60,
        };
        assert!(within_windows(std::slice::from_ref(&overnight), 5, 23 * 60));
        assert!(within_windows(std::slice::from_ref(&overnight), 6, 30));
        assert!(!within_windows(std::slice::from_ref(&overnight), 6, 90));
        assert!(!within_windows(std::slice::from_ref(&overnight), 5, 30));

        let mut kid = child(AccessMode::All);
        kid.parental.windows = vec![weekday];
        assert_eq!(
            check_game_access(&kid, "g", None, &now(6, 17 * 60), 0),
            Err(DenyReason::OutsideWindow)
        );
        assert!(check_game_access(&kid, "g", None, &now(2, 17 * 60), 0).is_ok());
    }

    #[test]
    fn fresh_install_gets_default_admin_without_picker() {
        let dir = std::env::temp_dir().join(format!("omniplay-users-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("profiles.json");
        let _ = std::fs::remove_file(&path);
        let store = ProfileStore::load_from(&path);
        assert_eq!(store.profiles.len(), 1);
        assert!(store.active().is_admin);
        assert!(!store.picker_needed());
        assert!(!path.exists(), "loading must not write anything");
        store.save_to(&path).unwrap();
        let again = ProfileStore::load_from(&path);
        assert_eq!(again, store);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn migration_of_older_layouts() {
        let legacy = r#"[{"name":"Alex","is_kids":false,"max_age_rating":null,"daily_limit_minutes":null,"pin_fingerprint":null},
                         {"name":"Sam","is_kids":true,"max_age_rating":7,"daily_limit_minutes":60,"pin_fingerprint":null}]"#;
        let mut store = ProfileStore::migrate(legacy).unwrap();
        store.normalize();
        assert_eq!(store.version, STORE_VERSION);
        assert_eq!(store.profiles.len(), 2);
        assert!(store.get("alex").unwrap().is_admin);
        let sam = store.get("sam").unwrap();
        assert!(sam.is_restricted());
        assert_eq!(sam.parental.access_mode, AccessMode::AgeLimit);
        assert_eq!(sam.parental.daily_limit_minutes, Some(60));
        assert_eq!(store.active_profile_id, "alex");

        let v0 = r#"{"active_profile_id":"kid","profiles":[{"id":"dad","name":"Dad"},{"id":"kid","name":"Kid","parental":{"child":true}}]}"#;
        let mut store = ProfileStore::migrate(v0).unwrap();
        store.normalize();
        assert!(store.get("dad").unwrap().is_admin);
        assert_eq!(store.active_profile_id, "kid");
        assert!(store.picker_needed());

        assert!(ProfileStore::migrate(r#"{"steam_api_key":null}"#).is_none());
        assert!(ProfileStore::migrate("garbage").is_none());
    }

    #[test]
    fn switching_out_of_child_profile_needs_pin() {
        let mut store = ProfileStore::default();
        assert!(store.add_profile("Kid", "🧒", "#ff0000", true).is_err());
        store.set_admin_pin(None, Some("4321")).unwrap();
        let kid = store.add_profile("Kid", "🧒", "#ff0000", true).unwrap();
        assert!(kid.is_restricted());
        store.switch_to(&kid.id, None).unwrap();
        assert!(store.switch_requires_pin(DEFAULT_PROFILE_ID));
        assert!(store.edit_requires_pin());
        assert!(store.switch_to(DEFAULT_PROFILE_ID, Some("0000")).is_err());
        assert!(store.switch_to(DEFAULT_PROFILE_ID, None).is_err());
        store.switch_to(DEFAULT_PROFILE_ID, Some("4321")).unwrap();
        assert!(!store.edit_requires_pin());
        // Going to the child profile never needs the PIN.
        store.switch_to(&kid.id, None).unwrap();
        assert!(store.set_admin_pin(Some("4321"), None).is_err());
        store.switch_to(DEFAULT_PROFILE_ID, Some("4321")).unwrap();
        assert!(store.set_admin_pin(Some("1111"), None).is_err());
        assert!(
            store.set_admin_pin(Some("4321"), None).is_err(),
            "child still restricted"
        );
        store
            .set_parental(&kid.id, ParentalControls::default())
            .unwrap();
        store.set_admin_pin(Some("4321"), None).unwrap();
        assert!(!store.has_admin_pin());
        let json = serde_json::to_string(&store).unwrap();
        assert!(!json.contains("4321"));
    }

    #[test]
    fn usage_is_tracked_per_day_and_profile() {
        let mut store = ProfileStore::default();
        store.add_usage("kid", "2026-12-29", 30);
        store.add_usage("kid", "2026-12-29", 15);
        store.add_usage("kid", "2026-12-30", 5);
        assert_eq!(played_today_seconds(&store.usage, "kid", "2026-12-29"), 45);
        assert_eq!(played_today_seconds(&store.usage, "dad", "2026-12-29"), 0);
    }

    #[test]
    fn local_clock_is_plausible() {
        let n = LocalNow::now();
        assert_eq!(n.day.len(), 10);
        assert!(n.weekday < 7);
        assert!(n.minute_of_day < 24 * 60);
        let u = utc_fallback(0);
        assert_eq!(u.day, "1970-01-01");
        assert_eq!(u.weekday, 4);
    }
}
