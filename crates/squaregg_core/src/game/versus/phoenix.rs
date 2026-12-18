//! Versus through the Phoenix app in `site`, which runs the round and decides what pops. It's a
//! Phoenix channel, so the messages are arrays: `[join_ref, ref, topic, event, payload]`.

use std::{
    collections::{HashSet, VecDeque},
    ops::ControlFlow,
    sync::mpsc::{channel, Receiver},
    time::Duration,
};

use bevy::platform::time::Instant;
use ewebsock::{WsEvent, WsMessage, WsSender};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::game::{
    pointers::Pointer,
    session::Round,
    squaregg::Area,
    team_stats::{PlayerStats, TeamStats},
};

use super::{Message, Player, Transport, FIRST_SLOTS};

const TOPIC: &str = "versus";
const JOIN_REF: &str = "1";
/// The server hangs up after 5 minutes of silence, and things in between may do so earlier.
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(25);

pub struct Socket {
    sender: WsSender,
    /// With when they came in: a browser tab in the background only handles them once it's back.
    receiver: Receiver<(Instant, WsEvent)>,
    last_ref: u64,
    last_heartbeat: Instant,
    /// The answer to this one says who and what is in the room.
    join: Option<String>,
    /// The pops that haven't been answered yet.
    pops: HashSet<String>,
    own_number: Option<i32>,
    messages: VecDeque<(Instant, Message)>,
}

/// The website that the game is on, as the server also serves the game.
#[cfg(target_arch = "wasm32")]
fn server() -> (&'static str, String) {
    let location = web_sys::window().map(|window| window.location());
    let secure = location.as_ref().and_then(|l| l.protocol().ok()) == Some("https:".to_string());
    let host = location.and_then(|location| location.host().ok());
    (if secure { "wss" } else { "ws" }, host.unwrap_or_default())
}

/// `squaregg 192.168.1.20:4000` plays with the server at that address.
#[cfg(not(target_arch = "wasm32"))]
fn server() -> (&'static str, String) {
    let host = std::env::args().nth(1);
    ("ws", host.unwrap_or_else(|| "localhost:4000".to_string()))
}

pub fn connecting_message() -> String {
    format!("Connecting to {}...", server().1)
}

fn unreachable_message() -> String {
    format!(
        "There is no versus server at {}.\n\n\
        One of you has to host: get github.com/RiceL123/squaregg10,\n\
        run ./scripts/host.sh, and everyone opens the address it shows.",
        server().1
    )
}

#[derive(Deserialize)]
struct Joined {
    number: i32,
    players: Vec<Player>,
    round: Option<Value>,
}

#[derive(Deserialize)]
struct Players {
    players: Vec<Player>,
}

/// What comes along with a round, every pop, and the end.
#[derive(Deserialize, Default)]
struct Stats {
    stats: Vec<PlayerStats>,
}

#[derive(Deserialize)]
struct PointerFrom {
    id: String,
    #[serde(flatten)]
    pointer: Pointer,
}

#[derive(Deserialize)]
struct Reply {
    status: String,
    response: Value,
}

impl Socket {
    /// Or what to tell the player.
    pub fn connect() -> Result<Self, String> {
        let (scheme, host) = server();
        let url = format!("{scheme}://{host}/socket/websocket?vsn=2.0.0");
        let (events, receiver) = channel();
        let on_event = move |event| match events.send((Instant::now(), event)) {
            Ok(()) => ControlFlow::Continue(()),
            Err(_) => ControlFlow::Break(()),
        };
        let sender = ewebsock::ws_connect(url, ewebsock::Options::default(), Box::new(on_event))
            .map_err(|_| unreachable_message())?;
        Ok(Self {
            sender,
            receiver,
            last_ref: 0,
            last_heartbeat: Instant::now(),
            join: None,
            pops: HashSet::new(),
            own_number: None,
            messages: VecDeque::new(),
        })
    }

    fn send(&mut self, join_ref: Option<&str>, topic: &str, event: &str, payload: Value) -> String {
        self.last_ref += 1;
        let reference = self.last_ref.to_string();
        let message = json!([join_ref, reference, topic, event, payload]);
        self.sender.send(WsMessage::Text(message.to_string()));
        reference
    }

    fn push(&mut self, event: &str, payload: Value) -> String {
        self.send(Some(JOIN_REF), TOPIC, event, payload)
    }

    fn lost(&self) -> Message {
        Message::Lost(match self.own_number {
            Some(_) => format!("The connection to {} was lost.", server().1),
            None => unreachable_message(),
        })
    }

    fn handle(&mut self, received: Instant, event: WsEvent) {
        let text = match event {
            WsEvent::Opened => {
                self.join = Some(self.push("phx_join", json!({})));
                return;
            }
            WsEvent::Message(WsMessage::Text(text)) => text,
            WsEvent::Message(_) => return,
            WsEvent::Error(_) | WsEvent::Closed => {
                let lost = self.lost();
                self.messages.push_back((received, lost));
                return;
            }
        };
        let Ok((_, reference, topic, event, payload)) =
            serde_json::from_str::<(Value, Option<String>, String, String, Value)>(&text)
        else {
            return;
        };
        if topic != TOPIC {
            return;
        }

        let own = self.own_number.unwrap_or_default();
        let stats_in = |payload: &Value| {
            let stats = Stats::deserialize(payload).ok()?;
            Some(TeamStats::new(own, stats.stats))
        };
        let mut tell = |message| self.messages.push_back((received, message));
        match event.as_str() {
            "phx_reply" => {
                let Ok(Reply { status, response }) = serde_json::from_value(payload) else {
                    return;
                };
                if reference == self.join {
                    match serde_json::from_value::<Joined>(response) {
                        Ok(joined) => {
                            self.own_number = Some(joined.number);
                            tell(Message::Joined(None));
                            tell(Message::Players {
                                own: joined.number,
                                all: joined.players,
                                slots: FIRST_SLOTS,
                            });
                            let round = joined.round.unwrap_or_default();
                            if let Ok(now) = Round::deserialize(&round) {
                                let stats = Stats::deserialize(&round).unwrap_or_default().stats;
                                tell(Message::Round(now));
                                tell(Message::Stats(TeamStats::new(joined.number, stats)));
                            }
                        }
                        Err(_) => {
                            let lost = self.lost();
                            self.messages.push_back((received, lost));
                        }
                    }
                } else if reference.is_some_and(|r| self.pops.remove(&r)) && status == "error" {
                    tell(Message::Refused);
                }
            }
            "players" => {
                let players = serde_json::from_value::<Players>(payload);
                if let (Some(own), Ok(Players { players: all })) = (self.own_number, players) {
                    tell(Message::Players {
                        own,
                        all,
                        slots: FIRST_SLOTS,
                    });
                }
            }
            "cursor" => {
                if let Ok(PointerFrom { id: from, pointer }) = serde_json::from_value(payload) {
                    tell(Message::Pointer { from, pointer });
                }
            }
            "round" => {
                let stats = stats_in(&payload);
                if let Ok(round) = serde_json::from_value(payload) {
                    tell(Message::Round(round));
                    stats.map(Message::Stats).map(&mut tell);
                }
            }
            "popped" => {
                let stats = stats_in(&payload);
                if let Ok(popped) = serde_json::from_value(payload) {
                    tell(Message::Popped(popped));
                    stats.map(Message::Stats).map(&mut tell);
                }
            }
            "shuffled" => {
                if let Ok(shuffled) = serde_json::from_value(payload) {
                    tell(Message::Shuffled(shuffled));
                }
            }
            "finished" => {
                tell(Message::Finished(stats_in(&payload).unwrap_or_default()));
            }
            "phx_error" | "phx_close" => {
                let lost = self.lost();
                self.messages.push_back((received, lost));
            }
            _ => {}
        }
    }
}

impl Transport for Socket {
    fn frame(&mut self) {
        if self.own_number.is_some() && self.last_heartbeat.elapsed() > HEARTBEAT_INTERVAL {
            self.last_heartbeat = Instant::now();
            self.send(None, "phoenix", "heartbeat", json!({}));
        }
    }

    fn next_message(&mut self) -> Option<(Instant, Message)> {
        while self.messages.is_empty() {
            let (received, event) = self.receiver.try_recv().ok()?;
            self.handle(received, event);
        }
        self.messages.pop_front()
    }

    fn start(&mut self, map: Option<u32>) {
        self.push(
            "start",
            match map {
                Some(map) => json!({ "map": map }),
                None => json!({}),
            },
        );
    }

    fn pop(&mut self, area: &Area) {
        let reference = self.push("pop", json!(area));
        self.pops.insert(reference);
    }

    fn shuffle(&mut self) {
        self.push("shuffle", json!({}));
    }

    fn point(&mut self, pointer: Pointer) {
        self.push("cursor", json!(pointer));
    }
}
