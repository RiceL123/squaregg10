use core::fmt;

use bevy::prelude::*;

use rand::RngExt;

use super::playing::TilesPoppedEvent;

pub const ROWS: usize = 11;
pub const COLS: usize = 18;
const DURATION: f32 = 200.;

#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    pub upper: i32,
    pub lower: i32,
    pub left: i32,
    pub right: i32,
}

impl Default for Area {
    fn default() -> Self {
        Self {
            upper: i32::MIN,
            lower: i32::MAX,
            left: i32::MAX,
            right: i32::MIN,
        }
    }
}

impl Area {
    /// The area with these two cells (column, row) in opposite corners.
    pub fn between(a: IVec2, b: IVec2) -> Self {
        Self {
            upper: a.y.max(b.y),
            lower: a.y.min(b.y),
            left: a.x.min(b.x),
            right: a.x.max(b.x),
        }
    }

    pub fn intersect(&self, other: &Area) -> bool {
        if self.right < other.left || other.right < self.left {
            return false;
        }

        if self.upper < other.lower || other.upper < self.lower {
            return false;
        }

        true
    }
}

#[derive(Debug, Clone)]
pub struct Position {
    pub row: usize,
    pub col: usize,
}

pub struct Squaregg {
    pub board: Vec<Vec<Option<i32>>>,
    pub score: i32,
    pub combo: i32,
    pub timer: Timer,
    pub prev_area: Area,
}

impl fmt::Debug for Squaregg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.board
            .iter()
            .map(|row| {
                row.iter()
                    .map(|tile| match tile {
                        Some(val) => val.to_string(),
                        None => " ".to_string(),
                    })
                    .collect::<Vec<String>>()
                    .join("")
            })
            .collect::<Vec<String>>()
            .iter()
            .rev() // the way I spawned the tiles in board/mod.rs makes it upside down lmao so flip
            .for_each(|row| println!("{:?}", row));

        f.debug_struct("Point")
            // .field("board", &&self, board)
            .field("score", &self.score)
            .field("timer", &self.timer)
            .field("prev_area", &self.prev_area)
            .finish()
    }
}

impl Squaregg {
    pub fn new() -> Self {
        let mut rng_generator = rand::rng();

        Squaregg {
            board: (0..ROWS)
                .map(|_| {
                    (0..COLS)
                        .map(|_| Some(rng_generator.random_range(1..10)))
                        .collect()
                })
                .collect(),
            score: 0,
            combo: 0,
            timer: Timer::from_seconds(DURATION, TimerMode::Once),
            prev_area: Area::default(),
        }
    }

    /// Pops the tiles if they add up to 10, and otherwise leaves everything as it is.
    pub fn try_pop_tiles(&mut self, tiles: &[Position]) -> Option<TilesPoppedEvent> {
        let mut bounds = Area::default();

        for pos in tiles {
            if (pos.row as i32) < bounds.lower {
                bounds.lower = pos.row as i32
            }

            if (pos.row as i32) > bounds.upper {
                bounds.upper = pos.row as i32
            }

            if (pos.col as i32) < bounds.left {
                bounds.left = pos.col as i32
            }

            if (pos.col as i32) > bounds.right {
                bounds.right = pos.col as i32
            }
        }

        let sum = tiles.iter().try_fold(0i32, |acc, tile| {
            // a tile that was already popped fails the whole selection
            acc.checked_add(self.board[tile.row][tile.col]?)
        })?;
        if sum != 10 {
            return None;
        }

        for pos in tiles {
            self.board[pos.row][pos.col] = None;
        }

        let combo_points = match combo_multiplier(&bounds, &self.prev_area, self.combo) {
            Some(combo_points) => {
                self.combo += 1;
                combo_points
            }
            None => {
                self.combo = 0;
                0
            }
        };
        let area_points = area_multiplier(&bounds);

        self.score += tiles.len() as i32 + area_points + combo_points;
        self.prev_area = bounds.clone();

        Some(TilesPoppedEvent {
            area: bounds,
            area_points,
            combo: self.combo,
            combo_points,
        })
    }
}

fn area_multiplier(area: &Area) -> i32 {
    let width = area.right - area.left + 1;
    let height = area.upper - area.lower + 1;
    height * width
}

fn combo_multiplier(area: &Area, prev_area: &Area, curr_combo: i32) -> Option<i32> {
    match area.intersect(prev_area) {
        true => {
            let n_combo = curr_combo + 1;
            let combo_bonus = match n_combo {
                0..6 => (n_combo as f32).powf(1.5 as f32) as i32,
                _ => n_combo * 2,
            };
            Some(combo_bonus)
        }
        false => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_top_row(numbers: &[i32]) -> Squaregg {
        let mut game = Squaregg::new();
        for (col, number) in numbers.iter().enumerate() {
            game.board[0][col] = Some(*number);
        }
        game
    }

    fn tiles(cols: &[usize]) -> Vec<Position> {
        cols.iter().map(|&col| Position { row: 0, col }).collect()
    }

    #[test]
    fn popping_scores_the_tiles_and_their_area() {
        let mut game = with_top_row(&[3, 7]);
        let popped = game.try_pop_tiles(&tiles(&[0, 1])).unwrap();

        assert_eq!((popped.area_points, popped.combo), (2, 0));
        assert_eq!(game.score, 2 + 2);
        assert_eq!(game.board[0][0], None);
    }

    #[test]
    fn touching_the_previous_area_is_a_combo() {
        let mut game = with_top_row(&[4, 3, 7, 6]);
        game.try_pop_tiles(&tiles(&[1, 2])).unwrap();
        let popped = game.try_pop_tiles(&tiles(&[0, 3])).unwrap();

        assert_eq!(
            (popped.area_points, popped.combo, popped.combo_points),
            (4, 1, 1)
        );
        assert_eq!(game.score, (2 + 2) + (2 + 4 + 1));
    }

    #[test]
    fn other_sums_and_popped_tiles_change_nothing() {
        let mut game = with_top_row(&[3, 7, 1]);
        assert_eq!(game.try_pop_tiles(&tiles(&[0, 2])), None);
        game.try_pop_tiles(&tiles(&[0, 1])).unwrap();
        assert_eq!(game.try_pop_tiles(&tiles(&[0, 1])), None);
        assert_eq!(game.score, 4);
    }
}
