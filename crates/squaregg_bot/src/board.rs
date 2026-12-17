//! The board as the search needs it: small enough to have millions of them, and quick at finding
//! everything that can be popped. The tests compare it with the rules.

use squaregg_rules::{Area, Board, COLS, ROWS, SUM_TARGET};

use crate::simd::Bytes;

const TARGET: u8 = SUM_TARGET as u8;
/// One bit for every row.
const ALL_ROWS: u16 = (1 << ROWS) - 1;
/// The rows of a column are looked up in two parts, as a table for all of them would be too big.
const LOW_BITS: usize = 6;
const HIGH_BITS: usize = ROWS - LOW_BITS;

/// Which eggs are still there: for every column a bit for each row.
pub type Left = [u16; COLS];

pub fn left_on(board: &Board) -> Left {
    let mut left = [0; COLS];
    for (row, eggs) in board.iter().enumerate() {
        for (col, egg) in eggs.iter().enumerate() {
            left[col] |= (egg.is_some() as u16) << row;
        }
    }
    left
}

/// A rectangle, like [`Area`] but small. `lower` and `upper` are rows, and all four are included.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rect {
    pub left: u8,
    pub right: u8,
    pub lower: u8,
    pub upper: u8,
}

impl Rect {
    /// Nothing overlaps this one.
    pub const NOWHERE: Rect = Rect {
        left: u8::MAX,
        right: 0,
        lower: u8::MAX,
        upper: 0,
    };
    pub const EVERYWHERE: Rect = Rect {
        left: 0,
        right: COLS as u8 - 1,
        lower: 0,
        upper: ROWS as u8 - 1,
    };

    pub fn squares(self) -> u32 {
        (self.right - self.left + 1) as u32 * (self.upper - self.lower + 1) as u32
    }

    pub fn overlaps(self, other: Rect) -> bool {
        self.left <= other.right
            && other.left <= self.right
            && self.lower <= other.upper
            && other.lower <= self.upper
    }

    /// The part of this area that is on the board, if there is one.
    pub fn on_board(area: &Area) -> Option<Self> {
        let (left, right) = (area.left.max(0), area.right.min(COLS as i32 - 1));
        let (lower, upper) = (area.lower.max(0), area.upper.min(ROWS as i32 - 1));
        (left <= right && lower <= upper).then_some(Self {
            left: left as u8,
            right: right as u8,
            lower: lower as u8,
            upper: upper as u8,
        })
    }

    /// A bit for each of its rows.
    #[inline(always)]
    pub fn rows(self) -> u16 {
        (2 << self.upper) - (1 << self.lower)
    }
}

impl From<Rect> for Area {
    fn from(rect: Rect) -> Self {
        Area {
            upper: rect.upper.into(),
            lower: rect.lower.into(),
            left: rect.left.into(),
            right: rect.right.into(),
        }
    }
}

/// The numbers of the eggs, which never change during a search.
pub struct Eggs {
    /// By column and row.
    pub numbers: [[u8; ROWS]; COLS],
    /// What the eggs below each row add up to, for every way that the lower rows of a column can be,
    /// and the same for the upper ones.
    low: Vec<[Bytes; 1 << LOW_BITS]>,
    high: Vec<[Bytes; 1 << HIGH_BITS]>,
}

impl Eggs {
    /// `None` if it isn't a board that can be played.
    pub fn new(board: &Board) -> Option<Self> {
        let mut numbers = [[0; ROWS]; COLS];
        if board.len() != ROWS || board.iter().any(|row| row.len() != COLS) {
            return None;
        }
        for (row, eggs) in board.iter().enumerate() {
            for (col, egg) in eggs.iter().enumerate() {
                if let Some(number) = *egg {
                    if !(1..SUM_TARGET).contains(&number) {
                        return None;
                    }
                    numbers[col][row] = number as u8;
                }
            }
        }
        let table = |col: usize, first: usize, bits: usize| {
            let numbers = &numbers[col];
            Bytes::from_fn(|row| {
                let below = (0..row.min(ROWS)).filter(|r| bits << first >> r & 1 == 1);
                below.map(|r| numbers[r]).sum()
            })
        };
        let low = (0..COLS).map(|col| std::array::from_fn(|bits| table(col, 0, bits)));
        let high = (0..COLS).map(|col| std::array::from_fn(|bits| table(col, LOW_BITS, bits)));
        Some(Self {
            numbers,
            low: low.collect(),
            high: high.collect(),
        })
    }

    /// What the eggs of this column below each row add up to.
    #[inline(always)]
    fn sums(&self, col: usize, left: u16) -> Bytes {
        let (low, high) = (
            left as usize & ((1 << LOW_BITS) - 1),
            left as usize >> LOW_BITS,
        );
        self.low[col][low].add(self.high[col][high & ((1 << HIGH_BITS) - 1)])
    }

    /// Everything that adds up to the target and overlaps `touching`, only as big as its eggs need
    /// it to be.
    ///
    /// For all columns from one to another, the eggs below each row are added up. The rows from a to
    /// b are a match if that is 10 more above b than below a, and this compares all rows at once.
    #[inline]
    pub fn pops(&self, left: &Left, touching: Rect, mut found: impl FnMut(Rect)) {
        self.pops_while(left, touching, |rect| {
            found(rect);
            true
        });
    }

    pub fn can_pop(&self, left: &Left, touching: Rect) -> bool {
        let mut can = false;
        self.pops_while(left, touching, |_| {
            can = true;
            false
        });
        can
    }

    /// Stops when `found` returns `false`.
    #[inline(always)]
    fn pops_while(&self, left: &Left, touching: Rect, mut found: impl FnMut(Rect) -> bool) {
        if touching == Rect::NOWHERE {
            return;
        }
        let (first, last) = (touching.left as usize, touching.right as usize);
        // the columns before `touching`
        let mut sums_before = Bytes::splat(0);
        let mut rows_before = 0;
        for from in (0..=last).rev() {
            if left[from] == 0 {
                continue;
            }
            let (mut sums, mut rows) = (Bytes::splat(0), 0);
            if from < first {
                sums_before = sums_before.add(self.sums(from, left[from]));
                rows_before |= left[from];
                (sums, rows) = (sums_before, rows_before);
            }
            for to in from.max(first)..COLS {
                if left[to] == 0 {
                    continue;
                }
                sums = sums.add(self.sums(to, left[to]));
                rows |= left[to];
                let mut goes_on = true;
                let found = |lower: u32, upper: u32| {
                    let rect = Rect {
                        left: from as u8,
                        right: to as u8,
                        lower: lower as u8,
                        upper: upper as u8,
                    };
                    if left[from] & rect.rows() != 0 && left[to] & rect.rows() != 0 {
                        goes_on &= found(rect);
                    }
                };
                let fits = find_rows(sums, rows, touching, found);
                if !goes_on {
                    return;
                }
                if !fits {
                    break;
                }
            }
        }
    }
}

/// Where the columns that were added up have the target. `rows` are the ones with eggs. `false` if
/// they have too much in every row of `touching`, so that more columns can't help.
#[inline(always)]
fn find_rows(sums: Bytes, rows: u16, touching: Rect, mut found: impl FnMut(u32, u32)) -> bool {
    // a match has to begin at or below the top of `touching`, and end at or above its bottom
    let ends = ALL_ROWS & !((1 << touching.lower) - 1);
    // the rows where one could begin, as it isn't too much yet
    let mut open = (2 << touching.upper) - 1;
    macro_rules! find {
        ($($height:literal)*) => {$(
            let more = sums.down::<$height>().sub(sums);
            let fits = more.at_most(TARGET);
            if $height == 1 && fits & touching.rows() == 0 {
                return false;
            }
            let top = $height - 1;
            open &= fits & (ALL_ROWS >> top);
            if open == 0 {
                return true;
            }
            let mut hits = open & more.equal(TARGET) & rows & (rows >> top) & (ends >> top);
            while hits != 0 {
                let lower = hits.trailing_zeros();
                hits &= hits - 1;
                found(lower, lower + top);
            }
        )*};
    }
    find!(1 2 3 4 5 6 7 8 9 10 11);
    true
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use squaregg_rules::{generate_board, Game};

    use super::*;

    /// With the rules of the game, for every selection there is.
    fn slowly(game: &Game) -> HashSet<[i32; 4]> {
        let (rows, cols) = (ROWS as i32, COLS as i32);
        let mut found = HashSet::new();
        for (lower, left) in (0..rows).flat_map(|row| (0..cols).map(move |col| (row, col))) {
            for (upper, right) in (lower..rows).flat_map(|r| (left..cols).map(move |c| (r, c))) {
                let pop = game.try_pop(&Area::between((left, lower), (right, upper)));
                found.extend(pop.map(|p| [p.area.left, p.area.right, p.area.lower, p.area.upper]));
            }
        }
        found
    }

    #[test]
    fn it_finds_what_the_rules_allow_and_nothing_else() {
        for map in [0, 42, 777, 123_456, 999_999] {
            let mut game = Game::new(generate_board(map));
            for turn in 0.. {
                let (eggs, left) = (Eggs::new(&game.board).unwrap(), left_on(&game.board));
                let quickly = |touching| {
                    let mut found = Vec::new();
                    eggs.pops(&left, touching, |rect| found.push(rect));
                    found
                };
                let areas = |rects: &[Rect]| -> HashSet<_> {
                    let rect = |r: &Rect| [r.left, r.right, r.lower, r.upper].map(i32::from);
                    rects.iter().map(rect).collect()
                };

                let all = quickly(Rect::EVERYWHERE);
                assert_eq!(areas(&all), slowly(&game));
                assert_eq!(areas(&all).len(), all.len(), "something is in there twice");
                let Some(next) = all.get(turn * 7 % all.len().max(1)) else {
                    break;
                };
                let mut touching = all.clone();
                touching.retain(|rect| rect.overlaps(*next));
                assert_eq!(areas(&quickly(*next)), areas(&touching));
                assert_eq!(eggs.can_pop(&left, *next), !touching.is_empty());
                assert_eq!(quickly(Rect::NOWHERE), []);

                game.apply(&game.try_pop(&(*next).into()).unwrap());
            }
        }
    }

    #[test]
    fn boards_that_make_no_sense_are_refused() {
        let board = generate_board(1);
        assert!(Eggs::new(&board).is_some());
        assert!(Eggs::new(&Vec::new()).is_none());
        assert!(Eggs::new(&board[1..].to_vec()).is_none());
        for number in [-1, 0, 10, 300] {
            let mut board = board.clone();
            board[3][4] = Some(number);
            assert!(Eggs::new(&board).is_none());
        }
    }
}
