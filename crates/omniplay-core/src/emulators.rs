//! Integrated emulators: ROM library with covers and save states.
//!
//! OmniPlay scans the user's own ROM folders and launches the right
//! emulator core (RetroArch-style). It ships **no ROMs and no BIOS
//! files**, ever: users provide dumps of games they own, and cores
//! that need a BIOS ask the user for their own dump.

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum System {
    Nes,
    Snes,
    GameBoy,
    GameBoyAdvance,
    Genesis,
    PlayStation1,
    Nintendo64,
    Dreamcast,
    Psp,
    Arcade,
    Unknown,
}

impl System {
    pub fn from_extension(ext: &str) -> System {
        match ext.to_lowercase().as_str() {
            "nes" => System::Nes,
            "sfc" | "smc" => System::Snes,
            "gb" | "gbc" => System::GameBoy,
            "gba" => System::GameBoyAdvance,
            "md" | "gen" | "smd" => System::Genesis,
            "cue" | "chd" | "pbp" => System::PlayStation1,
            "n64" | "z64" | "v64" => System::Nintendo64,
            "gdi" | "cdi" => System::Dreamcast,
            "iso" | "cso" => System::Psp,
            "zip" | "7z" => System::Arcade,
            _ => System::Unknown,
        }
    }

    /// Suggested libretro core name (installed separately).
    pub fn suggested_core(self) -> Option<&'static str> {
        match self {
            System::Nes => Some("mesen"),
            System::Snes => Some("snes9x"),
            System::GameBoy | System::GameBoyAdvance => Some("mgba"),
            System::Genesis => Some("genesis_plus_gx"),
            System::PlayStation1 => Some("duckstation"),
            System::Nintendo64 => Some("mupen64plus_next"),
            System::Dreamcast => Some("flycast"),
            System::Psp => Some("ppsspp"),
            System::Arcade => Some("fbneo"),
            System::Unknown => None,
        }
    }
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

/// Scan a ROM folder (non-recursive prototype) into library entries.
pub fn scan_rom_folder(folder: &Path) -> Vec<RomEntry> {
    let mut entries = Vec::new();
    let Ok(read) = std::fs::read_dir(folder) else {
        return entries;
    };
    for entry in read.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(ext) = path.extension().map(|e| e.to_string_lossy().to_string()) else {
            continue;
        };
        let system = System::from_extension(&ext);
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
    entries.sort_by_key(|e| e.title.to_lowercase());
    entries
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
        assert_eq!(System::PlayStation1.suggested_core(), Some("duckstation"));
    }

    #[test]
    fn scans_a_rom_folder() {
        let dir = std::env::temp_dir().join(format!("omniplay-roms-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Chrono Trigger (USA).sfc"), b"rom").unwrap();
        std::fs::write(dir.join("Chrono Trigger (USA).png"), b"img").unwrap();
        std::fs::write(dir.join("notes.txt"), b"no").unwrap();
        let entries = scan_rom_folder(&dir);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title, "Chrono Trigger");
        assert!(entries[0].cover.is_some());
        std::fs::remove_dir_all(&dir).ok();
    }
}
