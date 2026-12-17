//! One run of a beam search: it goes through the round pop by pop, and only keeps the positions
//! that look best after each. It can be interrupted at any time.

use squaregg_rules::{Game, COLS, ROWS};

use crate::{
    board::{left_on, Eggs, Left, Rect},
    clock::now,
    evaluation::{Goal, Weights, Worth},
};

/// It looks at the clock after this many positions.
const BETWEEN_CLOCKS: usize = 32;
/// How many candidates it looks at more closely for every position that it keeps.
const CLOSER: f32 = 1.5;

/// A position.
#[derive(Clone, Copy)]
pub struct Node {
    left: Left,
    last: Rect,
    /// Since the beam began.
    points: u32,
    combo: u16,
    /// Of the eggs that are left.
    hash: u64,
    /// How many pops the eggs that are left are good for.
    pops: f32,
    /// How it came about.
    step: u32,
}

impl Node {
    fn new(eggs: &Eggs, game: &Game, weights: &Weights) -> Self {
        let left = left_on(&game.board);
        let mut node = Self {
            left,
            last: Rect::on_board(&game.prev_area).unwrap_or(Rect::NOWHERE),
            points: 0,
            combo: game.combo as u16,
            hash: 0,
            pops: 0.,
            step: 0,
        };
        for_each_egg(&left, Rect::EVERYWHERE, |col, row| {
            node.hash ^= egg_key(col, row);
            node.pops += weights.pops(eggs.numbers[col][row]);
        });
        node
    }
}

/// A pop that leads to the next position, which is only worked out if this one is kept.
#[derive(Clone, Copy)]
struct Candidate {
    value: f32,
    from: u32,
    rect: Rect,
    /// Of the eggs that are left and the last area. Nothing else matters for what comes next, apart
    /// from the combo.
    hash: u64,
}

struct Step {
    before: u32,
    rect: Rect,
}

/// When a new chain begins.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Chains {
    /// Only when there is nothing to pop that goes on with the old one. That's almost always better, and
    /// there is a lot less to look at.
    GoOn,
    /// At any time.
    Break,
}

pub struct Beam {
    goal: Goal,
    chains: Chains,
    weights: Weights,
    width: usize,
    /// How many pops it's at, and how many more there is time for.
    pops: usize,
    pops_left: usize,
    nodes: Vec<Node>,
    /// The next one to look at.
    at: usize,
    candidates: Candidates,
    /// All of them, beginning with one that stands for where the beam began.
    steps: Vec<Step>,
    /// The points of the best way so far, its last step, and what it's worth.
    best: (u32, u32),
    best_worth: Worth,
    complete: bool,
    /// There was a chain that could have ended earlier.
    kept_chain: bool,
}

impl Beam {
    pub fn new(
        eggs: &Eggs,
        game: &Game,
        goal: Goal,
        chains: Chains,
        pops_left: usize,
        width: usize,
        weights: Weights,
    ) -> Self {
        Self {
            goal,
            chains,
            nodes: vec![Node::new(eggs, game, &weights)],
            weights,
            width,
            pops: 0,
            pops_left,
            at: 0,
            candidates: Candidates::new((width as f32 * CLOSER) as usize),
            steps: vec![Step {
                before: 0,
                rect: Rect::NOWHERE,
            }],
            best: (0, 0),
            best_worth: (0, 0),
            complete: true,
            kept_chain: false,
        }
    }

    /// Returns whether it got to the end before it was late.
    pub fn run(&mut self, eggs: &Eggs, until: f64) -> bool {
        while !self.nodes.is_empty() && self.pops_left > 0 {
            while self.at < self.nodes.len() {
                if (self.at + 1) % BETWEEN_CLOCKS == 0 && now() >= until {
                    return false;
                }
                self.look_at(eggs, self.at);
                self.at += 1;
            }
            self.next_pop(eggs);
        }
        true
    }

    /// Whether no position was left out, so that others would find the same.
    pub fn is_complete(&self) -> bool {
        self.complete
    }

    /// Whether it could find something else by breaking chains.
    pub fn kept_chain(&self) -> bool {
        self.kept_chain
    }

    /// Adds everything that can be popped in this position to the candidates.
    fn look_at(&mut self, eggs: &Eggs, at: usize) {
        let (node, candidates) = (&self.nodes[at], &mut self.candidates);
        let (goal, weights, most_pops) = (self.goal, &self.weights, self.pops_left as f32 - 1.);
        let value = |combo: u16, rect: Rect, eggs: u32, pops: f32| {
            let points = node.points + rect.squares() + eggs + points_for(combo);
            match goal {
                Goal::Points => points as f32 + weights.points(pops.min(most_pops), combo.into()),
                // all of them are in a combo that is as long, so this is about what can still come
                Goal::Combo => weights.points(pops, 0),
            }
        };
        let add = |candidates: &mut Candidates, combo: u16, rect: Rect| {
            // more than it can be, as this is for all eggs
            if !candidates.takes(value(combo, rect, 10, node.pops)) {
                return;
            }
            let (mut count, mut hash, mut pops) = (0, node.hash, node.pops);
            for_each_egg(&node.left, rect, |col, row| {
                count += 1;
                hash ^= egg_key(col, row);
                pops -= weights.pops(eggs.numbers[col][row]);
            });
            candidates.add(Candidate {
                value: value(combo, rect, count, pops),
                from: at as u32,
                rect,
                hash: hash ^ rect_key(rect),
            });
        };

        let mut is_stuck = true;
        eggs.pops(&node.left, node.last, |rect| {
            is_stuck = false;
            add(candidates, node.combo + 1, rect);
        });
        // a combo is over when its chain ends
        let can_begin = goal == Goal::Points || (is_stuck && self.pops == 0);
        if can_begin && !is_stuck && self.chains == Chains::GoOn {
            self.kept_chain = true;
            return;
        }
        if can_begin && candidates.takes(value(0, Rect::EVERYWHERE, 10, node.pops)) {
            eggs.pops(&node.left, Rect::EVERYWHERE, |rect| {
                if !rect.overlaps(node.last) {
                    add(candidates, 0, rect);
                }
            });
        }
    }

    /// The best candidates are the next positions.
    fn next_pop(&mut self, eggs: &Eggs) {
        self.pops += 1;
        self.pops_left -= 1;
        self.complete &= !self.candidates.dropped;

        let most_pops = self.pops_left as f32;
        let mut next = Vec::with_capacity(self.candidates.kept);
        for candidate in self.candidates.best() {
            let node = self.pop(eggs, candidate);
            let can_go_on = eggs.can_pop(&node.left, node.last);
            let value = match self.goal {
                Goal::Points => {
                    // a chain that can't go on isn't worth as much
                    let combo = if can_go_on { node.combo } else { 0 };
                    let to_come = self.weights.points(node.pops.min(most_pops), combo.into());
                    node.points as f32 + to_come
                }
                Goal::Combo if can_go_on => self.weights.points(node.pops, 0),
                Goal::Combo => -1.,
            };
            next.push((value, node));
        }
        if next.len() > self.width {
            next.select_nth_unstable_by(self.width, |(a, _), (b, _)| b.total_cmp(a));
            next.truncate(self.width);
            self.complete = false;
        }

        self.nodes = next.into_iter().map(|(_, node)| node).collect();
        for node in &mut self.nodes {
            self.steps.push(Step {
                before: node.step,
                rect: node.last,
            });
            node.step = self.steps.len() as u32 - 1;
            let worth = self.goal.worth(self.pops, node.points);
            if worth > self.best_worth {
                (self.best, self.best_worth) = ((node.points, node.step), worth);
            }
        }
        self.at = 0;
        self.candidates.clear();
    }

    fn pop(&self, eggs: &Eggs, candidate: &Candidate) -> Node {
        let rect = candidate.rect;
        let mut node = self.nodes[candidate.from as usize];
        let mut count = 0;
        for_each_egg(&node.left, rect, |col, row| {
            count += 1;
            node.hash ^= egg_key(col, row);
            node.pops -= self.weights.pops(eggs.numbers[col][row]);
        });
        for col in rect.left..=rect.right {
            node.left[col as usize] &= !rect.rows();
        }
        node.combo = match rect.overlaps(node.last) {
            true => node.combo + 1,
            false => 0,
        };
        node.last = rect;
        node.points += count + rect.squares() + points_for(node.combo);
        node
    }

    pub fn best_points(&self) -> u32 {
        self.best.0
    }

    /// The best pops.
    pub fn best_line(&self) -> Vec<Rect> {
        let mut line = Vec::new();
        let mut step = self.best.1;
        while step > 0 {
            let Step { before, rect } = self.steps[step as usize];
            line.push(rect);
            step = before;
        }
        line.reverse();
        line
    }
}

/// Keeps the best ones of everything it's given, and each position only once.
struct Candidates {
    width: usize,
    all: Vec<Candidate>,
    /// Where each position is in `all`, by its hash.
    places: Vec<u32>,
    /// How many have about the same value, for each of them.
    counts: Vec<u32>,
    /// The value that the counts begin with.
    lowest: f32,
    /// The ones with less than this have no chance any more.
    cut: usize,
    /// How many aren't below that.
    kept: usize,
    dropped: bool,
}

const FREE: u32 = u32::MAX;
/// Counts are for half a point each, and go this far below and above the first value.
const COUNTS: usize = 8192;

impl Candidates {
    fn new(width: usize) -> Self {
        let mut new = Self {
            width,
            all: Vec::new(),
            places: Vec::new(),
            counts: Vec::new(),
            lowest: f32::NAN,
            cut: 0,
            kept: 0,
            dropped: false,
        };
        new.clear();
        new
    }

    fn clear(&mut self) {
        self.all.clear();
        self.places.clear();
        self.places
            .resize((self.width * 16).next_power_of_two().max(1024), FREE);
        self.counts.clear();
        self.counts.resize(COUNTS, 0);
        self.lowest = f32::NAN;
        (self.cut, self.kept, self.dropped) = (0, 0, false);
    }

    #[inline(always)]
    fn count_for(&self, value: f32) -> usize {
        // also right for what is far outside, as this rounds to the first and the last
        (((value - self.lowest) * 2.) as usize).min(COUNTS - 1)
    }

    /// Whether something with this value can still be among the best.
    #[inline(always)]
    fn takes(&mut self, value: f32) -> bool {
        let takes = self.lowest.is_nan() || self.count_for(value) >= self.cut;
        self.dropped |= !takes;
        takes
    }

    #[inline(always)]
    fn add(&mut self, new: Candidate) {
        if self.lowest.is_nan() {
            self.lowest = new.value - COUNTS as f32 / 4.;
        }
        let count = self.count_for(new.value);
        if count < self.cut {
            self.dropped = true;
            return;
        }
        if self.all.len() * 2 >= self.places.len() {
            self.make_room();
        }
        let place = self.place_of(new.hash);
        match self.places[place] {
            FREE => {
                self.places[place] = self.all.len() as u32;
                self.all.push(new);
            }
            same => {
                let same = &mut self.all[same as usize];
                if new.value <= same.value {
                    return;
                }
                let old = std::mem::replace(same, new);
                let old = self.count_for(old.value);
                if old >= self.cut {
                    self.counts[old] -= 1;
                    self.kept -= 1;
                }
            }
        }
        self.counts[count] += 1;
        self.kept += 1;
        while self.kept - self.counts[self.cut] as usize >= self.width {
            self.kept -= self.counts[self.cut] as usize;
            self.dropped = true;
            self.cut += 1;
        }
    }

    /// Where the position with this hash is, or would be.
    #[inline(always)]
    fn place_of(&self, hash: u64) -> usize {
        let mask = self.places.len() - 1;
        let mut place = hash as usize & mask;
        while self.places[place] != FREE && self.all[self.places[place] as usize].hash != hash {
            place = (place + 1) & mask;
        }
        place
    }

    /// Forgets the ones that have no chance any more.
    #[cold]
    fn make_room(&mut self) {
        let mut all = std::mem::take(&mut self.all);
        all.retain(|candidate| self.count_for(candidate.value) >= self.cut);
        if all.len() * 4 >= self.places.len() {
            let twice = self.places.len() * 2;
            self.places.resize(twice, FREE);
        }
        self.places.fill(FREE);
        for candidate in all {
            let place = self.place_of(candidate.hash);
            self.places[place] = self.all.len() as u32;
            self.all.push(candidate);
        }
    }

    fn best(&self) -> impl Iterator<Item = &Candidate> {
        let best = move |candidate: &&Candidate| self.count_for(candidate.value) >= self.cut;
        self.all.iter().filter(best)
    }
}

#[inline(always)]
fn for_each_egg(left: &Left, rect: Rect, mut look_at: impl FnMut(usize, usize)) {
    for col in rect.left as usize..=rect.right as usize {
        let mut rows = left[col] & rect.rows();
        while rows != 0 {
            look_at(col, rows.trailing_zeros() as usize);
            rows &= rows - 1;
        }
    }
}

#[inline(always)]
fn points_for(combo: u16) -> u32 {
    2 * combo as u32
}

/// Random numbers, so that different eggs have different hashes.
static EGG_KEYS: [[u64; ROWS]; COLS] = {
    let mut keys = [[0; ROWS]; COLS];
    let mut egg = 0;
    while egg < ROWS * COLS {
        keys[egg / ROWS][egg % ROWS] = mix(egg as u64 + 1);
        egg += 1;
    }
    keys
};

#[inline(always)]
fn egg_key(col: usize, row: usize) -> u64 {
    EGG_KEYS[col][row]
}

#[inline(always)]
fn rect_key(rect: Rect) -> u64 {
    let rect = [rect.left, rect.right, rect.lower, rect.upper];
    (u32::from_le_bytes(rect) as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// The end of splitmix64.
const fn mix(number: u64) -> u64 {
    let mut z = number.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use squaregg_rules::combo_points;

    use super::*;

    #[test]
    fn combos_give_what_the_rules_say() {
        for combo in 0..200 {
            assert_eq!(points_for(combo) as i32, combo_points(combo.into()));
        }
    }
}
