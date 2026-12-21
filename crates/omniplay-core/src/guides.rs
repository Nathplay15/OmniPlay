//! Guides and maps overlay: quick reference without alt-tabbing.
//!
//! OmniPlay keeps per-game guide links and local map images, shown
//! in the overlay. Content is the user's (bookmarks, downloaded
//! maps); OmniPlay bundles no copyrighted guide content.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GuideKind {
    Walkthrough,
    Map,
    Wiki,
    Controls,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guide {
    pub game_id: String,
    pub title: String,
    pub kind: GuideKind,
    /// https URL or local file path.
    pub location: String,
    pub pinned: bool,
}

/// Overlay order: pinned first, maps before walkthroughs.
pub fn overlay_order(guides: &[Guide], game_id: &str) -> Vec<Guide> {
    let mut mine: Vec<Guide> = guides
        .iter()
        .filter(|g| g.game_id == game_id)
        .cloned()
        .collect();
    mine.sort_by_key(|g| {
        (
            std::cmp::Reverse(g.pinned),
            match g.kind {
                GuideKind::Map => 0,
                GuideKind::Controls => 1,
                GuideKind::Wiki => 2,
                GuideKind::Walkthrough => 3,
            },
        )
    });
    mine
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_maps_first() {
        let guides = vec![
            Guide {
                game_id: "steam:1".into(),
                title: "Walkthrough".into(),
                kind: GuideKind::Walkthrough,
                location: "https://example.com".into(),
                pinned: false,
            },
            Guide {
                game_id: "steam:1".into(),
                title: "World map".into(),
                kind: GuideKind::Map,
                location: "/maps/world.png".into(),
                pinned: true,
            },
            Guide {
                game_id: "steam:2".into(),
                title: "Other".into(),
                kind: GuideKind::Wiki,
                location: "https://example.com".into(),
                pinned: true,
            },
        ];
        let ordered = overlay_order(&guides, "steam:1");
        assert_eq!(ordered.len(), 2);
        assert_eq!(ordered[0].title, "World map");
    }
}
