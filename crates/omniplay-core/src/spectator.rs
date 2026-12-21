//! Local spectator mode: a second screen watches the game.
//!
//! The TV shows the game, a phone/tablet/second monitor shows the
//! same feed (or the map/guide view) without input. Transport is
//! the local network (Moonlight-style stream or HDMI split); this
//! module owns session rules: spectators never send input unless
//! the host promotes them to co-op.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpectatorView {
    /// Mirror of the game feed.
    GameFeed,
    /// Map/guide overlay view instead of the feed.
    Companion,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spectator {
    pub name: String,
    pub view: SpectatorView,
    /// Promoted spectators can send controller input (co-op).
    pub can_input: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpectatorSession {
    pub game_id: String,
    pub host: String,
    pub spectators: Vec<Spectator>,
    pub max_spectators: usize,
}

impl SpectatorSession {
    pub fn join(&mut self, name: &str, view: SpectatorView) -> Result<(), String> {
        if self.spectators.iter().any(|s| s.name == name) {
            return Err("already watching".to_string());
        }
        if self.spectators.len() >= self.max_spectators {
            return Err("spectator limit reached".to_string());
        }
        self.spectators.push(Spectator {
            name: name.to_string(),
            view,
            can_input: false,
        });
        Ok(())
    }

    pub fn promote(&mut self, name: &str) -> bool {
        match self.spectators.iter_mut().find(|s| s.name == name) {
            Some(spectator) => {
                spectator.can_input = true;
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spectators_watch_then_promote() {
        let mut session = SpectatorSession {
            game_id: "steam:1".into(),
            host: "Alex".into(),
            spectators: vec![],
            max_spectators: 2,
        };
        session.join("Sam", SpectatorView::GameFeed).unwrap();
        assert!(!session.spectators[0].can_input);
        assert!(session.promote("Sam"));
        assert!(session.spectators[0].can_input);
        session.join("Jo", SpectatorView::Companion).unwrap();
        assert!(session.join("Kim", SpectatorView::GameFeed).is_err());
    }
}
