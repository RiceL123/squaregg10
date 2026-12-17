//! Clearing one board together. The Phoenix app in `site` runs the round and decides what pops,
//! and everyone's game shows it. It's a Phoenix channel, so the messages are arrays:
//! `[join_ref, ref, topic, event, payload]`.

use std::{
    collections::HashSet,
    ops::ControlFlow,
    sync::mpsc::{channel, Receiver},
    time::Duration,
};

use bevy::{input_focus::AutoFocus, platform::time::Instant, prelude::*, ui_widgets::Activate};
use ewebsock::{WsEvent, WsMessage, WsSender};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::{
    background::PANEL_COLOR,
    button::{spawn_button, BUTTON_SIZE},
    despawn_screen,
    menu::{MenuButtonAction, MenuState},
    sfx::Sfx,
    SystemState,
};

use super::{
    playing::TilesPoppedEvent,
    pointers::{OtherPointers, OwnPointer, Pointer},
    session::{Mode, Round, Session},
    squaregg::Area,
    GameState,
};

pub fn coop_plugin(app: &mut App) {
    app.init_non_send::<Connection>()
        .init_resource::<CoopPlayers>()
        .init_resource::<Status>()
        .add_systems(
            OnEnter(MenuState::Coop),
            (
                connect.run_if(|status: Res<Status>| *status == Status::Offline),
                lobby_setup,
            ),
        )
        .add_systems(OnExit(MenuState::Coop), despawn_screen::<OnLobby>)
        .add_systems(OnEnter(MenuState::Loading), disconnect)
        .add_systems(
            Update,
            (
                (
                    receive,
                    heartbeat.run_if(|status: Res<Status>| *status == Status::Joined),
                )
                    .chain(),
                show_lobby.run_if(in_state(MenuState::Coop)),
                (send_pointer, show_team)
                    .run_if(in_state(GameState::Playing))
                    .run_if(is_coop),
            ),
        )
        .add_systems(OnEnter(GameState::Playing), team_setup.run_if(is_coop))
        .add_systems(OnExit(GameState::Playing), despawn_screen::<TeamText>)
        .add_observer(lobby_action);
}

fn is_coop(session: Res<Session>) -> bool {
    session.mode == Mode::Coop
}

#[derive(Resource, Default, PartialEq)]
pub enum Status {
    #[default]
    Offline,
    Connecting,
    Joined,
    /// With what went wrong, for the player.
    Failed(String),
}

#[derive(Deserialize, Clone)]
struct Player {
    id: String,
    number: i32,
}

#[derive(Resource, Default)]
pub struct CoopPlayers {
    pub own_number: i32,
    players: Vec<Player>,
}

impl CoopPlayers {
    fn number_of(&self, id: &str) -> Option<i32> {
        let player = self.players.iter().find(|player| player.id == id)?;
        Some(player.number)
    }

    fn teammates(&self) -> String {
        let mut numbers: Vec<_> = self.players.iter().map(|player| player.number).collect();
        numbers.retain(|number| *number != self.own_number);
        numbers.sort();
        let names: Vec<_> = numbers.iter().map(|number| format!("P{number}")).collect();
        match names.is_empty() {
            true => "nobody else yet".to_string(),
            false => names.join(", "),
        }
    }
}

struct Socket {
    sender: WsSender,
    /// With when they came in: a browser tab in the background only handles them once it's back.
    receiver: Receiver<(Instant, WsEvent)>,
    last_ref: u64,
    /// The answer to this one says who and what is in the room.
    join: Option<String>,
    /// The pops that haven't been answered yet.
    pops: HashSet<String>,
}

/// Not a resource, as a browser's websocket has to stay on one thread.
#[derive(Default)]
pub struct Connection(Option<Socket>);

const TOPIC: &str = "coop";
const JOIN_REF: &str = "1";
/// The server hangs up after 5 minutes of silence, and things in between may do so earlier.
const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(25);
const POINTER_INTERVAL: Duration = Duration::from_millis(50);
/// Pops that are older than this come in all at once, so they are only taken off the board.
const LATE: Duration = Duration::from_secs(1);

impl Socket {
    fn send(&mut self, join_ref: Option<&str>, topic: &str, event: &str, payload: Value) -> String {
        self.last_ref += 1;
        let reference = self.last_ref.to_string();
        let message = json!([join_ref, reference, topic, event, payload]);
        self.sender.send(WsMessage::Text(message.to_string()));
        reference
    }
}

impl Connection {
    fn push(&mut self, event: &str, payload: Value) -> Option<String> {
        let socket = self.0.as_mut()?;
        Some(socket.send(Some(JOIN_REF), TOPIC, event, payload))
    }

    /// Starts a round for everyone, unless there already is one. Without a map it's a random one.
    pub fn start(&mut self, map: Option<u32>) {
        let payload = match map {
            Some(map) => json!({ "map": map }),
            None => json!({}),
        };
        self.push("start", payload);
    }

    pub fn pop(&mut self, area: &Area) {
        if let Some(reference) = self.push("pop", json!(area)) {
            if let Some(socket) = &mut self.0 {
                socket.pops.insert(reference);
            }
        }
    }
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

fn connect(mut connection: NonSendMut<Connection>, mut status: ResMut<Status>) {
    let (scheme, host) = server();
    let url = format!("{scheme}://{host}/socket/websocket?vsn=2.0.0");
    let (events, receiver) = channel();
    let on_event = move |event| match events.send((Instant::now(), event)) {
        Ok(()) => ControlFlow::Continue(()),
        Err(_) => ControlFlow::Break(()),
    };
    match ewebsock::ws_connect(url, ewebsock::Options::default(), Box::new(on_event)) {
        Ok(sender) => {
            connection.0 = Some(Socket {
                sender,
                receiver,
                last_ref: 0,
                join: None,
                pops: HashSet::new(),
            });
            *status = Status::Connecting;
        }
        Err(_) => *status = Status::Failed(unreachable_message()),
    }
}

fn disconnect(
    mut connection: NonSendMut<Connection>,
    mut status: ResMut<Status>,
    mut players: ResMut<CoopPlayers>,
) {
    connection.0 = None;
    *status = Status::Offline;
    *players = CoopPlayers::default();
}

fn unreachable_message() -> String {
    format!(
        "There is no co-op server at {}.\n\n\
        One of you has to host: get github.com/RiceL123/squaregg10,\n\
        run ./scripts/host.sh, and everyone opens the address it shows.",
        server().1
    )
}

fn heartbeat(
    mut connection: NonSendMut<Connection>,
    time: Res<Time<Real>>,
    mut last: Local<Duration>,
) {
    if let Some(socket) = &mut connection.0 {
        if time.elapsed() - *last > HEARTBEAT_INTERVAL {
            *last = time.elapsed();
            socket.send(None, "phoenix", "heartbeat", json!({}));
        }
    }
}

#[derive(Deserialize)]
struct Joined {
    number: i32,
    players: Vec<Player>,
    round: Option<Round>,
}

#[derive(Deserialize)]
struct Players {
    players: Vec<Player>,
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

fn receive(
    mut commands: Commands,
    mut connection: NonSendMut<Connection>,
    mut status: ResMut<Status>,
    mut players: ResMut<CoopPlayers>,
    mut pointers: ResMut<OtherPointers>,
    mut session: ResMut<Session>,
    system_state: Res<State<SystemState>>,
    game_state: Res<State<GameState>>,
    mut next_system_state: ResMut<NextState<SystemState>>,
    mut next_menu_state: ResMut<NextState<MenuState>>,
    mut next_game_state: ResMut<NextState<GameState>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Connection(Some(socket)) = &mut *connection else {
        return;
    };

    let in_game = *system_state.get() == SystemState::Game;
    // What happens in a round has to wait until its board is there.
    if in_game && matches!(game_state.get(), GameState::Disabled | GameState::Starting) {
        return;
    }

    let mut round = None;
    let mut finished = false;
    let mut lost = false;
    // These only take effect in the next frame, so what comes after them has to wait too.
    while round.is_none() && !finished && !lost {
        let Ok((received, event)) = socket.receiver.try_recv() else {
            break;
        };
        let text = match event {
            WsEvent::Opened => {
                let join = socket.send(Some(JOIN_REF), TOPIC, "phx_join", json!({}));
                socket.join = Some(join);
                continue;
            }
            WsEvent::Message(WsMessage::Text(text)) => text,
            WsEvent::Message(_) => continue,
            WsEvent::Error(_) | WsEvent::Closed => {
                lost = true;
                continue;
            }
        };
        let Ok((_, reference, topic, event, payload)) =
            serde_json::from_str::<(Value, Option<String>, String, String, Value)>(&text)
        else {
            continue;
        };
        if topic != TOPIC {
            continue;
        }

        match event.as_str() {
            "phx_reply" => {
                let Ok(Reply {
                    status: result,
                    response,
                }) = serde_json::from_value(payload)
                else {
                    continue;
                };
                if reference == socket.join {
                    match serde_json::from_value::<Joined>(response) {
                        Ok(joined) => {
                            *status = Status::Joined;
                            players.own_number = joined.number;
                            players.players = joined.players;
                            round = joined.round.map(|round| (received, round));
                        }
                        Err(_) => lost = true,
                    }
                } else if reference.is_some_and(|r| socket.pops.remove(&r)) && result == "error" {
                    sfx.write(Sfx::Miss);
                }
            }
            "players" => {
                if let Ok(Players { players: now }) = serde_json::from_value(payload) {
                    players.players = now;
                    // in a replay these are the players of back then
                    if session.mode != Mode::Replay {
                        let here = |number| players.players.iter().any(|p| p.number == number);
                        pointers.0.retain(|number, _| here(*number));
                    }
                }
            }
            "cursor" => {
                if let Ok(PointerFrom { id, pointer }) = serde_json::from_value(payload) {
                    if let Some(number) = players.number_of(&id) {
                        pointers.0.insert(number, pointer);
                    }
                }
            }
            "round" => round = serde_json::from_value(payload).ok().map(|r| (received, r)),
            "popped" => {
                if let Ok(popped) = serde_json::from_value::<TilesPoppedEvent>(payload) {
                    let late = received.elapsed() > LATE;
                    commands.trigger(TilesPoppedEvent { late, ..popped });
                }
            }
            // unless the player just left
            "finished" if in_game => {
                finished = true;
                next_game_state.set(GameState::Finished);
                sfx.write(Sfx::TimeUp);
            }
            "phx_error" | "phx_close" => lost = true,
            _ => {}
        }
    }

    if let Some((received, round)) = round {
        *session = Session {
            mode: Mode::Coop,
            round: round.after(received.elapsed()),
        };
        next_menu_state.set(MenuState::Disabled);
        if in_game {
            next_game_state.set(GameState::Starting);
        } else {
            next_system_state.set(SystemState::Game);
        }
    }

    if lost {
        connection.0 = None;
        // the results and replays go on without it
        if in_game && (*game_state.get() == GameState::Finished || session.mode != Mode::Coop) {
            *status = Status::Offline;
            return;
        }
        *status = Status::Failed(match *status {
            Status::Joined => format!("The connection to {} was lost.", server().1),
            _ => unreachable_message(),
        });
        // the menu shows the lobby when it finds that the connection failed
        if in_game {
            next_system_state.set(SystemState::Menu);
        }
    }
}

fn send_pointer(
    mut connection: NonSendMut<Connection>,
    own: Res<OwnPointer>,
    players: Res<CoopPlayers>,
    game_state: Res<State<GameState>>,
    time: Res<Time<Real>>,
    mut last: Local<(Duration, Pointer)>,
) {
    // a new round and new players start without it
    if game_state.is_changed() || players.is_changed() {
        last.1 = Pointer::default();
    }
    if own.0 != last.1 && time.elapsed() - last.0 > POINTER_INTERVAL {
        *last = (time.elapsed(), own.0);
        connection.push("cursor", json!(own.0));
    }
}

#[derive(Component)]
struct OnLobby;

#[derive(Component)]
struct LobbyText;

/// Starts the round, or connects again when that failed.
#[derive(Component)]
struct LobbyButton;

fn lobby_setup(mut commands: Commands) {
    commands
        .spawn((
            OnLobby,
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(20.),
                padding: UiRect::horizontal(Val::Px(10.)),
                height: Val::Percent(100.),
                width: Val::Percent(100.),
                ..default()
            },
        ))
        .with_children(|parent| {
            parent.spawn((
                LobbyText,
                // show_lobby fills in the text
                Text::default(),
                TextLayout::justify(Justify::Center),
                BackgroundColor(PANEL_COLOR),
                Node {
                    padding: UiRect::all(Val::Px(20.)),
                    ..default()
                },
            ));
            spawn_button(parent, (LobbyButton, AutoFocus), BUTTON_SIZE, "");
            spawn_button(
                parent,
                MenuButtonAction::MainMenu,
                BUTTON_SIZE,
                "Back To Menu",
            );
        });
}

fn show_lobby(
    status: Res<Status>,
    players: Res<CoopPlayers>,
    mut text: Single<&mut Text, With<LobbyText>>,
    button: Single<&Children, With<LobbyButton>>,
    mut labels: Query<&mut Text, Without<LobbyText>>,
) {
    let (message, label) = match &*status {
        Status::Offline | Status::Connecting => (format!("Connecting to {}...", server().1), "..."),
        Status::Joined => (
            format!(
                "You are P{}. With you: {}.\n\nThe board, the score and the combos are everyone's.",
                players.own_number,
                players.teammates()
            ),
            "Start",
        ),
        Status::Failed(message) => (message.clone(), "Try again"),
    };

    text.set_if_neq(Text(message));
    let mut labels = labels.iter_many_mut(*button);
    if let Some(Ok(mut text)) = labels.fetch_next() {
        text.set_if_neq(Text(label.to_string()));
    }
}

fn lobby_action(
    activate: On<Activate>,
    button: Query<(), With<LobbyButton>>,
    mut connection: NonSendMut<Connection>,
    status: ResMut<Status>,
) {
    if !button.contains(activate.entity) {
        return;
    }
    match *status {
        Status::Joined => connection.start(None),
        Status::Failed(_) => connect(connection, status),
        Status::Offline | Status::Connecting => {}
    }
}

#[derive(Component)]
struct TeamText;

fn team_setup(mut commands: Commands) {
    commands.spawn((
        TeamText,
        Text::default(),
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(14.),
            width: Val::Percent(100.),
            ..default()
        },
        TextLayout::justify(Justify::Center),
    ));
}

fn show_team(players: Res<CoopPlayers>, mut text: Single<&mut Text, With<TeamText>>) {
    let (own, team) = (players.own_number, players.teammates());
    text.set_if_neq(Text(format!("You are P{own}. With you: {team}.")));
}
