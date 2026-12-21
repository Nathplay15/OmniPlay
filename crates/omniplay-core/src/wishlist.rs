//! Multi-store wishlist prices, sales and free-game alerts.
//!
//! Price observations come from store APIs/pages the user can see;
//! this module only compares them: best current price, discount,
//! historical low, alert threshold, and "free right now" claims
//! (Epic/GOG/Steam giveaways) with their deadline.

use crate::model::Store;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PriceObservation {
    pub store: Store,
    /// Price in euro cents; 0 means free.
    pub price_cents: u32,
    /// Regular price in euro cents, when the store reports one.
    pub regular_cents: Option<u32>,
    pub observed_unix: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WishlistEntry {
    pub title: String,
    /// Alert when the best price drops to this or below.
    pub alert_below_cents: Option<u32>,
    pub observations: Vec<PriceObservation>,
}

impl WishlistEntry {
    pub fn best_current(&self) -> Option<&PriceObservation> {
        // Latest observation per store, then the cheapest of those.
        let mut latest: Vec<&PriceObservation> = Vec::new();
        for obs in &self.observations {
            match latest.iter_mut().find(|o| o.store == obs.store) {
                Some(slot) if obs.observed_unix > slot.observed_unix => *slot = obs,
                Some(_) => {}
                None => latest.push(obs),
            }
        }
        latest.into_iter().min_by_key(|o| o.price_cents)
    }

    pub fn historical_low_cents(&self) -> Option<u32> {
        self.observations.iter().map(|o| o.price_cents).min()
    }

    pub fn discount_percent(&self) -> Option<u32> {
        let best = self.best_current()?;
        let regular = best.regular_cents.filter(|r| *r > 0)?;
        if best.price_cents >= regular {
            return Some(0);
        }
        Some((regular - best.price_cents) * 100 / regular)
    }

    pub fn should_alert(&self) -> bool {
        match (self.alert_below_cents, self.best_current()) {
            (Some(threshold), Some(best)) => best.price_cents <= threshold,
            _ => false,
        }
    }
}

/// A free-game giveaway, e.g. Epic's weekly free game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreeGame {
    pub store: Store,
    pub title: String,
    /// Claim deadline (unix seconds); None = no known deadline.
    pub claim_until_unix: Option<i64>,
    pub claimed: bool,
}

impl FreeGame {
    pub fn is_claimable(&self, now_unix: i64) -> bool {
        !self.claimed
            && self
                .claim_until_unix
                .map(|until| now_unix < until)
                .unwrap_or(true)
    }
}

/// Unclaimed, still-claimable free games, soonest deadline first.
pub fn claimable_now(games: &[FreeGame], now_unix: i64) -> Vec<&FreeGame> {
    let mut list: Vec<&FreeGame> = games.iter().filter(|g| g.is_claimable(now_unix)).collect();
    list.sort_by_key(|g| g.claim_until_unix.unwrap_or(i64::MAX));
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn best_price_discount_and_alert() {
        let entry = WishlistEntry {
            title: "Hades II".into(),
            alert_below_cents: Some(1500),
            observations: vec![
                PriceObservation {
                    store: Store::Steam,
                    price_cents: 2999,
                    regular_cents: Some(2999),
                    observed_unix: 100,
                },
                PriceObservation {
                    store: Store::Steam,
                    price_cents: 1499,
                    regular_cents: Some(2999),
                    observed_unix: 200,
                },
                PriceObservation {
                    store: Store::Gog,
                    price_cents: 1799,
                    regular_cents: Some(2999),
                    observed_unix: 200,
                },
            ],
        };
        assert_eq!(entry.best_current().unwrap().store, Store::Steam);
        assert_eq!(entry.discount_percent(), Some(50));
        assert_eq!(entry.historical_low_cents(), Some(1499));
        assert!(entry.should_alert());
    }

    #[test]
    fn free_games_deadline_order() {
        let games = vec![
            FreeGame {
                store: Store::Epic,
                title: "Later".into(),
                claim_until_unix: Some(5000),
                claimed: false,
            },
            FreeGame {
                store: Store::Gog,
                title: "Soon".into(),
                claim_until_unix: Some(2000),
                claimed: false,
            },
            FreeGame {
                store: Store::Steam,
                title: "Gone".into(),
                claim_until_unix: Some(500),
                claimed: true,
            },
            FreeGame {
                store: Store::Epic,
                title: "Expired".into(),
                claim_until_unix: Some(100),
                claimed: false,
            },
        ];
        let list = claimable_now(&games, 1000);
        let titles: Vec<&str> = list.iter().map(|g| g.title.as_str()).collect();
        assert_eq!(titles, vec!["Soon", "Later"]);
    }
}
