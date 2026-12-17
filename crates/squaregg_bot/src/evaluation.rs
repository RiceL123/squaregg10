//! What a position is worth, apart from the points so far. This decides what the search looks into.

/// What a search is after.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Goal {
    /// As many points as possible until the end of the round.
    #[default]
    Points,
    /// The longest combo from here, no matter what comes after it.
    Combo,
}

/// What some pops are worth. The second part only counts if the first one is the same.
pub type Worth = (usize, u32);

impl Goal {
    pub fn worth(self, pops: usize, points: u32) -> Worth {
        match self {
            Goal::Points => (0, points),
            Goal::Combo => (pops, points),
        }
    }
}

/// Only eggs that can still be popped bring something, so this counts how many pops they are good
/// for. Those that come later are in a longer chain, and all of them go on with the chain there is.
#[derive(Clone)]
pub struct Weights {
    /// How many pops an egg is good for, by its number. Small ones fit in with more others.
    pops: [f32; 10],
    per_pop: f32,
    per_pop_squared: f32,
    per_pop_and_combo: f32,
}

impl Default for Weights {
    fn default() -> Self {
        Self {
            pops: [0., 0.44, 0.38, 0.40, 0.34, 0.25, 0.26, 0.25, 0.19, 0.23],
            per_pop: 28.,
            per_pop_squared: 1.6,
            per_pop_and_combo: 0.75,
        }
    }
}

impl Weights {
    /// A bit different every time, so that the search finds other rounds.
    pub fn varied(random: &mut Random) -> Self {
        let mut weights = Self::default();
        let Self {
            pops,
            per_pop,
            per_pop_squared,
            per_pop_and_combo,
        } = &mut weights;
        let others = [per_pop, per_pop_squared, per_pop_and_combo];
        for weight in pops.iter_mut().chain(others) {
            *weight *= 1. + VARIETY * random.deviation();
        }
        weights
    }

    #[inline(always)]
    pub fn pops(&self, number: u8) -> f32 {
        self.pops[number as usize]
    }

    /// The points to expect from this many more pops.
    #[inline(always)]
    pub fn points(&self, pops: f32, combo: u32) -> f32 {
        let pops = pops.max(0.);
        let each = self.per_pop + self.per_pop_squared * pops;
        pops * (each + self.per_pop_and_combo * combo as f32)
    }
}

/// How much the weights usually differ from the normal ones.
const VARIETY: f32 = 0.2;

/// Always the same random numbers (splitmix32), so that a search can be repeated.
#[derive(Default)]
pub struct Random(u32);

impl Random {
    /// From 0 to 1.
    pub fn part(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9);
        let mut z = self.0;
        z = (z ^ (z >> 16)).wrapping_mul(0x21F0_AAAD);
        z = (z ^ (z >> 15)).wrapping_mul(0x735A_2D97);
        (z ^ (z >> 15)) as f32 / u32::MAX as f32
    }

    /// 1 on average, in both directions, and seldom more than 2.
    fn deviation(&mut self) -> f32 {
        let sum: f32 = (0..3).map(|_| self.part()).sum();
        2. * sum - 3.
    }
}
