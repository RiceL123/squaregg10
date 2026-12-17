//! In the browser a bot is a Web Worker.

use std::{cell::RefCell, collections::VecDeque, rc::Rc};

use bevy::prelude::*;
use wasm_bindgen::prelude::*;
use web_sys::{MessageEvent, Worker, WorkerOptions, WorkerType};

use super::{Bot, Heard, Link, ToBot, NOT_LOADED};

/// Starts the bot that someone needs.
pub fn open_link(mut bot: NonSendMut<Bot>) {
    let Some(who) = bot.who.filter(|_| bot.link.is_none()) else {
        return;
    };
    match WorkerLink::open(&who.worker) {
        Ok(link) => bot.link = Some(Box::new(link)),
        Err(_) => bot.give_up(NOT_LOADED),
    }
}

struct WorkerLink {
    worker: Worker,
    heard: Rc<RefCell<VecDeque<Heard>>>,
    _on_message: Closure<dyn FnMut(MessageEvent)>,
    _on_error: Closure<dyn FnMut()>,
}

/// More than this at once isn't an answer to anything.
const MOST_MESSAGES: usize = 100;

impl WorkerLink {
    fn open(script: &str) -> Result<Self, JsValue> {
        let options = WorkerOptions::new();
        options.set_type(WorkerType::Module);
        let worker = Worker::new_with_options(&format!("bots/{script}"), &options)?;

        let heard = Rc::new(RefCell::new(VecDeque::new()));
        let hear = {
            let heard = heard.clone();
            move |what| {
                let mut heard = heard.borrow_mut();
                if heard.len() < MOST_MESSAGES {
                    heard.push_back(what);
                }
            }
        };
        let on_error = {
            let hear = hear.clone();
            Closure::<dyn FnMut()>::new(move || hear(Heard::Gone))
        };
        let on_message = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
            let text = js_sys::JSON::stringify(&event.data());
            if let Some(text) = text.ok().and_then(|text| text.as_string()) {
                hear(Heard::Message(text));
            }
        });
        worker.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
        worker.set_onerror(Some(on_error.as_ref().unchecked_ref()));
        Ok(Self {
            worker,
            heard,
            _on_message: on_message,
            _on_error: on_error,
        })
    }
}

impl Link for WorkerLink {
    fn say(&mut self, message: &ToBot) {
        let text = serde_json::to_string(message).unwrap_or_default();
        if let Ok(message) = js_sys::JSON::parse(&text) {
            // fails only for what can't be copied, and this always can
            let _ = self.worker.post_message(&message);
        }
    }

    fn hear(&mut self) -> Option<Heard> {
        self.heard.borrow_mut().pop_front()
    }
}

impl Drop for WorkerLink {
    fn drop(&mut self) {
        self.worker.terminate();
    }
}
