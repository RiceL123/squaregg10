//! Boards that are solved by getting enough points, without a clock. Some were picked and are in
//! `puzzles.txt`. All the others, such as the daily ones, are made from a number.

use std::sync::{Arc, LazyLock, Mutex};

use crate::{Board, COLS, MAPS, ROWS};

pub mod date;
pub mod generator;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    /// Few eggs, with a lot of room between them.
    Sparse,
    /// A block of eggs without any room in it.
    Dense,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Sparse, Kind::Dense];

    /// As it is in addresses, in `puzzles.txt` and in what is saved.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Sparse => "sparse",
            Kind::Dense => "dense",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Kind::ALL.into_iter().find(|kind| kind.name() == name)
    }
}

/// How hard it is to reach the goal. `generator.rs` finds that out.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
    Expert,
}

impl Difficulty {
    pub const ALL: [Difficulty; 4] = [
        Difficulty::Easy,
        Difficulty::Medium,
        Difficulty::Hard,
        Difficulty::Expert,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Difficulty::Easy => "easy",
            Difficulty::Medium => "medium",
            Difficulty::Hard => "hard",
            Difficulty::Expert => "expert",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let mut all = Difficulty::ALL.into_iter();
        all.find(|difficulty| difficulty.name() == name)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PuzzleId {
    /// One from `puzzles.txt`, counted from 1. Only [`PuzzleId::picked`] makes these, so there always is
    /// one for it.
    Picked(Picked),
    /// The same one for everyone on this day. [`date`] knows which day it is.
    Daily(u32),
    /// Any other number, like the maps have.
    Random(u32),
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Picked {
    kind: Kind,
    number: usize,
}

impl Picked {
    pub fn kind(self) -> Kind {
        self.kind
    }

    pub fn number(self) -> usize {
        self.number
    }
}

impl PuzzleId {
    /// `None` if there is no such puzzle.
    pub fn picked(kind: Kind, number: usize) -> Option<Self> {
        let exists = (1..=picked(kind).count()).contains(&number);
        exists.then_some(Self::Picked(Picked { kind, number }))
    }

    /// From the easiest to the hardest.
    pub fn all_picked_of(kind: Kind) -> impl Iterator<Item = Self> {
        let numbers = 1..=picked(kind).count();
        numbers.map(move |number| Self::Picked(Picked { kind, number }))
    }

    pub fn all_picked() -> impl Iterator<Item = Self> {
        Kind::ALL.into_iter().flat_map(Self::all_picked_of)
    }

    /// Such as `sparse/3`, `daily/2026-12-17` or `random/001234`, for addresses and to save it.
    pub fn path(self) -> String {
        match self {
            Self::Picked(Picked { kind, number }) => format!("{}/{number}", kind.name()),
            Self::Daily(day) => {
                let (year, month, day) = date::date_of(day);
                format!("daily/{year}-{month:02}-{day:02}")
            }
            Self::Random(number) => format!("random/{number:06}"),
        }
    }

    /// `None` if it doesn't lead to a puzzle.
    pub fn from_path(path: &str) -> Option<Self> {
        let (kind, which) = path.split_once('/')?;
        match kind {
            "daily" => {
                let mut parts = which.splitn(3, '-').map(|part| part.parse().ok());
                let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
                date::day_of(year, month, day).map(Self::Daily)
            }
            "random" => {
                let number = which.parse().ok().filter(|number| *number < MAPS);
                number.map(Self::Random)
            }
            _ => Self::picked(Kind::from_name(kind)?, which.parse().ok()?),
        }
    }

    /// Making a daily or a random one takes a moment, so the last one is kept for as long as it's played.
    pub fn puzzle(self) -> Arc<Puzzle> {
        static MADE: Mutex<Option<(PuzzleId, Arc<Puzzle>)>> = Mutex::new(None);

        if let Self::Picked(Picked { kind, number }) = self {
            let mut puzzles = picked(kind);
            let puzzle = puzzles.nth(number - 1).expect("it was checked before");
            return puzzle.clone();
        }
        let mut made = MADE.lock().unwrap_or_else(|broken| broken.into_inner());
        if let Some((_, puzzle)) = made.as_ref().filter(|(id, _)| *id == self) {
            return puzzle.clone();
        }
        let puzzle = Arc::new(match self {
            // they take turns, and the days have other numbers than the random ones
            Self::Daily(day) => generator::generate(Kind::ALL[day as usize % 2], !day),
            Self::Random(number) => {
                generator::generate(Kind::ALL[generator::Random::new(!number).below(2)], number)
            }
            Self::Picked(_) => unreachable!("those are already there"),
        });
        *made = Some((self, puzzle.clone()));
        puzzle
    }
}

#[derive(Debug, PartialEq)]
pub struct Puzzle {
    pub kind: Kind,
    /// How many points solve it.
    pub goal: i32,
    pub difficulty: Difficulty,
    pub board: Board,
}

static PICKED: LazyLock<Vec<Arc<Puzzle>>> = LazyLock::new(|| {
    let puzzles = parse(include_str!("puzzles.txt"));
    let puzzles = puzzles.expect("the tests read them too");
    puzzles.into_iter().map(Arc::new).collect()
});

fn picked(kind: Kind) -> impl Iterator<Item = &'static Arc<Puzzle>> {
    PICKED.iter().filter(move |puzzle| puzzle.kind == kind)
}

/// A line with the kind, the goal and the difficulty, and then the board as it looks on the screen.
fn parse(text: &str) -> Option<Vec<Puzzle>> {
    let mut lines = text
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'));
    let mut puzzles = Vec::new();
    while let Some(title) = lines.next() {
        let mut words = title.split(' ');
        let kind = Kind::from_name(words.next()?)?;
        let goal = words.next()?.parse().ok()?;
        let difficulty = Difficulty::from_name(words.next()?)?;
        let mut board = Board::new();
        for _ in 0..ROWS {
            let egg = |cell: char| match cell {
                '.' => Some(None),
                _ => cell.to_digit(10).filter(|n| *n > 0).map(|n| Some(n as i32)),
            };
            let row: Vec<_> = lines.next()?.chars().map(egg).collect::<Option<_>>()?;
            if row.len() != COLS {
                return None;
            }
            board.push(row);
        }
        // the first row of a board is the one at the bottom
        board.reverse();
        puzzles.push(Puzzle {
            kind,
            goal,
            difficulty,
            board,
        });
    }
    Some(puzzles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_picked_puzzle_is_there() {
        for kind in Kind::ALL {
            let ids: Vec<_> = PuzzleId::all_picked_of(kind).collect();
            assert!(!ids.is_empty());
            for (index, id) in ids.iter().enumerate() {
                assert_eq!(PuzzleId::picked(kind, index + 1), Some(*id));
                assert_eq!(id.puzzle().kind, kind);
            }
            assert_eq!(PuzzleId::picked(kind, 0), None);
            assert_eq!(PuzzleId::picked(kind, ids.len() + 1), None);
        }
    }

    #[test]
    fn only_the_last_one_that_was_made_is_kept() {
        let first = PuzzleId::Random(1).puzzle();
        let kept = Arc::downgrade(&first);
        drop(first);
        // other tests make some at the same time, so this one may already be gone
        PuzzleId::Random(2).puzzle();
        assert!(kept.upgrade().is_none());
    }

    #[test]
    fn every_path_leads_back_to_its_puzzle() {
        let others = [
            PuzzleId::Daily(20_804),
            PuzzleId::Random(0),
            PuzzleId::Random(MAPS - 1),
        ];
        for id in PuzzleId::all_picked().chain(others) {
            assert_eq!(PuzzleId::from_path(&id.path()), Some(id));
        }
        assert_eq!(PuzzleId::Daily(20_804).path(), "daily/2026-12-17");
        assert_eq!(PuzzleId::Random(1234).path(), "random/001234");
        for broken in [
            "",
            "sparse",
            "sparse/0",
            "dense/1000",
            "fluffy/1",
            "daily/2026-02-30",
            "daily/2026-12",
            "random/1000000",
            "random/egg",
        ] {
            assert_eq!(PuzzleId::from_path(broken), None, "{broken}");
        }
    }

    fn some_made() -> impl Iterator<Item = PuzzleId> {
        let daily = (20_804..20_824).map(PuzzleId::Daily);
        daily.chain((0..MAPS).step_by(49_999).map(PuzzleId::Random))
    }

    #[test]
    fn dense_puzzles_have_no_gaps_and_sparse_ones_have_many() {
        for id in PuzzleId::all_picked().chain(some_made()) {
            let puzzle = id.puzzle();
            let eggs = || {
                let rows = puzzle.board.iter().enumerate();
                rows.flat_map(|(row, eggs)| {
                    let eggs = eggs.iter().enumerate().filter(|(_, egg)| egg.is_some());
                    eggs.map(move |(col, _)| (row, col))
                })
            };
            let span = |places: &mut dyn Iterator<Item = usize>| {
                let places: Vec<_> = places.collect();
                places.iter().max().unwrap() - places.iter().min().unwrap() + 1
            };
            let squares = span(&mut eggs().map(|egg| egg.0)) * span(&mut eggs().map(|egg| egg.1));
            match puzzle.kind {
                Kind::Dense => assert_eq!(eggs().count(), squares, "{id:?}"),
                Kind::Sparse => assert!(4 * eggs().count() <= ROWS * COLS, "{id:?}"),
            }
            // four digits for the score and the goal don't fit above the board on a phone
            assert!((1..1000).contains(&puzzle.goal), "{id:?}");
        }
    }

    #[test]
    fn the_difficulty_is_what_the_generator_says() {
        for id in PuzzleId::all_picked() {
            let puzzle = id.puzzle();
            let difficulty = Difficulty::of(&puzzle.board, puzzle.goal);
            assert_eq!(puzzle.difficulty, difficulty, "{id:?}");
        }
    }

    #[test]
    fn a_board_is_read_the_way_it_looks() {
        let empty = ".".repeat(COLS);
        let top = format!("12{}", ".".repeat(COLS - 2));
        let rows = |count| vec![empty.clone(); count].join("\n");
        let text = format!("# a comment\nsparse 42 hard\n{top}\n{}\n", rows(ROWS - 1));
        let puzzles = parse(&text).unwrap();
        assert_eq!((puzzles.len(), puzzles[0].goal), (1, 42));
        assert_eq!(puzzles[0].difficulty, Difficulty::Hard);
        assert_eq!(puzzles[0].board[ROWS - 1][..3], [Some(1), Some(2), None]);

        for broken in [
            format!("sparse 42 hard\n{}", rows(ROWS - 1)),
            format!("fluffy 42 hard\n{}", rows(ROWS)),
            format!("sparse many hard\n{}", rows(ROWS)),
            format!("sparse 42\n{}", rows(ROWS)),
            format!("sparse 42 hard\n{}", rows(ROWS).replace('.', "0")),
            format!("sparse 42 hard\n{}", rows(ROWS).replacen('.', "", 1)),
        ] {
            assert!(parse(&broken).is_none(), "{broken}");
        }
    }
}
