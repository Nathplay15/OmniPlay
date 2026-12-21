//! Living-room profiles and kids mode with screen-time limits.
//!
//! One profile per person on the couch: own favorites and ordering,
//! optional PIN, kids profiles see only allowed games and get a
//! daily screen-time budget with a gentle warning before the cutoff.
//! Profiles are local; syncing them is the library-sync roadmap item.

use crate::model::Game;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    pub name: String,
    pub is_kids: bool,
    /// Age rating ceiling for kids profiles (PEGI-style), if set.
    pub max_age_rating: Option<u8>,
    /// Daily screen-time budget in minutes for kids profiles.
    pub daily_limit_minutes: Option<u32>,
    /// SHA-style fingerprint of the PIN; never the PIN itself.
    pub pin_fingerprint: Option<u64>,
}

impl Profile {
    pub fn adult(name: &str) -> Self {
        Profile {
            name: name.to_string(),
            is_kids: false,
            max_age_rating: None,
            daily_limit_minutes: None,
            pin_fingerprint: None,
        }
    }

    pub fn kids(name: &str, max_age_rating: u8, daily_limit_minutes: u32) -> Self {
        Profile {
            name: name.to_string(),
            is_kids: true,
            max_age_rating: Some(max_age_rating),
            daily_limit_minutes: Some(daily_limit_minutes),
            pin_fingerprint: None,
        }
    }

    pub fn set_pin(&mut self, pin: &str) {
        self.pin_fingerprint = Some(crate::savesync::fingerprint(pin.as_bytes()));
    }

    pub fn check_pin(&self, pin: &str) -> bool {
        match self.pin_fingerprint {
            None => true,
            Some(fp) => fp == crate::savesync::fingerprint(pin.as_bytes()),
        }
    }

    /// Can this profile see/play a game with this age rating?
    /// Unknown rating is hidden from kids profiles: fail closed.
    pub fn can_play(&self, age_rating: Option<u8>) -> bool {
        if !self.is_kids {
            return true;
        }
        match (self.max_age_rating, age_rating) {
            (Some(max), Some(rating)) => rating <= max,
            _ => false,
        }
    }

    pub fn visible_games<'a>(
        &self,
        games: &'a [Game],
        rating_of: impl Fn(&Game) -> Option<u8>,
    ) -> Vec<&'a Game> {
        games
            .iter()
            .filter(|g| self.can_play(rating_of(g)))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenTimeState {
    Ok {
        remaining_minutes: u32,
    },
    /// Inside the last 10 minutes: warn, do not cut mid-game yet.
    Warning {
        remaining_minutes: u32,
    },
    Exhausted,
}

pub fn screen_time(profile: &Profile, played_today_minutes: u32) -> ScreenTimeState {
    match profile.daily_limit_minutes {
        None => ScreenTimeState::Ok {
            remaining_minutes: u32::MAX,
        },
        Some(limit) => {
            let remaining = limit.saturating_sub(played_today_minutes);
            if remaining == 0 {
                ScreenTimeState::Exhausted
            } else if remaining <= 10 {
                ScreenTimeState::Warning {
                    remaining_minutes: remaining,
                }
            } else {
                ScreenTimeState::Ok {
                    remaining_minutes: remaining,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Store;

    #[test]
    fn kids_profile_filters_and_limits() {
        let kid = Profile::kids("Sam", 7, 60);
        assert!(kid.can_play(Some(3)));
        assert!(!kid.can_play(Some(18)));
        assert!(!kid.can_play(None));
        assert_eq!(
            screen_time(&kid, 55),
            ScreenTimeState::Warning {
                remaining_minutes: 5
            }
        );
        assert_eq!(screen_time(&kid, 60), ScreenTimeState::Exhausted);
        let games = vec![Game::new(Store::Steam, "1", "Puzzle")];
        assert_eq!(kid.visible_games(&games, |_| Some(3)).len(), 1);
        assert_eq!(kid.visible_games(&games, |_| Some(16)).len(), 0);
    }

    #[test]
    fn pin_roundtrip() {
        let mut p = Profile::adult("Alex");
        assert!(p.check_pin("anything"));
        p.set_pin("1234");
        assert!(p.check_pin("1234"));
        assert!(!p.check_pin("0000"));
    }
}
