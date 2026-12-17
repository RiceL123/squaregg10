//! How a bot points at things, so that everyone can follow it: its cursor goes to one corner of the
//! area and from there to the other, with everything in between selected.

use std::time::Duration;

use bevy::prelude::*;

use crate::{
    game::{
        game_ui::board::conversions::{area_rect, cell_at, cell_center},
        pointers::Pointer,
        squaregg::Area,
    },
    menu::settings::GameConfig,
};

/// How long it takes for that, if there is enough time.
const REACH: Duration = Duration::from_millis(900);

/// The part of it in which it goes to the first corner, and the part in which it selects.
const APPROACH: f32 = 0.4;
const SELECTING: (f32, f32) = (0.45, 0.85);

/// Of the time between two pops.
pub fn reach(pause: Duration) -> Duration {
    REACH.min(pause.mul_f32(0.75))
}

/// Where it points after this part (0 to 1) of the way, if it began at `from`.
pub fn point(from: Vec2, area: &Area, progress: f32, config: &GameConfig) -> Pointer {
    // it begins at the corner that is closer
    let sides = [(area.left, area.right), (area.lower, area.upper)];
    let start = cell_at(from, config);
    let near = |(low, high): (i32, i32), at: i32| match (at - low).abs() <= (at - high).abs() {
        true => (low, high),
        false => (high, low),
    };
    let (x, y) = (near(sides[0], start.x), near(sides[1], start.y));
    let (first, last) = (IVec2::new(x.0, y.0), IVec2::new(x.1, y.1));
    let [corner, opposite] = [first, last].map(|cell| cell_center(cell.x, cell.y, config));

    let part = |from: f32, to: f32| {
        let part = ((progress - from) / (to - from)).clamp(0., 1.);
        EaseFunction::SineInOut.sample_clamped(part)
    };
    if progress < SELECTING.0 {
        return Pointer::new(from.lerp(corner, part(0., APPROACH)), None);
    }
    let position = corner.lerp(opposite, part(SELECTING.0, SELECTING.1));
    let selected = Area::between(first, cell_at(position, config));
    Pointer::new(position, Some(area_rect(&selected, config)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_whole_area_is_selected_in_the_end() {
        let config = GameConfig::default();
        let area = Area::between(IVec2::new(2, 3), IVec2::new(5, 4));
        for from in [Vec2::new(-500., 300.), Vec2::ZERO, Vec2::new(90., -200.)] {
            let at = |progress| point(from, &area, progress, &config);
            assert_eq!(at(0.), Pointer::new(from, None));
            let all = Some(area_rect(&area, &config));
            assert_eq!(at(1.), Pointer::new(at(1.).position(), all));
            let one_egg = at(SELECTING.0).rect().unwrap().size();
            assert_eq!(one_egg, Vec2::splat(45.));
        }
    }
}
