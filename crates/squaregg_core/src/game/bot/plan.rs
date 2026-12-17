//! Everything that a bot would pop from a position until the time is up.

use std::time::Duration;

use crate::game::{
    game_ui::board::hint::PATIENCE,
    playing::TilesPoppedEvent,
    squaregg::{areas_to_pop, Area, Squaregg},
};

use super::{list::ListedBot, Bot};

/// It doesn't pop more often than this, as nobody could follow that.
pub const PACE: Duration = Duration::from_secs(1);
/// How long to think about the later moves, when the bot only says one at a time.
const THINK_AGAIN: Duration = Duration::from_millis(150);

pub struct Plan {
    who: &'static ListedBot,
    /// After the pops so far.
    game: Squaregg,
    pub pops: Vec<TilesPoppedEvent>,
    /// It's still about the position that it began with.
    is_unmoved: bool,
}

impl Plan {
    pub fn new(bot: &mut Bot, who: &'static ListedBot, game: &Squaregg, think: Duration) -> Self {
        bot.start(who, game, PACE);
        bot.suggest(think);
        Self {
            who,
            game: game.clone(),
            pops: Vec::new(),
            is_unmoved: true,
        }
    }

    /// Asks again, for something better than the last time.
    pub fn think_longer(&mut self, bot: &mut Bot, game: &Squaregg, think: Duration) {
        if self.is_unmoved {
            // it goes on from what it found so far
            bot.suggest(think);
        } else {
            *self = Self::new(bot, self.who, game, think);
        }
    }

    /// Once per frame. Says whether it's complete.
    pub fn go_on(&mut self, bot: &mut Bot) -> bool {
        let Some(answer) = bot.answer() else {
            return false;
        };
        let line = answer.line.unwrap_or_default();
        let mut pops = follow(&self.game, &line).unwrap_or_default();
        if pops.is_empty() {
            let mut moves = answer.moves.iter();
            pops.extend(moves.find_map(|area| self.game.try_pop(area)));
            if pops.is_empty() && !answer.moves.is_empty() {
                bot.give_up_impossible();
                return false;
            }
        }

        let mut game = self.game.clone();
        for popped in &pops {
            play(&mut game, popped);
        }
        let shuffled = game.try_shuffle();
        if let Some(shuffled) = &shuffled {
            // it has to wait for that like everyone else
            game.shuffle(shuffled);
            game.timer.tick(PATIENCE);
        }
        let is_over = game.timer.remaining() < PACE || areas_to_pop(&game.board).is_empty();
        let count = pops.len();
        self.pops.extend(pops);
        if is_over || (count == 0 && shuffled.is_none()) {
            return true;
        }

        // this wasn't everything yet
        match count {
            // it doesn't know where the eggs went
            1 if shuffled.is_none() => bot.popped(&game, true),
            _ => bot.start(self.who, &game, PACE),
        }
        bot.suggest(THINK_AGAIN);
        self.game = game;
        self.is_unmoved = false;
        false
    }
}

/// What popping these one after another does, as far as there is time for it, or nothing if one of
/// them isn't possible.
pub fn follow(game: &Squaregg, line: &[Area]) -> Option<Vec<TilesPoppedEvent>> {
    let mut game = game.clone();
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
