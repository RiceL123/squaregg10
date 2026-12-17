//! Always pops the biggest area there is, and never looks ahead.

use std::cmp::Reverse;

use squaregg_rules::{areas_to_pop, Area, Game};

use crate::{
    board::Eggs,
    protocol::Points,
    search::{happened, Situation, SUGGESTED},
};

pub struct Greedy {
    game: Game,
    /// What it pops from here to the end.
    line: Vec<Area>,
    expected: Points,
}

impl Greedy {
    /// `None` if it isn't a board that can be played.
    pub fn new(situation: Situation) -> Option<Self> {
        Eggs::new(&situation.board)?;
        let pops_left = situation.pops;
        let game = situation.into_game();
        let (line, expected) = line(game.clone(), pops_left);
        Some(Self {
            game,
            line,
            expected,
        })
    }

    pub fn popped(&mut self, area: &Area, combo: i32, pops_left: usize) {
        happened(&mut self.game, area, combo);
        (self.line, self.expected) = line(self.game.clone(), pops_left);
    }

    pub fn line(&self) -> &[Area] {
        &self.line
    }

    pub fn expected(&self) -> Points {
        self.expected
    }

    /// The moves to make now, with the best one first.
    pub fn moves(&self) -> Vec<Area> {
        let mut moves = moves(&self.game);
        // there may be no time for any
        moves.truncate(if self.line.is_empty() { 0 } else { SUGGESTED });
        moves
    }
}

/// Every move that can be made now, with the biggest area first. Of those that are as big, the one
/// with the most points comes first.
fn moves(game: &Game) -> Vec<Area> {
    let mut moves = areas_to_pop(&game.board);
    moves.sort_by_cached_key(|(area, _)| {
        let pop = game.try_pop(area);
        Reverse(pop.map(|pop| (pop.area_points, pop.score)))
    });
    moves.into_iter().map(|(area, _)| area).collect()
}

fn line(mut game: Game, pops: usize) -> (Vec<Area>, Points) {
    let (mut line, mut points) = (Vec::new(), Points::default());
    while line.len() < pops {
        let next = moves(&game).into_iter().next();
        let Some(pop) = next.and_then(|area| game.try_pop(&area)) else {
            break;
        };
        game.apply(&pop);
        points.eggs += pop.tiles.len() as i32;
        points.area += pop.area_points;
        points.combos += pop.combo_points;
        line.push(pop.area);
    }
    (line, points)
}
