//! Per-game local screenshot gallery discovery and import.
//!
//! Scans known per-game local screenshot folders:
//! 1. Steam userdata screenshots: `<steam_root>/userdata/*/760/remote/<appid>/screenshots/`
//! 2. OmniPlay per-game captures: `<config_dir>/screenshots/<safe_game_id>/`
//! 3. Game install directory: `<install_dir>/screenshots/` or `Screenshots/`
//!
//! Produces safe `file://` URLs (forward slashes, percent-encoded special
//! characters) compatible with the UI's `safeArtUrl()` check across Linux,
//! macOS, and Windows.

use crate::model::{Game, Store};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

const MAX_SCREENSHOTS: usize = 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenshotEntry {
    pub path: String,
    pub url: String,
    pub filename: String,
    /// `"steam"`, `"omniplay"`, or `"game_dir"`.
    pub source: String,
    pub modified_unix: u64,
    pub size_bytes: u64,
}

pub fn is_supported_image(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp"
    )
}

/// Sanitize a game id into a safe single directory component (no path traversal).
pub fn safe_game_dir_name(game_id: &str) -> String {
    let cleaned: String = game_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if cleaned.is_empty() {
        "game".to_string()
    } else {
        cleaned
    }
}

/// Convert a local filesystem path into a `file://` URL safe for CSP and
/// `safeArtUrl()` (forward slashes, no unencoded quotes/parens/spaces/backslashes).
pub fn path_to_file_url(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    let normalized = if raw.starts_with('/') {
        raw
    } else {
        format!("/{raw}")
    };
    let mut encoded = String::with_capacity(normalized.len() + 16);
    encoded.push_str("file://");
    for b in normalized.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' | b':' => {
                encoded.push(b as char)
            }
            _ => encoded.push_str(&format!("%{:02X}", b)),
        }
    }
    encoded
}

fn scan_dir_images(
    dir: &Path,
    source: &str,
    seen: &mut HashSet<PathBuf>,
    out: &mut Vec<ScreenshotEntry>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() || !is_supported_image(&path) {
            continue;
        }
        let canonical = std::fs::canonicalize(&path).unwrap_or(path);
        if !seen.insert(canonical.clone()) {
            continue;
        }
        let meta = std::fs::metadata(&canonical).ok();
        let modified_unix = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let filename = canonical
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("screenshot")
            .to_string();
        out.push(ScreenshotEntry {
            url: path_to_file_url(&canonical),
            path: canonical.to_string_lossy().to_string(),
            filename,
            source: source.to_string(),
            modified_unix,
            size_bytes,
        });
    }
}

/// Collect local screenshots for `game` from Steam userdata, OmniPlay's
/// per-game screenshots folder, and the game's own `screenshots/` folder.
pub fn collect_screenshots(
    game: &Game,
    steam_roots: &[PathBuf],
    omniplay_config_dir: &Path,
) -> Vec<ScreenshotEntry> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();

    // 1. Steam local screenshots: <root>/userdata/<account_id>/760/remote/<appid>/screenshots/
    if game.store == Store::Steam {
        if let Some(appid) = game
            .store_id
            .as_deref()
            .map(str::trim)
            .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()))
        {
            for root in steam_roots {
                let userdata = root.join("userdata");
                if let Ok(users) = std::fs::read_dir(userdata) {
                    for user in users.flatten() {
                        let shot_dir = user
                            .path()
                            .join("760")
                            .join("remote")
                            .join(appid)
                            .join("screenshots");
                        if shot_dir.is_dir() {
                            scan_dir_images(&shot_dir, "steam", &mut seen, &mut out);
                        }
                    }
                }
            }
        }
    }

    // 2. OmniPlay per-game screenshots: <config_dir>/screenshots/<safe_game_id>/
    let omni_dir = omniplay_config_dir
        .join("screenshots")
        .join(safe_game_dir_name(&game.id));
    if omni_dir.is_dir() {
        scan_dir_images(&omni_dir, "omniplay", &mut seen, &mut out);
    }

    // 3. Game install directory screenshots/ or Screenshots/
    if let Some(install_dir) = &game.install_dir {
        for sub in ["screenshots", "Screenshots"] {
            let candidate = install_dir.join(sub);
            if candidate.is_dir() {
                scan_dir_images(&candidate, "game_dir", &mut seen, &mut out);
            }
        }
    }

    out.sort_by(|a, b| {
        b.modified_unix
            .cmp(&a.modified_unix)
            .then_with(|| b.filename.cmp(&a.filename))
    });
    out.truncate(MAX_SCREENSHOTS);
    out
}

/// Add a captured screenshot to a game's gallery without removing the original.
/// A hard link avoids duplicating data when both folders are on the same filesystem.
pub fn add_capture_to_gallery(
    game_id: &str,
    source_path: &Path,
    omniplay_config_dir: &Path,
) -> std::io::Result<PathBuf> {
    let filename = source_path.file_name().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Missing screenshot filename",
        )
    })?;
    let dir = omniplay_config_dir
        .join("screenshots")
        .join(safe_game_dir_name(game_id));
    std::fs::create_dir_all(&dir)?;
    let mut dest = dir.join(filename);
    if dest.symlink_metadata().is_ok() {
        let stem = source_path
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        for n in 1u64.. {
            dest = dir.join(format!("{stem}_gallery_{n}.png"));
            if dest.symlink_metadata().is_err() {
                break;
            }
        }
    }
    if std::fs::hard_link(source_path, &dest).is_err() {
        let mut input = std::fs::File::open(source_path)?;
        let mut output = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&dest)?;
        if let Err(e) = std::io::copy(&mut input, &mut output) {
            drop(output);
            let _ = std::fs::remove_file(&dest);
            return Err(e);
        }
    }
    Ok(dest)
}

/// Import a user-picked image into OmniPlay's per-game screenshots folder.
pub fn import_screenshot(
    game_id: &str,
    source_path: &Path,
    omniplay_config_dir: &Path,
) -> std::io::Result<ScreenshotEntry> {
    if !source_path.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "Selected screenshot file does not exist",
        ));
    }
    if !is_supported_image(source_path) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Unsupported image format (use PNG, JPG, or WebP)",
        ));
    }
    let dest_dir = omniplay_config_dir
        .join("screenshots")
        .join(safe_game_dir_name(game_id));
    std::fs::create_dir_all(&dest_dir)?;

    let stem = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("screenshot")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>();
    let ext = source_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();

    let mut dest = dest_dir.join(format!("{stem}.{ext}"));
    if dest.exists() {
        let ts = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        dest = dest_dir.join(format!("{stem}_{ts}.{ext}"));
    }

    std::fs::copy(source_path, &dest)?;
    let canonical = std::fs::canonicalize(&dest).unwrap_or(dest);
    let meta = std::fs::metadata(&canonical).ok();
    let modified_unix = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let filename = canonical
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("screenshot")
        .to_string();

    Ok(ScreenshotEntry {
        url: path_to_file_url(&canonical),
        path: canonical.to_string_lossy().to_string(),
        filename,
        source: "omniplay".to_string(),
        modified_unix,
        size_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_file_urls_safely() {
        let url = path_to_file_url(Path::new("/home/user/My Shots/boss (1).png"));
        assert_eq!(url, "file:///home/user/My%20Shots/boss%20%281%29.png");
        assert!(!url.contains(' '));
        assert!(!url.contains('('));
        assert!(!url.contains(')'));

        let win = path_to_file_url(Path::new(r"C:\Users\Me\shot 1.jpg"));
        assert!(win.starts_with("file:///C:/Users/Me/"));
        assert!(!win.contains('\\'));
    }

    #[test]
    fn sanitizes_game_dir_name() {
        assert_eq!(safe_game_dir_name("steam:1145360"), "steam_1145360");
        assert_eq!(safe_game_dir_name("../etc/passwd"), "___etc_passwd");
    }

    #[test]
    fn collects_steam_omniplay_and_game_dir_screenshots() {
        let base = std::env::temp_dir().join(format!("omniplay-shots-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);

        let steam_root = base.join("steam");
        let steam_shots = steam_root.join("userdata/12345/760/remote/1145360/screenshots");
        let steam_thumbs = steam_shots.join("thumbnails");
        std::fs::create_dir_all(&steam_thumbs).unwrap();
        std::fs::write(steam_shots.join("20260101_1.jpg"), b"jpg").unwrap();
        std::fs::write(steam_thumbs.join("20260101_1.jpg"), b"thumb").unwrap();
        std::fs::write(steam_shots.join("notes.txt"), b"ignore").unwrap();

        let install_dir = base.join("game");
        std::fs::create_dir_all(install_dir.join("Screenshots")).unwrap();
        std::fs::write(install_dir.join("Screenshots/capture.png"), b"png").unwrap();

        let omni_dir = base.join("config");
        let mut game = Game::new(Store::Steam, "1145360", "Hades");
        game.install_dir = Some(install_dir);

        // Also test import_screenshot
        let src = base.join("picked.webp");
        std::fs::write(&src, b"webp").unwrap();
        let imported = import_screenshot(&game.id, &src, &omni_dir).unwrap();
        assert_eq!(imported.source, "omniplay");
        assert!(imported.url.starts_with("file://"));

        let shots = collect_screenshots(&game, &[steam_root], &omni_dir);
        assert_eq!(shots.len(), 3);
        let sources: HashSet<&str> = shots.iter().map(|s| s.source.as_str()).collect();
        assert!(sources.contains("steam"));
        assert!(sources.contains("omniplay"));
        assert!(sources.contains("game_dir"));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn captured_screenshot_appears_only_in_its_game_gallery() {
        let base =
            std::env::temp_dir().join(format!("omniplay-quick-shots-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let src = base.join("omniplay-1.png");
        std::fs::write(&src, b"first").unwrap();
        let config = base.join("config");
        let game = Game::new(Store::Steam, "1145360", "Hades");
        let other = Game::new(Store::Steam, "20", "Other");

        let first = add_capture_to_gallery(&game.id, &src, &config).unwrap();
        std::fs::write(base.join("second.png"), b"second").unwrap();
        let second = add_capture_to_gallery(&game.id, &src, &config).unwrap();
        assert_ne!(first, second);
        assert_eq!(std::fs::read(&src).unwrap(), b"first");
        let shots = collect_screenshots(&game, &[], &config);
        assert_eq!(shots.len(), 2);
        assert!(shots.iter().all(|s| s.source == "omniplay"));
        assert!(collect_screenshots(&other, &[], &config).is_empty());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn import_rejects_non_images() {
        let base = std::env::temp_dir().join(format!("omniplay-shots-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let txt = base.join("readme.txt");
        std::fs::write(&txt, b"hello").unwrap();
        assert!(import_screenshot("steam:1", &txt, &base).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }
}
