//! In the browser a bot is a Web Worker. Which ones there are is in `bots/bots.json`, next to the
//! page.

use std::{cell::RefCell, collections::VecDeque, io, rc::Rc};

use bevy::{
    asset::{io::Reader, AssetLoader, LoadContext},
    prelude::*,
};
use serde::Deserialize;
use wasm_bindgen::prelude::*;
use web_sys::{MessageEvent, Worker, WorkerOptions, WorkerType};

use super::{Bot, Heard, Link, ToBot, NOT_LOADED};

pub fn link_plugin(app: &mut App) {
    app.init_asset::<BotList>()
        .init_asset_loader::<BotListLoader>();
}

#[derive(Asset, TypePath, Deserialize)]
pub struct BotList(Vec<ListedBot>);

#[derive(Deserialize)]
struct ListedBot {
    /// Where its script is, from the list.
    worker: String,
}

#[derive(Default, TypePath)]
struct BotListLoader;

impl AssetLoader for BotListLoader {
    type Asset = BotList;
    type Settings = ();
    type Error = io::Error;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &(),
        _load_context: &mut LoadContext<'_>,
    ) -> io::Result<BotList> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        Ok(serde_json::from_slice(&bytes)?)
    }

    fn extensions(&self) -> &[&str] {
        &["json"]
    }
}

/// Starts the first bot in the list once someone needs it.
pub fn open_link(
    mut bot: NonSendMut<Bot>,
    asset_server: Res<AssetServer>,
    lists: Res<Assets<BotList>>,
    mut list: Local<Option<Handle<BotList>>>,
) {
    if !bot.awake || bot.link.is_some() {
        return;
    }
    let handle = list.get_or_insert_with(|| asset_server.load("bots://bots.json"));
    if let Some(BotList(bots)) = lists.get(&*handle) {
        let worker = bots.first().map(|first| WorkerLink::open(&first.worker));
        match worker {
            Some(Ok(link)) => bot.link = Some(Box::new(link)),
            _ => bot.give_up(NOT_LOADED),
        }
    } else if asset_server.load_state(&*handle).is_failed() {
        // the next try asks for it again
        *list = None;
        bot.give_up(NOT_LOADED);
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
