//! Persisted OmniPlay settings that the Rust side must know about:
//! API keys, install folder, default Proton, extra scan folders and
//! per-game launch options. UI-only preferences (theme, tile size)
//! stay in the webview's localStorage; anything that changes how a
//! game is scanned, installed or started lives here so the backend
//! really applies it.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// Steam Web API key (https://steamcommunity.com/dev/apikey) for
    /// owned-but-not-installed Steam games.
    pub steam_api_key: Option<String>,
    /// SteamID64; auto-detected from the local Steam client when empty.
    pub steam_id: Option<String>,
    /// itch.io API key for the owned library.
    pub itch_api_key: Option<String>,
    /// Optional SteamGridDB API key for custom cover art search.
    pub steamgriddb_api_key: Option<String>,
    /// RetroAchievements username for emulated game achievements.
    pub retroachievements_username: Option<String>,
    /// RetroAchievements Web API key (stored with 0o600 permissions on Unix, never logged).
    pub retroachievements_api_key: Option<String>,
    /// Where Epic/GOG/Amazon games are installed.
    pub install_dir: Option<PathBuf>,
    /// Default Proton build name (Linux), `None` = automatic.
    pub default_proton: Option<String>,
    /// Folders whose executables join the library as manual games.
    pub extra_folders: Vec<String>,
    /// Folders scanned for emulator ROMs (no ROMs/BIOS ever shipped).
    pub rom_folders: Vec<String>,
    /// Destination folder for universal Save Sync (NAS mount, Nextcloud, USB...).
    pub save_sync_dir: Option<PathBuf>,
    /// Host PC IP/hostname for Sunshine/Moonlight streaming.
    pub moonlight_host: Option<String>,
    /// Host PC MAC address for Wake-on-LAN.
    pub moonlight_mac: Option<String>,
    /// Reversible Gaming Mode settings.
    pub gaming_mode: crate::gaming_mode::GamingModeConfig,
    /// Invisible Steam (background client) & optional SteamCMD settings.
    pub steam_background: crate::steam_client::SteamBackgroundConfig,
    /// Global default in-game controller remapping profile (used when a game has no custom override).
    pub default_controller_profile: Option<crate::controllers::ControllerProfile>,
    /// Handheld UI, quick-overlay combo, haptics and fast cold start settings.
    pub handheld: crate::handheld::HandheldConfig,
    /// Opt-in handheld hardware control (per-watt TDP, external manager yield, exit restore).
    pub handheld_hw: crate::handheld_hw::HandheldHwConfig,
}

impl AppConfig {
    pub fn path() -> PathBuf {
        crate::config_dir().join("config.json")
    }

    pub fn load() -> Self {
        Self::load_from(&Self::path())
    }

    pub fn load_from(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        self.save_to(&Self::path())
    }

    pub fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let payload = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        #[cfg(unix)]
        {
            use std::io::Write;
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(path)?;
            file.write_all(payload.as_bytes())?;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
        #[cfg(not(unix))]
        {
            std::fs::write(path, payload)?;
        }
        Ok(())
    }

    /// Effective install root for engine-managed stores.
    pub fn install_root(&self) -> PathBuf {
        self.install_dir
            .clone()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(default_install_root)
    }

    pub fn steam_api_key(&self) -> Option<String> {
        non_empty(self.steam_api_key.clone())
            .or_else(|| std::env::var("OMNIPLAY_STEAM_API_KEY").ok())
    }

    pub fn itch_api_key(&self) -> Option<String> {
        non_empty(self.itch_api_key.clone())
            .or_else(|| std::env::var(crate::itch::API_KEY_ENV).ok())
    }

    pub fn retroachievements_username(&self) -> Option<String> {
        non_empty(self.retroachievements_username.clone())
            .or_else(|| non_empty(std::env::var("OMNIPLAY_RA_USERNAME").ok()))
    }

    pub fn retroachievements_api_key(&self) -> Option<String> {
        non_empty(self.retroachievements_api_key.clone())
            .or_else(|| non_empty(std::env::var("OMNIPLAY_RA_API_KEY").ok()))
    }

    pub fn steam_id(&self) -> Option<String> {
        non_empty(self.steam_id.clone())
            .or_else(|| std::env::var("OMNIPLAY_STEAM_ID").ok())
            .or_else(
                || crate::steam::detect_steam_id(&crate::steam::SteamConnector::detect_roots()),
            )
    }
}

impl AppConfig {
    /// Copy of this configuration safe to send to the webview: every
    /// stored API key is removed.
    pub fn redacted_for_ui(&self) -> AppConfig {
        let mut public = self.clone();
        public.steam_api_key = None;
        public.itch_api_key = None;
        public.steamgriddb_api_key = None;
        public.retroachievements_api_key = None;
        public
    }

    /// Keep credentials managed by dedicated commands when the webview
    /// saves general settings. A stale or redacted settings snapshot must
    /// neither erase newly saved keys nor restore cleared ones.
    pub fn preserve_credentials(&mut self, current: &AppConfig) {
        self.steam_api_key = current.steam_api_key.clone();
        self.itch_api_key = current.itch_api_key.clone();
        self.steamgriddb_api_key = current.steamgriddb_api_key.clone();
        self.retroachievements_api_key = current.retroachievements_api_key.clone();
        self.retroachievements_username = current.retroachievements_username.clone();
    }
}

impl std::fmt::Debug for AppConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut value = serde_json::to_value(self).map_err(|_| std::fmt::Error)?;
        for key in [
            "steam_api_key",
            "itch_api_key",
            "steamgriddb_api_key",
            "retroachievements_api_key",
        ] {
            if let Some(v) = value.get_mut(key) {
                if !v.is_null() {
                    *v = serde_json::Value::String("[redacted]".into());
                }
            }
        }
        f.debug_tuple("AppConfig").field(&value).finish()
    }
}

fn non_empty(value: Option<String>) -> Option<String> {
    value
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// `~/Games/OmniPlay` on every platform: visible, easy to find,
/// outside the hidden config folder.
pub fn default_install_root() -> PathBuf {
    crate::steam::home_dir()
        .map(|h| h.join("Games").join("OmniPlay"))
        .unwrap_or_else(|| crate::config_dir().join("games"))
}

/// Per-game launch options, applied by the launcher for games it
/// starts itself (Epic, GOG, Amazon, itch.io, manual). Steam games
/// keep their options inside Steam.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameOptions {
    /// Proton build name, `None` = default.
    pub proton: Option<String>,
    /// Extra arguments appended to the game command line.
    pub args: String,
    /// `KEY=value` lines added to the environment.
    pub env: String,
    /// MangoHud FPS overlay (Linux).
    pub mangohud: bool,
    /// Feral GameMode (Linux).
    pub gamemode: bool,
    /// Run inside gamescope with FSR upscaling (Linux).
    pub gamescope: bool,
    /// gamescope output resolution, e.g. "2560x1440".
    pub gamescope_resolution: String,
    /// Run the game offline when the engine supports it (Epic).
    pub offline: bool,
    /// Per-game performance profile ("eco", "balanced", "turbo").
    pub perf_profile: Option<String>,
    /// Optional per-game sustained TDP ceiling in watts (clamped to detected handheld safe range).
    pub tdp_watts: Option<u32>,
    /// Optional FPS cap (applied via gamescope -r or MangoHud fps_limit on Linux).
    pub fps_cap: Option<u32>,
    /// Per-game upscaler ("none", "gamescope-fsr", "vkbasalt", "optiscaler", "lossless-scaling").
    pub upscaler: Option<String>,
    /// Internal render resolution for gamescope upscaling, e.g. "1280x720".
    pub render_resolution: String,
    /// Upscaler quality / sharpness step (0..=4).
    pub upscale_quality: Option<u8>,
    /// Optional custom Wine/Proton prefix directory path.
    pub custom_prefix: String,
    /// Optional per-game controller remapping profile (`None` inherits global default).
    pub controller_profile: Option<crate::controllers::ControllerProfile>,
}

fn parse_resolution(raw: &str) -> Option<(String, String)> {
    let trimmed = raw.trim();
    let (w, h) = trimmed
        .split_once('x')
        .or_else(|| trimmed.split_once('X'))?;
    let w = w.trim().parse::<u32>().ok()?;
    let h = h.trim().parse::<u32>().ok()?;
    (w > 0 && h > 0).then(|| (w.to_string(), h.to_string()))
}

impl GameOptions {
    pub fn env_pairs(&self) -> Vec<(String, String)> {
        let mut pairs: Vec<(String, String)> = self
            .env
            .lines()
            .filter_map(|line| {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    return None;
                }
                let (k, v) = line.split_once('=')?;
                let k = k.trim();
                (!k.is_empty()).then(|| (k.to_string(), v.trim().to_string()))
            })
            .collect();

        if cfg!(target_os = "linux") {
            if self.upscaler.as_deref() == Some("vkbasalt")
                && !pairs.iter().any(|(k, _)| k == "ENABLE_VKBASALT")
            {
                pairs.push(("ENABLE_VKBASALT".to_string(), "1".to_string()));
            }
            let use_gamescope = self.gamescope || self.upscaler.as_deref() == Some("gamescope-fsr");
            if let Some(fps) = self.fps_cap.filter(|&f| f > 0) {
                if self.mangohud
                    && !use_gamescope
                    && !pairs.iter().any(|(k, _)| k == "MANGOHUD_CONFIG")
                {
                    pairs.push(("MANGOHUD_CONFIG".to_string(), format!("fps_limit={fps}")));
                }
            }
        }
        if let Some(ref profile) = self.controller_profile {
            for (k, v) in profile.launch_env_pairs() {
                if !pairs.iter().any(|(existing, _)| existing == &k) {
                    pairs.push((k, v));
                }
            }
        }
        pairs
    }

    /// Return a copy of these options with `controller_profile` falling back
    /// to the global default when this game does not define its own override.
    pub fn with_default_controller(
        &self,
        default_profile: Option<&crate::controllers::ControllerProfile>,
    ) -> Self {
        let mut resolved = self.clone();
        if resolved.controller_profile.is_none() {
            resolved.controller_profile = default_profile.cloned();
        }
        resolved
    }

    pub fn arg_list(&self) -> Vec<String> {
        split_args(&self.args)
    }

    /// Wrapper programs to put in front of the game command, in order
    /// (gamemoderun → mangohud → gamescope … --). Linux only.
    pub fn wrappers(&self) -> Vec<String> {
        let mut out = Vec::new();
        if !cfg!(target_os = "linux") {
            return out;
        }
        if self.gamemode {
            out.push("gamemoderun".to_string());
        }
        if self.mangohud {
            out.push("mangohud".to_string());
        }
        let use_gamescope = self.gamescope || self.upscaler.as_deref() == Some("gamescope-fsr");
        if use_gamescope {
            out.push("gamescope".to_string());
            if let Some((w, h)) = parse_resolution(&self.render_resolution) {
                out.extend(["-w".into(), w, "-h".into(), h]);
            }
            if let Some((w, h)) = parse_resolution(&self.gamescope_resolution) {
                out.extend(["-W".into(), w, "-H".into(), h]);
            }
            if let Some(fps) = self.fps_cap.filter(|&f| f > 0) {
                out.extend(["-r".into(), fps.to_string()]);
            }
            out.extend(["-F".into(), "fsr".into()]);
            if let Some(q) = self.upscale_quality {
                let sharpness = (4u8.saturating_sub(q.min(4))) * 5;
                out.extend(["--fsr-sharpness".into(), sharpness.to_string()]);
            }
            out.extend(["-f".into(), "--".into()]);
        }
        out
    }
}

/// Split a command-line string on whitespace, honouring "double" and
/// 'single' quotes.
pub fn split_args(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut has_token = false;
    for c in text.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => current.push(c),
            (None, '"') | (None, '\'') => {
                quote = Some(c);
                has_token = true;
            }
            (None, c) if c.is_whitespace() => {
                if has_token || !current.is_empty() {
                    out.push(std::mem::take(&mut current));
                    has_token = false;
                }
            }
            (None, c) => current.push(c),
        }
    }
    if has_token || !current.is_empty() {
        out.push(current);
    }
    out
}

/// Store for per-game options, `<config>/games.json`.
#[derive(Debug, Default)]
pub struct GameOptionsStore {
    pub path: PathBuf,
    pub games: HashMap<String, GameOptions>,
}

impl GameOptionsStore {
    pub fn load() -> Self {
        Self::load_from(crate::config_dir().join("games.json"))
    }

    pub fn load_from(path: PathBuf) -> Self {
        let games = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        GameOptionsStore { path, games }
    }

    pub fn get(&self, id: &str) -> GameOptions {
        self.games.get(id).cloned().unwrap_or_default()
    }

    pub fn set(&mut self, id: &str, options: GameOptions) -> std::io::Result<()> {
        if options == GameOptions::default() {
            self.games.remove(id);
        } else {
            self.games.insert(id.to_string(), options);
        }
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(
            &self.path,
            serde_json::to_string_pretty(&self.games).unwrap(),
        )
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn ui_and_debug_configuration_hide_credentials() {
        let stored = AppConfig {
            steam_api_key: Some("steam-secret".into()),
            itch_api_key: Some("itch-secret".into()),
            steamgriddb_api_key: Some("grid-secret".into()),
            retroachievements_username: Some("player".into()),
            retroachievements_api_key: Some("ra-secret".into()),
            default_proton: Some("GE-Proton".into()),
            ..Default::default()
        };
        let public = stored.redacted_for_ui();
        let sent = serde_json::to_string(&public).unwrap();
        let debug = format!("{stored:?}");
        for secret in ["steam-secret", "itch-secret", "grid-secret", "ra-secret"] {
            assert!(!sent.contains(secret));
            assert!(!debug.contains(secret));
        }
        assert_eq!(public.default_proton.as_deref(), Some("GE-Proton"));
        assert!(serde_json::to_string(&stored)
            .unwrap()
            .contains("ra-secret"));

        let mut incoming = public;
        incoming.default_proton = Some("Proton Experimental".into());
        incoming.preserve_credentials(&stored);
        assert_eq!(incoming.steam_api_key, stored.steam_api_key);
        assert_eq!(incoming.itch_api_key, stored.itch_api_key);
        assert_eq!(incoming.steamgriddb_api_key, stored.steamgriddb_api_key);
        assert_eq!(
            incoming.retroachievements_api_key,
            stored.retroachievements_api_key
        );
        assert_eq!(
            incoming.retroachievements_username.as_deref(),
            Some("player")
        );
        assert_eq!(
            incoming.default_proton.as_deref(),
            Some("Proton Experimental")
        );

        // A stale snapshot cannot bring back credentials that were cleared.
        incoming.preserve_credentials(&AppConfig::default());
        assert!(incoming.retroachievements_api_key.is_none());
        assert!(incoming.steam_api_key.is_none());
    }

    use super::*;

    #[test]
    fn config_roundtrip_and_defaults() {
        let dir = std::env::temp_dir().join(format!("omniplay-cfg-{}", std::process::id()));
        let path = dir.join("config.json");
        let cfg = AppConfig {
            steam_api_key: Some("KEY".into()),
            install_dir: Some(PathBuf::from("/games")),
            ..Default::default()
        };
        cfg.save_to(&path).unwrap();
        let back = AppConfig::load_from(&path);
        assert_eq!(back, cfg);
        assert_eq!(back.install_root(), PathBuf::from("/games"));
        // Unknown/missing fields never break loading.
        std::fs::write(&path, r#"{"future_field": 1}"#).unwrap();
        assert_eq!(AppConfig::load_from(&path), AppConfig::default());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn args_split_with_quotes() {
        assert_eq!(
            split_args(r#"-windowed "-name=My Hero" '' x"#),
            ["-windowed", "-name=My Hero", "", "x"]
        );
        assert!(split_args("   ").is_empty());
    }

    #[test]
    fn env_lines_parse() {
        let opts = GameOptions {
            env: "DXVK_HUD=fps\n# comment\nbad line\n PROTON_LOG = 1 ".into(),
            ..Default::default()
        };
        assert_eq!(
            opts.env_pairs(),
            [
                ("DXVK_HUD".to_string(), "fps".to_string()),
                ("PROTON_LOG".to_string(), "1".to_string())
            ]
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn wrappers_chain_in_order() {
        let opts = GameOptions {
            gamemode: true,
            mangohud: true,
            gamescope: true,
            gamescope_resolution: "2560x1440".into(),
            ..Default::default()
        };
        let w = opts.wrappers();
        assert_eq!(w[0], "gamemoderun");
        assert_eq!(w[1], "mangohud");
        assert_eq!(w[2], "gamescope");
        assert!(w.contains(&"2560".to_string()));
        assert_eq!(w.last().unwrap(), "--");
    }

    #[cfg(unix)]
    #[test]
    fn config_saved_with_owner_only_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("omniplay-perm-{}", std::process::id()));
        let path = dir.join("config.json");
        AppConfig::default().save_to(&path).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        std::fs::remove_dir_all(dir).ok();
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn wrappers_and_env_apply_render_res_fps_and_vkbasalt() {
        let opts = GameOptions {
            gamescope: true,
            render_resolution: "1280x720".into(),
            gamescope_resolution: "2560x1440".into(),
            fps_cap: Some(60),
            upscale_quality: Some(3),
            upscaler: Some("vkbasalt".into()),
            ..Default::default()
        };
        let w = opts.wrappers();
        assert!(w.windows(2).any(|p| p == ["-w", "1280"]));
        assert!(w.windows(2).any(|p| p == ["-h", "720"]));
        assert!(w.windows(2).any(|p| p == ["-W", "2560"]));
        assert!(w.windows(2).any(|p| p == ["-r", "60"]));
        assert!(w.windows(2).any(|p| p == ["--fsr-sharpness", "5"]));
        assert!(opts
            .env_pairs()
            .iter()
            .any(|(k, v)| k == "ENABLE_VKBASALT" && v == "1"));
    }

    #[test]
    fn controller_profile_persistence_and_inheritance() {
        let dir = std::env::temp_dir().join(format!("omniplay-ctrl-{}", std::process::id()));
        let cfg_path = dir.join("config.json");
        let games_path = dir.join("games.json");

        let global =
            crate::controllers::ControllerProfile::from_preset("global", "nintendo").unwrap();
        let cfg = AppConfig {
            default_controller_profile: Some(global.clone()),
            ..Default::default()
        };
        cfg.save_to(&cfg_path).unwrap();
        let loaded_cfg = AppConfig::load_from(&cfg_path);
        assert_eq!(loaded_cfg.default_controller_profile, Some(global.clone()));

        // Game without explicit override inherits global default.
        let inherited = GameOptions::default()
            .with_default_controller(loaded_cfg.default_controller_profile.as_ref());
        let env = inherited.env_pairs();
        assert!(env.iter().any(|(k, _)| k == "SDL_GAMECONTROLLERCONFIG"));
        assert!(env
            .iter()
            .any(|(k, v)| k == "OMNIPLAY_CONTROLLER_PROFILE" && v.contains("Nintendo")));

        // Game with explicit identity override disables the global default.
        let mut store = GameOptionsStore::load_from(games_path);
        let explicit_default = GameOptions {
            controller_profile: Some(crate::controllers::ControllerProfile::identity("steam:42")),
            ..Default::default()
        };
        store.set("steam:42", explicit_default.clone()).unwrap();
        let reloaded = GameOptionsStore::load_from(store.path.clone()).get("steam:42");
        assert_eq!(reloaded, explicit_default);
        let resolved =
            reloaded.with_default_controller(loaded_cfg.default_controller_profile.as_ref());
        assert!(!resolved
            .env_pairs()
            .iter()
            .any(|(k, _)| k == "SDL_GAMECONTROLLERCONFIG"));

        // Explicit user SDL_GAMECONTROLLERCONFIG in `env` is never overwritten.
        let custom_env = GameOptions {
            env: "SDL_GAMECONTROLLERCONFIG=custom-line".into(),
            controller_profile: Some(global),
            ..Default::default()
        };
        let pairs = custom_env.env_pairs();
        let sdl_vals: Vec<&str> = pairs
            .iter()
            .filter(|(k, _)| k == "SDL_GAMECONTROLLERCONFIG")
            .map(|(_, v)| v.as_str())
            .collect();
        assert_eq!(sdl_vals, vec!["custom-line"]);

        std::fs::remove_dir_all(dir).ok();
    }
}
