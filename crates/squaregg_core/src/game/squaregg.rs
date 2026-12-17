use core::{fmt, time::Duration};

use bevy::prelude::*;

use super::{
    playing::{BoardCorrectedEvent, EggsShuffledEvent, TilesPoppedEvent},
    session::Round,
};

pub use squaregg_rules::{
    areas_to_pop, combo_points, generate_board,
    puzzles::{date, Kind, PuzzleId},
    shuffle::{move_eggs, shuffle},
    Area, Position, COLS, DURATION, MAPS, ROWS, SUM_TARGET,
};

/// A round with its clock. What can be popped and what that scores is in `squaregg_rules`.
#[derive(Clone, Deref, DerefMut)]
pub struct Squaregg {
    #[deref]
    pub rules: squaregg_rules::Game,
    pub timer: Timer,
    /// Whether the eggs that are left can shuffle when nothing adds up any more.
    shuffles: bool,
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
        let mut rules = squaregg_rules::Game::new(round.board.clone());
        rules.score = round.score;
        Squaregg {
            rules,
            timer,
            shuffles: !round.is_puzzle,
        }
    }

    /// What popping this part of the board does, if its tiles add up to [`SUM_TARGET`].
    pub fn try_pop(&self, selection: &Area) -> Option<TilesPoppedEvent> {
        let pop = self.rules.try_pop(selection)?;
        Some(TilesPoppedEvent {
            tiles: pop.tiles,
            area: pop.area,
            area_points: pop.area_points,
            combo: pop.combo,
            combo_points: pop.combo_points,
            score: pop.score,
            shuffled: Vec::new(),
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

    /// Where the eggs go when nothing adds up any more, if that helps.
    pub fn try_shuffle(&self) -> Option<EggsShuffledEvent> {
        let moves = match self.shuffles {
            true => shuffle(&self.board),
            false => Vec::new(),
        };
        (!moves.is_empty()).then_some(EggsShuffledEvent { moves })
    }

    pub fn shuffle(&mut self, shuffled: &EggsShuffledEvent) {
        move_eggs(&mut self.board, &shuffled.moves);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eggs_only_shuffle_in_rounds() {
        let mut round = Round::new(0);
        round.board = vec![vec![None; COLS]; ROWS];
        for (col, number) in [5, 5, 2, 9, 9, 8].into_iter().enumerate() {
            round.board[4][col] = Some(number);
        }
        let fives = Area::between((0, 4), (1, 4));
        let mut game = Squaregg::from_round(&round);
        assert_eq!(game.try_shuffle(), None);
        let popped = game.try_pop(&fives).unwrap();
        game.apply(&popped);
        assert!(areas_to_pop(&game.board).is_empty());
        game.shuffle(&game.try_shuffle().unwrap());
        assert!(!areas_to_pop(&game.board).is_empty());
        // the next pop can still be a combo
        assert_eq!((game.score, &game.prev_area), (popped.score, &fives));

        round.is_puzzle = true;
        let mut game = Squaregg::from_round(&round);
        game.apply(&popped);
        assert_eq!(game.try_shuffle(), None);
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
}
