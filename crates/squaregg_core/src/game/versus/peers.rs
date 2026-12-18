//! Versus without a server. `web/p2p.js` connects the browsers of the players to each other, and
//! hands the messages between them to the room.
//!
//! That happens as they come in and not once per frame, as a tab in the background has no frames.

use std::{cell::RefCell, rc::Rc};

use bevy::platform::time::Instant;
use wasm_bindgen::prelude::*;

use crate::game::{pointers::Pointer, squaregg::Area};

use super::{
    room::{Room, VERSION},
    Message, RoomChoice, RoomName, Transport,
};

#[wasm_bindgen(raw_module = "../p2p.js")]
extern "C" {
    type Link;

    #[wasm_bindgen(js_name = join)]
    fn join_room(version: u32, room: Option<u32>, on_event: &Closure<OnEvent>) -> Link;

    #[wasm_bindgen(method)]
    fn send(this: &Link, text: &str, to: Vec<String>);

    #[wasm_bindgen(method)]
    fn leave(this: &Link);
}

/// With what happened, whom it's from, and what they say.
type OnEvent = dyn FnMut(String, String, String);

pub struct Peers {
    room: Rc<RefCell<Room>>,
    /// Nothing in a room for one player and a bot.
    link: Option<(Rc<Link>, Closure<OnEvent>)>,
}

impl Peers {
    fn new_room() -> Rc<RefCell<Room>> {
        let time = js_sys::Date::now() as u64;
        Rc::new(RefCell::new(Room::new(time, Instant::now())))
    }

    pub fn alone() -> Self {
        let room = Self::new_room();
        room.borrow_mut().open(None, Instant::now());
        Self { room, link: None }
    }

    pub fn join(choice: RoomChoice) -> Self {
        let number = match choice {
            RoomChoice::Network => None,
            RoomChoice::Number(number) => Some(number),
        };
        let room = Self::new_room();
        let link = Rc::new(RefCell::new(None::<Rc<Link>>));

        let on_event = {
            let (room, link) = (room.clone(), link.clone());
            Closure::<OnEvent>::new(move |event: String, from: String, text: String| {
                handle(&mut room.borrow_mut(), &event, &from, &text);
                if let Some(link) = &*link.borrow() {
                    deliver(&room, link);
                }
            })
        };
        // it only calls back later, so there is a link by then
        let joined = Rc::new(join_room(VERSION, number, &on_event));
        *link.borrow_mut() = Some(joined.clone());

        Self {
            room,
            link: Some((joined, on_event)),
        }
    }

    fn change(&self, change: impl FnOnce(&mut Room)) {
        change(&mut self.room.borrow_mut());
        if let Some((link, _)) = &self.link {
            deliver(&self.room, link);
        }
    }
}

fn deliver(room: &RefCell<Room>, link: &Link) {
    let letters = room.borrow_mut().take_letters();
    for letter in letters {
        link.send(&letter.text, letter.to);
    }
}

fn handle(room: &mut Room, event: &str, from: &str, text: &str) {
    let now = Instant::now();
    match event {
        "room" => {
            if let Ok(number) = text.parse() {
                let is_networks = from == "network";
                let name = RoomName {
                    number,
                    is_networks,
                };
                room.open(Some(name), now);
            }
        }
        "connected" => {
            room.tell(Message::Trouble(None), now);
            room.connected(from, now);
        }
        "disconnected" => room.disconnected(from, now),
        "message" => room.receive(from, text, now),
        "trouble" if room.is_alone() => {
            room.tell(Message::Trouble(Some(explain(text).to_string())), now);
        }
        "failed" => room.tell(Message::Lost(explain(text).to_string()), now),
        _ => {}
    }
}

fn explain(problem: &str) -> &'static str {
    match problem {
        "insecure" => {
            "The browser only connects players on secure websites,\n\
            and the address of this one doesn't start with https."
        }
        "no-webrtc" => {
            "This browser can't connect players to each other: WebRTC is missing or turned off.\n\
            Try another browser, or without the extension that blocks it."
        }
        "no-relays" => {
            "The public relays that introduce players to each other can't be reached.\n\
            Check your internet connection. Some networks and extensions block them."
        }
        "blocked" => {
            "Someone else is here, but your networks don't let you connect to each other.\n\
            It works best on the same Wi-Fi, as long as that isn't one for guests."
        }
        _ => "Versus couldn't be loaded. Check your internet connection.",
    }
}

impl Drop for Peers {
    fn drop(&mut self) {
        if let Some((link, _)) = &self.link {
            link.leave();
        }
    }
}

impl Transport for Peers {
    fn frame(&mut self) {
        self.change(|room| room.frame(Instant::now()));
    }

    fn next_message(&mut self) -> Option<(Instant, Message)> {
        self.room.borrow_mut().next_message()
    }

    fn start(&mut self, map: Option<u32>) {
        self.change(|room| room.start(map, Instant::now()));
    }

    fn pop(&mut self, area: &Area) {
        self.change(|room| room.pop(area, Instant::now()));
    }

    fn shuffle(&mut self) {
        self.change(|room| room.shuffle(Instant::now()));
    }

    fn point(&mut self, pointer: Pointer) {
        self.change(|room| room.point(pointer));
    }

    fn set_bot(&mut self, slot: i32, kind: Option<&str>) {
        self.change(|room| room.set_bot(slot, kind, Instant::now()));
    }

    fn add_slot(&mut self) {
        self.change(|room| room.add_slot(Instant::now()));
    }

    fn pop_as_bot(&mut self, bot: u32, area: &Area) {
        self.change(|room| room.pop_as_bot(bot, area, Instant::now()));
    }

    fn point_as_bot(&mut self, bot: u32, pointer: Pointer) {
        self.change(|room| room.point_as_bot(bot, pointer, Instant::now()));
    }
}
