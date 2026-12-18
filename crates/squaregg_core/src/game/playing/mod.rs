use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::squaregg::{Area, Position, Squaregg};

/// The player selected tiles that don't add up to the target.
#[derive(Event)]
pub struct SelectionRejected {
    pub area: Area,
    pub sum: i32,
}

/// Tiles that added up to the target were popped. Triggering this is what pops them, no matter whether
/// that was the player, someone else or a recording.
#[derive(Event, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TilesPoppedEvent {
    pub tiles: Vec<Position>,
    pub area: Area,
    pub area_points: i32,
    /// How many pops in a row touched the one before them.
    pub combo: i32,
    pub combo_points: i32,
    /// The total after this.
    pub score: i32,
    /// Where the other eggs went, in recordings from when they didn't wait before they shuffled.
    #[serde(default, skip_serializing)]
    pub shuffled: Vec<(Position, Position)>,
    /// It happened a while ago, so there is no sound and text for it.
    #[serde(default)]
    pub late: bool,
}

/// Nothing added up to the target for a while, so the eggs that are left go from here to there. Triggering
/// this is what moves them.
#[derive(Event, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EggsShuffledEvent {
    pub moves: Vec<(Position, Position)>,
}

/// Two players went for the same eggs, and the board turned out differently from what was shown.
/// Triggering this sets it right.
#[derive(Event, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoardCorrectedEvent {
    pub popped: Vec<Position>,
    /// With their numbers. After a shuffle it can also be another egg than the one that was there.
    pub restored: Vec<(Position, i32)>,
    pub area: Area,
    pub combo: i32,
    pub score: i32,
}

impl BoardCorrectedEvent {
    /// What has to change to get from one to the other.
    // only happens in rooms, and those are only in browsers
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub fn between(shown: &Squaregg, real: &Squaregg) -> Option<Self> {
        let mut popped = Vec::new();
        let mut restored = Vec::new();
        for (row, numbers) in real.board.iter().enumerate() {
            for (col, number) in numbers.iter().enumerate() {
                let position = Position { row, col };
                match (shown.board[row][col], number) {
                    (Some(_), None) => popped.push(position),
                    (shown, Some(number)) if shown != Some(*number) => {
                        restored.push((position, *number));
                    }
                    _ => {}
                }
            }
        }
        let state = |game: &Squaregg| (game.score, game.combo, game.prev_area.clone());
        let same = popped.is_empty() && restored.is_empty() && state(shown) == state(real);
        (!same).then(|| Self {
            popped,
            restored,
            area: real.prev_area.clone(),
            combo: real.combo,
            score: real.score,
        })
    }
}
