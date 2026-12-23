//! Unpacks the game while it downloads. Brotli makes it a third smaller than gzip does, but the website's
//! host only offers gzip, and Chrome can't unpack Brotli for a page. `web/load.js` uses this.

use std::cell::RefCell;

use brotli_decompressor::{BrotliDecompressStream, BrotliResult, BrotliState, StandardAlloc};

const INPUT_SIZE: usize = 1 << 16;
const OUTPUT_SIZE: usize = 1 << 18;

/// What [Unpacker::step] and [unpack] return if the data is broken.
const BROKEN: i32 = -1;

struct Unpacker {
    state: BrotliState<StandardAlloc, StandardAlloc, StandardAlloc>,
    input: Vec<u8>,
    /// The part of the input that wasn't used yet.
    start: usize,
    left: usize,
    output: Vec<u8>,
    finished: bool,
}

impl Unpacker {
    fn new() -> Self {
        let alloc = StandardAlloc::default;
        Self {
            state: BrotliState::new(alloc(), alloc(), alloc()),
            input: vec![0; INPUT_SIZE],
            start: 0,
            left: 0,
            output: vec![0; OUTPUT_SIZE],
            finished: false,
        }
    }

    /// Fills the output and returns how much is in it. It's 0 once more input is needed.
    fn step(&mut self) -> i32 {
        if self.finished {
            return 0;
        }
        let (mut room, mut written, mut total) = (self.output.len(), 0, 0);
        let result = BrotliDecompressStream(
            &mut self.left,
            &mut self.start,
            &self.input,
            &mut room,
            &mut written,
            &mut self.output,
            &mut total,
            &mut self.state,
        );
        match result {
            BrotliResult::ResultFailure => return BROKEN,
            BrotliResult::ResultSuccess => self.finished = true,
            BrotliResult::NeedsMoreInput | BrotliResult::NeedsMoreOutput => {}
        }
        written as i32
    }
}

thread_local! {
    static UNPACKER: RefCell<Unpacker> = RefCell::new(Unpacker::new());
}

fn with<T>(what: impl FnOnce(&mut Unpacker) -> T) -> T {
    UNPACKER.with_borrow_mut(what)
}

/// Where to put what was downloaded, at most [input_size] at once.
#[no_mangle]
pub extern "C" fn input() -> *mut u8 {
    with(|unpacker| unpacker.input.as_mut_ptr())
}

#[no_mangle]
pub extern "C" fn input_size() -> usize {
    INPUT_SIZE
}

/// Where the unpacked data is after [unpack].
#[no_mangle]
pub extern "C" fn output() -> *const u8 {
    with(|unpacker| unpacker.output.as_ptr())
}

/// Call this with the length of the new input, and then with 0 until it returns 0. It returns how much
/// there is in the output, or -1 if the data is broken.
#[no_mangle]
pub extern "C" fn unpack(new_input: usize) -> i32 {
    with(|unpacker| {
        if new_input > 0 {
            (unpacker.start, unpacker.left) = (0, new_input.min(INPUT_SIZE));
        }
        unpacker.step()
    })
}

/// Whether that was all of it.
#[no_mangle]
pub extern "C" fn is_finished() -> bool {
    with(|unpacker| unpacker.finished)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "squaregg" a thousand times, packed by `brotli -q 11`.
    const PACKED: &[u8] = include_bytes!("squaregg.br");

    fn unpack_all(packed: &[u8], piece: usize) -> Result<(Vec<u8>, bool), ()> {
        let mut unpacker = Unpacker::new();
        let mut unpacked = Vec::new();
        for piece in packed.chunks(piece) {
            unpacker.input[..piece.len()].copy_from_slice(piece);
            (unpacker.start, unpacker.left) = (0, piece.len());
            loop {
                match unpacker.step() {
                    0 => break,
                    BROKEN => return Err(()),
                    length => unpacked.extend(&unpacker.output[..length as usize]),
                }
            }
        }
        Ok((unpacked, unpacker.finished))
    }

    #[test]
    fn it_unpacks_whatever_the_pieces_are() {
        let expected = "squaregg".repeat(1000).into_bytes();
        for piece in [1, 7, PACKED.len()] {
            assert_eq!(unpack_all(PACKED, piece), Ok((expected.clone(), true)));
        }
    }

    #[test]
    fn it_notices_when_something_is_missing_or_broken() {
        let (_, finished) = unpack_all(&PACKED[..PACKED.len() - 1], 7).unwrap();
        assert!(!finished);
        assert!(unpack_all(&[0xff; 64], 64).is_err());
    }
}
