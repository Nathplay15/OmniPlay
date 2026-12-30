//! Automatic artwork search, persistent custom artwork overrides, and
//! local disk caching so covers/heroes work offline.
//!
//! Search uses the public Steam Store search endpoint (no API key
//! needed) plus SteamGridDB when the user provides their own key.

use crate::connector::{ConnectorError, ConnectorResult};
use crate::model::Game;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GameArtwork {
    pub cover: Option<String>,
    pub banner: Option<String>,
    pub hero: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtworkCandidate {
    pub label: String,
    pub source: String,
    pub cover: Option<String>,
    pub banner: Option<String>,
    pub hero: Option<String>,
}

/// Persistent artwork overrides (`<config>/artwork.json`), keyed by
/// `game.id`.
#[derive(Debug, Default)]
pub struct ArtworkStore {
    pub path: PathBuf,
    pub entries: HashMap<String, GameArtwork>,
}

impl ArtworkStore {
    pub fn load() -> Self {
        Self::load_from(crate::config_dir().join("artwork.json"))
    }

    pub fn load_from(path: PathBuf) -> Self {
        let entries = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        ArtworkStore { path, entries }
    }

    pub fn save(&self) -> std::io::Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(
            &self.path,
            serde_json::to_string_pretty(&self.entries).unwrap(),
        )
    }

    pub fn set(&mut self, game_id: &str, art: GameArtwork) -> std::io::Result<()> {
        self.entries.insert(game_id.to_string(), art);
        self.save()
    }

    /// Overlay saved custom/fetched artwork onto a scanned game.
    pub fn apply(&self, game: &mut Game) {
        if let Some(art) = self.entries.get(&game.id) {
            if art.cover.is_some() {
                game.cover = art.cover.clone();
            }
            if art.banner.is_some() {
                game.banner = art.banner.clone();
            }
            if art.hero.is_some() {
                game.hero = art.hero.clone();
            }
        }
    }
}

/// Directory where downloaded artwork images can be cached offline.
pub fn art_cache_dir() -> PathBuf {
    crate::config_dir().join("cache").join("art")
}

/// Percent-encode a query string for URL parameters.
pub fn url_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(b as char);
        } else if b == b' ' {
            out.push_str("%20");
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Parse Steam's public `storesearch` JSON response into real artwork
/// candidates (cover 600x900, banner header, and wide library hero).
pub fn parse_steam_store_search(text: &str) -> ConnectorResult<Vec<ArtworkCandidate>> {
    let value: Value = serde_json::from_str(text)
        .map_err(|e| ConnectorError::Parse(format!("Steam store search JSON: {e}")))?;
    let items = value
        .get("items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let mut out = Vec::new();
    for item in items.into_iter().take(6) {
        let Some(appid) = item.get("id").and_then(Value::as_u64) else {
            continue;
        };
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Steam game")
            .to_string();
        let base = format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{appid}");
        out.push(ArtworkCandidate {
            label: name,
            source: "Steam".to_string(),
            cover: Some(format!("{base}/library_600x900.jpg")),
            banner: Some(format!("{base}/header.jpg")),
            hero: Some(format!("{base}/library_hero.jpg")),
        });
    }
    Ok(out)
}

/// Search real artwork candidates for any game title. Uses Steam's
/// public store search (zero API key required), plus SteamGridDB when
/// an API key is provided.
pub fn search_artwork(
    title: &str,
    steamgriddb_key: Option<&str>,
) -> ConnectorResult<Vec<ArtworkCandidate>> {
    let query = title.trim();
    if query.is_empty() {
        return Ok(vec![]);
    }
    let mut results = Vec::new();

    // 1. Optional SteamGridDB cover first if key is configured.
    if let Some(key) = steamgriddb_key.filter(|k| !k.trim().is_empty()) {
        if let Ok(Some(url)) = crate::metadata::fetch_steamgriddb_cover(key, query) {
            results.push(ArtworkCandidate {
                label: format!("{query} (SteamGridDB)"),
                source: "SteamGridDB".to_string(),
                cover: Some(url.clone()),
                banner: Some(url.clone()),
                hero: Some(url),
            });
        }
    }

    // 2. Free public Steam Store search (works for almost every PC/console title).
    let url = format!(
        "https://store.steampowered.com/api/storesearch/?term={}&l=english&cc=US",
        url_encode(query)
    );
    let mut response = ureq::get(&url)
        .header("User-Agent", "OmniPlay")
        .call()
        .map_err(|e| ConnectorError::Parse(format!("Artwork search failed: {e}")))?;
    let body = response
        .body_mut()
        .read_to_string()
        .map_err(|e| ConnectorError::Parse(format!("Artwork search read failed: {e}")))?;
    results.extend(parse_steam_store_search(&body)?);
    Ok(results)
}

/// Copy a local image chosen by the user into OmniPlay's art cache
/// and return a `file://` URL (or path) that survives moving the
/// original file.
pub fn import_local_art(game_id: &str, source: &Path, slot: &str) -> ConnectorResult<PathBuf> {
    let dir = art_cache_dir();
    std::fs::create_dir_all(&dir)?;
    let ext = source
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| "png".to_string());
    if !matches!(
        ext.as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp"
    ) {
        return Err(ConnectorError::Parse(
            "unsupported image format (use PNG, JPG, WebP, GIF or BMP)".into(),
        ));
    }
    if !source.is_file() {
        return Err(ConnectorError::NotFound(
            "selected artwork file does not exist".into(),
        ));
    }
    // Keep only file-name characters so neither the id nor the slot
    // can ever leave the artwork cache directory.
    let clean = |text: &str| -> String {
        text.chars()
            .take(96)
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    };
    let safe_id = clean(game_id);
    let slot = clean(slot);
    let slot = slot.as_str();
    let dest = dir.join(format!("{safe_id}-{slot}.{ext}"));
    std::fs::copy(source, &dest)?;
    Ok(dest)
}

#[cfg(test)]
mod import_tests {
    use super::*;

    #[test]
    fn import_rejects_non_images_and_sanitizes_names() {
        let dir = std::env::temp_dir().join(format!("omniplay-art-import-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("payload.sh");
        std::fs::write(&script, b"#!/bin/sh").unwrap();
        assert!(import_local_art("steam:1", &script, "custom").is_err());
        let missing = dir.join("missing.png");
        assert!(import_local_art("steam:1", &missing, "custom").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_store_search_parses_candidates() {
        let json = r#"{"total":1,"items":[{"id":1145360,"name":"Hades"}]}"#;
        let items = parse_steam_store_search(json).unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].label, "Hades");
        assert!(items[0].cover.as_deref().unwrap().contains("1145360"));
        assert!(items[0]
            .hero
            .as_deref()
            .unwrap()
            .contains("library_hero.jpg"));
    }

    #[test]
    fn artwork_store_roundtrips_and_applies() {
        let dir = std::env::temp_dir().join(format!("omniplay-art-import-{}", std::process::id()));
        let mut store = ArtworkStore::load_from(dir.join("artwork.json"));
        store
            .set(
                "manual:openmw",
                GameArtwork {
                    cover: Some("https://example/c.jpg".into()),
                    banner: Some("https://example/b.jpg".into()),
                    hero: Some("https://example/h.jpg".into()),
                },
            )
            .unwrap();
        let reloaded = ArtworkStore::load_from(dir.join("artwork.json"));
        let mut game = Game::new(crate::model::Store::Manual, "openmw", "Morrowind");
        reloaded.apply(&mut game);
        assert_eq!(game.banner.as_deref(), Some("https://example/b.jpg"));
        assert_eq!(game.hero.as_deref(), Some("https://example/h.jpg"));
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn url_encoding_handles_spaces_and_symbols() {
        assert_eq!(
            url_encode("The Witcher 3: Wild Hunt"),
            "The%20Witcher%203%3A%20Wild%20Hunt"
        );
    }
}
