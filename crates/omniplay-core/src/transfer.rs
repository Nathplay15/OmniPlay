//! LAN game transfer and family library sharing.
//!
//! Copying an installed game from the PC to the handheld over the
//! local network instead of re-downloading it (Steam does this
//! between its own clients; OmniPlay plans it for every store).
//! Only games the receiving account owns may be transferred into a
//! playable state: files move, licenses never do. The family
//! library is the same idea for people: see what the household owns,
//! install from the LAN copy, play under your own account.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferPlan {
    pub game_id: String,
    pub total_bytes: u64,
    /// Bytes already present at the destination (resume support).
    pub already_present_bytes: u64,
    pub estimated_seconds: u64,
}

pub fn plan_transfer(
    game_id: &str,
    total_bytes: u64,
    already_present_bytes: u64,
    lan_mbps_measured: u32,
) -> TransferPlan {
    let remaining = total_bytes.saturating_sub(already_present_bytes);
    let bytes_per_second = (u64::from(lan_mbps_measured.max(1)) * 1_000_000 / 8).max(1);
    TransferPlan {
        game_id: game_id.to_string(),
        total_bytes,
        already_present_bytes: already_present_bytes.min(total_bytes),
        estimated_seconds: remaining / bytes_per_second,
    }
}

/// Is LAN transfer worth it versus re-downloading? Yes when the LAN
/// is meaningfully faster than the internet connection.
pub fn lan_is_worth_it(lan_mbps: u32, internet_mbps: u32) -> bool {
    lan_mbps > internet_mbps.saturating_mul(3) / 2
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FamilyMember {
    pub name: String,
    /// Game ids this member owns (their accounts, their licenses).
    pub owned_game_ids: Vec<String>,
    /// Game ids installed on a machine reachable on the LAN.
    pub installed_on_lan: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FamilyGame {
    pub game_id: String,
    pub owners: Vec<String>,
    /// A LAN copy exists to install from without re-downloading.
    pub lan_copy_available: bool,
}

/// Household view: every game anyone owns, who owns it, and whether
/// a local copy can seed the install. Playing still requires owning
/// the game (or the store's own family-sharing rules).
pub fn family_library(members: &[FamilyMember]) -> Vec<FamilyGame> {
    let mut games: Vec<FamilyGame> = Vec::new();
    for member in members {
        for id in &member.owned_game_ids {
            match games.iter_mut().find(|g| &g.game_id == id) {
                Some(game) => game.owners.push(member.name.clone()),
                None => games.push(FamilyGame {
                    game_id: id.clone(),
                    owners: vec![member.name.clone()],
                    lan_copy_available: false,
                }),
            }
        }
    }
    for game in &mut games {
        game.lan_copy_available = members
            .iter()
            .any(|m| m.installed_on_lan.contains(&game.game_id));
    }
    games.sort_by(|a, b| a.game_id.cmp(&b.game_id));
    games
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfer_estimate_and_resume() {
        // 80 GB at 800 Mbps LAN = 100 MB/s -> 800 s, half already there.
        let plan = plan_transfer("steam:1", 80_000_000_000, 40_000_000_000, 800);
        assert_eq!(plan.estimated_seconds, 400);
        assert!(lan_is_worth_it(800, 100));
        assert!(!lan_is_worth_it(100, 800));
    }

    #[test]
    fn family_view() {
        let members = vec![
            FamilyMember {
                name: "Alex".into(),
                owned_game_ids: vec!["steam:1".into(), "gog:2".into()],
                installed_on_lan: vec!["steam:1".into()],
            },
            FamilyMember {
                name: "Sam".into(),
                owned_game_ids: vec!["steam:1".into()],
                installed_on_lan: vec![],
            },
        ];
        let library = family_library(&members);
        assert_eq!(library.len(), 2);
        let shared = library.iter().find(|g| g.game_id == "steam:1").unwrap();
        assert_eq!(shared.owners.len(), 2);
        assert!(shared.lan_copy_available);
        let solo = library.iter().find(|g| g.game_id == "gog:2").unwrap();
        assert!(!solo.lan_copy_available);
    }
}
