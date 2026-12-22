//! Persisted OmniPlay settings that the Rust side must know about:
//! API keys, install folder, default Proton, extra scan folders and
//! per-game launch options. UI-only preferences (theme, tile size)
//! stay in the webview's localStorage; anything that changes how a
//! game is scanned, installed or started lives here so the backend
//! really applies it.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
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
        std::fs::write(path, serde_json::to_string_pretty(self).unwrap())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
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

    pub fn steam_id(&self) -> Option<String> {
        non_empty(self.steam_id.clone())
            .or_else(|| std::env::var("OMNIPLAY_STEAM_ID").ok())
            .or_else(
                || crate::steam::detect_steam_id(&crate::steam::SteamConnector::detect_roots()),
            )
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
}

impl GameOptions {
    pub fn env_pairs(&self) -> Vec<(String, String)> {
        self.env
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
            .collect()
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
        if self.gamescope {
            out.push("gamescope".to_string());
            if let Some((w, h)) = self.gamescope_resolution.trim().split_once('x') {
                if w.parse::<u32>().is_ok() && h.parse::<u32>().is_ok() {
                    out.extend(["-W".into(), w.into(), "-H".into(), h.into()]);
                }
            }
            out.extend(["-F".into(), "fsr".into(), "-f".into(), "--".into()]);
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
}
