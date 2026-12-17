//! Makes puzzles to pick from: `puzzles <sparse or dense> <size> <difficulty> <boards to try>`
//!
//! The size is how many eggs a sparse puzzle has, and for a dense one its width and height, such as
//! `6x5`. The game makes daily and random puzzles in the same way, but this tries a lot more boards,
//! and has the bot find out how many points are possible. It prints the best one in the way that
//! `crates/squaregg_rules/src/puzzles.txt` has them, to be copied into there.

use std::sync::{
    atomic::{AtomicU32, Ordering},
    Mutex,
};

use squaregg_bot::{
    clock::now,
    evaluation::Goal,
    search::{Search, Situation},
};
use squaregg_rules::{
    puzzles::{
        generator::{random_board, Candidate, Random, Size},
        Difficulty, Kind,
    },
    Board,
};

/// For every board, in milliseconds.
const THINK_MS: f64 = 150.;

const USAGE: &str = "puzzles <sparse or dense> <size> <easy, medium, hard or expert> <boards>";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [kind, size, difficulty, tries] = args.as_slice() else {
        panic!("{USAGE}");
    };
    let number = |text: &str| text.parse::<usize>().expect(USAGE);
    let kind = Kind::from_name(kind).expect(USAGE);
    let difficulty = Difficulty::from_name(difficulty).expect(USAGE);
    let size = match size.split_once('x') {
        Some((width, height)) => Size::Block(number(width), number(height)),
        None => Size::Eggs(number(size)),
    };
    let tries = number(tries) as u32;

    let next = AtomicU32::new(0);
    let best = Mutex::new(None::<Candidate>);
    let threads = std::thread::available_parallelism().map_or(4, |threads| threads.get());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| loop {
                let start = next.fetch_add(1, Ordering::Relaxed);
                if start >= tries {
                    break;
                }
                let mut random = Random::new(start);
                let board = random_board(&mut random, size);
                let most = most_points(&board);
                let candidate = Candidate::new(board, most, &mut random);
                let mut best = best.lock().unwrap();
                if candidate.is_better_than(best.as_ref()) {
                    *best = Some(candidate);
                }
            });
        }
    });

    let best = best.into_inner().unwrap().expect("a board to play");
    let puzzle = best.into_puzzle(kind, difficulty, &mut Random::new(0));
    // the file has to say the same as the test finds out about this board and goal
    let difficulty = Difficulty::of(&puzzle.board, puzzle.goal);
    println!("{} {} {}", kind.name(), puzzle.goal, difficulty.name());
    for row in puzzle.board.iter().rev() {
        let cell = |egg: &Option<i32>| egg.map_or('.', |number| char::from(b'0' + number as u8));
        println!("{}", row.iter().map(cell).collect::<String>());
    }
    println!();
}

fn most_points(board: &Board) -> i32 {
    let mut search = Search::new(
        Situation {
            board: board.clone(),
            last_area: None,
            combo: 0,
            pops: usize::MAX,
        },
        Goal::Points,
    )
    .expect("a board of the right size");
    search.think(now() + THINK_MS);
    search.expected().sum()
}
