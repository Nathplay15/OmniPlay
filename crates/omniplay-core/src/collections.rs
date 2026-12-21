//! Smart collections: automatic shelves from rules, not folders.
//!
//! "Co-op games under 10 hours", "installed, not played in a year",
//! "handheld-friendly": a collection is a predicate over library
//! metadata, re-evaluated on every scan. Duplicate detection across
//! stores lives here too (same title key, several stores).

use crate::model::Game;
use crate::stats::title_key;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmartCollection {
    pub name: String,
    pub installed_only: bool,
    pub genre: Option<String>,
    pub max_playtime_minutes: Option<u64>,
    pub favorites_only: bool,
}

impl SmartCollection {
    pub fn matches(&self, game: &Game) -> bool {
        if self.installed_only && !game.installed {
            return false;
        }
        if self.favorites_only && !game.favorite {
            return false;
        }
        if let Some(genre) = &self.genre {
            if !game.genres.iter().any(|g| g.eq_ignore_ascii_case(genre)) {
                return false;
            }
        }
        if let Some(max) = self.max_playtime_minutes {
            if game.playtime_minutes.unwrap_or(0) > max {
                return false;
            }
        }
        true
    }

    pub fn members<'a>(&self, games: &'a [Game]) -> Vec<&'a Game> {
        games.iter().filter(|g| self.matches(g)).collect()
    }
}

/// Built-in shelves every library gets.
pub fn builtin_collections() -> Vec<SmartCollection> {
    vec![
        SmartCollection {
            name: "Installed".into(),
            installed_only: true,
            genre: None,
            max_playtime_minutes: None,
            favorites_only: false,
        },
        SmartCollection {
            name: "Favorites".into(),
            installed_only: false,
            genre: None,
            max_playtime_minutes: None,
            favorites_only: true,
        },
        SmartCollection {
            name: "Short sessions".into(),
            installed_only: true,
            genre: None,
            max_playtime_minutes: Some(600),
            favorites_only: false,
        },
    ]
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateGroup {
    pub title: String,
    /// Library ids of the same game across stores.
    pub game_ids: Vec<String>,
}

/// Same game owned on several stores. OmniPlay shows one entry and
/// keeps the rest reachable; it never deletes a license.
pub fn find_duplicates(games: &[Game]) -> Vec<DuplicateGroup> {
    let mut groups: Vec<(String, Vec<&Game>)> = Vec::new();
    for game in games {
        let key = title_key(&game.title);
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, items)) => items.push(game),
            None => groups.push((key, vec![game])),
        }
    }
    groups
        .into_iter()
        .filter(|(_, items)| items.len() > 1)
        .map(|(_, items)| DuplicateGroup {
            title: items[0].title.clone(),
            game_ids: items.iter().map(|g| g.id.clone()).collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Store;

    #[test]
    fn smart_collection_rules() {
        let mut game = Game::new(Store::Steam, "1", "Hades");
        game.installed = true;
        game.genres = vec!["Roguelike".into()];
        game.playtime_minutes = Some(300);
        let shelf = SmartCollection {
            name: "Short roguelikes".into(),
            installed_only: true,
            genre: Some("roguelike".into()),
            max_playtime_minutes: Some(600),
            favorites_only: false,
        };
        assert!(shelf.matches(&game));
        game.playtime_minutes = Some(5000);
        assert!(!shelf.matches(&game));
    }

    #[test]
    fn duplicates_across_stores() {
        let games = vec![
            Game::new(Store::Steam, "1", "Hades"),
            Game::new(Store::Gog, "2", "Hades"),
            Game::new(Store::Epic, "3", "Celeste"),
        ];
        let dupes = find_duplicates(&games);
        assert_eq!(dupes.len(), 1);
        assert_eq!(dupes[0].game_ids.len(), 2);
    }
}
