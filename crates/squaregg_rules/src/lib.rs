//! The rules of Squaregg: the maps, what can be popped and what that scores. The game, the bots and
//! their tests share them. The versus server has the same rules in
//! `site/lib/squaregg_site/coop/game.ex`, so change both together.

use std::time::Duration;

use serde::{Deserialize, Serialize};

pub mod puzzles;
pub mod shuffle;

pub const ROWS: usize = 11;
pub const COLS: usize = 18;
pub const DURATION: Duration = Duration::from_secs(200);

/// What a selection has to add up to.
pub const SUM_TARGET: i32 = 10;

/// How many maps there are: their numbers have up to 6 digits.
pub const MAPS: u32 = 1_000_000;

/// The rows from the bottom up, with `None` where there is no egg any more.
pub type Board = Vec<Vec<Option<i32>>>;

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
    pub fn between(a: impl Into<(i32, i32)>, b: impl Into<(i32, i32)>) -> Self {
        let (a, b) = (a.into(), b.into());
        Self {
            upper: a.1.max(b.1),
            lower: a.1.min(b.1),
            left: a.0.min(b.0),
            right: a.0.max(b.0),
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

/// The board of a round and everything that counts for the next pop.
#[derive(Debug, Clone, PartialEq)]
pub struct Game {
    pub board: Board,
    pub score: i32,
    pub combo: i32,
    /// What popped last. The default one is nowhere, so nothing touches it.
    pub prev_area: Area,
}

/// What popping a part of the board does.
#[derive(Debug, Clone, PartialEq)]
pub struct Pop {
    pub tiles: Vec<Position>,
    /// Only as big as its tiles need it to be.
    pub area: Area,
    pub area_points: i32,
    /// How many pops in a row touched the one before them.
    pub combo: i32,
    pub combo_points: i32,
    /// The total after this.
    pub score: i32,
}

impl Game {
    pub fn new(board: Board) -> Self {
        Self {
            board,
            score: 0,
            combo: 0,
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
    pub fn try_pop(&self, selection: &Area) -> Option<Pop> {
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

        Some(Pop {
            score: self.score + tiles.len() as i32 + area_points + combo_points,
            tiles,
            area,
            area_points,
            combo,
            combo_points,
        })
    }

    pub fn apply(&mut self, pop: &Pop) {
        for tile in &pop.tiles {
            self.board[tile.row][tile.col] = None;
        }
        self.score = pop.score;
        self.combo = pop.combo;
        self.prev_area = pop.area.clone();
    }
}

/// Every area that adds up to the target, only as big as its eggs need it to be, and how many eggs
/// it has.
pub fn areas_to_pop(board: &[Vec<Option<i32>>]) -> Vec<(Area, i32)> {
    let mut areas = Vec::new();
    find_areas(board, |area, eggs| {
        areas.push((area, eggs));
        true
    });
    areas
}

/// Whether there is any.
pub fn can_pop(board: &[Vec<Option<i32>>]) -> bool {
    let mut can = false;
    find_areas(board, |_, _| {
        can = true;
        false
    });
    can
}

/// Stops when `found` returns `false`.
fn find_areas(board: &[Vec<Option<i32>>], mut found: impl FnMut(Area, i32) -> bool) {
    for lower in 0..ROWS {
        // what every column adds up to between the lower and the upper row, and its eggs
        let mut columns = [(0, 0); COLS];
        for upper in lower..ROWS {
            for (column, number) in columns.iter_mut().zip(&board[upper]) {
                column.0 += number.unwrap_or(0);
                column.1 += number.is_some() as i32;
            }

            for left in (0..COLS).filter(|col| columns[*col].1 > 0) {
                let (mut sum, mut eggs) = (0, 0);
                // the first one with enough always has an egg
                let Some(right) = (left..COLS).find(|col| {
                    sum += columns[*col].0;
                    eggs += columns[*col].1;
                    sum >= SUM_TARGET
                }) else {
                    break;
                };
                let has_eggs = |row: usize| board[row][left..=right].iter().any(Option::is_some);
                if sum == SUM_TARGET && has_eggs(lower) && has_eggs(upper) {
                    let corner = |col, row| (col as i32, row as i32);
                    let area = Area::between(corner(left, lower), corner(right, upper));
                    if !found(area, eggs) {
                        return;
                    }
                }
            }
        }
    }
}

/// The same map is the same board for everyone, so this must not change. The versus server makes
/// the same boards. The random numbers are splitmix32.
pub fn generate_board(map: u32) -> Board {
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

/// What the n-th pop in a row that touches the one before it earns. The puzzles have to change
/// along with this, as their goals are in points.
pub fn combo_points(combo: i32) -> i32 {
    2 * combo
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_bottom_row(numbers: &[i32]) -> Game {
        let mut game = Game::new(generate_board(0));
        for (col, number) in numbers.iter().enumerate() {
            game.board[0][col] = Some(*number);
        }
        game
    }

    fn pop(game: &mut Game, left: i32, right: i32) -> Option<Pop> {
        let pop = game.try_pop(&Area::between((left, 0), (right, 0)))?;
        game.apply(&pop);
        Some(pop)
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
            (4, 1, 2)
        );
        assert_eq!(game.score, (2 + 2) + (2 + 4 + 2));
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
    fn combos_are_worth_more_and_more() {
        let points: Vec<_> = (0..=8).map(combo_points).collect();
        assert_eq!(points, [0, 2, 4, 6, 8, 10, 12, 14, 16]);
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

    /// The FNV-1a checksum of some numbers.
    fn checksum(numbers: &[i32]) -> u64 {
        let step = |hash: u64, n: &i32| (hash ^ *n as u32 as u64).wrapping_mul(0x100_0000_01b3);
        numbers.iter().fold(0xcbf2_9ce4_8422_2325, step)
    }

    /// Saved replays and the maps that people know depend on all of this. The first checksum is from
    /// before the rules had a crate of their own. The second one only changed when every combo became
    /// worth twice its number.
    #[test]
    fn thousands_of_maps_and_whole_rounds_never_change() {
        let maps = (0..MAPS).step_by(1009).flat_map(generate_board);
        let eggs: Vec<_> = maps.flatten().flatten().collect();
        assert_eq!(checksum(&eggs), 0x8610_46bf_f8b8_1a68);

        let mut log = Vec::new();
        for map in (0..MAPS).step_by(200_003) {
            let mut game = Game::new(generate_board(map));
            let mut turn = map as usize;
            loop {
                let pops = all_pops(&game);
                if pops.is_empty() {
                    break;
                }
                turn = (turn * 31 + 7) % 1_000_003;
                let pop = &pops[turn % pops.len()];
                log.push(pops.len() as i32);
                let tiles = pop.tiles.iter();
                log.extend(tiles.flat_map(|t| [t.row as i32, t.col as i32]));
                let area = &pop.area;
                log.extend([area.upper, area.lower, area.left, area.right]);
                log.extend([pop.area_points, pop.combo, pop.combo_points, pop.score]);
                game.apply(pop);
            }
        }
        assert_eq!(checksum(&log), 0xce05_97c4_8a59_1289);
    }

    /// For every selection there is, so the same pop can be in it more than once.
    fn all_pops(game: &Game) -> Vec<Pop> {
        let (rows, cols) = (ROWS as i32, COLS as i32);
        let heights = (0..rows).flat_map(|lower| (lower..rows).map(move |upper| (lower, upper)));
        let widths = move || (0..cols).flat_map(move |left| (left..cols).map(move |r| (left, r)));
        heights
            .flat_map(|(lower, upper)| {
                widths().map(move |(left, right)| Area::between((left, lower), (right, upper)))
            })
            .filter_map(|selection| game.try_pop(&selection))
            .collect()
    }
}
