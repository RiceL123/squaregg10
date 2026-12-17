//! What the current round is: played alone, together, or a recording.

use bevy::prelude::*;
use rand::RngExt;
use serde::{Deserialize, Serialize};

use super::squaregg::{generate_board, DURATION, MAPS};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Solo,
    Coop,
    Replay,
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
}

/// A round at some moment. The co-op server sends this, and recordings start with it.
#[derive(Clone, Serialize, Deserialize)]
pub struct Round {
    pub map: u32,
    pub board: Vec<Vec<Option<i32>>>,
    pub starts_in_ms: u64,
    pub left_ms: u64,
    pub score: i32,
}

impl Round {
    pub fn new(map: u32) -> Self {
        Self {
            map,
            board: generate_board(map),
            starts_in_ms: 3000,
            left_ms: DURATION.as_millis() as u64,
            score: 0,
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
    session.mode == Mode::Replay
}
