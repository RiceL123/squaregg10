//! Looks for the best way to play on from a position, for as long as it gets.

use std::cmp::Reverse;

use squaregg_rules::{Area, Board, Game};

use crate::{
    beam::{Beam, Node, MAX_WIDTH, MIN_WIDTH},
    board::{Eggs, Rect},
    clock::now,
    protocol::Points,
};

/// Each beam is this many times as wide as the one before, if it has the time.
const WIDER: usize = 4;
/// How much of the past counts for how fast it is now, at every pop.
const FORGET: f64 = 0.8;
/// How much of the time it plans to use, as some positions are more work than others.
const PLANNED: f64 = 0.95;
/// For how many more pops than before there has to be time.
const MORE_POPS: f32 = 8.;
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
    /// The game as it is now. Its score only counts from where the search began.
    game: Game,
    pops_left: usize,
    /// The best way to play on that it found so far.
    line: Vec<Rect>,
    expected: Points,
    /// The moves to make now, and the most points it found with each.
    moves: Vec<(Rect, u32)>,
    beam: Beam,
    /// When the game wants to know.
    answer_by: Option<f64>,
    /// How much work each of the pops from here on is, as far as it's known.
    work_ahead: Vec<f32>,
    /// The work it did lately, and the milliseconds that took.
    pace: (f64, f64),
    done: bool,
}

impl Search {
    /// `None` if it isn't a board that can be played.
    pub fn new(situation: Situation) -> Option<Self> {
        let eggs = Eggs::new(&situation.board)?;
        let mut game = Game::new(situation.board);
        game.combo = situation.combo.clamp(0, MAX_COMBO);
        let last = situation
            .last_area
            .filter(|area| Rect::on_board(area).is_some());
        game.prev_area = last.unwrap_or_default();
        Some(Self {
            beam: Beam::new(Node::new(&eggs, &game), MIN_WIDTH),
            eggs,
            game,
            pops_left: situation.pops,
            line: Vec::new(),
            expected: Points::default(),
            moves: Vec::new(),
            answer_by: None,
            work_ahead: Vec::new(),
            pace: (0., 0.),
            done: false,
        })
    }

    /// When the game wants an answer, so that the search is as far as it can be by then.
    pub fn answer_by(&mut self, time: f64) {
        self.answer_by = Some(time);
    }

    /// Whether it has something to answer.
    pub fn has_answer(&self) -> bool {
        self.done || !self.line.is_empty()
    }

    /// Whether there is nothing left to find out.
    pub fn is_done(&self) -> bool {
        self.done
    }

    pub fn think(&mut self, until: f64) {
        while !self.done {
            let start = now();
            // the first beam is quick, and without it there is nothing to say
            let until = match self.line.is_empty() {
                true => f64::INFINITY,
                false => until,
            };
            if start >= until {
                // it can be better already, even if it isn't at the end
                return self.learn_from_beam();
            }
            self.fit_width();
            let work = self.beam.run(&self.eggs, self.pops_left, until);
            self.pace.0 = self.pace.0 * FORGET + work as f64;
            self.pace.1 = self.pace.1 * FORGET + now() - start;
            if self.beam.is_finished() {
                self.learn_from_beam();
                self.work_ahead = self.beam.work().to_vec();
                self.next_beam();
            }
        }
    }

    /// Makes the beam as wide as it can be to get to the end in time.
    fn fit_width(&mut self) {
        let time = self.answer_by.map(|by| by - now());
        let Some(time) = time.filter(|time| *time > 0. && !self.line.is_empty()) else {
            return;
        };
        let (depth, last) = (self.beam.depth, self.work_ahead.last());
        let known = self.work_ahead.iter().skip(depth).sum::<f32>();
        // a wider one usually finds a longer round
        let more = last.map_or(0., |work| work * MORE_POPS);
        let work_per_position = f64::from(known + more).max(1.);
        let work = self.pace.0 / self.pace.1.max(0.1) * time * PLANNED;
        let fits = (work / work_per_position) as usize;
        self.beam.set_width(fits.clamp(MIN_WIDTH, MAX_WIDTH));
    }

    fn learn_from_beam(&mut self) {
        if self.beam.best_points() as i32 > self.expected.sum() {
            self.line = self.beam.best_line();
            self.expected = self.count_points();
        }
        for (rect, points) in self.beam.firsts() {
            match self.moves.iter_mut().find(|(known, _)| *known == rect) {
                Some((_, most)) => *most = points.max(*most),
                None => self.moves.push((rect, points)),
            }
        }
        self.moves.sort_by_key(|(_, points)| Reverse(*points));
    }

    fn next_beam(&mut self) {
        let width = self.beam.width();
        self.done = self.beam.is_complete() || width >= MAX_WIDTH;
        if !self.done {
            let width = (width * WIDER).min(MAX_WIDTH);
            self.beam = Beam::new(Node::new(&self.eggs, &self.game), width);
        }
    }

    /// Somebody popped this. Goes on from what it knows already, if it was expected.
    pub fn popped(&mut self, area: &Area, combo: i32, pops_left: usize) {
        let before = self.game.score;
        let pop = self.game.try_pop(area).filter(|pop| pop.combo == combo);
        let expected = match &pop {
            Some(pop) => {
                self.game.apply(pop);
                let rect = Rect::on_board(&pop.area);
                rect.filter(|rect| self.beam.follow(*rect, (pop.score - before) as u32))
            }
            None => {
                // not what the rules say, but the game knows best
                for tile in self.game.tiles_in(area) {
                    self.game.board[tile.row][tile.col] = None;
                }
                self.game.combo = combo.clamp(0, MAX_COMBO);
                self.game.prev_area = area.clone();
                None
            }
        };
        self.pops_left = pops_left;
        self.answer_by = None;
        if !self.work_ahead.is_empty() {
            self.work_ahead.remove(0);
        }
        self.keep_possible_moves();
        if expected.is_none() {
            let width = self.beam.width().min(MIN_WIDTH * WIDER);
            self.beam = Beam::new(Node::new(&self.eggs, &self.game), width);
        }
        self.done = false;
    }

    /// What's left of the best line is still good, and gives something to answer right away.
    fn keep_possible_moves(&mut self) {
        let mut game = self.game.clone();
        self.line.retain(|rect| {
            let pop = game.try_pop(&(*rect).into());
            let pop = pop.filter(|pop| pop.area == (*rect).into());
            if let Some(pop) = &pop {
                game.apply(pop);
            }
            pop.is_some()
        });
        self.line.truncate(self.pops_left);
        self.expected = self.count_points();
        self.moves.clear();
    }

    /// What the best line brings, by the rules of the game.
    fn count_points(&self) -> Points {
        let mut game = self.game.clone();
        let mut points = Points::default();
        for rect in &self.line {
            let pop = game
                .try_pop(&(*rect).into())
                .expect("it only looks at pops");
            points.eggs += pop.tiles.len() as i32;
            points.area += pop.area_points;
            points.combos += pop.combo_points;
            game.apply(&pop);
        }
        points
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
        let others = self.moves.iter().map(|(rect, _)| *rect);
        let others = others.filter(|rect| Some(*rect) != best);
        best.into_iter().chain(others).take(SUGGESTED).collect()
    }
}
