//! What a position is worth, apart from the points so far. This decides what the search looks into.

/// How many pops the eggs that are left are good for, by their number. The small ones are worth
/// more, as they fit in anywhere.
const POPS: [f32; 10] = [0., 0.37, 0.37, 0.39, 0.33, 0.26, 0.28, 0.27, 0.20, 0.30];
/// What such a pop brings by itself.
const PER_POP: f32 = 23.6;
/// Those that come later are in a longer chain.
const PER_POP_SQUARED: f32 = 1.07;
/// And they go on with the chain there is.
const PER_POP_AND_COMBO: f32 = 0.76;

pub fn pops(number: u8) -> f32 {
    POPS[number as usize]
}

/// The points to expect from this many more pops.
#[inline(always)]
pub fn points(pops: f32, combo: u32) -> f32 {
    let pops = pops.max(0.);
    pops * (PER_POP + PER_POP_SQUARED * pops + PER_POP_AND_COMBO * combo as f32)
}
