//! LAN party mode: what can this group play together right now?
//!
//! Each machine advertises its installed games on the local network
//! (mDNS, roadmap transport); this module intersects the libraries
//! and ranks games everyone has installed, then games everyone owns
//! but someone still needs to install (LAN transfer can fix that).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LanPeer {
    pub name: String,
    pub installed_game_ids: Vec<String>,
    pub owned_game_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommonGame {
    pub game_id: String,
    /// Peers who still need to install it.
    pub missing_install: Vec<String>,
}

/// Games every peer owns, ready-to-play first.
pub fn common_games(peers: &[LanPeer]) -> Vec<CommonGame> {
    if peers.is_empty() {
        return Vec::new();
    }
    let mut common: Vec<CommonGame> = peers[0]
        .owned_game_ids
        .iter()
        .filter(|id| peers.iter().all(|p| p.owned_game_ids.contains(id)))
        .map(|id| CommonGame {
            game_id: id.clone(),
            missing_install: peers
                .iter()
                .filter(|p| !p.installed_game_ids.contains(id))
                .map(|p| p.name.clone())
                .collect(),
        })
        .collect();
    common.sort_by_key(|g| (g.missing_install.len(), g.game_id.clone()));
    common
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intersection_ranked_by_readiness() {
        let peers = vec![
            LanPeer {
                name: "Alex".into(),
                installed_game_ids: vec!["a".into(), "b".into()],
                owned_game_ids: vec!["a".into(), "b".into(), "c".into()],
            },
            LanPeer {
                name: "Sam".into(),
                installed_game_ids: vec!["a".into()],
                owned_game_ids: vec!["a".into(), "b".into()],
            },
        ];
        let common = common_games(&peers);
        assert_eq!(common.len(), 2);
        assert_eq!(common[0].game_id, "a");
        assert!(common[0].missing_install.is_empty());
        assert_eq!(common[1].missing_install, vec!["Sam".to_string()]);
    }
}
