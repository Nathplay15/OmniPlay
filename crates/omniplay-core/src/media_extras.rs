//! Soundtracks and artbooks, grouped with their game.
//!
//! Stores scatter these (Steam soundtracks as separate apps, GOG
//! extras as downloads, itch.io bundles). OmniPlay groups them
//! under the game and plays/opens them with the system player.

use crate::model::Store;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExtraKind {
    Soundtrack,
    Artbook,
    Manual,
    WallpaperPack,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameExtra {
    pub game_id: String,
    pub game_title: String,
    pub title: String,
    pub kind: ExtraKind,
    pub store: Store,
    /// Local path when downloaded.
    pub path: Option<String>,
}

/// Guess the extra kind from a store title, e.g.
/// "Hades Original Soundtrack" or "Celeste Artbook".
pub fn classify(title: &str) -> ExtraKind {
    let lower = title.to_lowercase();
    if lower.contains("soundtrack") || lower.contains("ost") {
        ExtraKind::Soundtrack
    } else if lower.contains("artbook") || lower.contains("art book") {
        ExtraKind::Artbook
    } else if lower.contains("manual") {
        ExtraKind::Manual
    } else if lower.contains("wallpaper") {
        ExtraKind::WallpaperPack
    } else {
        ExtraKind::Other
    }
}

/// Extras grouped by game title, soundtracks first in each group.
pub fn group_extras(extras: &[GameExtra]) -> Vec<(String, Vec<GameExtra>)> {
    let mut groups: Vec<(String, Vec<GameExtra>)> = Vec::new();
    for extra in extras {
        match groups.iter_mut().find(|(t, _)| *t == extra.game_title) {
            Some((_, items)) => items.push(extra.clone()),
            None => groups.push((extra.game_title.clone(), vec![extra.clone()])),
        }
    }
    for (_, items) in &mut groups {
        items.sort_by_key(|e| match e.kind {
            ExtraKind::Soundtrack => 0,
            ExtraKind::Artbook => 1,
            _ => 2,
        });
    }
    groups.sort_by(|a, b| a.0.cmp(&b.0));
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_and_group() {
        assert_eq!(classify("Hades Original Soundtrack"), ExtraKind::Soundtrack);
        assert_eq!(classify("Celeste Artbook"), ExtraKind::Artbook);
        let extras = vec![
            GameExtra {
                game_id: "steam:1".into(),
                game_title: "Hades".into(),
                title: "Hades Artbook".into(),
                kind: ExtraKind::Artbook,
                store: Store::Steam,
                path: None,
            },
            GameExtra {
                game_id: "steam:1".into(),
                game_title: "Hades".into(),
                title: "Hades OST".into(),
                kind: ExtraKind::Soundtrack,
                store: Store::Steam,
                path: None,
            },
        ];
        let groups = group_extras(&extras);
        assert_eq!(groups[0].1[0].kind, ExtraKind::Soundtrack);
    }
}
