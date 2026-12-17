use bevy::prelude::*;

use super::squaregg::Area;

/// Tiles that added up to 10 were popped, and this is what that earned on top of one point each.
#[derive(Event, Debug, PartialEq)]
pub struct TilesPoppedEvent {
    pub area: Area,
    pub area_points: i32,
    /// How many pops in a row touched the one before them.
    pub combo: i32,
    pub combo_points: i32,
}
