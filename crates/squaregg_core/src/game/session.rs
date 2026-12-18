//! What the current round is: played alone, together, a recording, or a puzzle.

use std::time::Duration;

use bevy::prelude::*;
use rand::RngExt;
use serde::{Deserialize, Serialize};

use super::squaregg::{generate_board, PuzzleId, DURATION, MAPS};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Solo,
    Versus,
    /// Of a round, or of how this puzzle was solved.
    Replay(Option<PuzzleId>),
    /// Alone and without a clock, until there are enough points.
    Puzzle(PuzzleId),
}

impl Mode {
    /// The one that is played or shown.
    pub fn puzzle(self) -> Option<PuzzleId> {
        match self {
            Mode::Puzzle(id) => Some(id),
            Mode::Replay(puzzle) => puzzle,
            Mode::Solo | Mode::Versus => None,
        }
    }
}

#[derive(Resource)]
pub struct Session {
    pub mode: Mode,
    /// Where the round starts from.
    pub round: Round,
}

impl Session {
    pub fn solo(map: u32) -> Self {
        Self {
            mode: Mode::Solo,
            round: Round::new(map),
        }
    }

    pub fn puzzle(id: PuzzleId) -> Self {
        Self {
            mode: Mode::Puzzle(id),
            round: Round {
                board: id.puzzle().board.clone(),
                starts_in_ms: 0,
                is_puzzle: true,
                // it isn't on any map, so this is only what the maps in the menu begin with
                ..Round::new(random_map())
            },
        }
    }
}

/// A round at some moment. The versus server sends this, and recordings start with it.
#[derive(Clone, Serialize, Deserialize)]
pub struct Round {
    pub map: u32,
    pub board: Vec<Vec<Option<i32>>>,
    pub starts_in_ms: u64,
    pub left_ms: u64,
    pub score: i32,
    /// The eggs don't shuffle in those.
    #[serde(default)]
    pub is_puzzle: bool,
}

impl Round {
    pub fn new(map: u32) -> Self {
        Self {
            map,
            board: generate_board(map),
            starts_in_ms: 3000,
            left_ms: DURATION.as_millis() as u64,
            score: 0,
            is_puzzle: false,
        }
    }

    /// The same round this much later.
    pub fn after(self, time: Duration) -> Self {
        let ms = time.as_millis() as u64;
        Self {
            starts_in_ms: self.starts_in_ms.saturating_sub(ms),
            left_ms: self
                .left_ms
                .saturating_sub(ms.saturating_sub(self.starts_in_ms)),
            ..self
        }
    }
}

pub fn random_map() -> u32 {
    rand::rng().random_range(0..MAPS)
}

/// How a map is shown everywhere.
pub fn map_name(map: u32) -> String {
    format!("{map:06}")
}

pub fn is_replay(session: Res<Session>) -> bool {
    matches!(session.mode, Mode::Replay(_))
}

pub fn is_puzzle(session: Res<Session>) -> bool {
    matches!(session.mode, Mode::Puzzle(_))
}

/// Puzzles aren't: they can take as long as they want, and a pop that is taken back never happened. Only
/// what solved them is kept.
pub fn is_recorded(session: Res<Session>) -> bool {
    matches!(session.mode, Mode::Solo | Mode::Versus)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_round_first_counts_down_and_then_runs_out() {
        let times = |secs| {
            let round = Round::new(7).after(Duration::from_secs(secs));
            (round.starts_in_ms, round.left_ms)
        };
        assert_eq!(times(0), (3000, 200_000));
        assert_eq!(times(2), (1000, 200_000));
        assert_eq!(times(13), (0, 190_000));
        assert_eq!(times(500), (0, 0));
    }
}
