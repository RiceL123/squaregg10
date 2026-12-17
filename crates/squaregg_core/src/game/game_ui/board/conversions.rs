use bevy::prelude::*;

use crate::{
    game::squaregg::{Area, COLS, ROWS},
    menu::settings::GameConfig,
};

/// Where a cell's middle is in the world. The board is centered on the origin.
pub fn cell_center(col: i32, row: i32, config: &GameConfig) -> Vec2 {
    let middle = Vec2::new(COLS as f32 - 1., ROWS as f32 - 1.) / 2.;
    (Vec2::new(col as f32, row as f32) - middle) * (config.tile_size + config.tile_gap)
}

/// The part of the world that an area covers, including half the gap around it.
pub fn area_rect(area: &Area, config: &GameConfig) -> Rect {
    Rect::from_corners(
        cell_center(area.left, area.lower, config),
        cell_center(area.right, area.upper, config),
    )
    .inflate((config.tile_size + config.tile_gap) / 2.)
}

/// Makes a 1x1 sprite cover the rectangle.
pub fn cover(rect: Rect, z: f32) -> Transform {
    Transform::from_translation(rect.center().extend(z)).with_scale(rect.size().extend(1.))
}

pub fn board_size(config: &GameConfig) -> Vec2 {
    Vec2::new(COLS as f32, ROWS as f32) * (config.tile_size + config.tile_gap)
}
