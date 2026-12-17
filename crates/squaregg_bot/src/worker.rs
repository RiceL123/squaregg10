//! The bots for browsers. `web/bots/squaregg-bot/worker.js` runs them.

use wasm_bindgen::prelude::*;

use crate::{bot::Bot, style::Style};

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
    /// Without a style it's the strongest.
    #[wasm_bindgen(constructor)]
    pub fn new(style: Option<String>) -> Result<BotWorker, JsError> {
        let style = match style {
            None => Style::default(),
            Some(name) => {
                Style::from_name(&name).ok_or_else(|| JsError::new("there is no such bot"))?
            }
        };
        Ok(Self(Bot::new(style)))
    }

    pub fn info(&self) -> String {
        self.0.info()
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
