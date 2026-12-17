//! The bot for browsers. `web/bots/squaregg-bot/worker.js` runs it.

use wasm_bindgen::prelude::*;

use crate::bot::Bot;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = performance, js_name = now)]
    fn performance_now() -> f64;
}

/// In milliseconds.
pub fn now() -> f64 {
    performance_now()
}

#[wasm_bindgen]
pub struct BotWorker(Bot);

#[wasm_bindgen]
impl BotWorker {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self(Bot::default())
    }

    pub fn info(&self) -> String {
        Bot::info()
    }

    /// Takes a message as JSON, and returns the answers.
    pub fn receive(&mut self, message: &str) -> Vec<String> {
        self.0.receive(message)
    }

    /// Returns the answers that are ready by then.
    pub fn think(&mut self, ms: f64) -> Vec<String> {
        self.0.think(ms)
    }

    pub fn wants_to_think(&self) -> bool {
        self.0.wants_to_think()
    }
}
