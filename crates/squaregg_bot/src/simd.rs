//! 16 small numbers that are added and compared at once. Every browser that can run the game has
//! this, and so does every desktop processor.

#[derive(Clone, Copy)]
pub struct Bytes(imp::Bytes);

impl Bytes {
    pub fn from_fn(number: impl FnMut(usize) -> u8) -> Self {
        Self(imp::load(std::array::from_fn(number)))
    }

    #[inline(always)]
    pub fn splat(number: u8) -> Self {
        Self(imp::splat(number))
    }

    /// These and the next ones wrap around.
    #[inline(always)]
    pub fn add(self, other: Self) -> Self {
        Self(imp::add(self.0, other.0))
    }

    #[inline(always)]
    pub fn sub(self, other: Self) -> Self {
        Self(imp::sub(self.0, other.0))
    }

    /// Moves every number down by this many places. 0 comes in at the top.
    #[inline(always)]
    pub fn down<const PLACES: i32>(self) -> Self {
        Self(imp::down::<PLACES>(self.0))
    }

    /// A bit for every one that is this number.
    #[inline(always)]
    pub fn equal(self, number: u8) -> u16 {
        imp::equal(self.0, number)
    }

    /// A bit for every one that isn't more than this number.
    #[inline(always)]
    pub fn at_most(self, number: u8) -> u16 {
        imp::at_most(self.0, number)
    }
}

#[cfg(target_arch = "x86_64")]
mod imp {
    use std::arch::x86_64::*;

    pub type Bytes = __m128i;

    // SAFETY, for all of these: every x86_64 processor has SSE2
    pub fn load(numbers: [u8; 16]) -> Bytes {
        unsafe { _mm_loadu_si128(numbers.as_ptr().cast()) }
    }
    #[inline(always)]
    pub fn splat(number: u8) -> Bytes {
        unsafe { _mm_set1_epi8(number as i8) }
    }
    #[inline(always)]
    pub fn add(a: Bytes, b: Bytes) -> Bytes {
        unsafe { _mm_add_epi8(a, b) }
    }
    #[inline(always)]
    pub fn sub(a: Bytes, b: Bytes) -> Bytes {
        unsafe { _mm_sub_epi8(a, b) }
    }
    #[inline(always)]
    pub fn down<const PLACES: i32>(a: Bytes) -> Bytes {
        unsafe { _mm_srli_si128::<PLACES>(a) }
    }
    #[inline(always)]
    pub fn equal(a: Bytes, number: u8) -> u16 {
        unsafe { _mm_movemask_epi8(_mm_cmpeq_epi8(a, splat(number))) as u16 }
    }
    #[inline(always)]
    pub fn at_most(a: Bytes, number: u8) -> u16 {
        unsafe { _mm_movemask_epi8(_mm_cmpeq_epi8(_mm_min_epu8(a, splat(number)), a)) as u16 }
    }
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
mod imp {
    use std::arch::wasm32::*;

    pub type Bytes = v128;

    pub fn load(numbers: [u8; 16]) -> Bytes {
        // SAFETY: it reads the 16 bytes that are there
        unsafe { v128_load(numbers.as_ptr().cast()) }
    }
    #[inline(always)]
    pub fn splat(number: u8) -> Bytes {
        u8x16_splat(number)
    }
    #[inline(always)]
    pub fn add(a: Bytes, b: Bytes) -> Bytes {
        u8x16_add(a, b)
    }
    #[inline(always)]
    pub fn sub(a: Bytes, b: Bytes) -> Bytes {
        u8x16_sub(a, b)
    }
    #[inline(always)]
    pub fn down<const PLACES: i32>(a: Bytes) -> Bytes {
        let zero = u8x16_splat(0);
        macro_rules! shuffle {
            ($($places:literal)*) => {
                match PLACES {
                    $($places => i8x16_shuffle::<
                        { $places }, { $places + 1 }, { $places + 2 }, { $places + 3 },
                        { $places + 4 }, { $places + 5 }, { $places + 6 }, { $places + 7 },
                        { $places + 8 }, { $places + 9 }, { $places + 10 }, { $places + 11 },
                        { $places + 12 }, { $places + 13 }, { $places + 14 }, { $places + 15 },
                    >(a, zero),)*
                    _ => unreachable!(),
                }
            };
        }
        shuffle!(1 2 3 4 5 6 7 8 9 10 11)
    }
    #[inline(always)]
    pub fn equal(a: Bytes, number: u8) -> u16 {
        u8x16_bitmask(u8x16_eq(a, splat(number)))
    }
    #[inline(always)]
    pub fn at_most(a: Bytes, number: u8) -> u16 {
        u8x16_bitmask(u8x16_le(a, splat(number)))
    }
}

#[cfg(not(any(
    target_arch = "x86_64",
    all(target_arch = "wasm32", target_feature = "simd128")
)))]
mod imp {
    pub type Bytes = [u8; 16];

    pub fn load(numbers: [u8; 16]) -> Bytes {
        numbers
    }
    pub fn splat(number: u8) -> Bytes {
        [number; 16]
    }
    pub fn add(a: Bytes, b: Bytes) -> Bytes {
        std::array::from_fn(|i| a[i].wrapping_add(b[i]))
    }
    pub fn sub(a: Bytes, b: Bytes) -> Bytes {
        std::array::from_fn(|i| a[i].wrapping_sub(b[i]))
    }
    pub fn down<const PLACES: i32>(a: Bytes) -> Bytes {
        std::array::from_fn(|i| a.get(i + PLACES as usize).copied().unwrap_or(0))
    }
    pub fn equal(a: Bytes, number: u8) -> u16 {
        bits(a, |n| n == number)
    }
    pub fn at_most(a: Bytes, number: u8) -> u16 {
        bits(a, |n| n <= number)
    }
    fn bits(a: Bytes, is: impl Fn(u8) -> bool) -> u16 {
        let bits = a.iter().enumerate().map(|(i, n)| (is(*n) as u16) << i);
        bits.sum()
    }
}
