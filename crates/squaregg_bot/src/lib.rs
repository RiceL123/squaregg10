//! A bot that plays Squaregg. It talks to the game as `docs/bot-protocol.md` says.

mod beam;
mod board;
pub mod bot;
pub mod clock;
mod evaluation;
pub mod protocol;
pub mod search;
mod simd;
#[cfg(target_arch = "wasm32")]
mod worker;
