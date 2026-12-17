//! Everything that a bot would pop from a position until the time is up.

use std::time::Duration;

use crate::game::{
    playing::TilesPoppedEvent,
    squaregg::{Area, Squaregg},
};

use super::Bot;

/// It doesn't pop more often than this, as nobody could follow that.
pub const PACE: Duration = Duration::from_secs(1);
/// How long to think about the later moves, when the bot only says one at a time.
const THINK_AGAIN: Duration = Duration::from_millis(150);

pub struct Plan {
    /// After the pops so far.
    game: Squaregg,
    pub pops: Vec<TilesPoppedEvent>,
    is_unmoved: bool,
}

impl Plan {
    pub fn new(bot: &mut Bot, game: &Squaregg, think: Duration) -> Self {
        bot.start(game, PACE);
        bot.suggest(think);
        Self {
            game: copy(game),
            pops: Vec::new(),
            is_unmoved: true,
        }
    }

    /// The bot said everything at once, so it can be asked about the same position again.
    pub fn is_unmoved(&self) -> bool {
        self.is_unmoved
    }

    /// Once per frame. Says whether it's complete.
    pub fn go_on(&mut self, bot: &mut Bot) -> bool {
        let Some(answer) = bot.answer() else {
            return false;
        };
        let line = answer.line.unwrap_or_default();
        if let Some(pops) = follow(&self.game, &line).filter(|pops| !pops.is_empty()) {
            self.pops.extend(pops);
            return true;
        }

        let possible = |area| self.game.try_pop(area);
        match answer.moves.iter().find_map(possible) {
            Some(_) if self.game.timer.remaining() < PACE => true,
            Some(popped) => {
                play(&mut self.game, &popped);
                self.pops.push(popped);
                self.is_unmoved = false;
                bot.popped(&self.game, true);
                bot.suggest(THINK_AGAIN);
                false
            }
            None if answer.moves.is_empty() => true,
            None => {
                bot.give_up_impossible();
                false
            }
        }
    }
}

/// What popping these one after another does, as far as there is time for it, or nothing if one of
/// them isn't possible.
pub fn follow(game: &Squaregg, line: &[Area]) -> Option<Vec<TilesPoppedEvent>> {
    let mut game = copy(game);
    let mut pops = Vec::new();
    for area in line {
        if game.timer.remaining() < PACE {
            break;
        }
        let popped = game.try_pop(area)?;
        play(&mut game, &popped);
        pops.push(popped);
    }
    Some(pops)
}

fn play(game: &mut Squaregg, popped: &TilesPoppedEvent) {
    game.apply(popped);
    game.timer.tick(PACE);
}

fn copy(game: &Squaregg) -> Squaregg {
    Squaregg {
        board: game.board.clone(),
        score: game.score,
        combo: game.combo,
        timer: game.timer.clone(),
        prev_area: game.prev_area.clone(),
    }
}
