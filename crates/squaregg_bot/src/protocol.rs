//! The messages of `docs/bot-protocol.md`.

use serde::{Deserialize, Serialize};
use squaregg_rules::{Area, Board};

pub const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FromGame {
    Rules {
        rows: usize,
        cols: usize,
        target: i32,
        seconds: u64,
        scoring: String,
    },
    Start {
        position: u64,
        board: Board,
        #[serde(default)]
        last_area: Option<Area>,
        #[serde(default)]
        combo: i32,
        #[serde(default)]
        score: i32,
        left_ms: u64,
        #[serde(default)]
        pace_ms: u64,
    },
    Suggest {
        position: u64,
        think_ms: u64,
    },
    Popped {
        position: u64,
        area: Area,
        own: bool,
        combo: i32,
        score: i32,
        left_ms: u64,
    },
    Stop,
    Quit,
    /// From a newer version of the protocol.
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FromBot {
    Info {
        name: &'static str,
        version: &'static str,
        author: &'static str,
        protocol: u32,
        features: Vec<String>,
    },
    Ready,
    Error {
        reason: String,
    },
    Suggestion {
        position: u64,
        moves: Vec<Area>,
        line: Vec<Area>,
        expected: Points,
    },
}

/// Where the points come from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Points {
    pub eggs: i32,
    pub area: i32,
    pub combos: i32,
}

impl Points {
    pub fn sum(self) -> i32 {
        self.eggs + self.area + self.combos
    }
}
