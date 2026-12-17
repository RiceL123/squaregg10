use bevy::prelude::*;

use crate::{
    game::{
        squaregg::{Area, COLS, ROWS},
        view::View,
    },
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

/// What dragging the mouse from one corner to the other selects: the eggs whose middle is in between,
/// and those that the corners themselves are on. Along a single row or column, the line doesn't have
/// to go through the middle of the eggs.
pub fn dragged_over(corners: [Vec2; 2], upright: &View, config: &GameConfig) -> Option<Area> {
    let dragged = Rect::from_corners(corners[0], corners[1]);
    let board = board_size(config) / 2.;
    if dragged.min.cmpgt(board).any() || dragged.max.cmplt(-board).any() {
        return None;
    }

    let pitch = config.tile_size + config.tile_gap;
    let last = IVec2::new(COLS as i32, ROWS as i32) - 1;
    let nearest = cell_at(dragged.center(), config);
    let mut first = (dragged.min / pitch + last.as_vec2() / 2.)
        .ceil()
        .as_ivec2();
    let mut end = (dragged.max / pitch + last.as_vec2() / 2.)
        .floor()
        .as_ivec2();
    (first, end) = (first.max(IVec2::ZERO), end.min(last));
    let none = first.cmpgt(end);
    first = IVec2::select(none, nearest, first);
    end = IVec2::select(none, nearest, end);

    for corner in corners {
        let cell = cell_at(corner, config);
        let from_middle = corner - cell_center(cell.x, cell.y, config);
        // how far it is beside the middle of a line doesn't matter
        let from_middle = upright.to_screen(Vec2::select(none, Vec2::ZERO, from_middle));
        if (from_middle / EGG).length() < 1. {
            (first, end) = (first.min(cell), end.max(cell));
        }
    }
    Some(Area::between(first, end))
}

/// From an egg's middle to its edge, to the side and up.
const EGG: Vec2 = Vec2::new(17., 21.);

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
    fn dragging_along_a_line_selects_it_at_any_height() {
        let config = GameConfig::default();
        let view = View::default();
        let row = Area::between(IVec2::new(3, 5), IVec2::new(6, 5));
        let column = Area::between(IVec2::new(3, 2), IVec2::new(3, 5));

        for off in [-14., -5., 0., 5., 14.] {
            let from = cell_center(3, 5, &config);
            let right = cell_center(6, 5, &config) + Vec2::Y * off;
            let line = [from + Vec2::new(12., off), right - Vec2::X * 12.];
            assert_eq!(dragged_over(line, &view, &config), Some(row.clone()));
            let down = cell_center(3, 2, &config) + Vec2::X * off;
            let line = [from + Vec2::new(off, -12.), down + Vec2::Y * 12.];
            assert_eq!(dragged_over(line, &view, &config), Some(column.clone()));
        }
    }

    #[test]
    fn dragging_around_eggs_leaves_out_the_ones_beside_them() {
        let config = GameConfig::default();
        let view = View::default();
        let area = Area::between(IVec2::new(2, 3), IVec2::new(5, 4));

        // the corners are in the gaps between four eggs, or a bit too far
        for too_far in [0., 3.] {
            let around = area_rect(&area, &config).inflate(too_far);
            let corners = [around.min, around.max];
            assert_eq!(dragged_over(corners, &view, &config), Some(area.clone()));
        }

        let beside = Vec2::new(-600., 0.);
        assert_eq!(dragged_over([beside, beside + 50.], &view, &config), None);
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
