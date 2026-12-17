//! Bots that play Squaregg. They talk to the game as `docs/bot-protocol.md` says.

mod beam;
mod board;
pub mod bot;
pub mod clock;
pub mod evaluation;
mod greedy;
pub mod protocol;
pub mod search;
mod simd;
pub mod style;
#[cfg(target_arch = "wasm32")]
mod worker;
