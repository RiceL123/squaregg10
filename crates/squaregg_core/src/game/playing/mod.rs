use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use super::squaregg::{Area, Position};

/// Tiles that added up to 10 were popped. Triggering this is what pops them, no matter whether
/// that was the player, a teammate or a recording.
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
    /// It happened a while ago, so there is no sound and text for it.
    #[serde(default)]
    pub late: bool,
}
