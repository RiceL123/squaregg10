//! Nobody should get stuck on a puzzle that can't be solved, so the bot has to solve all of them.

use squaregg_bot::{
    clock::now,
    evaluation::Goal,
    search::{Search, Situation},
};
use squaregg_rules::{puzzles::PuzzleId, Game};

/// It usually only needs a moment. This is for a slow computer.
const PATIENCE_MS: f64 = 60_000.;

#[test]
fn every_puzzle_can_be_solved() {
    let daily = (20_804..20_816).map(PuzzleId::Daily);
    let random = (0..12).map(PuzzleId::Random);
    for id in PuzzleId::all_picked().chain(daily).chain(random) {
        let puzzle = id.puzzle();
        let mut search = Search::new(
            Situation {
                board: puzzle.board.clone(),
                last_area: None,
                combo: 0,
                pops: usize::MAX,
            },
            Goal::Points,
        )
        .expect("a board that can be played");
        let start = now();
        while search.expected().sum() < puzzle.goal && now() < start + PATIENCE_MS {
            assert!(!search.is_done(), "nobody can solve {id:?}");
            search.think(now() + 50.);
        }

        // by the rules of the game, and not only by what the bot says
        let mut game = Game::new(puzzle.board.clone());
        for rect in search.line() {
            let pop = game.try_pop(&(*rect).into()).expect("it can be popped");
            game.apply(&pop);
        }
        assert!(game.score >= puzzle.goal, "{id:?}: only {}", game.score);
    }
}
