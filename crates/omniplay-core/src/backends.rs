//! Full store connectors backed by existing free tools, run as
//! separate processes: Legendary (Epic), gogdl (GOG), Nile (Amazon).
//! Same backends Heroic uses; OmniPlay calls them as external
//! programs and never copies their code (see README, "Licensing").
//!
//! Wiring: tool detection, login/library/install/launch command
//! construction, output parsing, honest scan. Missing tool or
//! signed-out account is reported as such. gogdl has no library
//! listing (Heroic lists via the GOG API), so the GOG scan reports
//! installed games via `goggame-*.info` markers; downloads go
//! through gogdl. Parsers are fixture-tested, not yet validated
//! against real accounts.

use crate::connector::{Connector, ConnectorError, ConnectorResult};
use crate::model::{Game, LaunchKind, Store};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendCommand {
    pub program: String,
    pub args: Vec<String>,
}

impl BackendCommand {
    pub fn display(&self) -> String {
        std::iter::once(self.program.clone())
            .chain(self.args.iter().cloned())
            .collect::<Vec<_>>()
            .join(" ")
    }
    pub fn run(&self) -> ConnectorResult<String> {
        let out = Command::new(&self.program)
            .args(&self.args)
            .output()
            .map_err(ConnectorError::Io)?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).to_string())
        } else {
            let stderr = String::from_utf8_lossy(&out.stderr);
            Err(ConnectorError::Parse(format!(
                "{} failed: {}",
                self.display(),
                stderr.trim().lines().last().unwrap_or("unknown error")
            )))
        }
    }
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
            "https://github.com/legendary-gl/legendary",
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
        if let Some(paths) = std::env::var_os("PATH") {
            for dir in std::env::split_paths(&paths) {
                for name in [self.tool.to_string(), format!("{}.exe", self.tool)] {
                    let candidate = dir.join(name);
                    if candidate.exists() {
                        return Some(candidate);
                    }
                }
            }
        }
        None
    }

    fn cmd(&self, args: &[&str]) -> BackendCommand {
        BackendCommand {
            program: self
                .tool_path()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| self.tool.to_string()),
            args: args.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn gog_auth_path(&self) -> PathBuf {
        self.config_dir.join("gog/auth.json")
    }

    pub fn login_command(&self, code: Option<&str>) -> BackendCommand {
        match self.store {
            Store::Epic => self.cmd(&["auth"]),
            Store::Amazon => self.cmd(&["auth", "--login"]),
            Store::Gog => {
                let auth = self.gog_auth_path().display().to_string();
                let mut args = vec!["--auth-config-path", auth.as_str(), "auth"];
                if let Some(code) = code {
                    args.push("--code");
                    args.push(code);
                }
                self.cmd(&args)
            }
            _ => self.cmd(&[]),
        }
    }

    pub fn library_command(&self) -> Option<BackendCommand> {
        match self.store {
            Store::Epic => Some(self.cmd(&["list-games", "--tsv"])),
            Store::Amazon => Some(self.cmd(&["library", "list"])),
            _ => None,
        }
    }

    pub fn install_command(&self, store_id: &str, install_dir: Option<&Path>) -> BackendCommand {
        match self.store {
            Store::Epic => self.cmd(&["-y", "install", store_id]),
            Store::Amazon => match install_dir {
                Some(dir) => self.cmd(&[
                    "install",
                    store_id,
                    "--base-path",
                    &dir.display().to_string(),
                ]),
                None => self.cmd(&["install", store_id]),
            },
            Store::Gog => {
                let auth = self.gog_auth_path().display().to_string();
                let platform = if cfg!(target_os = "windows") {
                    "windows"
                } else if cfg!(target_os = "macos") {
                    "osx"
                } else {
                    "linux"
                };
                let path = install_dir
                    .map(|d| d.display().to_string())
                    .unwrap_or_else(|| ".".to_string());
                self.cmd(&[
                    "--auth-config-path",
                    &auth,
                    "download",
                    store_id,
                    "--platform",
                    platform,
                    "--path",
                    &path,
                ])
            }
            _ => self.cmd(&[]),
        }
    }

    pub fn launch_command(&self, store_id: &str) -> BackendCommand {
        match self.store {
            Store::Epic | Store::Amazon => self.cmd(&["launch", store_id]),
            Store::Gog => {
                let auth = self.gog_auth_path().display().to_string();
                self.cmd(&["--auth-config-path", &auth, "info", store_id])
            }
            _ => self.cmd(&[]),
        }
    }

    fn require_tool(&self) -> ConnectorResult<PathBuf> {
        self.tool_path().ok_or_else(|| {
            ConnectorError::NotFound(format!(
                "{} engine ({}) is not installed yet; press Install & connect in Stores and OmniPlay downloads it automatically",
                self.store.label(),
                self.tool
            ))
        })
    }
}

/// Parse `legendary list-games --tsv`: app name, title, extras.
pub fn parse_legendary_tsv(text: &str, installed: bool) -> Vec<Game> {
    let mut games = Vec::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        if fields.len() < 2 {
            continue;
        }
        let (app, title) = (fields[0].trim(), fields[1].trim());
        if app.is_empty() || title.is_empty() || app.eq_ignore_ascii_case("app name") {
            continue;
        }
        let mut game = Game::new(Store::Epic, app, title);
        game.installed = installed;
        game.launch = LaunchKind::Command {
            program: BackendConnector::epic()
                .tool_path()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "legendary".to_string()),
            args: vec!["launch".to_string(), app.to_string()],
        };
        games.push(game);
    }
    games
}

/// Parse `nile library list`: `Title (id)` lines, optional
/// `[installed]` marker.
pub fn parse_nile_library(text: &str) -> Vec<Game> {
    let mut games = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.to_lowercase().starts_with("library") {
            continue;
        }
        let installed = line.contains("[installed]");
        let clean = line.replace("[installed]", "").trim().to_string();
        let (id, title) = if clean.ends_with(')') {
            match clean.rfind('(') {
                Some(open) => (
                    clean[open + 1..clean.len() - 1].trim().to_string(),
                    clean[..open].trim().to_string(),
                ),
                None => continue,
            }
        } else if let Some((id, title)) = clean.split_once(char::is_whitespace) {
            (id.trim().to_string(), title.trim().to_string())
        } else {
            continue;
        };
        if id.is_empty() || title.is_empty() {
            continue;
        }
        let mut game = Game::new(Store::Amazon, &id, &title);
        game.installed = installed;
        game.launch = LaunchKind::Command {
            program: BackendConnector::amazon()
                .tool_path()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "nile".to_string()),
            args: vec!["launch".to_string(), id.clone()],
        };
        games.push(game);
    }
    games
}

/// Parse one `goggame-<id>.info` marker from an installed GOG game.
pub fn parse_gog_info(text: &str, install_dir: &Path) -> Option<Game> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let id = value.get("gameId")?.as_str()?.to_string();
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

pub fn scan_gog_installed(roots: &[PathBuf]) -> Vec<Game> {
    let mut games = Vec::new();
    for root in roots {
        let Ok(entries) = std::fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            if let Ok(files) = std::fs::read_dir(&dir) {
                for file in files.flatten() {
                    let name = file.file_name().to_string_lossy().to_string();
                    if name.starts_with("goggame-") && name.ends_with(".info") {
                        if let Ok(text) = std::fs::read_to_string(file.path()) {
                            if let Some(game) = parse_gog_info(&text, &dir) {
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

impl Connector for BackendConnector {
    fn store(&self) -> Store {
        self.store
    }

    fn scan(&self) -> ConnectorResult<Vec<Game>> {
        self.require_tool()?;
        match self.store {
            Store::Epic => {
                let owned = self.library_command().unwrap().run().map_err(|e| {
                    ConnectorError::Parse(format!(
                        "Epic library unavailable (signed in? run `legendary auth`): {e}"
                    ))
                })?;
                let mut games = parse_legendary_tsv(&owned, false);
                if let Ok(installed) = self.cmd(&["list-installed", "--tsv"]).run() {
                    for game in parse_legendary_tsv(&installed, true) {
                        if let Some(existing) = games.iter_mut().find(|g| g.id == game.id) {
                            existing.installed = true;
                        } else {
                            games.push(game);
                        }
                    }
                }
                Ok(games)
            }
            Store::Amazon => {
                let text = self.library_command().unwrap().run().map_err(|e| {
                    ConnectorError::Parse(format!(
                        "Amazon library unavailable (signed in? run `nile auth --login`): {e}"
                    ))
                })?;
                Ok(parse_nile_library(&text))
            }
            Store::Gog => {
                let mut roots = Vec::new();
                if let Some(home) = crate::steam::home_dir() {
                    roots.push(home.join("Games/Heroic"));
                    roots.push(home.join("GOG Games"));
                }
                roots.push(PathBuf::from(r"C:\Program Files (x86)\GOG Galaxy\Games"));
                let games = scan_gog_installed(&roots);
                if games.is_empty() && !self.gog_auth_path().exists() {
                    return Err(ConnectorError::NotFound(
                        "GOG: no installed games found and gogdl is not signed in yet".into(),
                    ));
                }
                Ok(games)
            }
            _ => Ok(Vec::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legendary_tsv_parses() {
        let games = parse_legendary_tsv("Anemone\tWorld of Goo\t1.0\nSugar\tFall Guys\n", false);
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].id, "epic:Anemone");
        assert!(!games[0].installed);
    }

    #[test]
    fn nile_library_parses() {
        let games = parse_nile_library(
            "Library:\nCool Game (amzn1.abc) [installed]\nOther Game (amzn1.def)\n",
        );
        assert_eq!(games.len(), 2);
        assert!(games[0].installed);
        assert_eq!(games[1].store_id.as_deref(), Some("amzn1.def"));
    }

    #[test]
    fn gog_info_parses() {
        let text = r#"{"gameId":"1207664643","name":"The Witcher 3","playTasks":[{"isPrimary":true,"path":"bin\\x64\\witcher3.exe"}]}"#;
        let game = parse_gog_info(text, Path::new("/games/witcher")).unwrap();
        assert_eq!(game.title, "The Witcher 3");
        assert!(game.executable.unwrap().ends_with("witcher3.exe"));
    }

    #[test]
    fn commands_are_built() {
        let epic = BackendConnector::epic();
        assert_eq!(epic.login_command(None).args, ["auth"]);
        assert!(epic
            .install_command("Anemone", None)
            .display()
            .contains("install Anemone"));
        let login = BackendConnector::gog().login_command(Some("CODE123"));
        assert!(login.args.iter().any(|a| a == "CODE123"));
        assert_eq!(
            BackendConnector::amazon().library_command().unwrap().args,
            ["library", "list"]
        );
    }
}
