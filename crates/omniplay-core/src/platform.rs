//! Operating-system gating for stores and launchers.
//! Microsoft Store / Xbox app PC games only run on Windows. Other
//! Windows launchers (EA app, Ubisoft Connect, Battle.net, Rockstar)
//! can still run through a compatibility layer on Linux and macOS.

use crate::model::{Game, LaunchKind, Store};
use crate::proton::ProtonBuild;
use std::path::{Path, PathBuf};

pub const MICROSOFT_STORE_WINDOWS_ONLY: &str =
    "Microsoft Store and PC Game Pass games are Windows-only. This library is not scanned on this operating system. Supported titles can be played with Xbox Cloud Gaming.";

/// Titles exposed by the existing Xbox Cloud Gaming quick launcher.
const XBOX_CLOUD_TITLES: &[(&str, &str, &str)] = &[
    (
        "fortnite",
        "BT5P2X999VH2",
        "https://www.xbox.com/play/games/fortnite/BT5P2X999VH2",
    ),
    (
        "forzahorizon5",
        "9NNX1VBB6R18",
        "https://www.xbox.com/play/games/forza-horizon-5/9NNX1VBB6R18",
    ),
    (
        "seaofthieves",
        "9P2N57MC619K",
        "https://www.xbox.com/play/games/sea-of-thieves-2024-edition/9P2N57MC619K",
    ),
    (
        "haloinfinite",
        "9NP1P1WFS0LB",
        "https://www.xbox.com/play/games/halo-infinite-campaign/9NP1P1WFS0LB",
    ),
    (
        "starfield",
        "9NCJSXWZTP88",
        "https://www.xbox.com/play/games/starfield/9NCJSXWZTP88",
    ),
];

pub fn store_supported(store: Store, os: &str) -> bool {
    store != Store::Xbox || os == "windows"
}

fn normalized(value: &str) -> String {
    value.replace('\\', "/").to_ascii_lowercase()
}

fn file_name(value: &str) -> String {
    normalized(value)
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_string()
}

fn is_microsoft_store_target(value: &str) -> bool {
    let value = normalized(value.trim());
    [
        "ms-windows-store://",
        "ms-windows-store-web://",
        "xbox://",
        "msxbox://",
        "shell:appsfolder",
    ]
    .iter()
    .any(|prefix| value.starts_with(prefix))
        || value
            .split('/')
            .any(|part| part == "windowsapps" || part == "modifiablewindowsapps")
        || [".appx", ".appxbundle", ".msix", ".msixbundle"]
            .iter()
            .any(|ext| value.ends_with(ext))
}

/// Whether this entry is a native Microsoft Store / Xbox PC game.
/// Copies from other stores and emulated console ROMs are unaffected.
pub fn is_microsoft_store_game(game: &Game) -> bool {
    if game.store == Store::Xbox {
        return true;
    }
    if game.id.to_ascii_lowercase().starts_with("xbox:") {
        return true;
    }
    let path_matches = |p: &Option<PathBuf>| {
        p.as_ref()
            .is_some_and(|p| is_microsoft_store_target(&p.to_string_lossy()))
    };
    if path_matches(&game.executable) || path_matches(&game.install_dir) {
        return true;
    }
    match &game.launch {
        LaunchKind::StoreUri { uri } => is_microsoft_store_target(uri),
        LaunchKind::Command { program, args } => {
            is_microsoft_store_target(program)
                || args.iter().any(|a| {
                    let lower = a.to_ascii_lowercase();
                    (lower.starts_with("ms-windows-store")
                        || lower.starts_with("xbox://")
                        || lower.starts_with("msxbox://")
                        || lower.starts_with("shell:appsfolder"))
                        && is_microsoft_store_target(a)
                })
        }
        LaunchKind::MacCompat { wrapper } => path_matches(wrapper),
        _ => false,
    }
}

pub fn local_launch_allowed(game: &Game, os: &str) -> bool {
    os == "windows" || !is_microsoft_store_game(game)
}

pub fn ensure_local_action(game: &Game, os: &str) -> Result<(), String> {
    if local_launch_allowed(game, os) {
        return Ok(());
    }
    let action = if xbox_cloud_url(game).is_some() {
        " Use Play in the cloud to play it with Xbox Cloud Gaming."
    } else {
        ""
    };
    Err(format!(
        "{} is a Microsoft Store / PC Game Pass game and can only be installed and launched on Windows.{action}",
        game.title
    ))
}

fn title_key(title: &str) -> String {
    title
        .chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Validate an Xbox Cloud Gaming URL with the same rules as the
/// existing cloud launcher: HTTPS, exactly www.xbox.com, /play path.
pub fn is_xbox_cloud_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://www.xbox.com") else {
        return false;
    };
    if url
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return false;
    }
    let path = rest.split(['?', '#']).next().unwrap_or_default();
    (path == "/play" || path.starts_with("/play/"))
        && !path.split('/').any(|p| p == ".." || p == ".")
}

/// Cloud URL for a Microsoft Store title known to the existing Xbox
/// Cloud integration. Unknown titles are not advertised as cloud-ready.
pub fn xbox_cloud_url(game: &Game) -> Option<String> {
    if !is_microsoft_store_game(game) {
        return None;
    }
    if let LaunchKind::StoreUri { uri } = &game.launch {
        if is_xbox_cloud_url(uri) {
            return Some(uri.clone());
        }
    }
    let title = title_key(&game.title);
    XBOX_CLOUD_TITLES
        .iter()
        .find(|(name, id, _)| {
            *name == title
                || (title == "seaofthieves2024edition" && *name == "seaofthieves")
                || game
                    .store_id
                    .as_deref()
                    .is_some_and(|s| s.eq_ignore_ascii_case(id))
        })
        .map(|(_, _, url)| (*url).to_string())
}

fn is_windows_executable(exe: &str) -> bool {
    let lower = exe.to_ascii_lowercase();
    [".exe", ".bat", ".cmd", ".com"]
        .iter()
        .any(|ext| lower.ends_with(ext))
}

fn is_known_windows_launcher(exe: &str) -> bool {
    matches!(
        file_name(exe).as_str(),
        "ealauncher.exe"
            | "eadesktop.exe"
            | "ea.exe"
            | "origin.exe"
            | "ubisoftconnect.exe"
            | "upc.exe"
            | "uplay.exe"
            | "battle.net.exe"
            | "battle.net launcher.exe"
            | "launcher.exe" // Rockstar Games Launcher; narrowed below.
            | "rockstargameslauncher.exe"
            | "rockstarservice.exe"
            | "playgtav.exe"
    )
}

/// The program of a Windows launcher that is currently configured to
/// start directly. Explicit compatibility profiles and other launch
/// managers (Heroic, Lutris, Steam) are left alone.
fn direct_windows_launcher(game: &Game) -> Option<String> {
    let exe = match &game.launch {
        LaunchKind::Native => game.executable.as_ref()?.to_string_lossy().to_string(),
        LaunchKind::Command { program, .. } => program.clone(),
        _ => return None,
    };
    if !is_windows_executable(&exe) {
        return None;
    }
    let store_launcher = matches!(game.store, Store::Ea | Store::Ubisoft | Store::BattleNet)
        && matches!(game.launch, LaunchKind::Native);
    let lower = normalized(&exe);
    let known = is_known_windows_launcher(&exe)
        && match file_name(&exe).as_str() {
            "launcher.exe" => lower.contains("rockstar"),
            _ => true,
        };
    (store_launcher || known).then_some(exe)
}

/// Infer the Wine prefix containing an installed Windows launcher.
pub fn prefix_for_executable(exe: &str) -> Option<PathBuf> {
    let lower = exe.to_ascii_lowercase();
    let idx = lower.find("/drive_c/")?;
    Some(PathBuf::from(&exe[..idx]))
}

/// Convert a direct Windows launcher into a compatibility-layer launch.
/// Returns an error when no compatible runner is available.
pub fn prepare_windows_launcher(
    game: &Game,
    os: &str,
    proton_builds: &[ProtonBuild],
    preferred_proton: Option<&str>,
    wine_available: bool,
    custom_prefix: Option<&Path>,
) -> Result<Game, String> {
    let mut prepared = game.clone();
    ensure_local_action(game, os)?;
    if os == "windows" {
        return Ok(prepared);
    }
    let Some(exe) = direct_windows_launcher(game) else {
        // Mac compatibility mode opens its wrapper; opening a Windows
        // launcher executable directly is not a compatibility layer.
        if let LaunchKind::MacCompat { wrapper } = &game.launch {
            let target = wrapper.as_ref().or(game.executable.as_ref());
            if let Some(target) = target {
                let target = target.to_string_lossy();
                if is_windows_executable(&target) {
                    let mut probe = game.clone();
                    probe.launch = LaunchKind::Native;
                    probe.executable = Some(PathBuf::from(target.as_ref()));
                    if direct_windows_launcher(&probe).is_some() {
                        return Err(format!(
                            "{} needs a macOS compatibility wrapper. Select CrossOver, a wrapper app, or Wine in the game settings.",
                            game.title
                        ));
                    }
                }
            }
        }
        return Ok(prepared);
    };

    let prefix = custom_prefix
        .map(Path::to_path_buf)
        .or_else(|| prefix_for_executable(&exe));
    prepared.executable = Some(PathBuf::from(&exe));
    if os == "linux" && !proton_builds.is_empty() && !(wine_available && prefix.is_some()) {
        prepared.launch = LaunchKind::Proton {
            proton: preferred_proton.map(str::to_string),
        };
    } else if wine_available {
        prepared.launch = LaunchKind::Wine { prefix };
    } else {
        return Err(format!(
            "{} is a Windows launcher and needs Wine or Proton on this operating system. Install a compatibility tool, or add the game through Heroic or Lutris.",
            game.title
        ));
    }
    Ok(prepared)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launch::build_command_for;
    use crate::proton::ProtonSource;

    fn builds() -> Vec<ProtonBuild> {
        vec![ProtonBuild {
            name: "GE-Proton9-20".into(),
            path: PathBuf::from("/steam/GE-Proton9-20"),
            source: ProtonSource::Custom,
        }]
    }

    fn game(store: Store, title: &str, exe: &str) -> Game {
        let mut g = Game::new(store, title, title);
        g.installed = true;
        g.executable = Some(PathBuf::from(exe));
        g
    }

    #[test]
    fn microsoft_store_is_supported_only_on_windows() {
        assert!(store_supported(Store::Xbox, "windows"));
        for os in ["linux", "macos", "freebsd"] {
            assert!(!store_supported(Store::Xbox, os));
            for store in [
                Store::Steam,
                Store::Epic,
                Store::Gog,
                Store::Amazon,
                Store::Itch,
                Store::Ea,
                Store::Ubisoft,
                Store::BattleNet,
                Store::Manual,
            ] {
                assert!(store_supported(store, os));
            }
        }
    }

    #[test]
    fn microsoft_games_never_launch_locally_outside_windows() {
        let mut g = game(Store::Xbox, "Starfield", "/games/Starfield.exe");
        let kinds = [
            LaunchKind::Native,
            LaunchKind::Wine { prefix: None },
            LaunchKind::Proton { proton: None },
            LaunchKind::Umu { proton: None },
            LaunchKind::MacCompat { wrapper: None },
            LaunchKind::Command {
                program: "explorer.exe".into(),
                args: vec![r"shell:AppsFolder\Package!Game".into()],
            },
        ];
        for kind in kinds {
            g.launch = kind;
            assert!(build_command_for(&g, "windows", &builds(), true, None).is_some());
            assert!(ensure_local_action(&g, "windows").is_ok());
            for os in ["linux", "macos"] {
                assert!(build_command_for(&g, os, &builds(), true, None).is_none());
                assert!(ensure_local_action(&g, os).is_err());
            }
        }
    }

    #[test]
    fn microsoft_package_targets_are_detected_without_blocking_other_copies() {
        let mut g = game(
            Store::Manual,
            "Packaged",
            r"C:\Program Files\WindowsApps\Package\game.exe",
        );
        assert!(is_microsoft_store_game(&g));
        g.executable = None;
        for uri in [
            "ms-windows-store://pdp/?ProductId=9ABC",
            "xbox://play/9ABC",
            "msxbox://",
        ] {
            g.launch = LaunchKind::StoreUri { uri: uri.into() };
            assert!(!local_launch_allowed(&g, "linux"), "{uri}");
            assert!(local_launch_allowed(&g, "windows"), "{uri}");
        }
        for store in [Store::Steam, Store::Epic, Store::Gog, Store::Manual] {
            let other = game(store, "Starfield", "/games/starfield");
            assert!(local_launch_allowed(&other, "linux"));
            assert!(xbox_cloud_url(&other).is_none());
        }
    }

    #[test]
    fn cloud_fallback_uses_only_known_and_valid_urls() {
        let g = game(Store::Xbox, "Forza Horizon 5", "/games/forza.exe");
        let url = xbox_cloud_url(&g).unwrap();
        assert_eq!(
            url,
            "https://www.xbox.com/play/games/forza-horizon-5/9NNX1VBB6R18"
        );
        assert!(is_xbox_cloud_url(&url));
        let unknown = game(Store::Xbox, "Unknown Game", "/games/unknown.exe");
        assert!(xbox_cloud_url(&unknown).is_none());
        for bad in [
            "http://www.xbox.com/play",
            "https://www.xbox.com.evil.example/play",
            "https://www.xbox.com@evil.example/play",
            "https://www.xbox.com/player",
            "https://evil.example/play",
            "https://www.xbox.com/play/../account",
        ] {
            assert!(!is_xbox_cloud_url(bad), "{bad}");
        }
    }

    #[test]
    fn other_windows_launchers_use_a_runner_outside_windows() {
        for (store, exe) in [
            (Store::Ea, "/launchers/EALauncher.exe"),
            (Store::Ubisoft, "/launchers/UbisoftConnect.exe"),
            (Store::BattleNet, "/launchers/Battle.net.exe"),
            (
                Store::Manual,
                "/launchers/Rockstar Games/Launcher/Launcher.exe",
            ),
        ] {
            let g = game(store, "Game", exe);
            let win = build_command_for(&g, "windows", &[], false, None).unwrap();
            assert_eq!(win.program, exe);
            let proton = build_command_for(&g, "linux", &builds(), false, None).unwrap();
            assert!(proton.program.ends_with("proton"));
            assert_eq!(proton.args, vec!["run", exe]);
            for os in ["linux", "macos"] {
                let prepared = prepare_windows_launcher(&g, os, &[], None, true, None).unwrap();
                assert_eq!(prepared.launch, LaunchKind::Wine { prefix: None });
                assert!(prepare_windows_launcher(&g, os, &[], None, false, None).is_err());
            }
        }
    }

    #[test]
    fn existing_prefixes_and_compatibility_launchers_are_preserved() {
        let exe = "/prefixes/ea/drive_c/Program Files/EA/EADesktop.exe";
        let g = game(Store::Manual, "EA", exe);
        let prepared = prepare_windows_launcher(&g, "linux", &builds(), None, true, None).unwrap();
        assert_eq!(
            prepared.launch,
            LaunchKind::Wine {
                prefix: Some(PathBuf::from("/prefixes/ea"))
            }
        );
        for program in ["lutris", "heroic", "wine"] {
            let mut managed = game(Store::Ea, "Managed", exe);
            managed.launch = LaunchKind::Command {
                program: program.into(),
                args: vec![exe.into()],
            };
            let cmd = build_command_for(&managed, "linux", &[], false, None).unwrap();
            assert_eq!(cmd.program, program);
            assert_eq!(cmd.args, vec![exe]);
        }
        let native = game(Store::Manual, "Native", "/games/native");
        let cmd = build_command_for(&native, "linux", &[], false, None).unwrap();
        assert_eq!(cmd.program, "/games/native");
    }

    #[test]
    fn microsoft_scan_skips_non_windows_hosts() {
        let base =
            std::env::temp_dir().join(format!("omniplay-msstore-scan-{}", std::process::id()));
        std::fs::create_dir_all(base.join("Starfield")).unwrap();
        let connector = crate::detect::DetectConnector {
            store: Store::Xbox,
            game_dirs: vec![base.clone()],
            client: None,
        };
        assert_eq!(connector.scan_for("windows").unwrap().len(), 1);
        for os in ["linux", "macos"] {
            assert!(connector.scan_for(os).unwrap().is_empty());
            let defaults = crate::detect::DetectConnector::defaults_for(Store::Xbox, os);
            assert!(defaults.game_dirs.is_empty());
        }
        assert_eq!(
            crate::detect::DetectConnector::defaults_for(Store::Xbox, "windows")
                .game_dirs
                .len(),
            2
        );
        std::fs::remove_dir_all(&base).ok();
    }
}
