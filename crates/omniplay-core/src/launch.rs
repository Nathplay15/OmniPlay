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

/// Build the command for a game. `proton_builds` and `umu` describe
/// what the Linux host offers; they are ignored on other profiles.
pub fn build_command(
    game: &Game,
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
        LaunchKind::StoreUri { uri } => Some(LaunchCommand {
            // The OS URI handler routes steam://, epicgames://, etc.
            program: uri.clone(),
            args: vec![],
            working_dir: None,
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
    fn no_proton_no_command() {
        assert!(build_command(&proton_game(), &[], true, None).is_none());
    }
}
