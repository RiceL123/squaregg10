//! When nothing on the board adds up to 10 any more, the eggs that are left shuffle. Puzzles don't do
//! that, as running out of pops is how they go wrong.

use crate::{
    can_pop,
    puzzles::generator::{empty_place, Random},
    Board, Position, COLS, ROWS, SUM_TARGET,
};

/// The first tries only use the places where there are eggs already. That isn't always enough: three
/// eggs of a block of four are never alone in a rectangle.
const SAME_PLACES: usize = 30;
const TRIES: usize = 300;

/// From where to where every egg goes that moves. It's nothing if there still is something to pop, or
/// if that wouldn't help. Afterwards there is at least one pop.
///
/// The same board always shuffles in the same way, so everyone in a versus room sees the same one, and
/// nobody has better luck than others. Like the maps, this must not change. The versus server in
/// `site/lib/squaregg_site/coop/shuffle.ex` shuffles in the same way.
pub fn shuffle(board: &Board) -> Vec<(Position, Position)> {
    if can_pop(board) || !can_add_up(board) {
        return Vec::new();
    }
    let eggs = eggs_of(board);
    let from: Vec<_> = eggs.iter().map(|(place, _)| *place).collect();
    let mut random = random_for(board);
    for number in 0..TRIES {
        let mut to = from.clone();
        let mut shuffled = vec![vec![None; COLS]; ROWS];
        if number < SAME_PLACES {
            random.mix(&mut to);
        }
        for (place, (_, number_of_egg)) in to.iter_mut().zip(&eggs) {
            if number >= SAME_PLACES {
                *place = empty_place(&mut random, &shuffled).into();
            }
            shuffled[place.row][place.col] = Some(*number_of_egg);
        }
        if can_pop(&shuffled) {
            let moves = from.into_iter().zip(to);
            return moves.filter(|(from, to)| from != to).collect();
        }
    }
    Vec::new()
}

/// Moves the eggs like that.
pub fn move_eggs(board: &mut Board, moves: &[(Position, Position)]) {
    let take = |(from, to): &(Position, Position)| (*to, board[from.row][from.col].take());
    // all of them are in the air before the first one lands
    let eggs: Vec<_> = moves.iter().map(take).collect();
    for (to, egg) in eggs {
        board[to.row][to.col] = egg;
    }
}

/// Whether some of the eggs add up to 10. Five 9s never do, wherever they are.
fn can_add_up(board: &Board) -> bool {
    // every sum that is possible with the eggs so far is a bit
    let sums = board.iter().flatten().flatten().fold(1_u32, |sums, egg| {
        (sums | sums << egg) & ((2 << SUM_TARGET) - 1)
    });
    sums >> SUM_TARGET & 1 == 1
}

/// Random numbers that only depend on the board (FNV).
fn random_for(board: &Board) -> Random {
    let eggs = board.iter().flatten().map(|egg| egg.unwrap_or(0) as u32);
    Random::new(eggs.fold(0x811c_9dc5, |hash, egg| {
        (hash ^ egg).wrapping_mul(0x0100_0193)
    }))
}

fn eggs_of(board: &Board) -> Vec<(Position, i32)> {
    let rows = board.iter().enumerate();
    let eggs = rows.flat_map(|(row, eggs)| {
        let eggs = eggs.iter().enumerate();
        eggs.filter_map(move |(col, egg)| Some((Position { row, col }, (*egg)?)))
    });
    eggs.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{areas_to_pop, generate_board, Game};

    fn board(eggs: &[(usize, usize, i32)]) -> Board {
        let mut board = vec![vec![None; COLS]; ROWS];
        for (row, col, number) in eggs {
            board[*row][*col] = Some(*number);
        }
        board
    }

    /// These eggs beside each other.
    fn row(numbers: &[i32]) -> Board {
        let eggs = numbers.iter().enumerate();
        board(
            &eggs
                .map(|(col, number)| (4, col, *number))
                .collect::<Vec<_>>(),
        )
    }

    fn numbers(board: &Board) -> Vec<i32> {
        let mut numbers: Vec<_> = board.iter().flatten().flatten().copied().collect();
        numbers.sort();
        numbers
    }

    #[test]
    fn eggs_that_never_add_up_stay_where_they_are() {
        for numbers in [&[9, 9, 9, 9, 9][..], &[8, 9, 3], &[6, 6, 7, 8], &[5], &[]] {
            assert_eq!(shuffle(&row(numbers)), [], "{numbers:?}");
        }
    }

    #[test]
    fn nothing_moves_while_there_is_something_to_pop() {
        assert_eq!(shuffle(&generate_board(7)), []);
        assert_eq!(shuffle(&row(&[9, 5, 5, 9])), []);
    }

    #[test]
    fn there_is_something_to_pop_afterwards() {
        let stuck = [
            row(&[5, 9, 5]),
            row(&[5, 7, 5, 3, 9, 9]),
            row(&[2, 9, 9, 9, 2, 9, 9, 6]),
            // only with three eggs, which never are alone in a rectangle here
            board(&[(3, 3, 3), (3, 4, 9), (4, 3, 4), (4, 4, 3)]),
        ];
        for before in stuck {
            let mut after = before.clone();
            move_eggs(&mut after, &shuffle(&before));
            assert!(!areas_to_pop(&after).is_empty(), "{before:?}");
            assert_eq!(numbers(&after), numbers(&before));
        }
    }

    /// The tests of the versus server have the same boards.
    #[test]
    fn the_same_board_always_shuffles_in_the_same_way() {
        let after_shuffle = |mut board: Board| {
            let moves = shuffle(&board);
            move_eggs(&mut board, &moves);
            board
        };
        let stuck = row(&[2, 9, 9, 9, 2, 9, 9, 6]);
        assert_eq!(after_shuffle(stuck), row(&[9, 9, 9, 9, 9, 6, 2, 2]));
        // these have to go somewhere else
        let block = board(&[(3, 3, 3), (3, 4, 9), (4, 3, 4), (4, 4, 3)]);
        let elsewhere = board(&[(1, 17, 9), (4, 16, 3), (7, 8, 3), (8, 12, 4)]);
        assert_eq!(after_shuffle(block), elsewhere);
    }

    #[test]
    fn a_whole_map_can_be_cleared_until_nothing_adds_up() {
        for map in 0..40 {
            let mut game = Game::new(generate_board(map));
            loop {
                while let Some((area, _)) = areas_to_pop(&game.board).first() {
                    let pop = game.try_pop(area).expect("it adds up");
                    game.apply(&pop);
                }
                let moves = shuffle(&game.board);
                if moves.is_empty() {
                    break;
                }
                move_eggs(&mut game.board, &moves);
            }
            assert!(!can_add_up(&game.board), "map {map} got stuck");
        }
    }
}
