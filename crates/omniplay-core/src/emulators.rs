//! Integrated emulators: Switch 1 + multi-console ROM scanner,
//! installed emulator auto-detection, and direct ROM launching.
//!
//! OmniPlay ships **no ROMs, no BIOS files, and no decryption keys**,
//! ever: users provide dumps of games they own and install their
//! preferred emulators (Ryujinx, Eden, Citron, Dolphin, PCSX2, RPCS3,
//! DuckStation, Cemu, RetroArch, etc.).

use crate::backends::find_on_path;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum System {
    Nes,
    Snes,
    GameBoy,
    GameBoyColor,
    GameBoyAdvance,
    NintendoDs,
    Nintendo3Ds,
    Nintendo64,
    GameCube,
    Wii,
    WiiU,
    Switch,
    Genesis,
    Dreamcast,
    PlayStation1,
    PlayStation2,
    PlayStation3,
    Psp,
    PsVita,
    Xbox,
    Xbox360,
    Arcade,
    Unknown,
}

impl System {
    pub fn label(self) -> &'static str {
        match self {
            System::Nes => "NES",
            System::Snes => "SNES",
            System::GameBoy => "Game Boy",
            System::GameBoyColor => "Game Boy Color",
            System::GameBoyAdvance => "Game Boy Advance",
            System::NintendoDs => "Nintendo DS",
            System::Nintendo3Ds => "Nintendo 3DS",
            System::Nintendo64 => "Nintendo 64",
            System::GameCube => "GameCube",
            System::Wii => "Wii",
            System::WiiU => "Wii U",
            System::Switch => "Nintendo Switch",
            System::Genesis => "Mega Drive / Genesis",
            System::Dreamcast => "Dreamcast",
            System::PlayStation1 => "PlayStation 1",
            System::PlayStation2 => "PlayStation 2",
            System::PlayStation3 => "PlayStation 3",
            System::Psp => "PSP",
            System::PsVita => "PS Vita",
            System::Xbox => "Xbox",
            System::Xbox360 => "Xbox 360",
            System::Arcade => "Arcade",
            System::Unknown => "Unknown",
        }
    }

    pub fn from_extension(ext: &str) -> System {
        match ext.to_lowercase().as_str() {
            "nes" => System::Nes,
            "sfc" | "smc" => System::Snes,
            "gb" => System::GameBoy,
            "gbc" => System::GameBoyColor,
            "gba" => System::GameBoyAdvance,
            "nds" => System::NintendoDs,
            "3ds" | "cci" | "cia" | "cxi" => System::Nintendo3Ds,
            "n64" | "z64" | "v64" => System::Nintendo64,
            "gcm" | "rvz" | "gcz" | "dol" => System::GameCube,
            "wbfs" | "wad" => System::Wii,
            "wua" | "wux" | "wud" | "rpx" => System::WiiU,
            "nsp" | "xci" | "nro" | "nca" => System::Switch,
            "md" | "gen" | "smd" => System::Genesis,
            "gdi" | "cdi" => System::Dreamcast,
            "cue" | "chd" | "pbp" => System::PlayStation1,
            "iso" | "cso" => System::Psp,
            "vpk" => System::PsVita,
            "xex" => System::Xbox360,
            "xiso" => System::Xbox,
            "zip" | "7z" => System::Arcade,
            _ => System::Unknown,
        }
    }

    /// Infer system from a parent folder name (useful for ambiguous
    /// `.iso`/`.chd` files inside `ROMs/ps2/`, `ROMs/switch/`, etc.).
    pub fn from_folder_hint(name: &str) -> Option<System> {
        match name.to_lowercase().as_str() {
            "switch" | "ns" | "nx" | "nintendo switch" => Some(System::Switch),
            "wiiu" | "wii u" => Some(System::WiiU),
            "wii" => Some(System::Wii),
            "gc" | "gamecube" | "ngc" => Some(System::GameCube),
            "3ds" | "n3ds" => Some(System::Nintendo3Ds),
            "nds" | "ds" => Some(System::NintendoDs),
            "n64" => Some(System::Nintendo64),
            "ps1" | "psx" => Some(System::PlayStation1),
            "ps2" => Some(System::PlayStation2),
            "ps3" => Some(System::PlayStation3),
            "psp" => Some(System::Psp),
            "vita" | "psvita" => Some(System::PsVita),
            "xbox" => Some(System::Xbox),
            "xbox360" | "x360" => Some(System::Xbox360),
            "dreamcast" | "dc" => Some(System::Dreamcast),
            "gba" => Some(System::GameBoyAdvance),
            "snes" => Some(System::Snes),
            "nes" => Some(System::Nes),
            _ => None,
        }
    }

    /// Suggested libretro core or standalone emulator name.
    pub fn suggested_core(self) -> Option<&'static str> {
        match self {
            System::Nes => Some("mesen"),
            System::Snes => Some("snes9x"),
            System::GameBoy | System::GameBoyColor | System::GameBoyAdvance => Some("mgba"),
            System::NintendoDs => Some("melonds"),
            System::Nintendo3Ds => Some("azahar"),
            System::Genesis => Some("genesis_plus_gx"),
            System::PlayStation1 => Some("duckstation"),
            System::PlayStation2 => Some("pcsx2"),
            System::PlayStation3 => Some("rpcs3"),
            System::Nintendo64 => Some("mupen64plus_next"),
            System::GameCube | System::Wii => Some("dolphin"),
            System::WiiU => Some("cemu"),
            System::Switch => Some("ryujinx"),
            System::Dreamcast => Some("flycast"),
            System::Psp => Some("ppsspp"),
            System::PsVita => Some("vita3k"),
            System::Xbox => Some("xemu"),
            System::Xbox360 => Some("xenia"),
            System::Arcade => Some("fbneo"),
            System::Unknown => None,
        }
    }
}

/// An emulator detected on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmulatorInfo {
    pub id: String,
    pub name: String,
    pub executable: String,
    pub systems: Vec<System>,
    pub installed: bool,
}

struct EmuSpec {
    id: &'static str,
    name: &'static str,
    bins: &'static [&'static str],
    systems: &'static [System],
}

const KNOWN_EMULATORS: &[EmuSpec] = &[
    // Switch 1 emulators
    EmuSpec {
        id: "ryujinx",
        name: "Ryujinx (Switch 1)",
        bins: &["Ryujinx", "ryujinx"],
        systems: &[System::Switch],
    },
    EmuSpec {
        id: "eden",
        name: "Eden (Switch 1)",
        bins: &["eden", "Eden"],
        systems: &[System::Switch],
    },
    EmuSpec {
        id: "citron",
        name: "Citron (Switch 1)",
        bins: &["citron", "Citron"],
        systems: &[System::Switch],
    },
    EmuSpec {
        id: "sudachi",
        name: "Sudachi (Switch 1)",
        bins: &["sudachi", "Sudachi"],
        systems: &[System::Switch],
    },
    EmuSpec {
        id: "suyu",
        name: "Suyu (Switch 1)",
        bins: &["suyu", "Suyu"],
        systems: &[System::Switch],
    },
    EmuSpec {
        id: "torzu",
        name: "Torzu (Switch 1)",
        bins: &["torzu", "Torzu"],
        systems: &[System::Switch],
    },
    EmuSpec {
        id: "yuzu",
        name: "Yuzu (Switch 1)",
        bins: &["yuzu", "Yuzu"],
        systems: &[System::Switch],
    },
    // Other console emulators
    EmuSpec {
        id: "dolphin",
        name: "Dolphin (GameCube / Wii)",
        bins: &["dolphin-emu", "dolphin", "Dolphin"],
        systems: &[System::GameCube, System::Wii],
    },
    EmuSpec {
        id: "cemu",
        name: "Cemu (Wii U)",
        bins: &["cemu", "Cemu"],
        systems: &[System::WiiU],
    },
    EmuSpec {
        id: "pcsx2",
        name: "PCSX2 (PS2)",
        bins: &["pcsx2-qt", "pcsx2", "PCSX2"],
        systems: &[System::PlayStation2],
    },
    EmuSpec {
        id: "rpcs3",
        name: "RPCS3 (PS3)",
        bins: &["rpcs3", "RPCS3"],
        systems: &[System::PlayStation3],
    },
    EmuSpec {
        id: "duckstation",
        name: "DuckStation (PS1)",
        bins: &["duckstation-qt", "duckstation", "DuckStation"],
        systems: &[System::PlayStation1],
    },
    EmuSpec {
        id: "ppsspp",
        name: "PPSSPP (PSP)",
        bins: &["ppsspp", "PPSSPPSDL", "PPSSPPQt", "PPSSPPWindows64"],
        systems: &[System::Psp],
    },
    EmuSpec {
        id: "azahar",
        name: "Azahar / Lime3DS / Citra (3DS)",
        bins: &["azahar", "lime3ds", "citra-qt", "citra"],
        systems: &[System::Nintendo3Ds],
    },
    EmuSpec {
        id: "melonds",
        name: "melonDS (Nintendo DS)",
        bins: &["melonDS", "melonds", "desmume"],
        systems: &[System::NintendoDs],
    },
    EmuSpec {
        id: "mgba",
        name: "mGBA (GB / GBC / GBA)",
        bins: &["mgba-qt", "mgba", "mGBA"],
        systems: &[System::GameBoy, System::GameBoyAdvance],
    },
    EmuSpec {
        id: "flycast",
        name: "Flycast (Dreamcast)",
        bins: &["flycast", "Flycast"],
        systems: &[System::Dreamcast],
    },
    EmuSpec {
        id: "xenia",
        name: "Xenia (Xbox 360)",
        bins: &["xenia_canary", "xenia"],
        systems: &[System::Xbox360],
    },
    EmuSpec {
        id: "xemu",
        name: "xemu (Xbox)",
        bins: &["xemu"],
        systems: &[System::Xbox],
    },
    EmuSpec {
        id: "vita3k",
        name: "Vita3K (PS Vita)",
        bins: &["Vita3K", "vita3k"],
        systems: &[System::PsVita],
    },
    EmuSpec {
        id: "retroarch",
        name: "RetroArch (Multi-console)",
        bins: &["retroarch"],
        systems: &[
            System::Nes,
            System::Snes,
            System::GameBoy,
            System::GameBoyAdvance,
            System::NintendoDs,
            System::Nintendo64,
            System::Genesis,
            System::Dreamcast,
            System::PlayStation1,
            System::Psp,
            System::Arcade,
        ],
    },
];

/// Detect which emulators are installed on this machine.
pub fn detect_emulators() -> Vec<EmulatorInfo> {
    KNOWN_EMULATORS
        .iter()
        .map(|spec| {
            let found: Option<PathBuf> = spec.bins.iter().find_map(|b| find_on_path(b));
            EmulatorInfo {
                id: spec.id.to_string(),
                name: spec.name.to_string(),
                executable: found
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
                systems: spec.systems.to_vec(),
                installed: found.is_some(),
            }
        })
        .collect()
}

/// Build `(program, args)` to launch a ROM with the best installed
/// emulator for its system.
pub fn build_rom_launch_command(
    rom: &RomEntry,
    emulators: &[EmulatorInfo],
) -> Option<(String, Vec<String>)> {
    let emu = emulators
        .iter()
        .find(|e| e.installed && e.systems.contains(&rom.system))?;
    let args = match emu.id.as_str() {
        "dolphin" => vec!["-b".into(), "-e".into(), rom.path.clone()],
        "cemu" => vec!["-g".into(), rom.path.clone()],
        "pcsx2" => vec!["-fullscreen".into(), rom.path.clone()],
        "rpcs3" => vec!["--no-gui".into(), rom.path.clone()],
        "duckstation" => vec!["-fullscreen".into(), "--".into(), rom.path.clone()],
        "yuzu" | "suyu" | "sudachi" | "citron" | "eden" | "torzu" => {
            vec!["-f".into(), "-g".into(), rom.path.clone()]
        }
        _ => vec![rom.path.clone()],
    };
    Some((emu.executable.clone(), args))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RomEntry {
    pub title: String,
    pub system: System,
    pub path: String,
    pub cover: Option<String>,
    /// Save-state slots present next to the ROM (0 = none).
    pub save_states: u8,
}

/// Clean a ROM filename into a display title:
/// "Super Mario World (USA) [!].sfc" -> "Super Mario World".
pub fn rom_title(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut title = stem.as_str();
    for marker in [" (", " ["] {
        if let Some(pos) = title.find(marker) {
            title = &title[..pos];
        }
    }
    title.trim().to_string()
}

/// Scan a ROM folder (and one level of per-console subfolders like
/// `switch/`, `ps2/`, `snes/`) into library entries.
pub fn scan_rom_folder(folder: &Path) -> Vec<RomEntry> {
    let mut entries = Vec::new();
    scan_dir(folder, None, 1, &mut entries);
    entries.sort_by_key(|e| e.title.to_lowercase());
    entries
}

fn scan_dir(folder: &Path, hint: Option<System>, depth: u8, entries: &mut Vec<RomEntry>) {
    let Ok(read) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in read.flatten() {
        let path = entry.path();
        if path.is_dir() && depth > 0 {
            let folder_hint = path
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(System::from_folder_hint)
                .or(hint);
            scan_dir(&path, folder_hint, depth - 1, entries);
            continue;
        }
        if !path.is_file() {
            continue;
        }
        let Some(ext) = path.extension().map(|e| e.to_string_lossy().to_string()) else {
            continue;
        };
        let mut system = System::from_extension(&ext);
        if let Some(h) = hint {
            // Folder hint disambiguates .iso / .chd / .zip.
            if matches!(
                ext.to_lowercase().as_str(),
                "iso" | "chd" | "cue" | "bin" | "zip" | "7z"
            ) {
                system = h;
            }
        }
        if system == System::Unknown {
            continue;
        }
        let cover = ["png", "jpg"].iter().find_map(|img| {
            let candidate = path.with_extension(img);
            candidate
                .is_file()
                .then(|| candidate.to_string_lossy().to_string())
        });
        let save_states = (0..10)
            .filter(|slot| {
                path.with_extension(format!("state{slot}")).is_file()
                    || path.with_extension(format!("state.{slot}")).is_file()
            })
            .count() as u8;
        entries.push(RomEntry {
            title: rom_title(&path),
            system,
            path: path.to_string_lossy().to_string(),
            cover,
            save_states,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_and_systems() {
        assert_eq!(
            rom_title(Path::new("/roms/Super Mario World (USA) [!].sfc")),
            "Super Mario World"
        );
        assert_eq!(System::from_extension("GBA"), System::GameBoyAdvance);
        assert_eq!(System::from_extension("nsp"), System::Switch);
        assert_eq!(System::from_extension("XCI"), System::Switch);
        assert_eq!(System::PlayStation1.suggested_core(), Some("duckstation"));
        assert_eq!(System::Switch.suggested_core(), Some("ryujinx"));
    }

    #[test]
    fn scans_a_rom_folder_including_switch_subfolder() {
        let dir = std::env::temp_dir().join(format!("omniplay-roms-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("switch")).unwrap();
        std::fs::write(dir.join("Chrono Trigger (USA).sfc"), b"rom").unwrap();
        std::fs::write(dir.join("Chrono Trigger (USA).png"), b"img").unwrap();
        std::fs::write(dir.join("switch/Zelda (USA).nsp"), b"rom").unwrap();
        std::fs::write(dir.join("notes.txt"), b"no").unwrap();
        let entries = scan_rom_folder(&dir);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].title, "Chrono Trigger");
        assert!(entries[0].cover.is_some());
        assert_eq!(entries[1].title, "Zelda");
        assert_eq!(entries[1].system, System::Switch);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rom_launch_uses_matching_switch_emulator() {
        let rom = RomEntry {
            title: "Metroid Dread".into(),
            system: System::Switch,
            path: "/roms/switch/dread.nsp".into(),
            cover: None,
            save_states: 0,
        };
        let emus = vec![EmulatorInfo {
            id: "eden".into(),
            name: "Eden (Switch 1)".into(),
            executable: "/usr/bin/eden".into(),
            systems: vec![System::Switch],
            installed: true,
        }];
        let (prog, args) = build_rom_launch_command(&rom, &emus).unwrap();
        assert_eq!(prog, "/usr/bin/eden");
        assert_eq!(args, ["-f", "-g", "/roms/switch/dread.nsp"]);
    }
}
