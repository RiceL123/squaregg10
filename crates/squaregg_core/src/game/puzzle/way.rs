//! How the strongest bot gets to the goal of a puzzle, for the hints and for the solution.

use std::{collections::VecDeque, time::Duration};

use crate::game::{
    bot::{list::strongest, plan::Plan, Bot},
    playing::TilesPoppedEvent,
    squaregg::Squaregg,
};

/// The bot rarely needs more than a few milliseconds for a puzzle. If it doesn't find a way, it gets
/// another chance.
const THINK: [Duration; 2] = [Duration::from_millis(300), Duration::from_millis(1500)];

/// While the bot looks for it.
pub struct Search {
    from: Squaregg,
    goal: i32,
    plan: Plan,
    /// How often the bot was asked.
    asked: usize,
}

pub enum Outcome {
    /// What to pop one after another.
    Way(VecDeque<TilesPoppedEvent>),
    /// The goal can't be reached from there, as far as the bot knows.
    Nowhere,
    /// Why the bot isn't there.
    Trouble(String),
}

impl Search {
    pub fn new(bot: &mut Bot, from: &Squaregg, goal: i32) -> Self {
        Self {
            from: from.clone(),
            goal,
            plan: Plan::new(bot, strongest(), from, THINK[0]),
            asked: 1,
        }
    }

    /// Once per frame, until there is an outcome.
    pub fn go_on(&mut self, bot: &mut Bot) -> Option<Outcome> {
        if let Some(trouble) = bot.trouble(strongest()) {
            return Some(Outcome::Trouble(trouble.to_string()));
        }
        if !self.plan.go_on(bot) {
            return None;
        }
        let pops = std::mem::take(&mut self.plan.pops);
        let outcome = match (way_to(self.goal, pops), THINK.get(self.asked)) {
            (Some(way), _) => Outcome::Way(way),
            (None, Some(longer)) => {
                self.asked += 1;
                self.plan.think_longer(bot, &self.from, *longer);
                return None;
            }
            (None, None) => Outcome::Nowhere,
        };
        bot.stop();
        Some(outcome)
    }
}

/// As many of these pops as the goal needs, if it can be reached with them.
fn way_to(goal: i32, mut pops: Vec<TilesPoppedEvent>) -> Option<VecDeque<TilesPoppedEvent>> {
    let last = pops.iter().position(|popped| popped.score >= goal)?;
    pops.truncate(last + 1);
    Some(pops.into())
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::game::{
        session::Session,
        squaregg::{areas_to_pop, Kind, PuzzleId},
    };

    /// What can be popped one after another at the beginning of a puzzle.
    pub fn some_pops(count: usize) -> Vec<TilesPoppedEvent> {
        let id = PuzzleId::picked(Kind::Dense, 8).unwrap();
        let mut game = Squaregg::from_round(&Session::puzzle(id).round);
        let pops = (0..count).map(|_| {
            let (area, _) = areas_to_pop(&game.board).swap_remove(0);
            let popped = game.try_pop(&area).unwrap();
            game.apply(&popped);
            popped
        });
        pops.collect()
    }

    #[test]
    fn the_way_ends_at_the_goal() {
        let pops = some_pops(4);
        let way = way_to(pops[2].score, pops.clone()).unwrap();
        assert!(way.iter().eq(&pops[..3]));
        assert_eq!(way_to(pops[3].score + 1, pops), None);
        assert_eq!(way_to(10, Vec::new()), None);
    }
}
