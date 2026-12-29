//! Emulation / ROM library: a "store" backend that turns the user's own
//! ROM folders into unified library entries.
//!
//! OmniPlay never bundles or downloads ROMs, BIOS files or keys. It
//! only scans folders the user adds, detects emulators already
//! installed on the machine, and tells the user which BIOS files are
//! missing when a system requires them. Box art comes from the public
//! libretro-thumbnails server and is cached locally.

use crate::emulators::{rom_title, System};
use crate::model::{Game, LaunchKind, Store};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// Systems offered by the ROM library, in display order.
pub const LIBRARY_SYSTEMS: &[System] = &[
    System::Nes,
    System::Snes,
    System::Nintendo64,
    System::GameBoy,
    System::GameBoyColor,
    System::GameBoyAdvance,
    System::NintendoDs,
    System::Genesis,
    System::PlayStation1,
    System::PlayStation2,
    System::Psp,
    System::GameCube,
    System::Wii,
    System::Switch,
    System::Arcade,
];

/// Stable lowercase id for a system (used in settings keys and UI).
pub fn system_id(system: System) -> &'static str {
    match system {
        System::Nes => "nes",
        System::Snes => "snes",
        System::GameBoy => "gb",
        System::GameBoyColor => "gbc",
        System::GameBoyAdvance => "gba",
        System::NintendoDs => "nds",
        System::Nintendo3Ds => "3ds",
        System::Nintendo64 => "n64",
        System::GameCube => "gc",
        System::Wii => "wii",
        System::WiiU => "wiiu",
        System::Switch => "switch",
        System::Genesis => "genesis",
        System::Dreamcast => "dreamcast",
        System::PlayStation1 => "ps1",
        System::PlayStation2 => "ps2",
        System::PlayStation3 => "ps3",
        System::Psp => "psp",
        System::PsVita => "vita",
        System::Xbox => "xbox",
        System::Xbox360 => "xbox360",
        System::Arcade => "arcade",
        System::Unknown => "unknown",
    }
}

/// Parse a system id such as `snes` or `ps2`.
pub fn system_from_id(id: &str) -> Option<System> {
    LIBRARY_SYSTEMS
        .iter()
        .copied()
        .find(|s| system_id(*s) == id.trim().to_lowercase())
}

/// Short badge text shown on library tiles.
pub fn system_badge(system: System) -> &'static str {
    match system {
        System::Nes => "NES",
        System::Snes => "SNES",
        System::Nintendo64 => "N64",
        System::GameBoy => "GB",
        System::GameBoyColor => "GBC",
        System::GameBoyAdvance => "GBA",
        System::NintendoDs => "NDS",
        System::Genesis => "Mega Drive",
        System::PlayStation1 => "PS1",
        System::PlayStation2 => "PS2",
        System::Psp => "PSP",
        System::GameCube => "GameCube",
        System::Wii => "Wii",
        System::Switch => "Switch",
        System::Arcade => "Arcade",
        other => other.label(),
    }
}

fn normalize_folder(name: &str) -> String {
    let cleaned: String = name
        .to_lowercase()
        .chars()
        .map(|c| if matches!(c, '_' | '-' | '.') { ' ' } else { c })
        .collect();
    let mut words: Vec<&str> = cleaned.split_whitespace().collect();
    // Drop a leading manufacturer prefix ("Sony PlayStation 2", "Nintendo SNES").
    if words.len() > 1 && matches!(words[0], "sony" | "nintendo" | "sega") {
        words.remove(0);
    }
    words.join(" ")
}

/// Map a folder name to a system. Accepts short ids (`snes`, `ps2`),
/// full names (`Super Nintendo`, `Sega Mega Drive`) and common
/// No-Intro / libretro playlist style names.
pub fn system_from_folder(name: &str) -> Option<System> {
    Some(match normalize_folder(name).as_str() {
        "nes" | "nintendo entertainment system" | "famicom" | "fc" => System::Nes,
        "snes"
        | "sfc"
        | "super nintendo"
        | "super nintendo entertainment system"
        | "super famicom" => System::Snes,
        "n64" | "nintendo 64" | "nintendo64" => System::Nintendo64,
        "gb" | "game boy" | "gameboy" => System::GameBoy,
        "gbc" | "game boy color" | "gameboy color" => System::GameBoyColor,
        "gba" | "game boy advance" | "gameboy advance" => System::GameBoyAdvance,
        "nds" | "ds" | "nintendo ds" => System::NintendoDs,
        "3ds" | "n3ds" | "nintendo 3ds" => System::Nintendo3Ds,
        "genesis" | "megadrive" | "mega drive" | "md" | "smd" | "genesis mega drive" => {
            System::Genesis
        }
        "ps1" | "psx" | "playstation" | "playstation 1" | "ps one" | "psone" => {
            System::PlayStation1
        }
        "ps2" | "playstation 2" | "playstation2" => System::PlayStation2,
        "ps3" | "playstation 3" => System::PlayStation3,
        "psp" | "playstation portable" => System::Psp,
        "vita" | "psvita" | "ps vita" => System::PsVita,
        "gc" | "gamecube" | "game cube" | "ngc" => System::GameCube,
        "wii" => System::Wii,
        "wiiu" | "wii u" => System::WiiU,
        "switch" | "nx" => System::Switch,
        "dreamcast" | "dc" => System::Dreamcast,
        "xbox" => System::Xbox,
        "xbox360" | "xbox 360" | "x360" => System::Xbox360,
        "arcade" | "mame" | "fbneo" | "fba" | "final burn neo" | "neo geo" | "neogeo" => {
            System::Arcade
        }
        _ => return None,
    })
}

/// Extensions that identify exactly one system.
fn unambiguous_extension(ext: &str) -> Option<System> {
    Some(match ext {
        "nes" | "fds" | "unf" | "unif" => System::Nes,
        "sfc" | "smc" | "swc" | "fig" => System::Snes,
        "n64" | "z64" | "v64" => System::Nintendo64,
        "gb" | "sgb" => System::GameBoy,
        "gbc" => System::GameBoyColor,
        "gba" | "agb" => System::GameBoyAdvance,
        "nds" | "dsi" | "srl" => System::NintendoDs,
        "md" | "gen" | "smd" | "68k" => System::Genesis,
        "pbp" => System::PlayStation1,
        "cso" => System::Psp,
        "gcm" => System::GameCube,
        "wbfs" => System::Wii,
        "nsp" | "xci" | "nro" | "nsz" | "xcz" => System::Switch,
        _ => return None,
    })
}

/// Extensions shared by several disc/archive based systems; the folder
/// name decides, otherwise a sensible fallback applies.
fn ambiguous_fallback(ext: &str) -> Option<Option<System>> {
    Some(match ext {
        "cue" | "chd" => Some(System::PlayStation1),
        "iso" => Some(System::Psp),
        "zip" | "7z" => Some(System::Arcade),
        "rvz" | "gcz" | "ciso" => Some(System::GameCube),
        "bin" | "img" | "m3u" => None,
        _ => return None,
    })
}

/// Decide the system of a ROM from its extension and an optional
/// folder hint (nearest ancestor folder that names a system).
pub fn detect_system(path: &Path, folder_hint: Option<System>) -> Option<System> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    if let Some(s) = unambiguous_extension(&ext) {
        // Game Boy Color dumps are sometimes kept as `.gb`; trust a GBC folder.
        if s == System::GameBoy && folder_hint == Some(System::GameBoyColor) {
            return Some(System::GameBoyColor);
        }
        return Some(s);
    }
    let fallback = ambiguous_fallback(&ext)?;
    if let Some(hint) = folder_hint {
        return Some(hint);
    }
    // `.bin` / `.img` / `.m3u` only count as ROMs when the folder names a
    // system, otherwise they are most likely data files or cue tracks.
    fallback
}

/// A ROM found on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RomFile {
    /// Stable library id: `emulation:<system>:<hash of path>`.
    pub id: String,
    pub title: String,
    /// Original file stem, used for libretro thumbnail lookup.
    pub file_stem: String,
    pub system: System,
    pub path: PathBuf,
    /// Local cover next to the ROM, when present.
    pub local_cover: Option<PathBuf>,
}

/// FNV-1a 64-bit hash, stable across runs and platforms.
fn stable_hash(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

pub fn rom_id(system: System, path: &Path) -> String {
    format!(
        "emulation:{}:{}",
        system_id(system),
        stable_hash(&path.to_string_lossy())
    )
}

const MAX_DEPTH: usize = 6;

/// Scan one ROM folder recursively (bounded depth) into ROM entries.
pub fn scan_folder(folder: &Path) -> Vec<RomFile> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    scan_dir(folder, None, 0, &mut out, &mut seen);
    out.sort_by_key(|r| r.title.to_lowercase());
    out
}

/// Scan every configured ROM folder.
pub fn scan_folders(folders: &[String]) -> Vec<RomFile> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for folder in folders {
        let path = Path::new(folder.trim());
        if folder.trim().is_empty() || !path.is_dir() {
            continue;
        }
        scan_dir(path, None, 0, &mut out, &mut seen);
    }
    out.sort_by_key(|r| r.title.to_lowercase());
    out.dedup_by(|a, b| a.path == b.path);
    out
}

fn ext_is(path: &Path, ext: &str) -> bool {
    path.extension()
        .is_some_and(|e| e.to_string_lossy().eq_ignore_ascii_case(ext))
}

fn scan_dir(
    dir: &Path,
    hint: Option<System>,
    depth: usize,
    out: &mut Vec<RomFile>,
    seen: &mut HashSet<PathBuf>,
) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let entries: Vec<PathBuf> = read.flatten().map(|e| e.path()).collect();
    let cue_stems: HashSet<String> = entries
        .iter()
        .filter(|p| ext_is(p, "cue"))
        .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase()))
        .collect();
    let has_m3u = entries.iter().any(|p| ext_is(p, "m3u"));

    for path in &entries {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        // Never follow symlinks (loop / escape safety).
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            if depth + 1 > MAX_DEPTH {
                continue;
            }
            let lower = name.to_lowercase();
            if matches!(
                lower.as_str(),
                "bios" | "saves" | "savestates" | "states" | "media" | "covers" | "images"
            ) {
                continue;
            }
            let child_hint = system_from_folder(name).or(hint);
            scan_dir(path, child_hint, depth + 1, out, seen);
            continue;
        }
        if !meta.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let stem = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        // A cue sheet already represents its .bin tracks.
        if matches!(ext.as_str(), "bin" | "img") && cue_stems.contains(&stem.to_lowercase()) {
            continue;
        }
        // Multi-disc sets referenced by an .m3u are launched through it.
        if has_m3u && ext != "m3u" && stem.to_lowercase().contains("disc") {
            continue;
        }
        let Some(system) = detect_system(path, hint) else {
            continue;
        };
        if !seen.insert(path.clone()) {
            continue;
        }
        let local_cover = ["png", "jpg", "jpeg", "webp"].iter().find_map(|img| {
            let c = path.with_extension(img);
            c.is_file().then_some(c)
        });
        out.push(RomFile {
            id: rom_id(system, path),
            title: rom_title(path),
            file_stem: stem,
            system,
            path: path.clone(),
            local_cover,
        });
    }
}

/// True when `path` is an existing file inside one of `folders`
/// (after resolving symlinks and `..`). Used before launching
/// anything addressed by a ROM path coming from the UI.
pub fn is_safe_rom_path(path: &Path, folders: &[String]) -> bool {
    let Ok(real) = path.canonicalize() else {
        return false;
    };
    if !real.is_file() {
        return false;
    }
    folders.iter().any(|folder| {
        let folder = folder.trim();
        if folder.is_empty() {
            return false;
        }
        Path::new(folder)
            .canonicalize()
            .map(|root| real.starts_with(&root))
            .unwrap_or(false)
    })
}

// ---------------------------------------------------------------------
// Emulator detection
// ---------------------------------------------------------------------

/// How an emulator is started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "kind")]
pub enum EmuTarget {
    /// Native executable.
    Native { path: PathBuf },
    /// Flatpak application id (Linux).
    Flatpak { app_id: String },
    /// macOS application bundle.
    MacApp { bundle: PathBuf },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetectedEmulator {
    pub id: String,
    pub name: String,
    pub target: EmuTarget,
    pub systems: Vec<System>,
    /// RetroArch cores found for this install (`core name` -> path).
    pub cores: BTreeMap<String, PathBuf>,
    /// RetroArch `system` directory (BIOS files), when known.
    pub system_dir: Option<PathBuf>,
    pub source: String,
}

impl DetectedEmulator {
    pub fn is_retroarch(&self) -> bool {
        self.id == "retroarch"
    }
}

struct Spec {
    id: &'static str,
    name: &'static str,
    bins: &'static [&'static str],
    flatpak: Option<&'static str>,
    mac_app: Option<&'static str>,
    win_dirs: &'static [&'static str],
    win_exe: &'static [&'static str],
    systems: &'static [System],
}

const SPECS: &[Spec] = &[
    Spec {
        id: "retroarch",
        name: "RetroArch",
        bins: &["retroarch"],
        flatpak: Some("org.libretro.RetroArch"),
        mac_app: Some("RetroArch.app"),
        win_dirs: &["RetroArch-Win64", "RetroArch", "RetroArch-Win32"],
        win_exe: &["retroarch.exe"],
        systems: &[
            System::Nes,
            System::Snes,
            System::Nintendo64,
            System::GameBoy,
            System::GameBoyColor,
            System::GameBoyAdvance,
            System::NintendoDs,
            System::Genesis,
            System::PlayStation1,
            System::PlayStation2,
            System::Psp,
            System::Arcade,
        ],
    },
    Spec {
        id: "dolphin",
        name: "Dolphin",
        bins: &["dolphin-emu", "dolphin", "Dolphin"],
        flatpak: Some("org.DolphinEmu.dolphin-emu"),
        mac_app: Some("Dolphin.app"),
        win_dirs: &["Dolphin", "Dolphin-x64"],
        win_exe: &["Dolphin.exe"],
        systems: &[System::GameCube, System::Wii],
    },
    Spec {
        id: "pcsx2",
        name: "PCSX2",
        bins: &["pcsx2-qt", "pcsx2", "PCSX2"],
        flatpak: Some("net.pcsx2.PCSX2"),
        mac_app: Some("PCSX2.app"),
        win_dirs: &["PCSX2"],
        win_exe: &["pcsx2-qt.exe", "pcsx2.exe"],
        systems: &[System::PlayStation2],
    },
    Spec {
        id: "duckstation",
        name: "DuckStation",
        bins: &["duckstation-qt", "duckstation", "DuckStation"],
        flatpak: Some("org.duckstation.DuckStation"),
        mac_app: Some("DuckStation.app"),
        win_dirs: &["DuckStation"],
        win_exe: &[
            "duckstation-qt-x64-ReleaseLTCG.exe",
            "duckstation-qt.exe",
            "duckstation.exe",
        ],
        systems: &[System::PlayStation1],
    },
    Spec {
        id: "ppsspp",
        name: "PPSSPP",
        bins: &["ppsspp", "PPSSPPSDL", "PPSSPPQt", "PPSSPPWindows64"],
        flatpak: Some("org.ppsspp.PPSSPP"),
        mac_app: Some("PPSSPP.app"),
        win_dirs: &["PPSSPP"],
        win_exe: &["PPSSPPWindows64.exe", "PPSSPPWindows.exe"],
        systems: &[System::Psp],
    },
    Spec {
        id: "melonds",
        name: "melonDS",
        bins: &["melonDS", "melonds"],
        flatpak: Some("net.kuribo64.melonDS"),
        mac_app: Some("melonDS.app"),
        win_dirs: &["melonDS"],
        win_exe: &["melonDS.exe"],
        systems: &[System::NintendoDs],
    },
    Spec {
        id: "mgba",
        name: "mGBA",
        bins: &["mgba-qt", "mgba", "mGBA"],
        flatpak: Some("io.mgba.mGBA"),
        mac_app: Some("mGBA.app"),
        win_dirs: &["mGBA"],
        win_exe: &["mGBA.exe"],
        systems: &[
            System::GameBoy,
            System::GameBoyColor,
            System::GameBoyAdvance,
        ],
    },
    Spec {
        id: "snes9x",
        name: "Snes9x",
        bins: &["snes9x-gtk", "snes9x", "snes9x-qt"],
        flatpak: Some("com.snes9x.Snes9x"),
        mac_app: Some("Snes9x.app"),
        win_dirs: &["Snes9x"],
        win_exe: &["snes9x-x64.exe", "snes9x.exe"],
        systems: &[System::Snes],
    },
    Spec {
        id: "mesen",
        name: "Mesen",
        bins: &["mesen", "Mesen"],
        flatpak: None,
        mac_app: None,
        win_dirs: &["Mesen"],
        win_exe: &["Mesen.exe"],
        systems: &[System::Nes],
    },
    Spec {
        id: "mame",
        name: "MAME",
        bins: &["mame", "mame64"],
        flatpak: Some("org.mamedev.MAME"),
        mac_app: None,
        win_dirs: &["MAME"],
        win_exe: &["mame.exe"],
        systems: &[System::Arcade],
    },
    Spec {
        id: "ryujinx",
        name: "Ryujinx",
        bins: &["Ryujinx", "ryujinx"],
        flatpak: None,
        mac_app: Some("Ryujinx.app"),
        win_dirs: &["Ryujinx"],
        win_exe: &["Ryujinx.exe"],
        systems: &[System::Switch],
    },
    Spec {
        id: "eden",
        name: "Eden",
        bins: &["eden", "Eden"],
        flatpak: None,
        mac_app: None,
        win_dirs: &["Eden"],
        win_exe: &["eden.exe"],
        systems: &[System::Switch],
    },
    Spec {
        id: "sudachi",
        name: "Sudachi",
        bins: &["sudachi", "Sudachi"],
        flatpak: None,
        mac_app: None,
        win_dirs: &["Sudachi"],
        win_exe: &["sudachi.exe"],
        systems: &[System::Switch],
    },
    Spec {
        id: "citron",
        name: "Citron",
        bins: &["citron", "Citron"],
        flatpak: None,
        mac_app: None,
        win_dirs: &["Citron"],
        win_exe: &["citron.exe"],
        systems: &[System::Switch],
    },
];

/// Preferred emulator order per system (standalone first where it is
/// the reference emulator, RetroArch otherwise).
pub fn preferred_order(system: System) -> &'static [&'static str] {
    match system {
        System::GameCube | System::Wii => &["dolphin", "retroarch"],
        System::PlayStation2 => &["pcsx2", "retroarch"],
        System::PlayStation1 => &["duckstation", "retroarch"],
        System::Psp => &["ppsspp", "retroarch"],
        System::NintendoDs => &["melonds", "retroarch"],
        System::Switch => &["ryujinx", "eden", "sudachi", "citron"],
        System::GameBoy | System::GameBoyColor | System::GameBoyAdvance => &["retroarch", "mgba"],
        System::Snes => &["retroarch", "snes9x"],
        System::Nes => &["retroarch", "mesen"],
        System::Arcade => &["retroarch", "mame"],
        _ => &["retroarch"],
    }
}

/// RetroArch cores per system, best first.
pub fn retroarch_cores(system: System) -> &'static [&'static str] {
    match system {
        System::Nes => &["mesen", "nestopia", "fceumm", "quicknes"],
        System::Snes => &["snes9x", "bsnes", "bsnes_mercury_balanced"],
        System::Nintendo64 => &["mupen64plus_next", "parallel_n64"],
        System::GameBoy | System::GameBoyColor => &["gambatte", "mgba", "sameboy", "gearboy"],
        System::GameBoyAdvance => &["mgba", "vba_next", "vbam"],
        System::NintendoDs => &["melondsds", "melonds", "desmume"],
        System::Genesis => &["genesis_plus_gx", "picodrive"],
        System::PlayStation1 => &[
            "swanstation",
            "pcsx_rearmed",
            "mednafen_psx_hw",
            "mednafen_psx",
        ],
        System::PlayStation2 => &["pcsx2", "play"],
        System::Psp => &["ppsspp"],
        System::GameCube | System::Wii => &["dolphin"],
        System::Arcade => &["fbneo", "mame", "mame2003_plus"],
        _ => &[],
    }
}

/// Filesystem view used for detection, injectable for tests.
pub struct DetectEnv {
    pub os: &'static str,
    pub home: Option<PathBuf>,
    pub path_dirs: Vec<PathBuf>,
    pub flatpak_roots: Vec<PathBuf>,
    /// Roots such as `C:\Program Files` that hold emulator folders.
    pub program_roots: Vec<PathBuf>,
    /// Inside a Flatpak sandbox, host apps are reached with `flatpak-spawn --host`.
    pub sandboxed: bool,
}

impl DetectEnv {
    pub fn current() -> Self {
        let home = crate::steam::home_dir();
        let path_dirs = std::env::var_os("PATH")
            .map(|p| std::env::split_paths(&p).collect())
            .unwrap_or_default();
        let mut flatpak_roots = vec![PathBuf::from("/var/lib/flatpak/app")];
        if let Some(h) = &home {
            flatpak_roots.insert(0, h.join(".local/share/flatpak/app"));
        }
        let mut program_roots: Vec<PathBuf> = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
            .iter()
            .filter_map(|k| std::env::var_os(k).map(PathBuf::from))
            .collect();
        if cfg!(target_os = "windows") {
            program_roots.push(PathBuf::from("C:\\"));
            if let Some(h) = &home {
                program_roots.push(h.join("Documents"));
            }
        }
        DetectEnv {
            os: if cfg!(target_os = "windows") {
                "windows"
            } else if cfg!(target_os = "macos") {
                "macos"
            } else {
                "linux"
            },
            home,
            path_dirs,
            flatpak_roots,
            program_roots,
            sandboxed: Path::new("/.flatpak-info").exists(),
        }
    }
}

fn exe_names(bin: &str, os: &str) -> Vec<String> {
    if os == "windows" {
        vec![format!("{bin}.exe"), bin.to_string()]
    } else {
        vec![bin.to_string()]
    }
}

fn retroarch_dirs(env: &DetectEnv, target: &EmuTarget) -> (Vec<PathBuf>, Option<PathBuf>) {
    let mut cores = Vec::new();
    let home = env.home.clone().unwrap_or_default();
    let system = match target {
        EmuTarget::Flatpak { .. } => {
            let base = home.join(".var/app/org.libretro.RetroArch/config/retroarch");
            cores.push(base.join("cores"));
            Some(base.join("system"))
        }
        EmuTarget::Native { path } if env.os == "windows" => {
            let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
            cores.push(dir.join("cores"));
            Some(dir.join("system"))
        }
        EmuTarget::Native { .. } => {
            cores.push(home.join(".config/retroarch/cores"));
            cores.push(PathBuf::from("/usr/lib/libretro"));
            cores.push(PathBuf::from("/usr/lib64/libretro"));
            cores.push(PathBuf::from("/usr/lib/x86_64-linux-gnu/libretro"));
            Some(home.join(".config/retroarch/system"))
        }
        EmuTarget::MacApp { .. } => {
            let base = home.join("Library/Application Support/RetroArch");
            cores.push(base.join("cores"));
            Some(base.join("system"))
        }
    };
    (cores, system)
}

fn core_extension(os: &str) -> &'static str {
    match os {
        "windows" => "dll",
        "macos" => "dylib",
        _ => "so",
    }
}

/// List RetroArch cores (`<name>_libretro.<ext>`) in the given dirs.
pub fn list_cores(dirs: &[PathBuf], os: &str) -> BTreeMap<String, PathBuf> {
    let mut cores = BTreeMap::new();
    let suffix = format!("_libretro.{}", core_extension(os));
    for dir in dirs {
        let Ok(read) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in read.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if let Some(core) = name.strip_suffix(&suffix) {
                cores.entry(core.to_string()).or_insert(path);
            }
        }
    }
    cores
}

/// Detect installed emulators for the current machine.
pub fn detect_installed() -> Vec<DetectedEmulator> {
    detect_with(&DetectEnv::current())
}

pub fn detect_with(env: &DetectEnv) -> Vec<DetectedEmulator> {
    let mut found = Vec::new();
    for spec in SPECS {
        let mut target: Option<(EmuTarget, String)> = None;
        // 1. PATH and per-user binary folders.
        let mut dirs = env.path_dirs.clone();
        if let Some(h) = &env.home {
            dirs.push(h.join(".local/bin"));
        }
        'outer: for dir in &dirs {
            for bin in spec.bins {
                for name in exe_names(bin, env.os) {
                    let candidate = dir.join(&name);
                    if candidate.is_file() {
                        target = Some((EmuTarget::Native { path: candidate }, "PATH".into()));
                        break 'outer;
                    }
                }
            }
        }
        // 2. Well-known install locations.
        if target.is_none() {
            if env.os == "windows" {
                'win: for root in &env.program_roots {
                    for sub in spec.win_dirs {
                        for exe in spec.win_exe {
                            let c = root.join(sub).join(exe);
                            if c.is_file() {
                                target =
                                    Some((EmuTarget::Native { path: c }, "Program Files".into()));
                                break 'win;
                            }
                        }
                    }
                }
            } else if env.os == "macos" {
                if let Some(app) = spec.mac_app {
                    let mut candidates = vec![PathBuf::from("/Applications").join(app)];
                    if let Some(h) = &env.home {
                        candidates.push(h.join("Applications").join(app));
                    }
                    if let Some(bundle) = candidates.into_iter().find(|c| c.is_dir()) {
                        target = Some((EmuTarget::MacApp { bundle }, "Applications".into()));
                    }
                }
            } else {
                'nix: for bin in spec.bins {
                    for dir in ["/usr/bin", "/usr/local/bin", "/var/lib/snapd/snap/bin"] {
                        let c = Path::new(dir).join(bin);
                        if c.is_file() {
                            target = Some((EmuTarget::Native { path: c }, dir.into()));
                            break 'nix;
                        }
                    }
                }
            }
        }
        // 3. Flatpak (Linux).
        if target.is_none() && env.os == "linux" {
            if let Some(app_id) = spec.flatpak {
                if env.flatpak_roots.iter().any(|r| r.join(app_id).is_dir()) {
                    target = Some((
                        EmuTarget::Flatpak {
                            app_id: app_id.to_string(),
                        },
                        "Flatpak".into(),
                    ));
                }
            }
        }
        let Some((target, source)) = target else {
            continue;
        };
        let (cores, system_dir) = if spec.id == "retroarch" {
            let (dirs, system) = retroarch_dirs(env, &target);
            (list_cores(&dirs, env.os), system)
        } else {
            (BTreeMap::new(), None)
        };
        found.push(DetectedEmulator {
            id: spec.id.to_string(),
            name: spec.name.to_string(),
            target,
            systems: spec.systems.to_vec(),
            cores,
            system_dir,
            source,
        });
    }
    found
}

// ---------------------------------------------------------------------
// Settings: per-system defaults and per-game overrides
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmulatorChoice {
    pub emulator: String,
    pub core: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmulationSettings {
    /// system id -> default emulator/core.
    pub system_defaults: HashMap<String, EmulatorChoice>,
    /// library game id -> override.
    pub game_overrides: HashMap<String, EmulatorChoice>,
    /// Disable box art downloads from libretro-thumbnails.
    pub artwork_disabled: bool,
}

impl EmulationSettings {
    pub fn path() -> PathBuf {
        crate::config_dir().join("emulation.json")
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
        let text = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, text)
    }

    /// Game override, then system default.
    pub fn choice_for(&self, game_id: &str, system: System) -> Option<&EmulatorChoice> {
        self.game_overrides
            .get(game_id)
            .filter(|c| !c.emulator.is_empty())
            .or_else(|| {
                self.system_defaults
                    .get(system_id(system))
                    .filter(|c| !c.emulator.is_empty())
            })
    }
}

// ---------------------------------------------------------------------
// Command building
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RomLaunch {
    pub program: String,
    pub args: Vec<String>,
    pub emulator: String,
    pub core: Option<String>,
}

fn pick_core(
    emu: &DetectedEmulator,
    system: System,
    wanted: Option<&str>,
) -> Result<(String, PathBuf), String> {
    if let Some(w) = wanted.filter(|w| !w.is_empty()) {
        // Core names are plain identifiers; never accept path pieces.
        if !w.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(format!("Invalid RetroArch core name '{w}'."));
        }
        return emu
            .cores
            .get(w)
            .map(|p| (w.to_string(), p.clone()))
            .ok_or_else(|| {
                format!(
                    "RetroArch core '{w}' is not installed. Install it from RetroArch > Online Updater > Core Downloader."
                )
            });
    }
    for core in retroarch_cores(system) {
        if let Some(p) = emu.cores.get(*core) {
            return Ok((core.to_string(), p.clone()));
        }
    }
    Err(format!(
        "No RetroArch core installed for {}. Install one (e.g. {}) from RetroArch > Online Updater > Core Downloader.",
        system.label(),
        retroarch_cores(system)
            .first()
            .copied()
            .unwrap_or("a compatible core")
    ))
}

fn emulator_args(
    emu: &DetectedEmulator,
    system: System,
    rom: &Path,
    core: Option<&str>,
) -> Result<(Vec<String>, Option<String>), String> {
    let rom_s = rom.to_string_lossy().to_string();
    Ok(match emu.id.as_str() {
        "retroarch" => {
            let (name, path) = pick_core(emu, system, core)?;
            (
                vec![
                    "-f".into(),
                    "-L".into(),
                    path.to_string_lossy().to_string(),
                    rom_s,
                ],
                Some(name),
            )
        }
        "dolphin" => (vec!["-b".into(), "-e".into(), rom_s], None),
        "pcsx2" => (vec!["-fullscreen".into(), "--".into(), rom_s], None),
        "duckstation" => (
            vec!["-batch".into(), "-fullscreen".into(), "--".into(), rom_s],
            None,
        ),
        "ppsspp" => (vec!["--fullscreen".into(), rom_s], None),
        "mame" => {
            // MAME wants the romset short name plus a rompath.
            let stem = rom
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            let dir = rom
                .parent()
                .map(|d| d.to_string_lossy().to_string())
                .unwrap_or_default();
            (
                vec!["-rompath".into(), dir, "-skip_gameinfo".into(), stem],
                None,
            )
        }
        "ryujinx" | "eden" | "sudachi" | "citron" => (vec!["-f".into(), "-g".into(), rom_s], None),
        _ => (vec![rom_s], None),
    })
}

/// Build the launch command for `rom`, honoring the per-game override,
/// then the per-system default, then the preferred installed emulator.
pub fn build_launch(
    rom: &RomFile,
    emulators: &[DetectedEmulator],
    settings: &EmulationSettings,
    sandboxed: bool,
) -> Result<RomLaunch, String> {
    let candidates: Vec<&DetectedEmulator> = emulators
        .iter()
        .filter(|e| e.systems.contains(&rom.system))
        .collect();
    let choice = settings.choice_for(&rom.id, rom.system);
    let emu: &DetectedEmulator = if let Some(c) = choice {
        candidates
            .iter()
            .copied()
            .find(|e| e.id == c.emulator)
            .ok_or_else(|| {
                format!(
                    "The selected emulator '{}' for {} is not installed.",
                    c.emulator,
                    rom.system.label()
                )
            })?
    } else {
        preferred_order(rom.system)
            .iter()
            .find_map(|id| candidates.iter().copied().find(|e| e.id == *id))
            .or_else(|| candidates.first().copied())
            .ok_or_else(|| {
                format!(
                    "No installed emulator found for {}. Install {} and try again.",
                    rom.system.label(),
                    preferred_order(rom.system)
                        .first()
                        .copied()
                        .unwrap_or("an emulator")
                )
            })?
    };
    let wanted_core = choice.and_then(|c| c.core.as_deref());
    let (args, core) = emulator_args(emu, rom.system, &rom.path, wanted_core)?;
    let (program, args) = match &emu.target {
        EmuTarget::Native { path } => (path.to_string_lossy().to_string(), args),
        EmuTarget::Flatpak { app_id } => {
            let mut full = vec!["run".to_string(), app_id.clone()];
            full.extend(args);
            if sandboxed {
                full.insert(0, "--host".into());
                ("flatpak-spawn".to_string(), full)
            } else {
                ("flatpak".to_string(), full)
            }
        }
        EmuTarget::MacApp { bundle } => {
            let mut full = vec!["-W".to_string(), "-a".to_string()];
            full.push(bundle.to_string_lossy().to_string());
            full.push("--args".into());
            full.extend(args);
            ("open".to_string(), full)
        }
    };
    Ok(RomLaunch {
        program,
        args,
        emulator: emu.id.clone(),
        core,
    })
}

// ---------------------------------------------------------------------
// BIOS checks (never downloaded)
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BiosStatus {
    pub system: System,
    pub label: String,
    /// Human description of what is needed.
    pub requirement: String,
    pub found: bool,
    /// Folders that were checked.
    pub searched: Vec<String>,
}

fn bios_dirs(system: System, emulators: &[DetectedEmulator], home: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    for emu in emulators.iter().filter(|e| e.systems.contains(&system)) {
        if let Some(s) = &emu.system_dir {
            dirs.push(s.clone());
        }
    }
    if let Some(h) = home {
        match system {
            System::PlayStation1 => {
                dirs.push(h.join(".local/share/duckstation/bios"));
                dirs.push(h.join(".var/app/org.duckstation.DuckStation/data/duckstation/bios"));
                dirs.push(h.join("Documents/DuckStation/bios"));
                dirs.push(h.join("Library/Application Support/DuckStation/bios"));
            }
            System::PlayStation2 => {
                dirs.push(h.join(".config/PCSX2/bios"));
                dirs.push(h.join(".var/app/net.pcsx2.PCSX2/config/PCSX2/bios"));
                dirs.push(h.join("Documents/PCSX2/bios"));
                dirs.push(h.join("Library/Application Support/PCSX2/bios"));
            }
            _ => {}
        }
    }
    dirs.dedup();
    dirs
}

fn dir_files(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .map(|r| {
            r.flatten()
                .filter(|e| e.path().is_file())
                .map(|e| e.file_name().to_string_lossy().to_lowercase())
                .collect()
        })
        .unwrap_or_default()
}

/// BIOS requirements for the given systems (PS1 and PS2 need one).
pub fn bios_status(
    systems: &[System],
    emulators: &[DetectedEmulator],
    home: Option<&Path>,
) -> Vec<BiosStatus> {
    let mut out = Vec::new();
    let mut systems: Vec<System> = systems.to_vec();
    systems.sort_by_key(|s| system_id(*s));
    systems.dedup();
    for system in systems {
        let (requirement, check): (&str, fn(&[String]) -> bool) = match system {
            System::PlayStation1 => (
                "a PlayStation BIOS dump (e.g. scph5501.bin, scph5502.bin or scph1001.bin)",
                |files| {
                    files.iter().any(|f| {
                        (f.starts_with("scph") && f.ends_with(".bin"))
                            || f.starts_with("psxonpsp")
                            || f == "ps1_rom.bin"
                    })
                },
            ),
            System::PlayStation2 => (
                "a PlayStation 2 BIOS dump (e.g. SCPH-70004_BIOS_V12_EUR_200.BIN)",
                |files| {
                    files.iter().any(|f| {
                        f.ends_with(".bin")
                            && (f.contains("scph") || f.contains("ps2") || f.contains("bios"))
                    })
                },
            ),
            _ => continue,
        };
        let dirs = bios_dirs(system, emulators, home);
        let found = dirs.iter().any(|d| check(&dir_files(d)));
        out.push(BiosStatus {
            system,
            label: system.label().to_string(),
            requirement: requirement.to_string(),
            found,
            searched: dirs.iter().map(|d| d.display().to_string()).collect(),
        });
    }
    out
}

// ---------------------------------------------------------------------
// Artwork: libretro-thumbnails
// ---------------------------------------------------------------------

/// libretro playlist (thumbnail repository) name for a system.
pub fn libretro_playlist(system: System) -> Option<&'static str> {
    Some(match system {
        System::Nes => "Nintendo - Nintendo Entertainment System",
        System::Snes => "Nintendo - Super Nintendo Entertainment System",
        System::Nintendo64 => "Nintendo - Nintendo 64",
        System::GameBoy => "Nintendo - Game Boy",
        System::GameBoyColor => "Nintendo - Game Boy Color",
        System::GameBoyAdvance => "Nintendo - Game Boy Advance",
        System::NintendoDs => "Nintendo - Nintendo DS",
        System::Genesis => "Sega - Mega Drive - Genesis",
        System::PlayStation1 => "Sony - PlayStation",
        System::PlayStation2 => "Sony - PlayStation 2",
        System::Psp => "Sony - PlayStation Portable",
        System::GameCube => "Nintendo - GameCube",
        System::Wii => "Nintendo - Wii",
        System::Arcade => "MAME",
        _ => return None,
    })
}

/// Normalize a ROM name the way libretro-thumbnails does: the
/// characters `& * / : ` ` `< > ? \ |` are replaced by `_`.
pub fn normalize_thumbnail_name(name: &str) -> String {
    name.chars()
        .map(|c| {
            if matches!(
                c,
                '&' | '*' | '/' | ':' | '`' | '<' | '>' | '?' | '\\' | '|'
            ) {
                '_'
            } else {
                c
            }
        })
        .collect()
}

fn percent_encode(segment: &str, keep_slash: bool) -> String {
    let mut out = String::new();
    for b in segment.bytes() {
        if b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'_' | b'.' | b'~')
            || (keep_slash && matches!(b, b'/' | b':'))
        {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Candidate thumbnail URLs for a ROM, best first: box art by full
/// file name, then by title without region tags, then title screens
/// and snapshots.
pub fn thumbnail_urls(system: System, file_stem: &str, title: &str) -> Vec<String> {
    let Some(playlist) = libretro_playlist(system) else {
        return Vec::new();
    };
    let mut names = vec![file_stem.to_string()];
    if title != file_stem && !title.is_empty() {
        names.push(title.to_string());
    }
    // Dumps without region tags: try the most common No-Intro suffixes.
    if !file_stem.contains('(') && !title.is_empty() {
        for region in ["(USA)", "(Europe)", "(World)", "(Japan)", "(USA, Europe)"] {
            names.push(format!("{title} {region}"));
        }
    }
    let mut urls = Vec::new();
    for kind in ["Named_Boxarts", "Named_Titles", "Named_Snaps"] {
        for name in &names {
            let normalized = normalize_thumbnail_name(name);
            if normalized.trim().is_empty() || normalized.contains("..") {
                continue;
            }
            urls.push(format!(
                "https://thumbnails.libretro.com/{}/{}/{}.png",
                percent_encode(playlist, false),
                kind,
                percent_encode(&normalized, false)
            ));
            // The query avoids stale cached 404 responses on the CDN.
            let last = urls.len() - 1;
            urls[last].push_str("?v=1");
        }
    }
    urls
}

pub fn artwork_cache_dir() -> PathBuf {
    crate::config_dir().join("rom-artwork")
}

fn cache_file(dir: &Path, rom: &RomFile) -> PathBuf {
    dir.join(system_id(rom.system))
        .join(format!("{}.png", stable_hash(&rom.file_stem)))
}

fn miss_file(dir: &Path, rom: &RomFile) -> PathBuf {
    dir.join(system_id(rom.system))
        .join(format!("{}.miss", stable_hash(&rom.file_stem)))
}

/// `file://` URL for a local image, percent-encoded so the UI accepts it.
pub fn file_url(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let encoded = percent_encode(&text, true);
    if encoded.starts_with('/') {
        format!("file://{encoded}")
    } else {
        format!("file:///{encoded}")
    }
}

/// Cached artwork for a ROM, if already downloaded.
pub fn cached_artwork(dir: &Path, rom: &RomFile) -> Option<PathBuf> {
    let f = cache_file(dir, rom);
    f.is_file().then_some(f)
}

fn looks_like_png(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A])
}

/// Fetch and cache box art for one ROM. Returns the cached file.
/// Network failures are not cached as misses; 404s are remembered for
/// 14 days so repeated scans stay offline-friendly.
pub fn fetch_artwork(dir: &Path, rom: &RomFile) -> Option<PathBuf> {
    if let Some(hit) = cached_artwork(dir, rom) {
        return Some(hit);
    }
    let miss = miss_file(dir, rom);
    if let Ok(meta) = std::fs::metadata(&miss) {
        let fresh = meta
            .modified()
            .ok()
            .and_then(|m| m.elapsed().ok())
            .is_some_and(|age| age.as_secs() < 14 * 24 * 3600);
        if fresh {
            return None;
        }
    }
    let urls = thumbnail_urls(rom.system, &rom.file_stem, &rom.title);
    if urls.is_empty() {
        return None;
    }
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(std::time::Duration::from_secs(10)))
        .http_status_as_error(false)
        .build()
        .new_agent();
    let mut all_missing = true;
    for url in urls {
        let Ok(mut resp) = agent.get(&url).header("User-Agent", "OmniPlay").call() else {
            return None;
        };
        if resp.status().as_u16() == 404 {
            continue;
        }
        if !resp.status().is_success() {
            all_missing = false;
            continue;
        }
        let Ok(bytes) = resp
            .body_mut()
            .with_config()
            .limit(8 * 1024 * 1024)
            .read_to_vec()
        else {
            all_missing = false;
            continue;
        };
        if !looks_like_png(&bytes) {
            continue;
        }
        let target = cache_file(dir, rom);
        if let Some(parent) = target.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if std::fs::write(&target, &bytes).is_ok() {
            let _ = std::fs::remove_file(&miss);
            return Some(target);
        }
    }
    if all_missing {
        if let Some(parent) = miss.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&miss, b"");
    }
    None
}

// ---------------------------------------------------------------------
// Library integration
// ---------------------------------------------------------------------

/// Convert scanned ROMs into unified library entries, attaching local
/// or cached artwork and BIOS notes.
pub fn library_games() -> Vec<Game> {
    let cfg = crate::config::AppConfig::load();
    if cfg.rom_folders.is_empty() {
        return Vec::new();
    }
    let roms = scan_folders(&cfg.rom_folders);
    if roms.is_empty() {
        return Vec::new();
    }
    let emus = detect_installed();
    let systems: Vec<System> = roms.iter().map(|r| r.system).collect();
    let bios = bios_status(&systems, &emus, crate::steam::home_dir().as_deref());
    let cache = artwork_cache_dir();
    roms.iter()
        .map(|rom| {
            let mut game = Game::new(
                Store::Emulation,
                rom.id.trim_start_matches("emulation:"),
                &rom.title,
            );
            game.id = rom.id.clone();
            game.installed = true;
            game.executable = Some(rom.path.clone());
            game.install_dir = rom.path.parent().map(Path::to_path_buf);
            game.launch = LaunchKind::Native;
            game.categories = vec![
                system_id(rom.system).to_string(),
                system_badge(rom.system).to_string(),
            ];
            game.developer = Some(rom.system.label().to_string());
            let cover = rom
                .local_cover
                .clone()
                .or_else(|| cached_artwork(&cache, rom));
            game.cover = cover.as_deref().map(file_url);
            let mut notes = vec![format!(
                "{} ROM. OmniPlay never downloads ROMs or BIOS files.",
                rom.system.label()
            )];
            if let Some(b) = bios.iter().find(|b| b.system == rom.system && !b.found) {
                notes.push(format!("Missing BIOS: {}.", b.requirement));
            }
            if !emus.iter().any(|e| e.systems.contains(&rom.system)) {
                notes.push(format!(
                    "No emulator detected for {}.",
                    system_badge(rom.system)
                ));
            }
            game.note = Some(notes.join(" "));
            game
        })
        .collect()
}

/// Find a scanned ROM by library id, only inside configured folders.
pub fn find_rom(game_id: &str) -> Option<RomFile> {
    let cfg = crate::config::AppConfig::load();
    scan_folders(&cfg.rom_folders)
        .into_iter()
        .find(|r| r.id == game_id && is_safe_rom_path(&r.path, &cfg.rom_folders))
}

/// Resolve the launch command for a library ROM id.
pub fn launch_for_game(game_id: &str) -> Result<(RomFile, RomLaunch), String> {
    let rom = find_rom(game_id).ok_or_else(|| {
        "This ROM is no longer inside a configured ROM folder. Rescan the library.".to_string()
    })?;
    let emus = detect_installed();
    let settings = EmulationSettings::load();
    build_launch(&rom, &emus, &settings, Path::new("/.flatpak-info").exists())
        .map(|launch| (rom, launch))
}

/// Summary for the Console Hub emulation panel.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmulationOverview {
    pub systems: Vec<SystemOverview>,
    pub emulators: Vec<DetectedEmulator>,
    pub bios: Vec<BiosStatus>,
    pub rom_count: usize,
    pub settings: EmulationSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemOverview {
    pub id: String,
    pub label: String,
    pub badge: String,
    pub rom_count: usize,
    /// Emulators installed that support this system.
    pub available: Vec<String>,
    /// RetroArch cores installed for this system.
    pub cores: Vec<String>,
    pub default_emulator: Option<String>,
    pub default_core: Option<String>,
}

pub fn overview() -> EmulationOverview {
    let cfg = crate::config::AppConfig::load();
    let roms = scan_folders(&cfg.rom_folders);
    let emus = detect_installed();
    let settings = EmulationSettings::load();
    let ra_cores = emus
        .iter()
        .find(|e| e.is_retroarch())
        .map(|e| e.cores.clone())
        .unwrap_or_default();
    let systems = LIBRARY_SYSTEMS
        .iter()
        .map(|&system| {
            let default = settings.system_defaults.get(system_id(system));
            SystemOverview {
                id: system_id(system).to_string(),
                label: system.label().to_string(),
                badge: system_badge(system).to_string(),
                rom_count: roms.iter().filter(|r| r.system == system).count(),
                available: emus
                    .iter()
                    .filter(|e| e.systems.contains(&system))
                    .map(|e| e.id.clone())
                    .collect(),
                cores: retroarch_cores(system)
                    .iter()
                    .filter(|c| ra_cores.contains_key(**c))
                    .map(|c| c.to_string())
                    .collect(),
                default_emulator: default.map(|d| d.emulator.clone()),
                default_core: default.and_then(|d| d.core.clone()),
            }
        })
        .collect();
    let present: Vec<System> = roms.iter().map(|r| r.system).collect();
    let bios = bios_status(&present, &emus, crate::steam::home_dir().as_deref());
    EmulationOverview {
        systems,
        emulators: emus,
        bios,
        rom_count: roms.len(),
        settings,
    }
}

/// Per-game emulator options for the Game Detail page.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameEmulatorOptions {
    pub system: String,
    pub badge: String,
    pub available: Vec<String>,
    pub cores: Vec<String>,
    pub game_override: Option<EmulatorChoice>,
    pub system_default: Option<EmulatorChoice>,
    /// Emulator that would be used right now, or the error.
    pub resolved: Result<String, String>,
}

pub fn game_options(game_id: &str) -> Result<GameEmulatorOptions, String> {
    let rom = find_rom(game_id).ok_or_else(|| "Unknown ROM.".to_string())?;
    let emus = detect_installed();
    let settings = EmulationSettings::load();
    let ra_cores = emus
        .iter()
        .find(|e| e.is_retroarch())
        .map(|e| e.cores.clone())
        .unwrap_or_default();
    let sandboxed = Path::new("/.flatpak-info").exists();
    Ok(GameEmulatorOptions {
        system: system_id(rom.system).to_string(),
        badge: system_badge(rom.system).to_string(),
        available: emus
            .iter()
            .filter(|e| e.systems.contains(&rom.system))
            .map(|e| e.id.clone())
            .collect(),
        cores: retroarch_cores(rom.system)
            .iter()
            .filter(|c| ra_cores.contains_key(**c))
            .map(|c| c.to_string())
            .collect(),
        game_override: settings.game_overrides.get(game_id).cloned(),
        system_default: settings.system_defaults.get(system_id(rom.system)).cloned(),
        resolved: build_launch(&rom, &emus, &settings, sandboxed).map(|l| match l.core {
            Some(c) => format!("{} ({c})", l.emulator),
            None => l.emulator,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "omniplay-emu-{name}-{}-{}",
            std::process::id(),
            stable_hash(name)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn detects_systems_by_extension_and_folder() {
        assert_eq!(detect_system(Path::new("a.sfc"), None), Some(System::Snes));
        assert_eq!(
            detect_system(Path::new("a.GBA"), None),
            Some(System::GameBoyAdvance)
        );
        assert_eq!(
            detect_system(Path::new("a.gbc"), None),
            Some(System::GameBoyColor)
        );
        assert_eq!(
            detect_system(Path::new("a.gb"), Some(System::GameBoyColor)),
            Some(System::GameBoyColor)
        );
        assert_eq!(
            detect_system(Path::new("a.z64"), None),
            Some(System::Nintendo64)
        );
        assert_eq!(
            detect_system(Path::new("a.md"), None),
            Some(System::Genesis)
        );
        assert_eq!(
            detect_system(Path::new("a.nsp"), None),
            Some(System::Switch)
        );
        // Ambiguous disc images follow the folder.
        assert_eq!(
            detect_system(Path::new("a.iso"), Some(System::PlayStation2)),
            Some(System::PlayStation2)
        );
        assert_eq!(
            detect_system(Path::new("a.iso"), Some(System::GameCube)),
            Some(System::GameCube)
        );
        assert_eq!(detect_system(Path::new("a.iso"), None), Some(System::Psp));
        assert_eq!(
            detect_system(Path::new("a.chd"), Some(System::PlayStation2)),
            Some(System::PlayStation2)
        );
        assert_eq!(
            detect_system(Path::new("a.zip"), Some(System::Snes)),
            Some(System::Snes)
        );
        assert_eq!(
            detect_system(Path::new("a.zip"), None),
            Some(System::Arcade)
        );
        // .bin only with a system folder.
        assert_eq!(detect_system(Path::new("a.bin"), None), None);
        assert_eq!(
            detect_system(Path::new("a.bin"), Some(System::Genesis)),
            Some(System::Genesis)
        );
        assert_eq!(
            detect_system(Path::new("readme.txt"), Some(System::Nes)),
            None
        );
    }

    #[test]
    fn folder_names_map_to_systems() {
        assert_eq!(system_from_folder("Super Nintendo"), Some(System::Snes));
        assert_eq!(system_from_folder("sega_mega-drive"), Some(System::Genesis));
        assert_eq!(
            system_from_folder("Game Boy Color"),
            Some(System::GameBoyColor)
        );
        assert_eq!(
            system_from_folder("Sony - PlayStation 2"),
            Some(System::PlayStation2)
        );
        assert_eq!(
            system_from_folder("Nintendo - Game Boy Advance"),
            Some(System::GameBoyAdvance)
        );
        assert_eq!(
            system_from_folder("PlayStation 2"),
            Some(System::PlayStation2)
        );
        assert_eq!(system_from_folder("PSX"), Some(System::PlayStation1));
        assert_eq!(system_from_folder("MAME"), Some(System::Arcade));
        assert_eq!(
            system_from_folder("Nintendo GameCube"),
            Some(System::GameCube)
        );
        assert_eq!(system_from_folder("documents"), None);
    }

    #[test]
    fn scans_nested_folders_and_skips_cue_tracks() {
        let dir = temp("scan");
        std::fs::create_dir_all(dir.join("Sony/ps2")).unwrap();
        std::fs::create_dir_all(dir.join("ps1")).unwrap();
        std::fs::create_dir_all(dir.join("bios")).unwrap();
        std::fs::write(dir.join("Sony/ps2/Shadow (USA).iso"), b"x").unwrap();
        std::fs::write(dir.join("ps1/Game (USA).cue"), b"x").unwrap();
        std::fs::write(dir.join("ps1/Game (USA).bin"), b"x").unwrap();
        std::fs::write(dir.join("bios/scph5501.bin"), b"x").unwrap();
        std::fs::write(dir.join("Zelda (USA).sfc"), b"x").unwrap();
        std::fs::write(dir.join("Zelda (USA).png"), b"x").unwrap();
        let roms = scan_folder(&dir);
        let mut got: Vec<(String, System)> =
            roms.iter().map(|r| (r.title.clone(), r.system)).collect();
        got.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(
            got,
            vec![
                ("Game".to_string(), System::PlayStation1),
                ("Shadow".to_string(), System::PlayStation2),
                ("Zelda".to_string(), System::Snes),
            ]
        );
        let zelda = roms.iter().find(|r| r.title == "Zelda").unwrap();
        assert!(zelda.local_cover.is_some());
        assert_eq!(zelda.file_stem, "Zelda (USA)");
        assert!(zelda.id.starts_with("emulation:snes:"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn normalizes_thumbnail_names_like_libretro() {
        assert_eq!(
            normalize_thumbnail_name("Mario & Luigi: Partners (USA)"),
            "Mario _ Luigi_ Partners (USA)"
        );
        assert_eq!(normalize_thumbnail_name("Q*bert?/|<>`\\"), "Q_bert_______");
        let urls = thumbnail_urls(System::Snes, "Super Mario World (USA)", "Super Mario World");
        assert_eq!(
            urls[0],
            "https://thumbnails.libretro.com/Nintendo%20-%20Super%20Nintendo%20Entertainment%20System/Named_Boxarts/Super%20Mario%20World%20%28USA%29.png?v=1"
        );
        assert!(urls
            .iter()
            .any(|u| u.ends_with("/Named_Boxarts/Super%20Mario%20World.png?v=1")));
        assert!(thumbnail_urls(System::Switch, "Game", "Game").is_empty());
        // Traversal attempts never survive normalization.
        let evil = thumbnail_urls(System::Nes, "../../etc/passwd", "x");
        assert!(evil.iter().all(|u| !u.contains("/../")));
    }

    fn ra(cores: &[(&str, &str)]) -> DetectedEmulator {
        DetectedEmulator {
            id: "retroarch".into(),
            name: "RetroArch".into(),
            target: EmuTarget::Native {
                path: "/usr/bin/retroarch".into(),
            },
            systems: SPECS[0].systems.to_vec(),
            cores: cores
                .iter()
                .map(|(n, p)| (n.to_string(), PathBuf::from(p)))
                .collect(),
            system_dir: None,
            source: "test".into(),
        }
    }

    fn standalone(id: &str, systems: &[System]) -> DetectedEmulator {
        DetectedEmulator {
            id: id.into(),
            name: id.into(),
            target: EmuTarget::Native {
                path: format!("/usr/bin/{id}").into(),
            },
            systems: systems.to_vec(),
            cores: BTreeMap::new(),
            system_dir: None,
            source: "test".into(),
        }
    }

    fn rom(system: System, path: &str) -> RomFile {
        RomFile {
            id: rom_id(system, Path::new(path)),
            title: rom_title(Path::new(path)),
            file_stem: Path::new(path)
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .to_string(),
            system,
            path: PathBuf::from(path),
            local_cover: None,
        }
    }

    #[test]
    fn builds_retroarch_command_with_core() {
        let emus = vec![ra(&[
            ("nestopia", "/cores/nestopia_libretro.so"),
            ("snes9x", "/cores/snes9x_libretro.so"),
        ])];
        let r = rom(System::Snes, "/roms/snes/Game (USA).sfc");
        let launch = build_launch(&r, &emus, &EmulationSettings::default(), false).unwrap();
        assert_eq!(launch.program, "/usr/bin/retroarch");
        assert_eq!(
            launch.args,
            [
                "-f",
                "-L",
                "/cores/snes9x_libretro.so",
                "/roms/snes/Game (USA).sfc"
            ]
        );
        assert_eq!(launch.core.as_deref(), Some("snes9x"));

        let nes = rom(System::Nintendo64, "/roms/n64/Game.z64");
        let err = build_launch(&nes, &emus, &EmulationSettings::default(), false).unwrap_err();
        assert!(err.contains("No RetroArch core"), "{err}");
    }

    #[test]
    fn honors_system_default_and_game_override() {
        let emus = vec![
            ra(&[("mgba", "/c/mgba.so"), ("gambatte", "/c/gambatte.so")]),
            standalone("mgba", &[System::GameBoyAdvance]),
            standalone("dolphin", &[System::GameCube, System::Wii]),
        ];
        let r = rom(System::GameBoyAdvance, "/roms/gba/Game.gba");
        let mut settings = EmulationSettings::default();
        let l = build_launch(&r, &emus, &settings, false).unwrap();
        assert_eq!(l.emulator, "retroarch");
        assert_eq!(l.core.as_deref(), Some("mgba"));

        settings.system_defaults.insert(
            "gba".into(),
            EmulatorChoice {
                emulator: "mgba".into(),
                core: None,
            },
        );
        let l = build_launch(&r, &emus, &settings, false).unwrap();
        assert_eq!(l.program, "/usr/bin/mgba");
        assert_eq!(l.args, ["/roms/gba/Game.gba"]);

        settings.game_overrides.insert(
            r.id.clone(),
            EmulatorChoice {
                emulator: "retroarch".into(),
                core: Some("gambatte".into()),
            },
        );
        let l = build_launch(&r, &emus, &settings, false).unwrap();
        assert_eq!(l.core.as_deref(), Some("gambatte"));

        let gc = rom(System::GameCube, "/roms/gc/Game.rvz");
        let l = build_launch(&gc, &emus, &settings, false).unwrap();
        assert_eq!(l.args, ["-b", "-e", "/roms/gc/Game.rvz"]);
    }

    #[test]
    fn builds_flatpak_and_macos_commands() {
        let mut dolphin = standalone("dolphin", &[System::GameCube, System::Wii]);
        dolphin.target = EmuTarget::Flatpak {
            app_id: "org.DolphinEmu.dolphin-emu".into(),
        };
        let wii = rom(System::Wii, "/roms/wii/Game.wbfs");
        let l = build_launch(
            &wii,
            std::slice::from_ref(&dolphin),
            &EmulationSettings::default(),
            false,
        )
        .unwrap();
        assert_eq!(l.program, "flatpak");
        assert_eq!(
            l.args,
            [
                "run",
                "org.DolphinEmu.dolphin-emu",
                "-b",
                "-e",
                "/roms/wii/Game.wbfs"
            ]
        );
        let l = build_launch(&wii, &[dolphin], &EmulationSettings::default(), true).unwrap();
        assert_eq!(l.program, "flatpak-spawn");
        assert_eq!(l.args[0], "--host");

        let mut pcsx2 = standalone("pcsx2", &[System::PlayStation2]);
        pcsx2.target = EmuTarget::MacApp {
            bundle: "/Applications/PCSX2.app".into(),
        };
        let ps2 = rom(System::PlayStation2, "/roms/ps2/Game.iso");
        let l = build_launch(&ps2, &[pcsx2], &EmulationSettings::default(), false).unwrap();
        assert_eq!(l.program, "open");
        assert_eq!(
            l.args,
            [
                "-W",
                "-a",
                "/Applications/PCSX2.app",
                "--args",
                "-fullscreen",
                "--",
                "/roms/ps2/Game.iso"
            ]
        );
    }

    #[test]
    fn missing_emulator_is_a_clear_error() {
        let r = rom(System::PlayStation2, "/roms/ps2/Game.iso");
        let err = build_launch(&r, &[], &EmulationSettings::default(), false).unwrap_err();
        assert!(err.contains("No installed emulator"), "{err}");
        let mut settings = EmulationSettings::default();
        settings.system_defaults.insert(
            "ps2".into(),
            EmulatorChoice {
                emulator: "pcsx2".into(),
                core: None,
            },
        );
        let err = build_launch(&r, &[], &settings, false).unwrap_err();
        assert!(err.contains("not installed"), "{err}");
    }

    #[test]
    fn detects_flatpak_emulators_and_cores_on_linux() {
        let dir = temp("flatpak");
        let fp = dir.join("flatpak/app");
        std::fs::create_dir_all(fp.join("org.libretro.RetroArch")).unwrap();
        std::fs::create_dir_all(fp.join("net.pcsx2.PCSX2")).unwrap();
        let cores = dir.join(".var/app/org.libretro.RetroArch/config/retroarch/cores");
        std::fs::create_dir_all(&cores).unwrap();
        std::fs::write(cores.join("snes9x_libretro.so"), b"x").unwrap();
        std::fs::write(cores.join("readme.txt"), b"x").unwrap();
        let env = DetectEnv {
            os: "linux",
            home: Some(dir.clone()),
            path_dirs: vec![],
            flatpak_roots: vec![fp],
            program_roots: vec![],
            sandboxed: false,
        };
        let found = detect_with(&env);
        let retro = found
            .iter()
            .find(|e| e.id == "retroarch")
            .expect("RetroArch detected");
        if matches!(retro.target, EmuTarget::Flatpak { .. }) {
            assert!(retro.cores.contains_key("snes9x"));
            assert_eq!(retro.cores.len(), 1);
        }
        assert!(
            found.iter().any(|e| e.id == "pcsx2"
                && e.target
                    == EmuTarget::Flatpak {
                        app_id: "net.pcsx2.PCSX2".into()
                    })
                || Path::new("/usr/bin/pcsx2").exists()
                || Path::new("/usr/bin/pcsx2-qt").exists()
        );
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn detects_windows_install_folders() {
        let dir = temp("windows");
        std::fs::create_dir_all(dir.join("RetroArch-Win64")).unwrap();
        std::fs::write(dir.join("RetroArch-Win64/retroarch.exe"), b"x").unwrap();
        std::fs::create_dir_all(dir.join("RetroArch-Win64/cores")).unwrap();
        std::fs::write(dir.join("RetroArch-Win64/cores/mgba_libretro.dll"), b"x").unwrap();
        let env = DetectEnv {
            os: "windows",
            home: Some(dir.clone()),
            path_dirs: vec![],
            flatpak_roots: vec![],
            program_roots: vec![dir.clone()],
            sandboxed: false,
        };
        let found = detect_with(&env);
        let retro = found.iter().find(|e| e.id == "retroarch").unwrap();
        assert!(retro.cores.contains_key("mgba"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rom_paths_must_stay_inside_rom_folders() {
        let dir = temp("safety");
        let roms = dir.join("roms");
        std::fs::create_dir_all(roms.join("snes")).unwrap();
        std::fs::write(roms.join("snes/Game.sfc"), b"x").unwrap();
        std::fs::write(dir.join("secret.txt"), b"x").unwrap();
        let folders = vec![roms.to_string_lossy().to_string()];
        assert!(is_safe_rom_path(&roms.join("snes/Game.sfc"), &folders));
        assert!(!is_safe_rom_path(&dir.join("secret.txt"), &folders));
        assert!(!is_safe_rom_path(
            &roms.join("snes/../../secret.txt"),
            &folders
        ));
        assert!(!is_safe_rom_path(&roms.join("snes/missing.sfc"), &folders));
        assert!(!is_safe_rom_path(&roms, &folders));
        assert!(!is_safe_rom_path(&roms.join("snes/Game.sfc"), &[]));
        #[cfg(unix)]
        {
            let link = roms.join("snes/link.sfc");
            std::os::unix::fs::symlink(dir.join("secret.txt"), &link).unwrap();
            assert!(!is_safe_rom_path(&link, &folders));
        }
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn reports_missing_bios_without_downloading() {
        let home = temp("bios");
        let ps1 = standalone("duckstation", &[System::PlayStation1]);
        let status = bios_status(
            &[System::PlayStation1, System::PlayStation2, System::Snes],
            std::slice::from_ref(&ps1),
            Some(&home),
        );
        assert_eq!(status.len(), 2);
        assert!(status.iter().all(|s| !s.found));
        let bios = home.join(".local/share/duckstation/bios");
        std::fs::create_dir_all(&bios).unwrap();
        std::fs::write(bios.join("scph5501.bin"), b"x").unwrap();
        let status = bios_status(&[System::PlayStation1], &[ps1], Some(&home));
        assert!(status[0].found);
        std::fs::remove_dir_all(home).ok();
    }

    #[test]
    fn settings_roundtrip_and_priority() {
        let dir = temp("settings");
        let path = dir.join("emulation.json");
        let mut s = EmulationSettings::default();
        s.system_defaults.insert(
            "snes".into(),
            EmulatorChoice {
                emulator: "retroarch".into(),
                core: Some("snes9x".into()),
            },
        );
        s.save_to(&path).unwrap();
        let back = EmulationSettings::load_from(&path);
        assert_eq!(back, s);
        assert_eq!(
            back.choice_for("emulation:snes:1", System::Snes)
                .unwrap()
                .core
                .as_deref(),
            Some("snes9x")
        );
        assert!(back.choice_for("x", System::Nes).is_none());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn file_urls_are_encoded() {
        assert_eq!(
            file_url(Path::new("/home/me/rom art/a&b.png")),
            "file:///home/me/rom%20art/a%26b.png"
        );
    }
}
