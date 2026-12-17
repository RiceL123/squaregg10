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

/// The cells whose middle is in the rectangle.
pub fn cells_in(rect: Rect, config: &GameConfig) -> Option<Area> {
    let pitch = config.tile_size + config.tile_gap;
    let last = IVec2::new(COLS as i32, ROWS as i32) - 1;
    let min = (rect.min / pitch + last.as_vec2() / 2.).ceil().as_ivec2();
    let max = (rect.max / pitch + last.as_vec2() / 2.).floor().as_ivec2();
    let (min, max) = (min.max(IVec2::ZERO), max.min(last));
    (min.x <= max.x && min.y <= max.y).then(|| Area::between(min, max))
}

/// The cell at a position, or the one that is closest to it.
pub fn cell_at(position: Vec2, config: &GameConfig) -> IVec2 {
    let last = IVec2::new(COLS as i32, ROWS as i32) - 1;
    let cell = position / (config.tile_size + config.tile_gap) + last.as_vec2() / 2.;
    cell.round().as_ivec2().clamp(IVec2::ZERO, last)
}

/// On the board, or less than a cell away from it.
pub fn near_board(position: Vec2, config: &GameConfig) -> bool {
    let reach = board_size(config) / 2. + config.tile_size + config.tile_gap;
    position.abs().cmplt(reach).all()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rectangle_selects_the_cells_whose_middle_it_covers() {
        let config = GameConfig::default();
        let area = Area::between(IVec2::new(2, 3), IVec2::new(5, 4));
        let rect = area_rect(&area, &config);

        assert_eq!(cells_in(rect, &config), Some(area.clone()));
        assert_eq!(cells_in(rect.inflate(-20.), &config), Some(area));
        assert_eq!(cells_in(Rect::new(1., 1., 2., 2.), &config), None);
    }

    #[test]
    fn every_position_has_a_closest_cell() {
        let config = GameConfig::default();
        let center = cell_center(17, 4, &config);

        assert_eq!(
            cell_at(center + Vec2::new(-12., 15.), &config),
            IVec2::new(17, 4)
        );
        assert_eq!(
            cell_at(center + Vec2::new(90., 0.), &config),
            IVec2::new(17, 4)
        );
        assert!(near_board(center + Vec2::X * 40., &config));
        assert!(!near_board(center + Vec2::X * 90., &config));
    }

    #[test]
    fn a_rectangle_bigger_than_the_board_selects_all_of_it() {
        let everything = Rect::new(-5000., -5000., 5000., 5000.);
        let last = IVec2::new(COLS as i32 - 1, ROWS as i32 - 1);
        assert_eq!(
            cells_in(everything, &GameConfig::default()),
            Some(Area::between(IVec2::ZERO, last))
        );
    }
}
