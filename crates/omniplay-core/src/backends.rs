//! Full store connectors backed by existing free engines, run as
//! separate processes: Legendary (Epic), gogdl (GOG), Nile (Amazon).
//! Same engines Heroic uses; OmniPlay calls them as external programs
//! and never copies their code (see README, "Licensing").
//!
//! What lives here:
//! - engine detection and per-engine config folders (kept inside
//!   OmniPlay's own data folder so state is predictable);
//! - account state and the in-app sign-in flow: which page to open,
//!   how to read the authorization code from the redirect, and the
//!   engine command that finishes the login;
//! - library listing with artwork (Legendary/Nile JSON, GOG API);
//! - install / uninstall / launch command construction, including
//!   Proton/umu wrappers on Linux;
//! - progress parsing for the in-app download manager.

use crate::connector::{Connector, ConnectorError, ConnectorResult};
use crate::model::{Game, LaunchKind, Store};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

/// GOG Galaxy's public OAuth client (the one every third-party
/// launcher and gogdl itself use).
pub const GOG_CLIENT_ID: &str = "46899977096215655";
pub const GOG_LOGIN_URL: &str = "https://auth.gog.com/auth?client_id=46899977096215655&redirect_uri=https%3A%2F%2Fembed.gog.com%2Fon_login_success%3Forigin%3Dclient&response_type=code&layout=galaxy";
/// Epic login that ends on a JSON page carrying an authorization code
/// for the launcher client Legendary uses.
pub const EPIC_LOGIN_URL: &str = "https://www.epicgames.com/id/login?redirectUrl=https%3A%2F%2Fwww.epicgames.com%2Fid%2Fapi%2Fredirect%3FclientId%3D34a02cf8f4414e29b15921876da36f9a%26responseType%3Dcode";
/// Sentinel origin the login window navigates to once it has read a
/// code out of a page; the shell intercepts and never loads it.
pub const CODE_SENTINEL: &str = "https://omniplay.invalid/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendCommand {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

impl BackendCommand {
    pub fn display(&self) -> String {
        std::iter::once(self.program.clone())
            .chain(self.args.iter().map(|a| {
                if a.contains(' ') {
                    format!("\"{a}\"")
                } else {
                    a.clone()
                }
            }))
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn command(&self) -> Command {
        let mut cmd = self.command_visible();
        hide_console(&mut cmd);
        cmd
    }

    /// Build a `Command` without `CREATE_NO_WINDOW` (used when spawning
    /// actual games so Windows GUI / DirectX windows are never suppressed).
    pub fn command_visible(&self) -> Command {
        let mut cmd = Command::new(&self.program);
        cmd.args(&self.args);
        for (k, v) in &self.env {
            cmd.env(k, v);
        }
        cmd
    }

    /// Run to completion; stdout on success, the engine's last error
    /// line otherwise.
    pub fn run(&self) -> ConnectorResult<String> {
        let out = self.command().output().map_err(ConnectorError::Io)?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).to_string())
        } else {
            let stderr = String::from_utf8_lossy(&out.stderr);
            Err(ConnectorError::Parse(last_error_line(&stderr)))
        }
    }

    /// Run and return (success, stdout, stderr) without judging.
    pub fn run_raw(&self) -> ConnectorResult<(bool, String, String)> {
        let out = self.command().output().map_err(ConnectorError::Io)?;
        Ok((
            out.status.success(),
            String::from_utf8_lossy(&out.stdout).to_string(),
            String::from_utf8_lossy(&out.stderr).to_string(),
        ))
    }
}

/// Never flash a console window on Windows when running engines.
#[cfg(windows)]
pub fn hide_console(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    cmd.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
pub fn hide_console(_cmd: &mut Command) {}

/// The most useful line of an engine's stderr: the last ERROR/
/// CRITICAL line if any, else the last non-empty line.
pub fn last_error_line(stderr: &str) -> String {
    let lines: Vec<&str> = stderr
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let picked = lines
        .iter()
        .rev()
        .find(|l| l.contains("ERROR") || l.contains("CRITICAL") || l.contains("Error"))
        .or(lines.last())
        .copied()
        .unwrap_or("unknown error");
    // Strip "[cli] ERROR: " style prefixes.
    match picked.find("ERROR:") {
        Some(i) => picked[i + 6..].trim().to_string(),
        None => picked.to_string(),
    }
}

/// Account state for one engine-backed store.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Account {
    pub signed_in: bool,
    pub username: Option<String>,
}

/// Login data Nile hands out before the web sign-in; must be kept
/// until the redirect arrives, then passed to `nile register`.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct NileLogin {
    pub url: String,
    pub code_verifier: String,
    pub serial: String,
    pub client_id: String,
}

/// Linux compatibility layer chosen for a Windows game started
/// through an engine. Built by the shell from detected Proton builds.
#[derive(Debug, Clone, PartialEq)]
pub enum Compat {
    /// Native game or non-Linux host: no wrapper.
    None,
    /// umu-launcher with an optional explicit Proton directory.
    Umu {
        umu: PathBuf,
        proton_dir: Option<PathBuf>,
        prefix: PathBuf,
        store: &'static str,
    },
    /// A Proton build run directly.
    Proton {
        proton: PathBuf,
        steam_root: Option<PathBuf>,
        prefix: PathBuf,
    },
    /// Plain Wine.
    Wine { prefix: PathBuf },
}

impl Compat {
    /// Wrapper command (as a shell-quoted string, which the engines
    /// split with shlex) plus environment for this layer.
    pub fn wrapper_and_env(&self, game_id: &str) -> (Vec<String>, Vec<(String, String)>) {
        match self {
            Compat::None | Compat::Wine { .. } => (vec![], vec![]),
            Compat::Umu {
                umu,
                proton_dir,
                prefix,
                store,
            } => {
                let mut env = vec![
                    ("WINEPREFIX".to_string(), prefix.display().to_string()),
                    ("GAMEID".to_string(), "umu-0".to_string()),
                    ("STORE".to_string(), store.to_string()),
                ];
                env.push((
                    "PROTONPATH".to_string(),
                    proton_dir
                        .as_ref()
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "GE-Proton".to_string()),
                ));
                let _ = game_id;
                (vec![umu.display().to_string()], env)
            }
            Compat::Proton {
                proton,
                steam_root,
                prefix,
            } => {
                let env = vec![
                    (
                        "STEAM_COMPAT_DATA_PATH".to_string(),
                        prefix.display().to_string(),
                    ),
                    (
                        "STEAM_COMPAT_CLIENT_INSTALL_PATH".to_string(),
                        steam_root
                            .as_ref()
                            .map(|p| p.display().to_string())
                            .unwrap_or_default(),
                    ),
                    ("STEAM_COMPAT_APP_ID".to_string(), "0".to_string()),
                    ("SteamAppId".to_string(), "0".to_string()),
                ];
                (
                    vec![
                        proton.display().to_string(),
                        "waitforexitandrun".to_string(),
                    ],
                    env,
                )
            }
        }
    }
}

/// Quote words for a shlex-style split (what the engines do with
/// `--wrapper`).
pub fn shell_join(words: &[String]) -> String {
    words
        .iter()
        .map(|w| {
            if !w.is_empty()
                && w.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_./=:,+@%".contains(c))
            {
                w.clone()
            } else {
                format!("'{}'", w.replace('\'', "'\"'\"'"))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Clone)]
pub struct BackendConnector {
    pub store: Store,
    pub tool: &'static str,
    pub upstream: &'static str,
    pub config_dir: PathBuf,
}

impl BackendConnector {
    pub fn epic() -> Self {
        Self::new(
            Store::Epic,
            "legendary",
            "https://github.com/derrod/legendary",
        )
    }
    pub fn gog() -> Self {
        Self::new(
            Store::Gog,
            "gogdl",
            "https://github.com/Heroic-Games-Launcher/heroic-gogdl",
        )
    }
    pub fn amazon() -> Self {
        Self::new(Store::Amazon, "nile", "https://github.com/imLinguin/nile")
    }
    pub fn for_store(store: Store) -> Option<Self> {
        match store {
            Store::Epic => Some(Self::epic()),
            Store::Gog => Some(Self::gog()),
            Store::Amazon => Some(Self::amazon()),
            _ => None,
        }
    }
    pub fn for_id(id: &str) -> Option<Self> {
        Store::from_id(id).and_then(Self::for_store)
    }
    fn new(store: Store, tool: &'static str, upstream: &'static str) -> Self {
        BackendConnector {
            store,
            tool,
            upstream,
            config_dir: crate::config_dir(),
        }
    }

    pub fn tool_path(&self) -> Option<PathBuf> {
        // OmniPlay-managed engine first (downloaded by the Stores
        // screen into the data folder), then a system install.
        let managed = crate::backend_install::managed_path(self.tool);
        if managed.exists() {
            return Some(managed);
        }
        find_on_path(self.tool)
    }

    // ---- engine state folders -------------------------------------

    /// Legendary's config folder. OmniPlay keeps its own copy so it
    /// never fights another launcher, but keeps using the default one
    /// when the user signed in there before (OmniPlay ≤ 0.2).
    pub fn legendary_dir(&self) -> PathBuf {
        let ours = self.config_dir.join("legendary");
        if !ours.join("user.json").exists() {
            if let Some(home) = crate::steam::home_dir() {
                let default = std::env::var_os("XDG_CONFIG_HOME")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| home.join(".config"))
                    .join("legendary");
                if default.join("user.json").exists() {
                    return default;
                }
            }
        }
        ours
    }

    /// Nile's data folder (`$NILE_CONFIG_PATH/nile`).
    pub fn nile_dir(&self) -> PathBuf {
        self.config_dir.join("nile")
    }

    pub fn gog_dir(&self) -> PathBuf {
        self.config_dir.join("gog")
    }

    fn gog_auth_path(&self) -> PathBuf {
        self.gog_dir().join("auth.json")
    }

    fn engine_env(&self) -> Vec<(String, String)> {
        match self.store {
            Store::Epic => vec![(
                "LEGENDARY_CONFIG_PATH".to_string(),
                self.legendary_dir().display().to_string(),
            )],
            Store::Amazon => vec![(
                "NILE_CONFIG_PATH".to_string(),
                self.config_dir.display().to_string(),
            )],
            _ => vec![],
        }
    }

    pub fn cmd(&self, args: &[&str]) -> BackendCommand {
        let mut all: Vec<String> = Vec::new();
        if self.store == Store::Gog {
            all.push("--auth-config-path".into());
            all.push(self.gog_auth_path().display().to_string());
        }
        all.extend(args.iter().map(|s| s.to_string()));
        BackendCommand {
            program: self
                .tool_path()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| self.tool.to_string()),
            args: all,
            env: self.engine_env(),
        }
    }

    fn require_tool(&self) -> ConnectorResult<PathBuf> {
        self.tool_path().ok_or_else(|| {
            ConnectorError::NotFound(format!(
                "the {} engine is not installed yet — press Connect in Stores",
                self.store.label()
            ))
        })
    }

    // ---- account ---------------------------------------------------

    pub fn account(&self) -> Account {
        match self.store {
            Store::Epic => read_json(&self.legendary_dir().join("user.json"))
                .map(|v| Account {
                    signed_in: v.get("access_token").is_some() || v.get("refresh_token").is_some(),
                    username: v
                        .get("displayName")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                })
                .unwrap_or_default(),
            Store::Amazon => read_json(&self.nile_dir().join("current_user.json"))
                .filter(|v| v.as_object().is_some_and(|o| !o.is_empty()))
                .map(|v| Account {
                    signed_in: true,
                    username: v.get("name").and_then(Value::as_str).map(str::to_string),
                })
                .unwrap_or_default(),
            Store::Gog => {
                let signed_in = read_json(&self.gog_auth_path())
                    .and_then(|v| v.get(GOG_CLIENT_ID).cloned())
                    .is_some_and(|c| c.get("refresh_token").is_some());
                Account {
                    signed_in,
                    username: read_json(&self.gog_dir().join("user.json")).and_then(|v| {
                        v.get("username")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    }),
                }
            }
            _ => Account::default(),
        }
    }

    /// Page the sign-in window opens. Amazon's URL is per-login and
    /// comes from `nile_begin_login`.
    pub fn login_url(&self) -> Option<&'static str> {
        match self.store {
            Store::Epic => Some(EPIC_LOGIN_URL),
            Store::Gog => Some(GOG_LOGIN_URL),
            _ => None,
        }
    }

    /// Ask Nile for a fresh PKCE login (URL + verifier + device).
    pub fn nile_begin_login(&self) -> ConnectorResult<NileLogin> {
        self.require_tool()?;
        let (_, stdout, stderr) = self
            .cmd(&["auth", "--login", "--non-interactive"])
            .run_raw()?;
        if stdout.trim().is_empty() && stderr.contains("already logged in") {
            // Stale session without user data: reset and retry once.
            let _ = self.cmd(&["auth", "--logout"]).run_raw();
            let _ = std::fs::remove_file(self.nile_dir().join("current_user.json"));
            let (_, stdout, stderr) = self
                .cmd(&["auth", "--login", "--non-interactive"])
                .run_raw()?;
            return parse_nile_login(&stdout).ok_or_else(|| {
                ConnectorError::Parse(format!(
                    "Nile gave no login data: {}",
                    last_error_line(&stderr)
                ))
            });
        }
        parse_nile_login(&stdout).ok_or_else(|| {
            ConnectorError::Parse(format!(
                "Nile gave no login data: {}",
                last_error_line(&stderr)
            ))
        })
    }

    /// Finish a sign-in with the code read from the login window.
    pub fn finish_login(&self, code: &str, nile: Option<&NileLogin>) -> ConnectorResult<Account> {
        self.require_tool()?;
        match self.store {
            Store::Epic => {
                std::fs::create_dir_all(self.config_dir.join("legendary")).ok();
                self.cmd(&["auth", "--code", code]).run()?;
            }
            Store::Gog => {
                std::fs::create_dir_all(self.gog_dir())?;
                let out = self.cmd(&["auth", "--code", code]).run()?;
                if out.contains("\"error\"") {
                    return Err(ConnectorError::Parse(
                        "GOG refused the sign-in code; try again".into(),
                    ));
                }
                if let Ok(token) = self.gog_access_token() {
                    if let Ok(user) =
                        http_get_json("https://embed.gog.com/userData.json", Some(&token))
                    {
                        let name = user.get("username").cloned().unwrap_or(Value::Null);
                        let _ = std::fs::write(
                            self.gog_dir().join("user.json"),
                            serde_json::json!({ "username": name }).to_string(),
                        );
                    }
                }
            }
            Store::Amazon => {
                let nile = nile.ok_or_else(|| {
                    ConnectorError::Parse("Amazon sign-in expired; press Connect again".into())
                })?;
                let (_, _, stderr) = self
                    .cmd(&[
                        "register",
                        "--code",
                        code,
                        "--code-verifier",
                        &nile.code_verifier,
                        "--serial",
                        &nile.serial,
                        "--client-id",
                        &nile.client_id,
                    ])
                    .run_raw()?;
                if !self.account().signed_in {
                    return Err(ConnectorError::Parse(format!(
                        "Amazon sign-in failed: {}",
                        last_error_line(&stderr)
                    )));
                }
                let _ = self.cmd(&["library", "sync"]).run_raw();
            }
            _ => {}
        }
        let account = self.account();
        if account.signed_in {
            Ok(account)
        } else {
            Err(ConnectorError::Parse(format!(
                "{} did not confirm the sign-in",
                self.store.label()
            )))
        }
    }

    pub fn logout(&self) -> ConnectorResult<()> {
        match self.store {
            Store::Epic => {
                if self.tool_path().is_some() {
                    let _ = self.cmd(&["auth", "--delete"]).run_raw();
                }
                let _ = std::fs::remove_file(self.legendary_dir().join("user.json"));
            }
            Store::Amazon => {
                if self.tool_path().is_some() {
                    let _ = self.cmd(&["auth", "--logout"]).run_raw();
                }
                let _ = std::fs::remove_file(self.nile_dir().join("current_user.json"));
            }
            Store::Gog => {
                let _ = std::fs::remove_file(self.gog_auth_path());
                let _ = std::fs::remove_file(self.gog_dir().join("user.json"));
                let _ = std::fs::remove_file(self.gog_dir().join("library.json"));
            }
            _ => {}
        }
        Ok(())
    }

    /// Fresh GOG access token: gogdl refreshes it when expired and
    /// prints the credentials.
    pub fn gog_access_token(&self) -> ConnectorResult<String> {
        let out = self.cmd(&["auth"]).run()?;
        let value: Value = serde_json::from_str(out.trim())
            .map_err(|e| ConnectorError::Parse(format!("gogdl auth output: {e}")))?;
        value
            .get("access_token")
            .and_then(Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| ConnectorError::NotFound("GOG is not signed in".into()))
    }

    // ---- install / uninstall / launch -------------------------------

    /// Folder this store installs into, under the user's install root.
    pub fn install_base(&self, root: &Path) -> PathBuf {
        root.join(match self.store {
            Store::Epic => "Epic",
            Store::Gog => "GOG",
            Store::Amazon => "Amazon",
            _ => "Other",
        })
    }

    pub fn install_command(&self, store_id: &str, root: &Path) -> BackendCommand {
        let base = self.install_base(root).display().to_string();
        match self.store {
            Store::Epic => self.cmd(&[
                "-y",
                "install",
                store_id,
                "--base-path",
                &base,
                "--skip-sdl",
            ]),
            Store::Amazon => self.cmd(&["install", store_id, "--base-path", &base]),
            Store::Gog => self.cmd(&[
                "download",
                store_id,
                "--platform",
                gog_platform(),
                "--path",
                &base,
                "--skip-dlcs",
            ]),
            _ => self.cmd(&[]),
        }
    }

    /// Uninstall. GOG has no engine-side uninstall: the caller deletes
    /// the game folder (returned by `None` here).
    pub fn uninstall_command(&self, store_id: &str) -> Option<BackendCommand> {
        match self.store {
            Store::Epic => Some(self.cmd(&["-y", "uninstall", store_id])),
            Store::Amazon => Some(self.cmd(&["uninstall", store_id])),
            _ => None,
        }
    }

    /// Launch command for an installed engine game.
    pub fn launch_command(
        &self,
        game: &Game,
        compat: &Compat,
        options: &crate::config::GameOptions,
    ) -> Option<BackendCommand> {
        let store_id = game.store_id.as_deref()?;
        let is_native_gog = self.store == Store::Gog
            && game
                .install_dir
                .as_deref()
                .is_some_and(|d| game_platform_for_gog(d) == "linux");
        let effective_compat = if is_native_gog { &Compat::None } else { compat };
        let mut wrapper = options.wrappers();
        let (compat_wrapper, compat_env) = effective_compat.wrapper_and_env(&game.id);
        wrapper.extend(compat_wrapper);
        let mut args: Vec<String> = Vec::new();
        match self.store {
            Store::Epic => {
                args.extend([
                    "launch".into(),
                    store_id.into(),
                    "--skip-version-check".into(),
                ]);
                if options.offline {
                    args.push("--offline".into());
                }
            }
            Store::Amazon => args.extend(["launch".into(), store_id.into()]),
            Store::Gog => {
                let dir = game.install_dir.as_ref()?;
                args.extend([
                    "launch".into(),
                    dir.display().to_string(),
                    store_id.into(),
                    "--platform".into(),
                    game_platform_for_gog(dir).into(),
                ]);
            }
            _ => return None,
        }
        if let Compat::Wine { prefix } = effective_compat {
            args.extend([
                "--wine".into(),
                "wine".into(),
                "--wine-prefix".into(),
                prefix.display().to_string(),
            ]);
        } else if matches!(effective_compat, Compat::Umu { .. } | Compat::Proton { .. }) {
            args.push("--no-wine".into());
        }
        if !wrapper.is_empty() {
            args.push("--wrapper".into());
            args.push(shell_join(&wrapper));
        }
        args.extend(options.arg_list());
        let mut cmd = self.cmd(&[]);
        cmd.args.extend(args);
        cmd.env.extend(compat_env);
        cmd.env.extend(options.env_pairs());
        Some(cmd)
    }

    /// Ask Legendary for exact launch parameters (`legendary launch --json`)
    /// so OmniPlay can spawn the game executable directly (with the real
    /// working directory, Epic auth tokens, and proper process tracking)
    /// instead of going through Legendary's fire-and-forget `Popen(..., shell=True)`.
    pub fn legendary_launch_plan(
        &self,
        store_id: &str,
        offline: bool,
    ) -> ConnectorResult<DirectLaunchPlan> {
        self.require_tool()?;
        let mut args = vec!["launch", store_id, "--skip-version-check", "--json"];
        if cfg!(not(target_os = "windows")) {
            args.push("--no-wine");
        }
        if offline {
            args.push("--offline");
        }
        let (ok, stdout, stderr) = self.cmd(&args).run_raw()?;
        if !ok {
            let err = last_error_line(&stderr);
            let msg = if err == "unknown error" {
                last_error_line(&stdout)
            } else {
                err
            };
            return Err(ConnectorError::Parse(msg));
        }
        parse_legendary_launch_json(&stdout).ok_or_else(|| {
            ConnectorError::Parse(format!(
                "Legendary returned no launch parameters ({})",
                last_error_line(&stderr)
            ))
        })
    }

    // ---- library ---------------------------------------------------

    /// Owned + installed games for this store. `refresh` asks the
    /// engine/API for fresh data instead of its cache.
    pub fn library(&self, refresh: bool, install_root: &Path) -> ConnectorResult<Vec<Game>> {
        match self.store {
            Store::Epic => self.epic_library(refresh),
            Store::Amazon => self.amazon_library(refresh),
            Store::Gog => self.gog_library(refresh, install_root),
            _ => Ok(vec![]),
        }
    }

    fn epic_library(&self, refresh: bool) -> ConnectorResult<Vec<Game>> {
        self.require_tool()?;
        if !self.account().signed_in {
            return Err(ConnectorError::NotFound("Epic Games: not signed in".into()));
        }
        let mut args = vec!["list", "--json"];
        if refresh {
            args.push("--force-refresh");
        }
        let owned = self
            .cmd(&args)
            .run()
            .map_err(|e| ConnectorError::Parse(format!("Epic library unavailable: {e}")))?;
        let installed = self
            .cmd(&["list-installed", "--json"])
            .run()
            .unwrap_or_default();
        Ok(parse_legendary_json(&owned, &installed))
    }

    fn amazon_library(&self, refresh: bool) -> ConnectorResult<Vec<Game>> {
        self.require_tool()?;
        if !self.account().signed_in {
            return Err(ConnectorError::NotFound("Amazon: not signed in".into()));
        }
        let library_path = self.nile_dir().join("library.json");
        let stale = std::fs::metadata(&library_path)
            .and_then(|m| m.modified())
            .map(|t| t.elapsed().map(|e| e.as_secs() > 6 * 3600).unwrap_or(true))
            .unwrap_or(true);
        if refresh || stale {
            let (ok, _, stderr) = self.cmd(&["library", "sync"]).run_raw()?;
            if !ok && !library_path.exists() {
                return Err(ConnectorError::Parse(format!(
                    "Amazon library sync failed: {}",
                    last_error_line(&stderr)
                )));
            }
        }
        let library = std::fs::read_to_string(&library_path).unwrap_or_else(|_| "[]".into());
        let installed = std::fs::read_to_string(self.nile_dir().join("installed.json"))
            .unwrap_or_else(|_| "[]".into());
        Ok(parse_nile_json(&library, &installed))
    }

    fn gog_library(&self, refresh: bool, install_root: &Path) -> ConnectorResult<Vec<Game>> {
        let mut roots = vec![self.install_base(install_root)];
        if let Some(home) = crate::steam::home_dir() {
            roots.push(home.join("Games/Heroic"));
            roots.push(home.join("GOG Games"));
        }
        roots.push(PathBuf::from(r"C:\Program Files (x86)\GOG Galaxy\Games"));
        roots.push(PathBuf::from(r"C:\GOG Games"));
        let installed = scan_gog_installed(&roots);

        let signed_in = self.account().signed_in;
        let mut owned = Vec::new();
        if signed_in && self.tool_path().is_some() {
            let cache = self.gog_dir().join("library.json");
            let fresh_cache = std::fs::metadata(&cache)
                .and_then(|m| m.modified())
                .map(|t| t.elapsed().map(|e| e.as_secs() < 6 * 3600).unwrap_or(false))
                .unwrap_or(false);
            let pages: Vec<Value> = if fresh_cache && !refresh {
                read_json(&cache)
                    .and_then(|v| v.as_array().cloned())
                    .unwrap_or_default()
            } else {
                match self.fetch_gog_pages() {
                    Ok(pages) => {
                        let _ = std::fs::write(&cache, Value::Array(pages.clone()).to_string());
                        pages
                    }
                    Err(e) => {
                        let cached = read_json(&cache).and_then(|v| v.as_array().cloned());
                        match cached {
                            Some(pages) => pages,
                            None if installed.is_empty() => return Err(e),
                            None => vec![],
                        }
                    }
                }
            };
            for page in &pages {
                owned.extend(parse_gog_products(&page.to_string()));
            }
        } else if installed.is_empty() {
            return Err(ConnectorError::NotFound("GOG: not signed in".into()));
        }
        // Merge: installed info wins for path/exe, owned for art.
        for game in installed {
            if let Some(existing) = owned.iter_mut().find(|g| g.id == game.id) {
                existing.installed = true;
                existing.install_dir = game.install_dir;
                existing.executable = game.executable;
                existing.launch = game.launch;
            } else {
                owned.push(game);
            }
        }
        Ok(owned)
    }

    fn fetch_gog_pages(&self) -> ConnectorResult<Vec<Value>> {
        let token = self.gog_access_token()?;
        let mut pages = Vec::new();
        let mut page = 1;
        loop {
            let url = format!(
                "https://embed.gog.com/account/getFilteredProducts?mediaType=1&sortBy=title&page={page}"
            );
            let value = http_get_json(&url, Some(&token))?;
            let total = value.get("totalPages").and_then(Value::as_u64).unwrap_or(1);
            pages.push(value);
            if page as u64 >= total || page >= 50 {
                break;
            }
            page += 1;
        }
        Ok(pages)
    }
}

fn gog_platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "osx"
    } else {
        "windows"
    }
}

/// Native Linux GOG installs (gogdl `--platform linux`) carry a
/// `gameinfo` file; everything else is the Windows/macOS build.
fn game_platform_for_gog(dir: &Path) -> &'static str {
    if dir.join("gameinfo").exists() || dir.join("start.sh").exists() {
        "linux"
    } else {
        gog_platform()
    }
}

pub fn find_on_path(tool: &str) -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&paths) {
        for name in [tool.to_string(), format!("{tool}.exe")] {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

pub fn http_get_json(url: &str, bearer: Option<&str>) -> ConnectorResult<Value> {
    let mut req = ureq::get(url).header("User-Agent", "OmniPlay");
    if let Some(token) = bearer {
        req = req.header("Authorization", &format!("Bearer {token}"));
    }
    let mut response = req
        .call()
        .map_err(|e| ConnectorError::Parse(format!("request to {url} failed: {e}")))?;
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| ConnectorError::Parse(format!("read failed: {e}")))?;
    serde_json::from_str(&text).map_err(|e| ConnectorError::Parse(format!("bad JSON: {e}")))
}

// ---- sign-in redirect parsing ---------------------------------------

/// Read the authorization code out of a URL the sign-in window is
/// about to load. Pure, so every store's redirect shape is tested.
pub fn extract_login_code(store: Store, url: &str) -> Option<String> {
    let (base, query) = url.split_once('?')?;
    let param = |name: &str| -> Option<String> {
        query
            .split('&')
            .filter_map(|kv| kv.split_once('='))
            .find(|(k, _)| *k == name)
            .map(|(_, v)| percent_decode(v))
            .filter(|v| !v.is_empty())
    };
    if base.starts_with(CODE_SENTINEL.trim_end_matches('/')) {
        return param("code");
    }
    match store {
        Store::Gog if base.starts_with("https://embed.gog.com/on_login_success") => param("code"),
        Store::Epic => {
            let host_is_local =
                base.starts_with("http://localhost") || base.starts_with("https://localhost");
            if host_is_local {
                param("code")
            } else {
                None
            }
        }
        Store::Amazon => param("openid.oa2.authorization_code"),
        _ => None,
    }
}

/// Init script for the Epic login window: when the flow lands on the
/// JSON redirect page, hand the code to OmniPlay through a sentinel
/// navigation (no IPC is exposed to remote pages).
pub const EPIC_LOGIN_SCRIPT: &str = r#"
(function () {
  function grab(text) {
    try {
      var data = JSON.parse(text);
      var code = data.authorizationCode || (data.redirectUrl && new URL(data.redirectUrl).searchParams.get('code'));
      if (code) { window.location.replace('https://omniplay.invalid/epic?code=' + encodeURIComponent(code)); return true; }
    } catch (e) {}
    return false;
  }
  function check() {
    if (location.hostname.indexOf('epicgames.com') === -1) return;
    if (location.pathname.indexOf('/id/api/redirect') !== -1) {
      if (!grab(document.body ? document.body.innerText : '')) {
        var xhr = new XMLHttpRequest();
        xhr.onload = function () { grab(xhr.responseText); };
        xhr.open('GET', '/id/api/redirect?clientId=34a02cf8f4414e29b15921876da36f9a&responseType=code');
        xhr.send();
      }
    }
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', check); else check();
})();
"#;

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(b) => {
                        out.push(b);
                        i += 3;
                    }
                    Err(_) => {
                        out.push(b'%');
                        i += 1;
                    }
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).to_string()
}

pub fn parse_nile_login(stdout: &str) -> Option<NileLogin> {
    stdout
        .lines()
        .rev()
        .find_map(|l| serde_json::from_str::<NileLogin>(l.trim()).ok())
}

// ---- library parsers ------------------------------------------------

fn epic_image(meta: &Value, kinds: &[&str]) -> Option<String> {
    let images = meta.get("keyImages")?.as_array()?;
    for kind in kinds {
        if let Some(url) = images
            .iter()
            .find(|i| i.get("type").and_then(Value::as_str) == Some(kind))
            .and_then(|i| i.get("url").and_then(Value::as_str))
        {
            return Some(url.to_string());
        }
    }
    None
}

/// Parse `legendary list --json` + `legendary list-installed --json`.
pub fn parse_legendary_json(owned: &str, installed: &str) -> Vec<Game> {
    fn push_game(games: &mut Vec<Game>, app: &str, title: &str, meta: Option<&Value>) -> usize {
        if let Some(i) = games
            .iter()
            .position(|g: &Game| g.store_id.as_deref() == Some(app))
        {
            return i;
        }
        let mut game = Game::new(Store::Epic, app, title);
        game.launch = LaunchKind::Command {
            program: "legendary".into(),
            args: vec!["launch".into(), app.into()],
        };
        if let Some(meta) = meta {
            game.cover = epic_image(meta, &["DieselGameBoxTall", "OfferImageTall", "Thumbnail"]);
            game.banner = epic_image(
                meta,
                &["DieselGameBox", "OfferImageWide", "DieselStoreFrontWide"],
            );
            game.hero = epic_image(
                meta,
                &["DieselStoreFrontWide", "DieselGameBox", "OfferImageWide"],
            );
            game.description = meta
                .get("description")
                .and_then(Value::as_str)
                .map(str::to_string);
            game.developer = meta
                .get("developer")
                .and_then(Value::as_str)
                .map(str::to_string);
            if let Some(third) = meta
                .pointer("/customAttributes/ThirdPartyManagedApp/value")
                .and_then(Value::as_str)
            {
                game.note = Some(format!(
                    "Epic hands this game to {third}: install and launch go through that app."
                ));
            }
        }
        games.push(game);
        games.len() - 1
    }

    let owned: Vec<Value> = serde_json::from_str(owned).unwrap_or_default();
    let installed: Vec<Value> = serde_json::from_str(installed).unwrap_or_default();
    let mut games = Vec::new();
    for entry in &owned {
        let Some(app) = entry.get("app_name").and_then(Value::as_str) else {
            continue;
        };
        let title = entry
            .get("app_title")
            .and_then(Value::as_str)
            .unwrap_or(app);
        push_game(&mut games, app, title, entry.get("metadata"));
    }
    for entry in &installed {
        let Some(app) = entry.get("app_name").and_then(Value::as_str) else {
            continue;
        };
        let title = entry.get("title").and_then(Value::as_str).unwrap_or(app);
        let i = push_game(&mut games, app, title, None);
        let game = &mut games[i];
        game.installed = true;
        game.install_dir = entry
            .get("install_path")
            .and_then(Value::as_str)
            .map(PathBuf::from);
        game.install_size = entry.get("install_size").and_then(Value::as_u64);
    }
    games
}

/// Parse Nile's `library.json` + `installed.json`.
pub fn parse_nile_json(library: &str, installed: &str) -> Vec<Game> {
    let library: Vec<Value> = serde_json::from_str(library).unwrap_or_default();
    let installed: Vec<Value> = serde_json::from_str(installed).unwrap_or_default();
    let mut games: Vec<Game> = Vec::new();
    for entry in &library {
        let Some(product) = entry.get("product") else {
            continue;
        };
        let Some(id) = product.get("id").and_then(Value::as_str) else {
            continue;
        };
        if games.iter().any(|g| g.store_id.as_deref() == Some(id)) {
            continue;
        }
        let title = product.get("title").and_then(Value::as_str).unwrap_or(id);
        let mut game = Game::new(Store::Amazon, id, title);
        game.launch = LaunchKind::Command {
            program: "nile".into(),
            args: vec!["launch".into(), id.into()],
        };
        let details = product.pointer("/productDetail/details");
        let s = |p: &str| -> Option<String> {
            details
                .and_then(|d| d.get(p))
                .and_then(Value::as_str)
                .filter(|v| !v.is_empty())
                .map(str::to_string)
        };
        game.banner = s("backgroundUrl2").or_else(|| s("backgroundUrl1"));
        game.hero = s("backgroundUrl1").or_else(|| s("backgroundUrl2"));
        game.cover = product
            .pointer("/productDetail/iconUrl")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| s("logoUrl"));
        game.description = s("shortDescription").or_else(|| s("description"));
        game.developer = s("developer");
        if let Some(i) = installed
            .iter()
            .find(|i| i.get("id").and_then(Value::as_str) == Some(id))
        {
            game.installed = true;
            game.install_dir = i.get("path").and_then(Value::as_str).map(PathBuf::from);
        }
        games.push(game);
    }
    games
}

/// Parse one page of GOG's `getFilteredProducts`.
pub fn parse_gog_products(text: &str) -> Vec<Game> {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return vec![];
    };
    let mut games = Vec::new();
    for product in value
        .get("products")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        if product.get("isGame").and_then(Value::as_bool) == Some(false) {
            continue;
        }
        let id = match product.get("id") {
            Some(Value::Number(n)) => n.to_string(),
            Some(Value::String(s)) => s.clone(),
            _ => continue,
        };
        let Some(title) = product.get("title").and_then(Value::as_str) else {
            continue;
        };
        let mut game = Game::new(Store::Gog, &id, title);
        if let Some(image) = product.get("image").and_then(Value::as_str) {
            let base = if image.starts_with("//") {
                format!("https:{image}")
            } else {
                image.to_string()
            };
            game.banner = Some(format!("{base}_392.jpg"));
            game.hero = Some(format!("{base}.jpg"));
        }
        games.push(game);
    }
    games
}

/// Parse one `goggame-<id>.info` marker from an installed GOG game.
pub fn parse_gog_info(text: &str, install_dir: &Path) -> Option<Game> {
    let value: Value = serde_json::from_str(text).ok()?;
    let id = value.get("gameId")?.as_str()?.to_string();
    // DLC markers point at their parent game; skip them.
    if value
        .get("rootGameId")
        .and_then(Value::as_str)
        .is_some_and(|root| root != id)
    {
        return None;
    }
    let title = value
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("GOG game")
        .to_string();
    let mut game = Game::new(Store::Gog, &id, &title);
    game.installed = true;
    game.install_dir = Some(install_dir.to_path_buf());
    if let Some(exe) = value
        .get("playTasks")
        .and_then(|t| t.as_array())
        .and_then(|tasks| {
            tasks.iter().find_map(|t| {
                let primary = t
                    .get("isPrimary")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if primary {
                    t.get("path").and_then(|p| p.as_str())
                } else {
                    None
                }
            })
        })
    {
        game.executable = Some(install_dir.join(exe.replace('\\', "/")));
        #[cfg(target_os = "linux")]
        {
            game.launch = LaunchKind::Umu { proton: None };
        }
    }
    Some(game)
}

/// Installed GOG games under the given roots (game folders one level
/// down, each holding a `goggame-<id>.info`).
pub fn scan_gog_installed(roots: &[PathBuf]) -> Vec<Game> {
    let mut games: Vec<Game> = Vec::new();
    for root in roots {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() || dir.join(".gogdl-resume").exists() {
                continue;
            }
            let Ok(files) = std::fs::read_dir(&dir) else {
                continue;
            };
            for file in files.flatten() {
                let name = file.file_name().to_string_lossy().to_string();
                if name.starts_with("goggame-") && name.ends_with(".info") {
                    if let Ok(text) = std::fs::read_to_string(file.path()) {
                        if let Some(game) = parse_gog_info(&text, &dir) {
                            if !games.iter().any(|g| g.id == game.id) {
                                games.push(game);
                            }
                        }
                    }
                }
            }
        }
    }
    games
}

// ---- download progress ----------------------------------------------

/// One progress update parsed from an engine's log output.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Progress {
    pub percent: Option<f64>,
    pub eta: Option<String>,
    /// Download speed as printed, e.g. "12.30 MiB/s".
    pub speed: Option<String>,
}

/// Parse a Legendary/gogdl/Nile progress line. All three print
/// `= Progress: <pct>[%] …, ETA: hh:mm:ss` and `+ Download - <speed>`.
pub fn parse_progress(line: &str) -> Option<Progress> {
    if let Some(i) = line.find("Progress:") {
        let rest = line[i + 9..].trim_start();
        let number: String = rest
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        let percent = number.parse::<f64>().ok();
        let eta = line.find("ETA:").map(|j| {
            line[j + 4..]
                .trim()
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == ':')
                .collect::<String>()
        });
        return Some(Progress {
            percent,
            eta: eta.filter(|e| !e.is_empty()),
            speed: None,
        });
    }
    if let Some(i) = line.find("+ Download") {
        let rest = line[i + 10..].trim_start_matches([' ', '\t', '-']);
        let speed: String = rest
            .split(['(', '/'])
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        if !speed.is_empty() {
            return Some(Progress {
                percent: None,
                eta: None,
                speed: Some(format!("{speed}/s")),
            });
        }
    }
    None
}

/// Exact executable, working directory, arguments, and environment
/// returned by `legendary launch <app> --json` so OmniPlay can spawn
/// the game directly (tracking the real game PID and never inheriting
/// `CREATE_NO_WINDOW` or `cmd.exe /c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectLaunchPlan {
    pub executable: PathBuf,
    pub working_dir: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
}

pub fn parse_legendary_launch_json(json_text: &str) -> Option<DirectLaunchPlan> {
    let v: Value = serde_json::from_str(json_text.trim()).ok()?;
    let game_dir = v.get("game_directory").and_then(Value::as_str)?;
    let game_exe = v.get("game_executable").and_then(Value::as_str)?;
    if game_dir.is_empty() || game_exe.is_empty() {
        return None;
    }
    let windows_host = cfg!(target_os = "windows");
    let dir_path = PathBuf::from(crate::epic_launch::normalize_separators(
        game_dir,
        windows_host,
    ));
    let executable = crate::epic_launch::resolve_executable(game_dir, game_exe, windows_host);
    // Use the on-disk spelling when only the case differs: Linux and
    // Wine are case-sensitive, Epic manifests are not always consistent.
    let executable = crate::epic_launch::find_case_insensitive(&executable).unwrap_or(executable);
    let working_dir = v
        .get("working_directory")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(|s| PathBuf::from(crate::epic_launch::normalize_separators(s, windows_host)))
        .unwrap_or_else(|| executable.parent().unwrap_or(&dir_path).to_path_buf());
    let working_dir =
        crate::epic_launch::find_case_insensitive(&working_dir).unwrap_or(working_dir);

    let mut args = Vec::new();
    for key in ["game_parameters", "user_parameters", "egl_parameters"] {
        if let Some(arr) = v.get(key).and_then(Value::as_array) {
            for item in arr {
                if let Some(s) = item.as_str() {
                    args.push(s.to_string());
                }
            }
        }
    }
    let mut env = Vec::new();
    if let Some(map) = v.get("environment").and_then(Value::as_object) {
        for (k, val) in map {
            if let Some(s) = val.as_str() {
                env.push((k.clone(), s.to_string()));
            }
        }
    }
    Some(DirectLaunchPlan {
        executable,
        working_dir,
        args,
        env,
    })
}

impl Connector for BackendConnector {
    fn store(&self) -> Store {
        self.store
    }

    fn scan(&self) -> ConnectorResult<Vec<Game>> {
        let root = crate::config::AppConfig::load().install_root();
        self.library(false, &root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legendary_json_parses_with_art_and_install() {
        let owned = r#"[
          {"app_name":"Anemone","app_title":"World of Goo","metadata":{
            "developer":"2D Boy","description":"Goo!",
            "keyImages":[{"type":"DieselGameBoxTall","url":"https://e/tall.jpg"},{"type":"DieselGameBox","url":"https://e/wide.jpg"}]}},
          {"app_name":"Sims","app_title":"The Sims","metadata":{"keyImages":[],
            "customAttributes":{"ThirdPartyManagedApp":{"type":"STRING","value":"the EA app"}}}}
        ]"#;
        let installed = r#"[{"app_name":"Anemone","title":"World of Goo","install_path":"/g/goo","install_size":1024}]"#;
        let games = parse_legendary_json(owned, installed);
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].id, "epic:Anemone");
        assert!(games[0].installed);
        assert_eq!(games[0].cover.as_deref(), Some("https://e/tall.jpg"));
        assert_eq!(games[0].banner.as_deref(), Some("https://e/wide.jpg"));
        assert_eq!(games[0].install_size, Some(1024));
        assert!(games[1].note.as_deref().unwrap().contains("EA app"));
        assert!(!games[1].installed);
    }

    #[test]
    fn nile_json_parses() {
        let library = r#"[{"id":"e1","product":{"id":"amzn1.adg.product.1","title":"Cool Game",
            "productDetail":{"iconUrl":"https://a/icon.png","details":{"backgroundUrl1":"https://a/bg.jpg","developer":"Dev"}}}}]"#;
        let installed = r#"[{"id":"amzn1.adg.product.1","path":"/g/cool","version":"1"}]"#;
        let games = parse_nile_json(library, installed);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].id, "amazon:amzn1.adg.product.1");
        assert!(games[0].installed);
        assert_eq!(games[0].hero.as_deref(), Some("https://a/bg.jpg"));
        assert!(parse_nile_json("garbage", "").is_empty());
    }

    #[test]
    fn gog_products_parse() {
        let text = r#"{"totalPages":1,"products":[
            {"id":1207664643,"title":"The Witcher 3","image":"//images-1.gog-statics.com/abc","isGame":true},
            {"id":5,"title":"Movie","isGame":false}]}"#;
        let games = parse_gog_products(text);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].id, "gog:1207664643");
        assert_eq!(
            games[0].banner.as_deref(),
            Some("https://images-1.gog-statics.com/abc_392.jpg")
        );
    }

    #[test]
    fn gog_info_parses_and_skips_dlc() {
        let text = r#"{"gameId":"1207664643","rootGameId":"1207664643","name":"The Witcher 3","playTasks":[{"isPrimary":true,"path":"bin\\x64\\witcher3.exe"}]}"#;
        let game = parse_gog_info(text, Path::new("/games/witcher")).unwrap();
        assert_eq!(game.title, "The Witcher 3");
        assert!(game.executable.unwrap().ends_with("witcher3.exe"));
        let dlc = r#"{"gameId":"2","rootGameId":"1","name":"DLC"}"#;
        assert!(parse_gog_info(dlc, Path::new("/g")).is_none());
    }

    #[test]
    fn login_codes_are_extracted_per_store() {
        assert_eq!(
            extract_login_code(
                Store::Gog,
                "https://embed.gog.com/on_login_success?origin=client&code=ABC%2D1"
            )
            .as_deref(),
            Some("ABC-1")
        );
        assert_eq!(
            extract_login_code(Store::Gog, "https://auth.gog.com/auth?code=nope"),
            None
        );
        assert_eq!(
            extract_login_code(Store::Epic, "https://omniplay.invalid/epic?code=xyz").as_deref(),
            Some("xyz")
        );
        assert_eq!(
            extract_login_code(Store::Epic, "http://localhost/launcher/authorized?code=e1")
                .as_deref(),
            Some("e1")
        );
        assert_eq!(
            extract_login_code(Store::Epic, "https://www.epicgames.com/id/login?code=x"),
            None
        );
        assert_eq!(
            extract_login_code(
                Store::Amazon,
                "https://www.amazon.com/?openid.assoc_handle=x&openid.oa2.authorization_code=ANcode"
            )
            .as_deref(),
            Some("ANcode")
        );
    }

    #[test]
    fn nile_login_json_parses() {
        let out = "some log\n{\"client_id\":\"c\",\"code_verifier\":\"v\",\"serial\":\"s\",\"url\":\"https://www.amazon.com/ap/signin?x\"}\n";
        let login = parse_nile_login(out).unwrap();
        assert_eq!(login.serial, "s");
        assert!(parse_nile_login("nothing").is_none());
    }

    #[test]
    fn progress_lines_parse() {
        let legendary =
            "[DLManager] INFO: = Progress: 3.53% (127/3597), Running for 00:00:05, ETA: 00:02:16";
        let p = parse_progress(legendary).unwrap();
        assert_eq!(p.percent, Some(3.53));
        assert_eq!(p.eta.as_deref(), Some("00:02:16"));
        let gogdl =
            "[PROGRESS] INFO: = Progress: 42.10 1234/5678, Running for: 00:01:00, ETA: 00:01:20";
        assert_eq!(parse_progress(gogdl).unwrap().percent, Some(42.10));
        let speed =
            "[DLManager] INFO:  + Download\t- 30.54 MiB/s (raw) / 25.00 MiB/s (decompressed)";
        assert_eq!(
            parse_progress(speed).unwrap().speed.as_deref(),
            Some("30.54 MiB/s")
        );
        assert!(parse_progress("random line").is_none());
    }

    #[test]
    fn error_line_is_the_useful_one() {
        let stderr = "[cli] INFO: Logging in...\n[cli] ERROR: Login failed: bad code\n\n";
        assert_eq!(last_error_line(stderr), "Login failed: bad code");
        assert_eq!(last_error_line(""), "unknown error");
    }

    #[test]
    fn launch_commands_use_wrappers() {
        let epic = BackendConnector::epic();
        let mut game = Game::new(Store::Epic, "Anemone", "World of Goo");
        game.installed = true;
        let compat = Compat::Umu {
            umu: PathBuf::from("/usr/bin/umu-run"),
            proton_dir: None,
            prefix: PathBuf::from("/p/goo"),
            store: "egs",
        };
        let options = crate::config::GameOptions {
            args: "-windowed".into(),
            offline: true,
            ..Default::default()
        };
        let cmd = epic.launch_command(&game, &compat, &options).unwrap();
        assert!(cmd.args.contains(&"--no-wine".to_string()));
        assert!(cmd.args.contains(&"--offline".to_string()));
        let w = cmd.args.iter().position(|a| a == "--wrapper").unwrap();
        assert_eq!(cmd.args[w + 1], "/usr/bin/umu-run");
        assert_eq!(cmd.args.last().unwrap(), "-windowed");
        assert!(cmd
            .env
            .iter()
            .any(|(k, v)| k == "WINEPREFIX" && v == "/p/goo"));
        assert!(cmd.env.iter().any(|(k, _)| k == "LEGENDARY_CONFIG_PATH"));

        let none = epic
            .launch_command(&game, &Compat::None, &Default::default())
            .unwrap();
        assert!(!none.args.contains(&"--wrapper".to_string()));
    }

    #[test]
    fn proton_wrapper_is_quoted() {
        let compat = Compat::Proton {
            proton: PathBuf::from("/steam/Proton 9.0/proton"),
            steam_root: Some(PathBuf::from("/steam")),
            prefix: PathBuf::from("/p"),
        };
        let (wrapper, env) = compat.wrapper_and_env("gog:1");
        assert_eq!(
            shell_join(&wrapper),
            "'/steam/Proton 9.0/proton' waitforexitandrun"
        );
        assert!(env.iter().any(|(k, _)| k == "STEAM_COMPAT_DATA_PATH"));
    }

    #[test]
    fn install_commands_target_store_folders() {
        let root = Path::new("/games");
        let epic = BackendConnector::epic().install_command("Anemone", root);
        assert!(epic.display().contains(&format!(
            "install Anemone --base-path {}",
            root.join("Epic").display()
        )));
        let gog = BackendConnector::gog().install_command("123", root);
        assert!(gog.args.starts_with(&["--auth-config-path".to_string()]));
        assert!(gog.display().contains("download 123"));
        assert!(gog
            .display()
            .contains(&root.join("GOG").display().to_string()));
        let amazon = BackendConnector::amazon().install_command("amzn1", root);
        assert!(amazon.env.iter().any(|(k, _)| k == "NILE_CONFIG_PATH"));
    }

    #[test]
    fn legendary_launch_json_parses() {
        let sample = r#"{
          "game_directory": "C:\\Games\\Epic\\Hob",
          "game_executable": "Hob.exe",
          "working_directory": "C:\\Games\\Epic\\Hob",
          "game_parameters": ["-fullscreen"],
          "user_parameters": [],
          "egl_parameters": ["-AUTH_LOGIN=unused", "-epicapp=Hob"],
          "environment": {"EPIC_TEST": "1"}
        }"#;
        let plan = parse_legendary_launch_json(sample).unwrap();
        assert!(plan.executable.to_string_lossy().ends_with("Hob.exe"));
        assert_eq!(
            plan.args,
            vec!["-fullscreen", "-AUTH_LOGIN=unused", "-epicapp=Hob"]
        );
        assert_eq!(plan.env, vec![("EPIC_TEST".into(), "1".into())]);
    }
}
