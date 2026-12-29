//! Turning a library entry into a concrete command line, per platform
//! and launch profile. Pure functions: building the command is tested
//! here, actually spawning it is the shell/CLI layer's job.

use crate::model::{Game, LaunchKind};
use crate::proton::{pick_proton, ProtonBuild};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchCommand {
    pub program: String,
    pub args: Vec<String>,
    pub working_dir: Option<PathBuf>,
    /// Extra environment variables (WINEPREFIX, STEAM_COMPAT_DATA_PATH…).
    pub env: Vec<(String, String)>,
}

impl LaunchCommand {
    /// Apply per-game options (Linux wrappers like gamemode/mangohud/
    /// gamescope, extra args, and environment variables).
    pub fn apply_options(&mut self, options: &crate::config::GameOptions) {
        self.args.extend(options.arg_list());
        self.env.extend(options.env_pairs());
        let mut wrappers = options.wrappers();
        if !wrappers.is_empty() {
            let original_program = std::mem::replace(&mut self.program, wrappers.remove(0));
            wrappers.push(original_program);
            wrappers.append(&mut self.args);
            self.args = wrappers;
        }
    }
}

/// Automatic selection for an Epic, GOG or Amazon Windows game that is
/// launched without its store engine: use Proton when one is installed.
/// A prefix recorded on the game itself stays on Wine, because Proton
/// uses a different prefix layout. Native games are never changed.
pub fn prefer_proton_for_store_game(game: &mut Game, os: &str, builds: &[ProtonBuild]) {
    if os == "linux"
        && !builds.is_empty()
        && matches!(
            game.store,
            crate::model::Store::Epic | crate::model::Store::Gog | crate::model::Store::Amazon
        )
        && matches!(game.launch, LaunchKind::Wine { prefix: None })
    {
        game.launch = LaunchKind::Proton { proton: None };
    }
}

/// Build the command for a game. `proton_builds` and `umu` describe
/// what the Linux host offers; they are ignored on other profiles.
pub fn build_command(
    game: &Game,
    proton_builds: &[ProtonBuild],
    umu: bool,
    compat_data_dir: Option<PathBuf>,
) -> Option<LaunchCommand> {
    build_command_for(
        game,
        std::env::consts::OS,
        proton_builds,
        umu,
        compat_data_dir,
    )
}

/// build_command with an explicit OS name, for platform gating tests.
pub fn build_command_for(
    game: &Game,
    os: &str,
    proton_builds: &[ProtonBuild],
    umu: bool,
    compat_data_dir: Option<PathBuf>,
) -> Option<LaunchCommand> {
    crate::platform::ensure_local_action(game, os).ok()?;
    if os != "windows" {
        let wine = crate::backends::find_on_path("wine").is_some();
        let prepared =
            crate::platform::prepare_windows_launcher(game, os, proton_builds, None, wine, None)
                .ok()?;
        if prepared != *game {
            let mut command =
                build_raw_command(&prepared, os, proton_builds, umu, compat_data_dir)?;
            if let LaunchKind::Command { args, .. } = &game.launch {
                command.args.extend(args.iter().cloned());
            }
            return Some(command);
        }
    }
    build_raw_command(game, os, proton_builds, umu, compat_data_dir)
}

fn build_raw_command(
    game: &Game,
    os: &str,
    proton_builds: &[ProtonBuild],
    umu: bool,
    compat_data_dir: Option<PathBuf>,
) -> Option<LaunchCommand> {
    match &game.launch {
        LaunchKind::Native => {
            let exe = game.executable.as_ref()?;
            Some(LaunchCommand {
                program: exe.to_string_lossy().to_string(),
                args: vec![],
                working_dir: game.install_dir.clone(),
                env: vec![],
            })
        }
        LaunchKind::StoreUri { uri } => is_safe_uri(uri).then(|| uri_command_for(uri, os)),
        LaunchKind::Command { program, args } => Some(LaunchCommand {
            program: program.clone(),
            args: args.clone(),
            working_dir: game.install_dir.clone(),
            env: vec![],
        }),
        LaunchKind::Proton { proton } | LaunchKind::Umu { proton } => {
            let exe = game.executable.as_ref()?;
            let build = pick_proton(proton_builds, proton.as_deref())?;
            let mut env = Vec::new();
            if let Some(dir) = compat_data_dir {
                env.push((
                    "STEAM_COMPAT_DATA_PATH".to_string(),
                    dir.to_string_lossy().to_string(),
                ));
            }
            // Prefer umu when present: Steam Runtime container plus
            // per-game fixes, the reliable way to run Proton outside
            // Steam. Fall back to invoking Proton directly.
            if umu {
                env.push((
                    "PROTONPATH".to_string(),
                    build.path.to_string_lossy().to_string(),
                ));
                Some(LaunchCommand {
                    program: "umu-run".to_string(),
                    args: vec![exe.to_string_lossy().to_string()],
                    working_dir: game.install_dir.clone(),
                    env,
                })
            } else {
                Some(LaunchCommand {
                    program: build.entry_point().to_string_lossy().to_string(),
                    args: vec!["run".to_string(), exe.to_string_lossy().to_string()],
                    working_dir: game.install_dir.clone(),
                    env,
                })
            }
        }
        LaunchKind::Wine { prefix } => {
            let exe = game.executable.as_ref()?;
            let mut env = Vec::new();
            if let Some(prefix) = prefix {
                env.push((
                    "WINEPREFIX".to_string(),
                    prefix.to_string_lossy().to_string(),
                ));
            }
            Some(LaunchCommand {
                program: "wine".to_string(),
                args: vec![exe.to_string_lossy().to_string()],
                working_dir: game.install_dir.clone(),
                env,
            })
        }
        LaunchKind::MacCompat { wrapper } => {
            // macOS: the wrapper is a CrossOver bottle launcher, a
            // Game Porting Toolkit / Sikarugir app bundle, or similar.
            // See docs/macos.md for the realistic options and limits.
            let wrapper = wrapper.as_ref().or(game.executable.as_ref())?;
            Some(LaunchCommand {
                program: "open".to_string(),
                args: vec![wrapper.to_string_lossy().to_string()],
                working_dir: None,
                env: vec![],
            })
        }
    }
}

/// Command that hands a URI (steam://, epicgames://...) to the OS
/// handler. Spawning the URI itself as a program never works: no
/// such executable exists, which is exactly why Steam games did
/// not launch in 0.2.0.
pub fn uri_command(uri: &str) -> LaunchCommand {
    uri_command_for(uri, std::env::consts::OS)
}

/// Validate that a store/web URI uses an allowlisted scheme and contains
/// no shell metacharacters that could be interpreted by `cmd /C start`.
pub fn is_safe_uri(uri: &str) -> bool {
    let allowed = [
        "steam://",
        "epicgames://",
        "com.epicgames.launcher://",
        "uplay://",
        "origin://",
        "battlenet://",
        "https://",
        "http://",
    ];
    let lower = uri.to_ascii_lowercase();
    let matched = match allowed.iter().find(|p| lower.starts_with(**p)) {
        Some(p) => *p,
        None => return false,
    };
    if uri.len() <= matched.len() {
        return false;
    }
    !uri.chars().any(|c| {
        c.is_control()
            || c.is_whitespace()
            || matches!(
                c,
                '&' | '|' | ';' | '<' | '>' | '^' | '%' | '"' | '\'' | '`' | '(' | ')' | '!'
            )
    })
}

/// `uri_command` with an explicit OS name, for tests.
pub fn uri_command_for(uri: &str, os: &str) -> LaunchCommand {
    let safe = if is_safe_uri(uri) { uri } else { "" };
    let (program, args): (&str, Vec<String>) = match os {
        // `start` is a cmd builtin; the empty string is the window
        // title argument, without it start treats the URI as title.
        "windows" => (
            "cmd",
            vec![
                "/C".to_string(),
                "start".to_string(),
                String::new(),
                safe.to_string(),
            ],
        ),
        "macos" => ("open", vec![safe.to_string()]),
        _ => ("xdg-open", vec![safe.to_string()]),
    };
    LaunchCommand {
        program: program.to_string(),
        args,
        working_dir: None,
        env: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Store;
    use crate::proton::ProtonSource;

    fn proton_game() -> Game {
        let mut game = Game::new(Store::Manual, "win", "Windows game");
        game.executable = Some(PathBuf::from("/games/win/game.exe"));
        game.launch = LaunchKind::Umu {
            proton: Some("GE-Proton9-20".to_string()),
        };
        game
    }

    fn builds() -> Vec<ProtonBuild> {
        vec![ProtonBuild {
            name: "GE-Proton9-20".to_string(),
            path: PathBuf::from("/steam/compatibilitytools.d/GE-Proton9-20"),
            source: ProtonSource::Custom,
        }]
    }

    #[test]
    fn store_wine_games_automatically_prefer_proton_on_linux() {
        for store in [Store::Epic, Store::Gog, Store::Amazon] {
            let mut game = proton_game();
            game.store = store;
            game.launch = LaunchKind::Wine { prefix: None };

            let mut none = game.clone();
            prefer_proton_for_store_game(&mut none, "linux", &[]);
            assert_eq!(none.launch, LaunchKind::Wine { prefix: None });

            let mut mac = game.clone();
            prefer_proton_for_store_game(&mut mac, "macos", &builds());
            assert_eq!(mac.launch, LaunchKind::Wine { prefix: None });

            let mut custom = game.clone();
            custom.launch = LaunchKind::Wine {
                prefix: Some(PathBuf::from("/prefix")),
            };
            prefer_proton_for_store_game(&mut custom, "linux", &builds());
            assert!(matches!(
                custom.launch,
                LaunchKind::Wine { prefix: Some(_) }
            ));

            let mut native = game.clone();
            native.launch = LaunchKind::Native;
            prefer_proton_for_store_game(&mut native, "linux", &builds());
            assert_eq!(native.launch, LaunchKind::Native);

            prefer_proton_for_store_game(&mut game, "linux", &builds());
            let umu = build_command_for(&game, "linux", &builds(), true, None).unwrap();
            assert_eq!(umu.program, "umu-run");
            let direct = build_command_for(&game, "linux", &builds(), false, None).unwrap();
            assert_eq!(
                PathBuf::from(direct.program),
                PathBuf::from("/steam/compatibilitytools.d/GE-Proton9-20").join("proton")
            );
        }
        for store in [Store::Manual, Store::Steam] {
            let mut game = proton_game();
            game.store = store;
            game.launch = LaunchKind::Wine { prefix: None };
            prefer_proton_for_store_game(&mut game, "linux", &builds());
            assert_eq!(game.launch, LaunchKind::Wine { prefix: None });
        }
    }

    #[test]
    fn umu_is_preferred_when_available() {
        let cmd = build_command(&proton_game(), &builds(), true, None).unwrap();
        assert_eq!(cmd.program, "umu-run");
        assert!(cmd
            .env
            .iter()
            .any(|(k, v)| k == "PROTONPATH" && v.contains("GE-Proton9-20")));
    }

    #[test]
    fn direct_proton_fallback() {
        let cmd = build_command(&proton_game(), &builds(), false, None).unwrap();
        // Path separators differ on Windows; compare normalized.
        assert!(cmd
            .program
            .replace('\\', "/")
            .ends_with("GE-Proton9-20/proton"));
        assert_eq!(cmd.args[0], "run");
    }

    #[test]
    fn store_uri_goes_through_os_handler() {
        let win = uri_command_for("steam://rungameid/570", "windows");
        assert_eq!(win.program, "cmd");
        assert_eq!(win.args, vec!["/C", "start", "", "steam://rungameid/570"]);
        let mac = uri_command_for("steam://rungameid/570", "macos");
        assert_eq!(mac.program, "open");
        assert_eq!(mac.args, vec!["steam://rungameid/570"]);
        let linux = uri_command_for("steam://rungameid/570", "linux");
        assert_eq!(linux.program, "xdg-open");
        assert_eq!(linux.args, vec!["steam://rungameid/570"]);
        // Regression: the URI itself must never be the program.
        for cmd in [win, mac, linux] {
            assert!(!cmd.program.contains("://"));
        }
    }

    #[test]
    fn backend_command_launch() {
        let mut game = Game::new(Store::Epic, "app", "Epic game");
        game.launch = LaunchKind::Command {
            program: "legendary".to_string(),
            args: vec!["launch".to_string(), "app".to_string()],
        };
        let cmd = build_command(&game, &[], false, None).unwrap();
        assert_eq!(cmd.program, "legendary");
        assert_eq!(cmd.args, vec!["launch", "app"]);
    }

    #[test]
    fn no_proton_no_command() {
        assert!(build_command(&proton_game(), &[], true, None).is_none());
    }

    #[test]
    fn unsafe_uris_are_rejected() {
        assert!(is_safe_uri("steam://rungameid/570"));
        assert!(is_safe_uri("https://store.epicgames.com/en-US/p/hades"));
        assert!(!is_safe_uri("javascript:alert(1)"));
        assert!(!is_safe_uri("file:///etc/passwd"));
        assert!(!is_safe_uri("https://"));
        assert!(!is_safe_uri("https://example.com/?a=1&b=2"));
        assert!(!is_safe_uri("steam://rungameid/570 | calc"));
        assert!(!is_safe_uri("https://example.com/a(b)"));
        assert!(!is_safe_uri("https://example.com/a!b"));
        assert!(!is_safe_uri("https://example.com/with space"));
    }

    #[test]
    fn build_command_rejects_unsafe_store_uri() {
        let mut game = Game::new(Store::Steam, "bad", "Bad URI");
        game.launch = LaunchKind::StoreUri {
            uri: "javascript:alert(1)".to_string(),
        };
        assert!(build_command(&game, &[], false, None).is_none());
    }
}
