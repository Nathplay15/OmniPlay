//! "I have 30 minutes, pick something" random mode, weekly friend
//! challenges, and the pile of shame with a plan.
//!
//! Picks are deterministic given a seed (testable, and the same
//! seed reshuffles identically), filtered by time available and
//! installed state. Challenges compare friends on a weekly metric;
//! the backlog planner turns the unplayed pile into a schedule.

use crate::model::Game;
use serde::{Deserialize, Serialize};

/// Small deterministic PRNG (xorshift64) for reproducible picks.
pub fn next_random(state: &mut u64) -> u64 {
    let mut x = if *state == 0 {
        0x9E37_79B9_7F4A_7C15
    } else {
        *state
    };
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

/// Pick a game fitting the time available. `typical_session_minutes`
/// is what a satisfying session of that game takes (metadata);
/// unknown games are assumed to fit a short session.
pub fn pick_for_time(
    games: &[Game],
    minutes_available: u32,
    typical_session: impl Fn(&Game) -> Option<u32>,
    seed: u64,
) -> Option<&Game> {
    let candidates: Vec<&Game> = games
        .iter()
        .filter(|g| g.installed)
        .filter(|g| typical_session(g).unwrap_or(30) <= minutes_available)
        .collect();
    if candidates.is_empty() {
        return None;
    }
    let mut state = seed;
    let index = (next_random(&mut state) % candidates.len() as u64) as usize;
    Some(candidates[index])
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeeklyChallenge {
    pub title: String,
    /// Metric key, e.g. "minutes-played", "achievements", "games-finished".
    pub metric: String,
    pub week_start_unix: i64,
    pub scores: Vec<(String, u64)>,
}

impl WeeklyChallenge {
    /// Leaderboard, best first; ties share the better rank.
    pub fn leaderboard(&self) -> Vec<(usize, String, u64)> {
        let mut sorted = self.scores.clone();
        sorted.sort_by_key(|(_, score)| std::cmp::Reverse(*score));
        let mut board = Vec::new();
        for (i, (name, score)) in sorted.into_iter().enumerate() {
            let rank = if i > 0 && board.last().map(|(_, _, s)| *s) == Some(score) {
                board.last().map(|(r, _, _)| *r).unwrap()
            } else {
                i + 1
            };
            board.push((rank, name, score));
        }
        board
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BacklogGame {
    pub title: String,
    pub estimated_hours: u32,
    pub installed: bool,
}

/// Pile-of-shame plan: shortest games first (quick wins), with the
/// week each game lands in given a weekly gaming budget.
pub fn backlog_plan(backlog: &[BacklogGame], hours_per_week: u32) -> Vec<(String, u32)> {
    let budget = hours_per_week.max(1);
    let mut sorted: Vec<&BacklogGame> = backlog.iter().collect();
    sorted.sort_by_key(|g| g.estimated_hours);
    let mut elapsed_hours = 0u32;
    sorted
        .into_iter()
        .map(|game| {
            let week = elapsed_hours / budget + 1;
            elapsed_hours += game.estimated_hours;
            (game.title.clone(), week)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Store;

    #[test]
    fn pick_respects_time_and_seed() {
        let mut short = Game::new(Store::Steam, "1", "Short");
        short.installed = true;
        let mut long = Game::new(Store::Steam, "2", "Long");
        long.installed = true;
        let games = vec![short, long];
        let typical = |g: &Game| Some(if g.title == "Short" { 20 } else { 120 });
        for seed in 0..10 {
            assert_eq!(
                pick_for_time(&games, 30, typical, seed).unwrap().title,
                "Short"
            );
        }
        assert!(pick_for_time(&games, 10, typical, 1).is_none());
    }

    #[test]
    fn challenge_leaderboard_with_ties() {
        let challenge = WeeklyChallenge {
            title: "Most achievements".into(),
            metric: "achievements".into(),
            week_start_unix: 0,
            scores: vec![("Alex".into(), 12), ("Sam".into(), 12), ("Jo".into(), 5)],
        };
        let board = challenge.leaderboard();
        assert_eq!(board[0].0, 1);
        assert_eq!(board[1].0, 1);
        assert_eq!(board[2].0, 3);
    }

    #[test]
    fn backlog_plan_shortest_first() {
        let backlog = vec![
            BacklogGame {
                title: "Epic RPG".into(),
                estimated_hours: 80,
                installed: true,
            },
            BacklogGame {
                title: "Puzzle".into(),
                estimated_hours: 4,
                installed: true,
            },
            BacklogGame {
                title: "Shooter".into(),
                estimated_hours: 10,
                installed: false,
            },
        ];
        let plan = backlog_plan(&backlog, 7);
        assert_eq!(plan[0], ("Puzzle".to_string(), 1));
        assert_eq!(plan[1].0, "Shooter");
        assert_eq!(plan[2].0, "Epic RPG");
    }
}
