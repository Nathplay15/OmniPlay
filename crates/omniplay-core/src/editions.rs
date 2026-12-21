//! Edition comparison across stores: standard vs deluxe vs complete,
//! what each includes, and the cheapest way to get the content.

use crate::model::Store;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edition {
    pub store: Store,
    pub name: String,
    pub price_cents: u32,
    /// Included content keys, e.g. "base", "dlc:expansion", "season-pass".
    pub includes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditionAdvice {
    pub cheapest_complete: Option<Edition>,
    /// Content the cheapest edition is missing versus the fullest.
    pub missing_from_cheapest: Vec<String>,
}

pub fn compare(editions: &[Edition]) -> EditionAdvice {
    let fullest: Vec<String> = editions
        .iter()
        .flat_map(|e| e.includes.iter().cloned())
        .collect();
    let mut wanted: Vec<String> = Vec::new();
    for item in fullest {
        if !wanted.contains(&item) {
            wanted.push(item);
        }
    }
    let cheapest_complete = editions
        .iter()
        .filter(|e| wanted.iter().all(|w| e.includes.contains(w)))
        .min_by_key(|e| e.price_cents)
        .cloned();
    let cheapest = editions.iter().min_by_key(|e| e.price_cents);
    let missing_from_cheapest = match cheapest {
        Some(edition) => wanted
            .iter()
            .filter(|w| !edition.includes.contains(w))
            .cloned()
            .collect(),
        None => Vec::new(),
    };
    EditionAdvice {
        cheapest_complete,
        missing_from_cheapest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cheapest_complete_edition() {
        let editions = vec![
            Edition {
                store: Store::Steam,
                name: "Standard".into(),
                price_cents: 2999,
                includes: vec!["base".into()],
            },
            Edition {
                store: Store::Steam,
                name: "Deluxe".into(),
                price_cents: 4999,
                includes: vec!["base".into(), "dlc:expansion".into()],
            },
            Edition {
                store: Store::Gog,
                name: "Complete".into(),
                price_cents: 3999,
                includes: vec!["base".into(), "dlc:expansion".into()],
            },
        ];
        let advice = compare(&editions);
        assert_eq!(advice.cheapest_complete.unwrap().store, Store::Gog);
        assert_eq!(
            advice.missing_from_cheapest,
            vec!["dlc:expansion".to_string()]
        );
    }
}
