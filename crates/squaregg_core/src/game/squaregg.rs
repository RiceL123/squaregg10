use core::{fmt, time::Duration};

use bevy::prelude::*;

use serde::{Deserialize, Serialize};

use super::{
    playing::{BoardCorrectedEvent, TilesPoppedEvent},
    session::Round,
};

pub const ROWS: usize = 11;
pub const COLS: usize = 18;
pub const DURATION: Duration = Duration::from_secs(200);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

    pub fn contains(&self, row: usize, col: usize) -> bool {
        let (row, col) = (row as i32, col as i32);
        (self.lower..=self.upper).contains(&row) && (self.left..=self.right).contains(&col)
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

/// In JSON this is `[row, col]`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(from = "(usize, usize)", into = "(usize, usize)")]
pub struct Position {
    pub row: usize,
    pub col: usize,
}

impl From<(usize, usize)> for Position {
    fn from((row, col): (usize, usize)) -> Self {
        Self { row, col }
    }
}

impl From<Position> for (usize, usize) {
    fn from(position: Position) -> Self {
        (position.row, position.col)
    }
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
    pub fn from_round(round: &Round) -> Self {
        let mut timer = Timer::new(DURATION, TimerMode::Once);
        timer.set_elapsed(DURATION.saturating_sub(Duration::from_millis(round.left_ms)));
        Squaregg {
            board: round.board.clone(),
            score: round.score,
            combo: 0,
            timer,
            prev_area: Area::default(),
        }
    }

    /// The tiles that are still there in this part of the board.
    pub fn tiles_in(&self, area: &Area) -> Vec<Position> {
        let mut tiles = Vec::new();
        for (row, numbers) in self.board.iter().enumerate() {
            for (col, number) in numbers.iter().enumerate() {
                if number.is_some() && area.contains(row, col) {
                    tiles.push(Position { row, col });
                }
            }
        }
        tiles
    }

    /// What the tiles in this part of the board add up to.
    pub fn sum(&self, selection: &Area) -> i32 {
        let tiles = self.tiles_in(selection);
        tiles
            .iter()
            .filter_map(|tile| self.board[tile.row][tile.col])
            .sum()
    }

    /// What popping this part of the board does, if its tiles add up to [`SUM_TARGET`].
    pub fn try_pop(&self, selection: &Area) -> Option<TilesPoppedEvent> {
        if self.sum(selection) != SUM_TARGET {
            return None;
        }
        let tiles = self.tiles_in(selection);

        // only as far as there are tiles, however big the selection was
        let mut area = Area::default();
        for tile in &tiles {
            area.lower = area.lower.min(tile.row as i32);
            area.upper = area.upper.max(tile.row as i32);
            area.left = area.left.min(tile.col as i32);
            area.right = area.right.max(tile.col as i32);
        }

        let area_points = area_multiplier(&area);
        let combo = match area.intersect(&self.prev_area) {
            true => self.combo + 1,
            false => 0,
        };
        let combo_points = combo_points(combo);

        Some(TilesPoppedEvent {
            score: self.score + tiles.len() as i32 + area_points + combo_points,
            tiles,
            area,
            area_points,
            combo,
            combo_points,
            late: false,
        })
    }

    pub fn apply(&mut self, popped: &TilesPoppedEvent) {
        for tile in &popped.tiles {
            self.board[tile.row][tile.col] = None;
        }
        self.score = popped.score;
        self.combo = popped.combo;
        self.prev_area = popped.area.clone();
    }

    pub fn correct(&mut self, corrected: &BoardCorrectedEvent) {
        for tile in &corrected.popped {
            self.board[tile.row][tile.col] = None;
        }
        for (tile, number) in &corrected.restored {
            self.board[tile.row][tile.col] = Some(*number);
        }
        self.score = corrected.score;
        self.combo = corrected.combo;
        self.prev_area = corrected.area.clone();
    }
}

/// What a selection has to add up to.
pub const SUM_TARGET: i32 = 10;

/// How many maps there are: their numbers have up to 6 digits.
pub const MAPS: u32 = 1_000_000;

/// The same map is the same board for everyone, so this must not change. The co-op server makes
/// the same boards in `site/lib/squaregg_site/coop/game.ex`. The random numbers are splitmix32.
pub fn generate_board(map: u32) -> Vec<Vec<Option<i32>>> {
    let mut state = map;
    let mut number = || {
        state = state.wrapping_add(0x9E37_79B9);
        let mut z = state;
        z = (z ^ (z >> 16)).wrapping_mul(0x21F0_AAAD);
        z = (z ^ (z >> 15)).wrapping_mul(0x735A_2D97);
        z ^= z >> 15;
        1 + ((z as u64 * 9) >> 32) as i32
    };
    (0..ROWS)
        .map(|_| (0..COLS).map(|_| Some(number())).collect())
        .collect()
}

fn area_multiplier(area: &Area) -> i32 {
    let width = area.right - area.left + 1;
    let height = area.upper - area.lower + 1;
    height * width
}

/// What the n-th pop in a row that touches the one before it earns.
pub fn combo_points(combo: i32) -> i32 {
    match combo {
        0..6 => (combo as f32).powf(1.5) as i32,
        _ => combo * 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_bottom_row(numbers: &[i32]) -> Squaregg {
        let mut game = Squaregg::from_round(&Round::new(0));
        for (col, number) in numbers.iter().enumerate() {
            game.board[0][col] = Some(*number);
        }
        game
    }

    fn pop(game: &mut Squaregg, left: i32, right: i32) -> Option<TilesPoppedEvent> {
        let popped = game.try_pop(&Area::between(IVec2::new(left, 0), IVec2::new(right, 0)))?;
        game.apply(&popped);
        Some(popped)
    }

    #[test]
    fn popping_scores_the_tiles_and_their_area() {
        let mut game = with_bottom_row(&[3, 7]);
        let popped = pop(&mut game, 0, 1).unwrap();

        assert_eq!((popped.area_points, popped.combo), (2, 0));
        assert_eq!(game.score, 2 + 2);
        assert_eq!(game.board[0][0], None);
    }

    #[test]
    fn touching_the_previous_area_is_a_combo() {
        let mut game = with_bottom_row(&[4, 3, 7, 6]);
        pop(&mut game, 1, 2).unwrap();
        let popped = pop(&mut game, 0, 3).unwrap();

        assert_eq!(
            (popped.area_points, popped.combo, popped.combo_points),
            (4, 1, 1)
        );
        assert_eq!(game.score, (2 + 2) + (2 + 4 + 1));
    }

    #[test]
    fn the_area_only_reaches_as_far_as_there_are_tiles() {
        let mut game = with_bottom_row(&[3, 7, 2, 8]);
        pop(&mut game, 0, 1).unwrap();
        assert_eq!(pop(&mut game, 0, 3).unwrap().area_points, 2);
    }

    #[test]
    fn other_sums_change_nothing() {
        let mut game = with_bottom_row(&[3, 7, 1]);
        assert_eq!(pop(&mut game, 0, 2), None);
        assert_eq!(game.score, 0);
        assert!(game.board[0][0].is_some());
    }

    #[test]
    fn a_round_can_be_joined_halfway() {
        let mut round = Round::new(0);
        round.left_ms = 150_000;
        round.score = 4;
        let game = Squaregg::from_round(&round);

        assert_eq!(game.score, 4);
        assert_eq!(game.timer.remaining(), Duration::from_secs(150));
    }

    #[test]
    fn maps_never_change() {
        let bottom_row =
            |map| -> Vec<_> { generate_board(map)[0].iter().flatten().copied().collect() };
        assert_eq!(
            bottom_row(0),
            [4, 8, 7, 5, 7, 9, 5, 6, 9, 5, 2, 5, 6, 5, 7, 9, 6, 7]
        );
        assert_eq!(
            bottom_row(123456),
            [8, 6, 6, 3, 6, 7, 9, 2, 6, 4, 4, 6, 7, 2, 2, 3, 2, 3]
        );
        let top_row: Vec<_> = generate_board(999999)[10]
            .iter()
            .flatten()
            .copied()
            .collect();
        assert_eq!(
            top_row,
            [9, 8, 7, 7, 2, 5, 4, 4, 7, 2, 3, 9, 6, 4, 6, 9, 8, 7]
        );
    }
}
