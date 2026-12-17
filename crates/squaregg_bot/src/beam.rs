//! One run of a beam search: it goes through the round pop by pop, and only keeps the positions
//! that look best after each. It can be interrupted at any time.

use squaregg_rules::{Game, COLS, ROWS};

use crate::{
    board::{left_on, Eggs, Left, Rect},
    clock::now,
    evaluation,
};

/// It looks at the clock after this many positions.
const BETWEEN_CLOCKS: usize = 32;
/// How long things take, compared with each other: a position, finding everything on the whole board,
/// and looking at something that can be popped.
const WORK: usize = 8;
const WORK_FOR_ALL: usize = 24;
const WORK_FOR_POP: usize = 1;
pub const MIN_WIDTH: usize = 30;
/// This one needs about 70 MB.
pub const MAX_WIDTH: usize = 60_000;

/// A position.
#[derive(Clone, Copy)]
pub struct Node {
    left: Left,
    last: Rect,
    /// Since the beam began.
    points: u32,
    combo: u16,
    /// Which of the first pops it came from.
    first: u16,
    /// Of the eggs that are left.
    hash: u64,
    /// How many pops the eggs that are left are good for.
    pops: f32,
    /// How it came about.
    step: u32,
}

impl Node {
    pub fn new(eggs: &Eggs, game: &Game) -> Self {
        let left = left_on(&game.board);
        let mut node = Self {
            left,
            last: Rect::on_board(&game.prev_area).unwrap_or(Rect::NOWHERE),
            points: 0,
            combo: game.combo as u16,
            first: 0,
            hash: 0,
            pops: 0.,
            step: 0,
        };
        for_each_egg(&left, Rect::EVERYWHERE, |col, row| {
            node.hash ^= egg_key(col, row);
            node.pops += evaluation::pops(eggs.numbers[col][row]);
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

pub struct Beam {
    width: usize,
    nodes: Vec<Node>,
    /// The next one to look at.
    at: usize,
    candidates: Candidates,
    /// All of them, beginning with one that stands for where the search began.
    steps: Vec<Step>,
    start: u32,
    /// What the game has got since the beam began.
    start_points: u32,
    /// How many pops were made to get here.
    pub depth: usize,
    /// The pops that were possible at first, and the most points that were found with each.
    firsts: Vec<(Rect, u32)>,
    /// The most points, and the last step to get them.
    best: (u32, u32),
    /// How much work the positions after each pop were, for each of them.
    work: Vec<f32>,
    work_now: usize,
    complete: bool,
}

impl Beam {
    pub fn new(start: Node, width: usize) -> Self {
        let nowhere = Step {
            before: 0,
            rect: Rect::NOWHERE,
        };
        Self {
            width,
            nodes: vec![start],
            at: 0,
            candidates: Candidates::new(width),
            steps: vec![nowhere],
            start: 0,
            start_points: 0,
            depth: 0,
            firsts: Vec::new(),
            best: (0, 0),
            work: Vec::new(),
            work_now: 0,
            complete: true,
        }
    }

    /// Goes on until the next pop or until it's late. Returns how much work that was.
    pub fn run(&mut self, eggs: &Eggs, pops_left: usize, until: f64) -> usize {
        if self.depth >= pops_left {
            self.nodes.clear();
        }
        let before = self.work_now;
        while self.at < self.nodes.len() {
            if (self.at + 1) % BETWEEN_CLOCKS == 0 && now() >= until {
                return self.work_now - before;
            }
            self.work_now += self.look_at(eggs, self.at, pops_left - self.depth - 1);
            self.at += 1;
        }
        let work = self.work_now - before;
        self.work
            .push(self.work_now as f32 / self.nodes.len().max(1) as f32);
        self.work_now = 0;
        self.next_pop(eggs);
        work
    }

    /// How much work the positions after each pop were, for each of them.
    pub fn work(&self) -> &[f32] {
        &self.work
    }

    pub fn is_finished(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Whether nothing was left out, so that a wider one can't find anything else.
    pub fn is_complete(&self) -> bool {
        self.complete
    }

    pub fn width(&self) -> usize {
        self.width
    }

    /// This can only change between two pops.
    pub fn set_width(&mut self, width: usize) {
        if self.at == 0 && width != self.width {
            self.width = width;
            self.candidates.clear(width);
        }
    }

    /// Adds everything that can be popped in this position to the candidates. Returns how much work
    /// that was.
    fn look_at(&mut self, eggs: &Eggs, at: usize, pops_left: usize) -> usize {
        let (node, candidates) = (&self.nodes[at], &mut self.candidates);
        let most_pops = pops_left as f32;
        let value = |combo: u16, rect: Rect, eggs: u32, pops: f32| {
            let points = node.points + rect.squares() + eggs + points_for(combo);
            points as f32 + evaluation::points(pops.min(most_pops), combo.into())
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
                pops -= evaluation::pops(eggs.numbers[col][row]);
            });
            candidates.add(Candidate {
                value: value(combo, rect, count, pops),
                from: at as u32,
                rect,
                hash: hash ^ rect_key(rect),
            });
        };

        let mut work = WORK;
        eggs.pops(&node.left, node.last, |rect| {
            work += WORK_FOR_POP;
            add(candidates, node.combo + 1, rect);
        });
        // breaking a chain that could go on is never better by much
        if work == WORK && candidates.takes(value(0, Rect::EVERYWHERE, 10, node.pops)) {
            work += WORK_FOR_ALL;
            eggs.pops(&node.left, Rect::EVERYWHERE, |rect| {
                work += WORK_FOR_POP;
                add(candidates, 0, rect);
            });
        }
        work
    }

    /// The best candidates are the next positions.
    fn next_pop(&mut self, eggs: &Eggs) {
        let mut next = Vec::with_capacity(self.candidates.kept);
        for candidate in self.candidates.best() {
            let rect = candidate.rect;
            let mut node = self.nodes[candidate.from as usize];
            let mut count = 0;
            for_each_egg(&node.left, rect, |col, row| {
                count += 1;
                node.hash ^= egg_key(col, row);
                node.pops -= evaluation::pops(eggs.numbers[col][row]);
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
            self.steps.push(Step {
                before: node.step,
                rect,
            });
            node.step = self.steps.len() as u32 - 1;
            if self.depth == 0 {
                node.first = self.firsts.len() as u16;
                self.firsts.push((rect, 0));
            }
            let first = &mut self.firsts[node.first as usize].1;
            *first = node.points.max(*first);
            self.best = self.best.max((node.points, node.step));
            next.push(node);
        }
        self.complete &= !self.candidates.dropped;
        self.nodes = next;
        self.at = 0;
        self.depth += 1;
        self.candidates.clear(self.width);
    }

    /// The game goes on with this pop, which gave that many points. Keeps everything that began
    /// with it, and returns whether that's enough to go on with.
    pub fn follow(&mut self, pop: Rect, points: u32) -> bool {
        let Some(first) = self.firsts.iter().position(|(rect, _)| *rect == pop) else {
            return false;
        };
        let before = self.nodes.len();
        self.nodes.retain(|node| node.first == first as u16);
        if self.nodes.len() * 4 < before || self.nodes.is_empty() {
            return false;
        }

        // Every step comes after the one before it, so one pass finds out which belong to which of
        // the pops that come first now.
        const NONE: u16 = u16::MAX;
        let is_start = |step: &Step| step.before == self.start && step.rect == pop;
        let start = self
            .steps
            .iter()
            .skip(self.start as usize + 1)
            .position(is_start);
        let start = self.start + 1 + start.expect("it's one of the first steps") as u32;
        self.start_points += points;
        let mut firsts = Vec::new();
        let mut first_of = vec![NONE; self.steps.len()];
        for (index, step) in self.steps.iter().enumerate().skip(start as usize + 1) {
            first_of[index] = match step.before == start {
                true => {
                    firsts.push((step.rect, self.start_points));
                    firsts.len() as u16 - 1
                }
                false => first_of[step.before as usize],
            };
        }
        self.start = start;
        self.depth -= 1;
        self.best = (self.start_points, start);
        for node in &mut self.nodes {
            node.first = first_of[node.step as usize];
            if let Some((_, most)) = firsts.get_mut(node.first as usize) {
                *most = node.points.max(*most);
            }
            self.best = self.best.max((node.points, node.step));
        }
        self.firsts = firsts;
        self.work.remove(0);
        // the candidates were made from positions that may be gone
        self.at = 0;
        self.work_now = 0;
        self.candidates.clear(self.width);
        true
    }

    pub fn best_points(&self) -> u32 {
        self.best.0 - self.start_points
    }

    /// The pops that were possible at first, and the most points that were found with each.
    pub fn firsts(&self) -> impl Iterator<Item = (Rect, u32)> + '_ {
        let since_start = |(rect, points): &(Rect, u32)| (*rect, points - self.start_points);
        self.firsts.iter().map(since_start)
    }

    /// The pops of the best round.
    pub fn best_line(&self) -> Vec<Rect> {
        let mut line = Vec::new();
        let mut step = self.best.1;
        while step > self.start {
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
            width: 0,
            all: Vec::new(),
            places: Vec::new(),
            counts: Vec::new(),
            lowest: f32::NAN,
            cut: 0,
            kept: 0,
            dropped: false,
        };
        new.clear(width);
        new
    }

    fn clear(&mut self, width: usize) {
        self.width = width;
        self.all.clear();
        self.places.clear();
        self.places
            .resize((width * 16).next_power_of_two().max(1024), FREE);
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
    match combo {
        0..6 => [0, 1, 2, 5, 8, 11][combo as usize],
        _ => combo as u32 * 2,
    }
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
