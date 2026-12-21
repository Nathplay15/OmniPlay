//! OmniPlay command line: scan the unified library, manage manual
//! entries, inspect Proton builds. The Big Screen UI is the main
//! front end; this CLI exists for scripting, debugging and headless
//! handheld setups.

use omniplay_core::backends::BackendConnector;
use omniplay_core::manual::{ManualEntry, ManualStore};
use omniplay_core::model::Store;
use omniplay_core::updates::{self, Channel, Decision};
use omniplay_core::{config_dir, export, geproton, metadata, proton, scan_all, steam};
use std::path::PathBuf;
use std::process::ExitCode;

fn usage() {
    eprintln!(
        "OmniPlay — universal game launcher\n\n\
         Usage:\n  \
         omniplay scan [--json]            Scan every store and list the library\n  \
         omniplay add <title> <exe> [--profile native|proton|umu|wine|mac-compat] [--proton <name>]\n  \
         omniplay proton list              List detected Proton builds (Linux)\n  \
         omniplay stores                   Show store integration levels\n  \
         omniplay export <file.html>       Export a shareable library page\n  \
         omniplay update check [--channel stable|prerelease]  Check for an OmniPlay update\n  \
         omniplay backend <epic|gog|amazon> status|install-engine|login|install <id>|launch <id>\n  \
         omniplay proton ge-check|ge-install   GE-Proton latest / install\n  \
         omniplay protondb <appid>             ProtonDB rating for a Steam game\n  \
         omniplay cover <title>                SteamGridDB cover (OMNIPLAY_STEAMGRIDDB_KEY)"
    );
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("scan") => cmd_scan(args.iter().any(|a| a == "--json")),
        Some("add") => cmd_add(&args[1..]),
        Some("proton") => cmd_proton(&args[1..]),
        Some("stores") => cmd_stores(),
        Some("export") => cmd_export(&args[1..]),
        Some("update") => cmd_update(&args[1..]),
        Some("backend") => cmd_backend(&args[1..]),
        Some("protondb") => cmd_protondb(&args[1..]),
        Some("cover") => cmd_cover(&args[1..]),
        _ => {
            usage();
            ExitCode::from(2)
        }
    }
}

fn cmd_scan(json: bool) -> ExitCode {
    let (library, errors) = scan_all();
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&library).expect("serializable library")
        );
    } else {
        for game in &library.games {
            let state = if game.installed { "installed" } else { "owned" };
            println!("[{}] {} ({})", game.store.label(), game.title, state);
        }
        println!("\n{} game(s) in the unified library.", library.games.len());
    }
    for (store, error) in errors {
        eprintln!("note: {}: {}", store.label(), error);
    }
    ExitCode::SUCCESS
}

fn cmd_add(args: &[String]) -> ExitCode {
    if args.len() < 2 {
        usage();
        return ExitCode::from(2);
    }
    let mut profile = "native".to_string();
    let mut proton_name = None;
    let mut i = 2;
    while i < args.len() {
        match args[i].as_str() {
            "--profile" if i + 1 < args.len() => {
                profile = args[i + 1].clone();
                i += 2;
            }
            "--proton" if i + 1 < args.len() => {
                proton_name = Some(args[i + 1].clone());
                i += 2;
            }
            _ => i += 1,
        }
    }
    let entry = ManualEntry {
        title: args[0].clone(),
        executable: PathBuf::from(&args[1]),
        arguments: vec![],
        working_dir: None,
        cover: None,
        description: None,
        categories: vec![],
        profile,
        proton: proton_name,
    };
    let store = ManualStore::new(config_dir().join("manual.json"));
    match store.add(entry) {
        Ok(()) => {
            println!("Added \"{}\" to the library.", args[0]);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_proton(args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("list") => {
            let roots = steam::SteamConnector::detect_roots();
            let builds = proton::detect_proton_builds(&roots);
            if builds.is_empty() {
                println!("No Proton build detected. Install Proton from Steam, or drop a GE-Proton build into compatibilitytools.d.");
            }
            for build in &builds {
                println!(
                    "{}  ({:?})  {}",
                    build.name,
                    build.source,
                    build.path.display()
                );
            }
            println!(
                "umu-launcher: {}",
                if proton::umu_available() {
                    "available"
                } else {
                    "not found (direct Proton fallback will be used)"
                }
            );
            ExitCode::SUCCESS
        }
        Some("ge-check") => match geproton::fetch_latest_ge() {
            Ok(release) => {
                println!("Latest GE-Proton: {}", release.tag);
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        Some("ge-install") => {
            let roots = steam::SteamConnector::detect_roots();
            let Some(root) = roots.first() else {
                eprintln!("error: no Steam installation detected");
                return ExitCode::FAILURE;
            };
            match geproton::fetch_latest_ge()
                .and_then(|release| geproton::install_ge(&release, root))
            {
                Ok(dir) => {
                    println!("Installed to {}", dir.display());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            usage();
            ExitCode::from(2)
        }
    }
}

fn cmd_backend(args: &[String]) -> ExitCode {
    let connector = match args.first().map(String::as_str) {
        Some("epic") => BackendConnector::epic(),
        Some("gog") => BackendConnector::gog(),
        Some("amazon") => BackendConnector::amazon(),
        _ => {
            usage();
            return ExitCode::from(2);
        }
    };
    match args.get(1).map(String::as_str) {
        Some("status") => {
            match connector.tool_path() {
                Some(path) => println!("{} backend: {}", connector.store.label(), path.display()),
                None => println!(
                    "{} engine ({}) not installed; run: omniplay backend {} install-engine",
                    connector.store.label(),
                    connector.tool,
                    args[0]
                ),
            }
            ExitCode::SUCCESS
        }
        Some("install-engine") => {
            match omniplay_core::backend_install::install_backend(
                connector.store,
                &mut |downloaded, total| {
                    if let Some(percent) = (downloaded * 100).checked_div(total) {
                        eprint!("\rDownloading {} engine… {percent}%", connector.tool);
                    }
                },
            ) {
                Ok(path) => {
                    println!("\n{} engine installed: {}", connector.tool, path.display());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("login") => {
            if let Some(code) = args.get(2) {
                match connector.finish_login(code, None) {
                    Ok(acc) => {
                        println!(
                            "Signed in to {} ({}).",
                            connector.store.label(),
                            acc.username.as_deref().unwrap_or("ok")
                        );
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        ExitCode::FAILURE
                    }
                }
            } else {
                let command = match connector.store {
                    omniplay_core::model::Store::Epic => connector.cmd(&["auth"]),
                    omniplay_core::model::Store::Amazon => connector.cmd(&["auth", "--login"]),
                    _ => connector.cmd(&["auth"]),
                };
                println!("Running: {}", command.display());
                match command.run() {
                    Ok(out) => {
                        print!("{out}");
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        ExitCode::FAILURE
                    }
                }
            }
        }
        Some("install") | Some("launch") => {
            let Some(id) = args.get(2) else {
                usage();
                return ExitCode::from(2);
            };
            let root = omniplay_core::config::AppConfig::load().install_root();
            let command = if args[1] == "install" {
                connector.install_command(id, &root)
            } else {
                let mut game = omniplay_core::model::Game::new(connector.store, id, id);
                game.installed = true;
                match connector.launch_command(
                    &game,
                    &omniplay_core::backends::Compat::None,
                    &Default::default(),
                ) {
                    Some(cmd) => cmd,
                    None => {
                        eprintln!("error: cannot build launch command for {id}");
                        return ExitCode::FAILURE;
                    }
                }
            };
            println!("Running: {}", command.display());
            match command.run() {
                Ok(out) => {
                    print!("{out}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        _ => {
            usage();
            ExitCode::from(2)
        }
    }
}

fn cmd_protondb(args: &[String]) -> ExitCode {
    let Some(appid) = args.first().and_then(|a| a.parse::<u64>().ok()) else {
        usage();
        return ExitCode::from(2);
    };
    match metadata::fetch_protondb(appid) {
        Ok(rating) => {
            println!(
                "ProtonDB: {} ({} reports)",
                rating.tier, rating.total_reports
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_cover(args: &[String]) -> ExitCode {
    if args.is_empty() {
        usage();
        return ExitCode::from(2);
    }
    let Ok(key) = std::env::var("OMNIPLAY_STEAMGRIDDB_KEY") else {
        eprintln!("error: OMNIPLAY_STEAMGRIDDB_KEY is not set");
        return ExitCode::FAILURE;
    };
    match metadata::fetch_steamgriddb_cover(&key, &args.join(" ")) {
        Ok(Some(url)) => {
            println!("{url}");
            ExitCode::SUCCESS
        }
        Ok(None) => {
            println!("No cover found.");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_stores() -> ExitCode {
    for store in [
        Store::Steam,
        Store::Epic,
        Store::Gog,
        Store::Amazon,
        Store::Itch,
        Store::Ea,
        Store::Ubisoft,
        Store::Xbox,
        Store::BattleNet,
        Store::Manual,
    ] {
        println!("{:<24} {:?}", store.label(), store.integration());
    }
    ExitCode::SUCCESS
}

fn cmd_export(args: &[String]) -> ExitCode {
    let Some(path) = args.first() else {
        usage();
        return ExitCode::from(2);
    };
    let (library, errors) = scan_all();
    for (store, error) in errors {
        eprintln!("note: {}: {}", store.label(), error);
    }
    let html = export::library_page_html(&library, "OmniPlay user");
    match std::fs::write(path, html) {
        Ok(()) => {
            println!("Exported {} game(s) to {path}", library.games.len());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_update(args: &[String]) -> ExitCode {
    if args.first().map(String::as_str) != Some("check") {
        usage();
        return ExitCode::from(2);
    }
    let mut channel = Channel::Stable;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--channel" && i + 1 < args.len() {
            channel = Channel::parse(&args[i + 1]);
            i += 2;
        } else {
            i += 1;
        }
    }
    let current = env!("CARGO_PKG_VERSION");
    println!("OmniPlay {current} ({} channel)", channel.as_str());
    match updates::check(current, channel) {
        Ok(Decision::UpToDate { .. }) => {
            println!("Up to date.");
            ExitCode::SUCCESS
        }
        Ok(Decision::UpdateAvailable { version, .. }) => {
            println!("Update available: {version}. Install it from Settings \u{2192} Updates in the launcher.");
            ExitCode::SUCCESS
        }
        Ok(Decision::ManualOnly {
            version,
            release_url,
            ..
        }) => {
            println!("Version {version} is out, but it has no signed updater manifest.");
            println!("Download it manually: {release_url}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
