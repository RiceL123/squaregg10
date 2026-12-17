//! Looks for the best way to play on from a position, for as long as it gets.
//!
//! One beam misses a lot, and which one finds the best round is mostly luck. So it makes many of
//! them that judge positions a bit differently. Half of them begin in the middle of the best round
//! so far, to look for a better end.

use std::cmp::Reverse;

use squaregg_rules::{Area, Board, Game};

use crate::{
    beam::Beam,
    board::{left_on, Eggs, Rect},
    clock::now,
    evaluation::{Random, Weights},
    protocol::Points,
};

/// The first beam is narrow, to have an answer within a few milliseconds. Each one is twice as wide
/// as the one before, up to the last of these.
const FIRST_WIDTH: usize = 30;
const LAST_WIDTH: usize = 1000;
/// More combos than any board has eggs for.
const MAX_COMBO: i32 = 10_000;
/// How many moves it suggests, as a teammate can be faster with the first one.
const SUGGESTED: usize = 10;

/// Where a search begins.
pub struct Situation {
    pub board: Board,
    pub last_area: Option<Area>,
    pub combo: i32,
    /// How many pops there is time for.
    pub pops: usize,
}

pub struct Search {
    eggs: Eggs,
    /// The game as it is now.
    game: Game,
    pops_left: usize,
    /// The best way to play on that it found so far.
    line: Vec<Rect>,
    expected: Points,
    line_is_finished: bool,
    /// The moves to make now, and the most points it found with each.
    moves: Vec<(Rect, i32)>,
    beam: Beam,
    width: usize,
    /// How many pops of the best line come before the beam, and their points.
    before_beam: (usize, i32),
    random: Random,
    done: bool,
}

impl Search {
    /// `None` if it isn't a board that can be played.
    pub fn new(situation: Situation) -> Option<Self> {
        let eggs = Eggs::new(&situation.board)?;
        let last = situation.last_area;
        let last = last.filter(|area| Rect::on_board(area).is_some());
        let game = Game {
            combo: situation.combo.clamp(0, MAX_COMBO),
            prev_area: last.unwrap_or_default(),
            ..Game::new(situation.board)
        };
        let pops_left = situation.pops;
        Some(Self {
            beam: Beam::new(&eggs, &game, pops_left, FIRST_WIDTH, Weights::default()),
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
        let points = points + self.beam.best_points() as i32;
        let mut line = self.line[..before].to_vec();
        line.extend(self.beam.best_line());

        if let Some(first) = line.first() {
            match self.moves.iter_mut().find(|(known, _)| known == first) {
                Some((_, most)) => *most = points.max(*most),
                None => self.moves.push((*first, points)),
            }
        }
        if points > self.expected.sum() {
            self.line = line;
            self.expected = self.after(self.line.len()).1;
        }
        self.done = before == 0 && self.beam.is_complete();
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
        self.before_beam = (before, points.sum());
        self.beam = Beam::new(&self.eggs, &game, pops_left, width, weights);
    }

    /// Finds out if the best line goes on for as long as something can be popped.
    fn check_line(&mut self) {
        let (game, _) = self.after(self.line.len());
        let can_go_on = self.eggs.can_pop(&left_on(&game.board), Rect::EVERYWHERE);
        self.line_is_finished = !can_go_on || self.line.len() >= self.pops_left;
    }

    /// Somebody popped this. What's left of the best line is still good, and the search goes on
    /// from that.
    pub fn popped(&mut self, area: &Area, combo: i32, pops_left: usize) {
        // the game knows best, even if it isn't what the rules say
        for tile in self.game.tiles_in(area) {
            self.game.board[tile.row][tile.col] = None;
        }
        self.game.combo = combo.clamp(0, MAX_COMBO);
        let is_on_board = Rect::on_board(area).is_some();
        self.game.prev_area = is_on_board.then(|| area.clone()).unwrap_or_default();

        let mut game = self.game.clone();
        self.line.retain(|rect| pop(&mut game, *rect).is_some());
        self.line.truncate(pops_left);
        self.pops_left = pops_left;
        self.expected = self.after(self.line.len()).1;
        self.check_line();
        self.moves.clear();
        self.width = FIRST_WIDTH;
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
        others.sort_by_key(|(_, points)| Reverse(*points));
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
