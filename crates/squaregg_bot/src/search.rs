//! Looks for the best way to play on from a position, for as long as it gets.
//!
//! One beam misses a lot, and which one finds the best round is mostly luck. So it makes many of
//! them that judge positions a bit differently. Half of them begin in the middle of the best round
//! so far, to look for a better end.
//!
//! None of them breaks a chain that can go on, as that's hardly ever better. Only when there is nothing
//! else left to find, which takes a board with few eggs, it looks into that as well.
//!
//! What's best depends on the goal: the most points, or only the longest combo from here.

use std::cmp::Reverse;

use squaregg_rules::{Area, Board, Game};

use crate::{
    beam::{Beam, Chains},
    board::{left_on, Eggs, Rect},
    clock::now,
    evaluation::{Goal, Random, Weights, Worth},
    protocol::Points,
};

/// The first beam is narrow, to have an answer within a few milliseconds. Each one is twice as wide
/// as the one before, up to the last of these.
const FIRST_WIDTH: usize = 30;
const LAST_WIDTH: usize = 1000;
/// More combos than any board has eggs for.
const MAX_COMBO: i32 = 10_000;
/// How many moves it suggests, as someone else can be faster with the first one.
pub const SUGGESTED: usize = 10;

/// Where a search begins.
pub struct Situation {
    pub board: Board,
    pub last_area: Option<Area>,
    pub combo: i32,
    /// How many pops there is time for.
    pub pops: usize,
}

impl Situation {
    pub fn into_game(self) -> Game {
        let last = self.last_area;
        let last = last.filter(|area| Rect::on_board(area).is_some());
        Game {
            combo: self.combo.clamp(0, MAX_COMBO),
            prev_area: last.unwrap_or_default(),
            ..Game::new(self.board)
        }
    }
}

/// Somebody popped this. The game knows best, even if it isn't what the rules say.
pub fn happened(game: &mut Game, area: &Area, combo: i32) {
    for tile in game.tiles_in(area) {
        game.board[tile.row][tile.col] = None;
    }
    game.combo = combo.clamp(0, MAX_COMBO);
    let is_on_board = Rect::on_board(area).is_some();
    game.prev_area = is_on_board.then(|| area.clone()).unwrap_or_default();
}

pub struct Search {
    goal: Goal,
    chains: Chains,
    eggs: Eggs,
    /// The game as it is now.
    game: Game,
    pops_left: usize,
    /// The best way to play on that it found so far.
    line: Vec<Rect>,
    expected: Points,
    line_is_finished: bool,
    /// The moves to make now, and the most that it found with each.
    moves: Vec<(Rect, Worth)>,
    beam: Beam,
    width: usize,
    /// How many pops of the best line come before the beam, and their points.
    before_beam: (usize, u32),
    random: Random,
    done: bool,
}

impl Search {
    /// `None` if it isn't a board that can be played.
    pub fn new(situation: Situation, goal: Goal) -> Option<Self> {
        let eggs = Eggs::new(&situation.board)?;
        let pops_left = situation.pops;
        let game = situation.into_game();
        Some(Self {
            beam: Beam::new(
                &eggs,
                &game,
                goal,
                Chains::GoOn,
                pops_left,
                FIRST_WIDTH,
                Weights::default(),
            ),
            goal,
            chains: Chains::GoOn,
            eggs,
            game,
            pops_left,
            line: Vec::new(),
            expected: Points::default(),
            line_is_finished: false,
            moves: Vec::new(),
            width: FIRST_WIDTH,
            before_beam: (0, 0),
            random: Random::default(),
            done: false,
        })
    }

    /// Whether it has something to answer.
    pub fn has_answer(&self) -> bool {
        self.done || self.line_is_finished
    }

    /// Whether more time wouldn't change anything.
    pub fn is_done(&self) -> bool {
        self.done
    }

    pub fn think(&mut self, until: f64) {
        while !self.done && (now() < until || !self.has_answer()) {
            // the first one is quick, and without it there is nothing to say
            let until = match self.has_answer() {
                true => until,
                false => f64::INFINITY,
            };
            if self.beam.run(&self.eggs, until) {
                self.learn_from_beam();
                self.next_beam();
            }
        }
    }

    fn learn_from_beam(&mut self) {
        let (before, points) = self.before_beam;
        let points = points + self.beam.best_points();
        let mut line = self.line[..before].to_vec();
        line.extend(self.beam.best_line());

        let worth = self.goal.worth(line.len(), points);
        if let Some(first) = line.first() {
            match self.moves.iter_mut().find(|(known, _)| known == first) {
                Some((_, most)) => *most = worth.max(*most),
                None => self.moves.push((*first, worth)),
            }
        }
        let so_far = self.expected.sum() as u32;
        if worth > self.goal.worth(self.line.len(), so_far) {
            self.line = line;
            self.expected = self.after(self.line.len()).1;
        }
        if before == 0 && self.beam.is_complete() {
            match self.beam.kept_chain() {
                true => self.chains = Chains::Break,
                false => self.done = true,
            }
        }
    }

    fn next_beam(&mut self) {
        self.check_line();
        if self.line_is_finished {
            let before = match self.random.part() < 0.5 {
                true => (self.random.part() * self.line.len() as f32) as usize,
                false => 0,
            };
            self.width = (self.width * 2).min(LAST_WIDTH);
            self.begin_beam(before, self.width);
        } else {
            // it was left out for something that only looked better
            self.begin_beam(self.line.len(), FIRST_WIDTH);
        }
    }

    /// Looks for a better way to go on after this many pops of the best line.
    fn begin_beam(&mut self, before: usize, width: usize) {
        let (game, points) = self.after(before);
        let weights = Weights::varied(&mut self.random);
        let pops_left = self.pops_left - before;
        self.before_beam = (before, points.sum() as u32);
        self.beam = Beam::new(
            &self.eggs,
            &game,
            self.goal,
            self.chains,
            pops_left,
            width,
            weights,
        );
    }

    /// Finds out if the best line goes on for as long as something can be popped, or touched when it's
    /// about a combo.
    fn check_line(&mut self) {
        let (game, _) = self.after(self.line.len());
        let touching = match self.goal {
            Goal::Combo if !self.line.is_empty() => {
                Rect::on_board(&game.prev_area).unwrap_or(Rect::NOWHERE)
            }
            _ => Rect::EVERYWHERE,
        };
        let can_go_on = self.eggs.can_pop(&left_on(&game.board), touching);
        self.line_is_finished = !can_go_on || self.line.len() >= self.pops_left;
    }

    /// Somebody popped this. What's left of the best line is still good, and the search goes on
    /// from that.
    pub fn popped(&mut self, area: &Area, combo: i32, pops_left: usize) {
        happened(&mut self.game, area, combo);
        let mut game = self.game.clone();
        self.line.retain(|rect| {
            let touches = Area::from(*rect).intersect(&game.prev_area);
            (touches || self.goal == Goal::Points) && pop(&mut game, *rect).is_some()
        });
        self.line.truncate(pops_left);
        self.pops_left = pops_left;
        self.expected = self.after(self.line.len()).1;
        self.check_line();
        self.moves.clear();
        self.width = FIRST_WIDTH;
        self.chains = Chains::GoOn;
        self.begin_beam(0, FIRST_WIDTH);
        self.done = false;
    }

    /// The game after the first pops of the best line, and what they bring by its rules.
    fn after(&self, pops: usize) -> (Game, Points) {
        let mut game = self.game.clone();
        let mut points = Points::default();
        for rect in &self.line[..pops] {
            let more = pop(&mut game, *rect).expect("it only looks at what can be popped");
            points.eggs += more.eggs;
            points.area += more.area;
            points.combos += more.combos;
        }
        (game, points)
    }

    /// The best way to play on that it found so far.
    pub fn line(&self) -> &[Rect] {
        &self.line
    }

    /// What that brings.
    pub fn expected(&self) -> Points {
        self.expected
    }

    /// The moves to make now, with the best one first.
    pub fn moves(&self) -> Vec<Rect> {
        let best = self.line.first().copied();
        let mut others = self.moves.clone();
        others.sort_by_key(|(_, worth)| Reverse(*worth));
        let others = others.into_iter().map(|(rect, _)| rect);
        let others = others.filter(|rect| Some(*rect) != best);
        best.into_iter().chain(others).take(SUGGESTED).collect()
    }
}

/// Pops exactly this area, if that's possible, and returns what it brings.
fn pop(game: &mut Game, rect: Rect) -> Option<Points> {
    let area = Area::from(rect);
    let pop = game.try_pop(&area).filter(|pop| pop.area == area)?;
    game.apply(&pop);
    Some(Points {
        eggs: pop.tiles.len() as i32,
        area: pop.area_points,
        combos: pop.combo_points,
    })
}
