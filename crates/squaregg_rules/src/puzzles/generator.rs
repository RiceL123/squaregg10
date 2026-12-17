//! Makes a puzzle from a number, so that there are as many as anyone wants without storing them. It
//! only counts with whole numbers: the same number has to be the same puzzle on every computer.
//!
//! A goal that can't be reached would be bad, and one that everyone reaches is boring. So it plays
//! the board many times like someone who only looks one pop ahead. How often that reaches a goal is
//! how hard it is.

use std::cmp::Reverse;

use super::{Difficulty, Kind, Puzzle};
use crate::{areas_to_pop, combo_points, Area, Board, Game, COLS, ROWS, SUM_TARGET};

#[derive(Clone, Copy, Debug)]
pub enum Size {
    /// How many, with room between them.
    Eggs(usize),
    /// How many eggs wide and high a block without any room in it is.
    Block(usize, usize),
}

const SPARSE: [Size; 6] = [
    Size::Eggs(9),
    Size::Eggs(11),
    Size::Eggs(13),
    Size::Eggs(15),
    Size::Eggs(17),
    Size::Eggs(19),
];
const DENSE: [Size; 6] = [
    Size::Block(4, 4),
    Size::Block(5, 4),
    Size::Block(6, 4),
    Size::Block(5, 5),
    Size::Block(6, 5),
    Size::Block(7, 5),
];
/// It chooses the best one of this many boards.
const BOARDS: usize = 6;

/// This must not change, like the maps. What a pop is worth is a part of it, too.
pub fn generate(kind: Kind, number: u32) -> Puzzle {
    let mut random = Random::new(number);
    let size = match kind {
        Kind::Sparse => SPARSE[random.below(SPARSE.len())],
        Kind::Dense => DENSE[random.below(DENSE.len())],
    };
    let wanted = Difficulty::ALL[random.below(Difficulty::ALL.len())];

    let mut best: Option<Candidate> = None;
    for boards in 0.. {
        // in case there was hardly anything to pop on any of them
        if boards >= BOARDS && best.is_some() {
            break;
        }
        let board = random_board(&mut random, size);
        let most = plan(&board);
        let candidate = Candidate::new(board, most, &mut random);
        if candidate.is_better_than(best.as_ref()) {
            best = Some(candidate);
        }
    }
    let best = best.expect("it looked until there was one");
    best.into_puzzle(kind, wanted, &mut random)
}

/// A board that could become a puzzle.
pub struct Candidate {
    board: Board,
    /// The most points with and without one.
    with_plan: i32,
    without_plan: i32,
}

impl Candidate {
    pub fn new(board: Board, with_plan: i32, random: &mut Random) -> Self {
        let rounds = (0..ROUNDS).map(|_| Player::Careful.play(&board, random));
        let without_plan = rounds.max().unwrap_or(0);
        Self {
            board,
            with_plan: with_plan.max(without_plan),
            without_plan,
        }
    }

    /// Where a plan helps the most. Never if there is hardly anything to pop.
    pub fn is_better_than(&self, other: Option<&Self>) -> bool {
        let product = |a: i32, b: i32| a as i64 * b as i64;
        let eggs = self.board.iter().flatten().flatten().count() as i32;
        2 * self.with_plan >= 5 * eggs
            && other.is_none_or(|other| {
                // the same as comparing with_plan / without_plan
                product(self.with_plan, other.without_plan)
                    > product(other.with_plan, self.without_plan)
            })
    }

    pub fn into_puzzle(self, kind: Kind, wanted: Difficulty, random: &mut Random) -> Puzzle {
        let scores = scores_one_ahead(&self.board, random);
        let most = self.with_plan.max(scores[0]);
        let goal = match wanted {
            Difficulty::Easy => scores[JUDGES * 40 / 100],
            Difficulty::Medium => scores[JUDGES * 12 / 100],
            Difficulty::Hard => scores[JUDGES * 3 / 100],
            // halfway to what is possible. Longer chains are worth more and more, so that isn't the
            // middle.
            Difficulty::Expert => (scores[0] * most).isqrt(),
        };
        // neither one pop nor trying for long enough without a plan should solve it
        let goal = goal.max(self.without_plan + 1).max(most / 3).min(most);
        Puzzle {
            kind,
            goal,
            // what is wanted isn't always possible: many rounds can end with the same points
            difficulty: Difficulty::from_scores(&scores, goal),
            board: self.board,
        }
    }
}

/// How many rounds a player without a plan has to show what is possible.
const ROUNDS: usize = 60;

/// How many of the possible pops they see each time, often not all of them.
const SEES: usize = 20;

/// Someone who takes the best pop that they see.
#[derive(Clone, Copy, PartialEq)]
enum Player {
    /// Best for now.
    Careful,
    /// Best with the one after it, and a chain only ends when it has to.
    OneAhead,
}

impl Player {
    /// The points of a whole round.
    fn play(self, board: &Board, random: &mut Random) -> i32 {
        let mut game = Game::new(board.clone());
        loop {
            let mut pops = areas_to_pop(&game.board);
            if self == Player::OneAhead
                && pops.iter().any(|(area, _)| area.intersect(&game.prev_area))
            {
                pops.retain(|(area, _)| area.intersect(&game.prev_area));
            }
            let value = |(area, eggs): &(Area, i32)| match self {
                Player::OneAhead => {
                    let next = after(&game, area);
                    let later = areas_to_pop(&next.board).into_iter();
                    let later = later.filter(|(area, _)| area.intersect(&next.prev_area));
                    let later = later.map(|(area, eggs)| score_after(&next, &area, eggs));
                    later.max().unwrap_or(next.score)
                }
                Player::Careful => score_after(&game, area, *eggs),
            };
            // the same one can be seen more than once, but that doesn't change what it's worth
            let mut values = vec![None; pops.len()];
            let mut best: Option<(i32, usize)> = None;
            for _ in 0..SEES.min(pops.len()) {
                let index = random.below(pops.len());
                let value = *values[index].get_or_insert_with(|| value(&pops[index]));
                if best.is_none_or(|(most, _)| value > most) {
                    best = Some((value, index));
                }
            }
            match best {
                Some((_, index)) => game = after(&game, &pops[index].0),
                None => return game.score,
            }
        }
    }
}

/// How many rounds decide how hard a goal is.
const JUDGES: usize = 100;

/// What someone gets who always looks one pop ahead, from the best round to the worst.
fn scores_one_ahead(board: &Board, random: &mut Random) -> Vec<i32> {
    let rounds = (0..JUDGES).map(|_| Player::OneAhead.play(board, random));
    let mut scores: Vec<_> = rounds.collect();
    scores.sort_by_key(|score| Reverse(*score));
    scores
}

impl Difficulty {
    pub fn of(board: &Board, goal: i32) -> Self {
        let mut random = Random::new(goal as u32);
        Self::from_scores(&scores_one_ahead(board, &mut random), goal)
    }

    fn from_scores(scores: &[i32], goal: i32) -> Self {
        let solved = scores.iter().filter(|score| **score >= goal).count();
        match 100 * solved / scores.len() {
            0 => Difficulty::Expert,
            1..6 => Difficulty::Hard,
            6..20 => Difficulty::Medium,
            _ => Difficulty::Easy,
        }
    }
}

/// How many positions it keeps after every pop.
const WIDTH: usize = 24;
/// What an egg that is left is worth to it.
const EGG: i32 = 6;

/// The most points that it finds. It goes through the round pop by pop, and only keeps the positions
/// that look best after each, like the bot does with a lot more of them.
fn plan(board: &Board) -> i32 {
    let eggs_left = |game: &Game| game.board.iter().flatten().flatten().count() as i32;
    let mut games = vec![Game::new(board.clone())];
    let mut best = 0;
    while !games.is_empty() {
        let mut pops = Vec::new();
        for (from, game) in games.iter().enumerate() {
            let left = eggs_left(game);
            for (area, eggs) in areas_to_pop(&game.board) {
                let value = score_after(game, &area, eggs) + EGG * (left - eggs);
                pops.push((value, from, area));
            }
        }
        // equal ones stay in the order in which they were found
        pops.sort_by_key(|(value, ..)| Reverse(*value));

        let mut next: Vec<Game> = Vec::with_capacity(WIDTH);
        for (_, from, area) in pops {
            let game = after(&games[from], &area);
            // the same eggs can go in another order
            if !next.contains(&game) {
                best = best.max(game.score);
                next.push(game);
            }
            if next.len() == WIDTH {
                break;
            }
        }
        games = next;
    }
    best
}

fn after(game: &Game, area: &Area) -> Game {
    let mut game = game.clone();
    let pop = game.try_pop(area).expect("it adds up to the target");
    game.apply(&pop);
    game
}

/// The same as popping it, but faster.
fn score_after(game: &Game, area: &Area, eggs: i32) -> i32 {
    let squares = (area.right - area.left + 1) * (area.upper - area.lower + 1);
    let combo = match area.intersect(&game.prev_area) {
        true => game.combo + 1,
        false => 0,
    };
    game.score + eggs + squares + combo_points(combo)
}

/// The eggs can be divided into groups that add up to 10, so often all of them can be popped.
pub fn random_board(random: &mut Random, size: Size) -> Board {
    let mut board = vec![vec![None; COLS]; ROWS];
    match size {
        Size::Eggs(count) => {
            for number in numbers(random, count) {
                let (row, col) = empty_place(random, &board);
                board[row][col] = Some(number);
            }
        }
        Size::Block(width, height) => {
            let mut numbers = numbers(random, width * height).into_iter();
            let (left, lower) = ((COLS - width) / 2, (ROWS - height) / 2);
            for row in &mut board[lower..lower + height] {
                for egg in &mut row[left..left + width] {
                    *egg = numbers.next();
                }
            }
        }
    }
    board
}

/// Not right beside another egg, unless it doesn't find such a place.
pub fn empty_place(random: &mut Random, board: &Board) -> (usize, usize) {
    for tries in 0.. {
        let (row, col) = (random.below(ROWS), random.below(COLS));
        let is_egg = |row: usize, col: usize| {
            let egg = board.get(row).and_then(|eggs| eggs.get(col));
            egg.is_some_and(Option::is_some)
        };
        let has_neighbour = is_egg(row + 1, col)
            || is_egg(row, col + 1)
            || (row > 0 && is_egg(row - 1, col))
            || (col > 0 && is_egg(row, col - 1));
        if !is_egg(row, col) && (!has_neighbour || tries > 100) {
            return (row, col);
        }
    }
    unreachable!("there are far more places than eggs")
}

fn numbers(random: &mut Random, count: usize) -> Vec<i32> {
    let mut numbers = Vec::new();
    while numbers.len() < count {
        let left = count - numbers.len();
        // one egg alone can't be 10
        let size = match random.below(10) {
            _ if left <= 3 => left,
            0..5 => 2,
            5..9 if left != 4 => 3,
            _ if left != 5 => 4,
            _ => 2,
        };
        let mut rest = SUM_TARGET;
        for more in (1..size as i32).rev() {
            let number = 1 + random.below((rest - more) as usize) as i32;
            numbers.push(number);
            rest -= number;
        }
        numbers.push(rest);
    }
    random.mix(&mut numbers);
    numbers
}

/// The same numbers as for the maps (splitmix32).
pub struct Random(u32);

impl Random {
    pub fn new(start: u32) -> Self {
        Self(start)
    }

    pub fn below(&mut self, end: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9);
        let mut z = self.0;
        z = (z ^ (z >> 16)).wrapping_mul(0x21F0_AAAD);
        z = (z ^ (z >> 15)).wrapping_mul(0x735A_2D97);
        z ^= z >> 15;
        ((z as u64 * end as u64) >> 32) as usize
    }

    /// Puts them in another order.
    pub fn mix<T>(&mut self, things: &mut [T]) {
        for index in (1..things.len()).rev() {
            things.swap(index, self.below(index + 1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::puzzles::PuzzleId;

    #[test]
    fn a_number_is_the_same_puzzle_for_everyone() {
        let ids = [PuzzleId::Daily(20_804), PuzzleId::Random(123_456)];
        let goals = ids.map(|id| (id.puzzle().goal, id.puzzle().difficulty));
        assert_eq!(goals, [(143, Difficulty::Hard), (339, Difficulty::Hard)]);

        // everything about a lot of them, in a single number (FNV)
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        let mut add = |value: u64| hash = (hash ^ value).wrapping_mul(0x0100_0000_01b3);
        for number in 0..40 {
            for kind in Kind::ALL {
                let puzzle = generate(kind, number);
                add(puzzle.goal as u64);
                add(puzzle.difficulty as u64);
                for egg in puzzle.board.iter().flatten() {
                    add(egg.unwrap_or(0) as u64);
                }
            }
        }
        assert_eq!(
            hash, 0x97c0_52b7_bd18_0fb7,
            "links would lead to other puzzles, and the daily one would change"
        );
    }

    #[test]
    fn every_difficulty_comes_up() {
        let puzzles: Vec<_> = (0..40)
            .flat_map(|number| Kind::ALL.map(|kind| generate(kind, number)))
            .collect();
        for wanted in Difficulty::ALL {
            let count = puzzles.iter().filter(|p| p.difficulty == wanted).count();
            assert!(count >= 8, "{wanted:?}: {count} of {}", puzzles.len());
        }
    }
}
