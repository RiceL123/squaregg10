//! A clock in milliseconds. The standard library doesn't have one for browsers.

#[cfg(target_arch = "wasm32")]
pub use crate::worker::now;

#[cfg(not(target_arch = "wasm32"))]
pub fn now() -> f64 {
    use std::{sync::OnceLock, time::Instant};

    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.
}
