//! Clearing one board together. Either the players' browsers are connected to each other, or the
//! Phoenix app in `site` is in between. Both say the same things to the game.

use std::time::Duration;

use bevy::{
    clipboard::Clipboard,
    input_focus::AutoFocus,
    platform::time::Instant,
    prelude::*,
    ui_widgets::{Activate, ActivateOnPress},
};
use serde::Deserialize;

use crate::{
    background::PANEL_COLOR,
    button::{button_list, spawn_button, BUTTON_SIZE, COMPACT_BUTTON_SIZE},
    despawn_screen,
    layout::Touchscreen,
    menu::{MenuButtonAction, MenuState},
    route::Route,
    sfx::Sfx,
    SystemState,
};

use super::{
    bot::Bot,
    playing::{BoardCorrectedEvent, TilesPoppedEvent},
    pointers::{player_name, OtherPointers, OwnPointer, Pointer, BOT},
    session::{Mode, Round, Session},
    squaregg::Area,
    team_stats::TeamStats,
    GameState,
};

use teammate::{Speed, Teammate};

#[cfg(target_arch = "wasm32")]
mod peers;
mod phoenix;
#[cfg(any(target_arch = "wasm32", test))]
#[cfg_attr(test, allow(dead_code))]
mod room;
pub mod teammate;

pub fn coop_plugin(app: &mut App) {
    app.init_non_send::<Connection>()
        .init_resource::<CoopPlayers>()
        .init_resource::<Status>()
        .init_resource::<CurrentRoom>()
        .insert_resource(NextRoom(None))
        .add_plugins(teammate::teammate_plugin)
        .add_systems(OnEnter(MenuState::Coop), (enter_room, lobby_setup).chain())
        .add_systems(OnExit(MenuState::Coop), despawn_screen::<OnLobby>)
        .add_systems(OnEnter(MenuState::Main), disconnect)
        .add_systems(
            Update,
            (
                receive,
                (
                    show_bot_buttons,
                    show_lobby,
                    copy_when_lifted.run_if(|touchscreen: Res<Touchscreen>| touchscreen.0),
                )
                    .chain()
                    .run_if(in_state(MenuState::Coop)),
                (send_pointer, show_team)
                    .run_if(in_state(GameState::Playing))
                    .run_if(is_coop),
            ),
        )
        .add_systems(OnEnter(GameState::Playing), team_setup.run_if(is_coop))
        .add_systems(OnExit(GameState::Playing), despawn_screen::<TeamText>)
        .add_observer(lobby_action)
        .add_observer(bot_action)
        .add_observer(change_room)
        .add_observer(copy_link);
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
        // someone who just came back may still be here from before, too
        numbers.dedup();
        let names: Vec<_> = numbers.iter().map(|number| player_name(*number)).collect();
        match names.is_empty() {
            true => "nobody else yet".to_string(),
            false => names.join(", "),
        }
    }

    /// Without the bots.
    fn people(&self) -> usize {
        let people = self.players.iter().filter(|player| player.number < BOT);
        people.count()
    }
}

/// What the bot of this player is called between the players.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn bot_of(id: &str) -> String {
    format!("{id} bot")
}

/// What a room is called, if the players are connected to each other.
#[derive(Clone, Copy)]
struct RoomName {
    number: u32,
    /// Everyone on the same network gets this number by themselves.
    is_networks: bool,
}

/// The room that the player is in, when they are connected to each other.
#[derive(Resource, Default)]
pub struct CurrentRoom {
    name: Option<RoomName>,
    /// Why nobody else is here.
    trouble: Option<String>,
    /// What the player asked for. They come back to it when they open the lobby again.
    wanted: RoomChoice,
}

impl CurrentRoom {
    /// Once it's known.
    pub fn number(&self) -> Option<u32> {
        match (self.name, self.wanted) {
            (Some(name), _) => Some(name.number),
            (None, RoomChoice::Number(number)) => Some(number),
            (None, RoomChoice::Network) => None,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub enum RoomChoice {
    /// The one that everyone on this network gets by themselves.
    #[default]
    Network,
    Number(u32),
}

/// The lobby goes to this room when it opens, for instance because it was in a link.
#[derive(Resource)]
pub struct NextRoom(pub Option<RoomChoice>);

/// What the other side says to the game.
// the server never takes anything back, and it's the only other side that the native build has
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
enum Message {
    Joined(Option<RoomName>),
    Players {
        own: i32,
        all: Vec<Player>,
    },
    Pointer {
        from: String,
        pointer: Pointer,
    },
    Round(Round),
    Popped(TilesPoppedEvent),
    Corrected(BoardCorrectedEvent),
    /// Who did what so far. Comes after everything that changes it.
    Stats(TeamStats),
    /// What the player selected can't be popped.
    Refused,
    Finished(TeamStats),
    Trouble(Option<String>),
    /// With what to tell the player.
    Lost(String),
}

trait Transport {
    /// Once per frame.
    fn frame(&mut self);
    /// With when it came in.
    fn next_message(&mut self) -> Option<(Instant, Message)>;
    fn start(&mut self, map: Option<u32>);
    fn pop(&mut self, area: &Area);
    fn point(&mut self, pointer: Pointer);

    // the server doesn't know bots
    fn bring_bot(&mut self, _here: bool) {}
    fn pop_as_bot(&mut self, _area: &Area) {}
    fn point_as_bot(&mut self, _pointer: Pointer) {}
}

/// Not a resource, as what a browser connects with has to stay on one thread.
#[derive(Default)]
pub struct Connection(Option<Box<dyn Transport>>);

const POINTER_INTERVAL: Duration = Duration::from_millis(50);
/// Pops that are older than this come in all at once, so they are only taken off the board.
const LATE: Duration = Duration::from_secs(1);

impl Connection {
    /// Starts a round for everyone, unless there already is one. Without a map it's a random one.
    pub fn start(&mut self, map: Option<u32>) {
        if let Some(transport) = &mut self.0 {
            transport.start(map);
        }
    }

    pub fn pop(&mut self, area: &Area) {
        if let Some(transport) = &mut self.0 {
            transport.pop(area);
        }
    }
}

/// The players are connected to each other, and not all to the same server. `scripts/host.sh` is
/// one, and serves the game at this path.
#[cfg(target_arch = "wasm32")]
fn has_rooms() -> bool {
    let path = web_sys::window().and_then(|window| window.location().pathname().ok());
    !path.is_some_and(|path| path.starts_with("/play/"))
}

/// Only browsers can be connected to each other.
#[cfg(not(target_arch = "wasm32"))]
fn has_rooms() -> bool {
    false
}

fn open_transport(_room: RoomChoice) -> Result<Box<dyn Transport>, String> {
    #[cfg(target_arch = "wasm32")]
    if has_rooms() {
        return Ok(Box::new(peers::Peers::join(_room)));
    }
    Ok(Box::new(phoenix::Socket::connect()?))
}

/// A room for this player and a bot, which needs no connection to anything.
#[cfg(target_arch = "wasm32")]
fn open_room_alone() -> Option<Box<dyn Transport>> {
    Some(Box::new(peers::Peers::alone()))
}

#[cfg(not(target_arch = "wasm32"))]
fn open_room_alone() -> Option<Box<dyn Transport>> {
    None
}

fn connect(
    mut connection: NonSendMut<Connection>,
    mut status: ResMut<Status>,
    mut players: ResMut<CoopPlayers>,
    mut room: ResMut<CurrentRoom>,
    teammate: Res<Teammate>,
) {
    *players = CoopPlayers::default();
    room.name = None;
    room.trouble = None;
    *status = match open_transport(room.wanted) {
        Ok(mut transport) => {
            transport.bring_bot(teammate.speed.is_some());
            connection.0 = Some(transport);
            Status::Connecting
        }
        Err(message) => Status::Failed(message),
    };
}

fn enter_room(
    connection: NonSendMut<Connection>,
    status: ResMut<Status>,
    players: ResMut<CoopPlayers>,
    mut room: ResMut<CurrentRoom>,
    teammate: Res<Teammate>,
    mut next: ResMut<NextRoom>,
) {
    let is_there = match next.0.take().filter(|_| has_rooms()) {
        None => *status != Status::Offline,
        Some(next) => {
            let same = next == room.wanted || Some(next) == room.number().map(RoomChoice::Number);
            room.wanted = next;
            same && *status == Status::Joined
        }
    };
    if !is_there {
        connect(connection, status, players, room, teammate);
    }
}

fn disconnect(
    mut connection: NonSendMut<Connection>,
    mut status: ResMut<Status>,
    mut players: ResMut<CoopPlayers>,
    mut room: ResMut<CurrentRoom>,
    mut teammate: ResMut<Teammate>,
    mut bot: NonSendMut<Bot>,
) {
    connection.0 = None;
    *teammate = Teammate::default();
    bot.stop();
    *status = Status::Offline;
    *players = CoopPlayers::default();
    room.name = None;
}

fn receive(
    mut commands: Commands,
    mut connection: NonSendMut<Connection>,
    mut status: ResMut<Status>,
    mut players: ResMut<CoopPlayers>,
    mut room: ResMut<CurrentRoom>,
    mut pointers: ResMut<OtherPointers>,
    mut session: ResMut<Session>,
    mut team_stats: ResMut<TeamStats>,
    mut teammate: ResMut<Teammate>,
    system_state: Res<State<SystemState>>,
    game_state: Res<State<GameState>>,
    mut next_system_state: ResMut<NextState<SystemState>>,
    mut next_menu_state: ResMut<NextState<MenuState>>,
    mut next_game_state: ResMut<NextState<GameState>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Connection(Some(transport)) = &mut *connection else {
        return;
    };
    transport.frame();

    let in_game = *system_state.get() == SystemState::Game;
    // What happens in a round has to wait until its board is there.
    if in_game && matches!(game_state.get(), GameState::Disabled | GameState::Starting) {
        return;
    }

    let mut round = None;
    let mut finished = false;
    let mut lost = None;
    // These only take effect in the next frame, so what comes after them has to wait too.
    while round.is_none() && !finished && lost.is_none() {
        let Some((received, message)) = transport.next_message() else {
            break;
        };
        match message {
            Message::Joined(name) => {
                *status = Status::Joined;
                room.name = name;
            }
            Message::Players { own, all } => {
                players.own_number = own;
                players.players = all;
                // in a replay these are the players of back then
                if session.mode != Mode::Replay {
                    let here = |number| players.players.iter().any(|p| p.number == number);
                    pointers.0.retain(|number, _| here(*number));
                }
            }
            Message::Pointer { from, pointer } => {
                if let Some(number) = players.number_of(&from) {
                    pointers.0.insert(number, pointer);
                }
            }
            Message::Round(now) => round = Some((received, now)),
            Message::Popped(popped) => {
                let late = popped.late || received.elapsed() > LATE;
                commands.trigger(TilesPoppedEvent { late, ..popped });
            }
            Message::Corrected(corrected) => commands.trigger(corrected),
            Message::Stats(stats) => *team_stats = stats,
            Message::Refused => {
                sfx.write(Sfx::Miss);
            }
            // unless the player just left
            Message::Finished(stats) if in_game => {
                finished = true;
                *team_stats = stats;
                next_game_state.set(GameState::Finished);
                sfx.write(Sfx::TimeUp);
            }
            Message::Finished(_) => {}
            Message::Trouble(trouble) => room.trouble = trouble,
            Message::Lost(message) => lost = Some(message),
        }
    }

    if let Some((received, round)) = round {
        *session = Session {
            mode: Mode::Coop,
            round: round.after(received.elapsed()),
        };
        *team_stats = TeamStats::default();
        next_menu_state.set(MenuState::Disabled);
        if in_game {
            next_game_state.set(GameState::Starting);
        } else {
            next_system_state.set(SystemState::Game);
        }
    }

    if let Some(message) = lost {
        connection.0 = None;
        *teammate = Teammate::default();
        // the results and replays go on without it
        if in_game && (*game_state.get() == GameState::Finished || session.mode != Mode::Coop) {
            *status = Status::Offline;
            return;
        }
        *status = Status::Failed(message);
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
        if let Some(transport) = &mut connection.0 {
            transport.point(own.0);
        }
    }
}

#[derive(Component)]
struct OnLobby;

#[derive(Component)]
struct LobbyText;

/// Starts the round, or connects again when that failed.
#[derive(Component)]
struct LobbyButton;

#[derive(Component)]
struct CopyLinkButton;

#[derive(Component)]
struct OtherRoomButton;

/// In these it's different when there is a bot.
#[derive(Component)]
struct LobbyButtons;

#[derive(Component, Clone, Copy)]
enum BotButton {
    Add,
    ChangeSpeed,
    Remove,
}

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
            if !has_rooms() {
                spawn_button(parent, (LobbyButton, AutoFocus), BUTTON_SIZE, "");
                let back = MenuButtonAction::MainMenu;
                spawn_button(parent, back, BUTTON_SIZE, "Back To Menu");
                return;
            }
            // show_bot_buttons fills it
            parent.spawn((LobbyButtons, Node::default()));
        });
}

fn show_bot_buttons(
    mut commands: Commands,
    bot: Res<Teammate>,
    list: Single<(Entity, Option<&Children>), With<LobbyButtons>>,
    mut shown: Local<Option<Speed>>,
) {
    let (list, buttons) = *list;
    if buttons.is_some() && *shown == bot.speed {
        return;
    }
    let is_new = buttons.is_none();
    *shown = bot.speed;

    let bot_buttons = match bot.speed {
        None => vec![(BotButton::Add, "Add bot".to_string())],
        Some(speed) => vec![
            (BotButton::ChangeSpeed, format!("Bot: {}", speed.name())),
            (BotButton::Remove, "Remove bot".to_string()),
        ],
    };
    commands
        .entity(list)
        .insert(button_list(4 + bot_buttons.len(), 12.))
        .despawn_children()
        .with_children(|list| {
            match is_new {
                true => spawn_button(list, (LobbyButton, AutoFocus), COMPACT_BUTTON_SIZE, ""),
                false => spawn_button(list, LobbyButton, COMPACT_BUTTON_SIZE, ""),
            }
            for (index, (button, text)) in bot_buttons.into_iter().enumerate() {
                match index == 0 && !is_new {
                    // in place of the one that was pressed
                    true => spawn_button(list, (button, AutoFocus), COMPACT_BUTTON_SIZE, text),
                    false => spawn_button(list, button, COMPACT_BUTTON_SIZE, text),
                }
            }
            spawn_button(list, CopyLinkButton, COMPACT_BUTTON_SIZE, "Copy link");
            spawn_button(list, OtherRoomButton, COMPACT_BUTTON_SIZE, "Another room");
            let back = MenuButtonAction::MainMenu;
            spawn_button(list, back, COMPACT_BUTTON_SIZE, "Back To Menu");
        });
}

fn bot_action(
    activate: On<Activate>,
    buttons: Query<&BotButton>,
    mut teammate: ResMut<Teammate>,
    mut bot: NonSendMut<Bot>,
    mut connection: NonSendMut<Connection>,
    mut status: ResMut<Status>,
    mut room: ResMut<CurrentRoom>,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    teammate.trouble = None;
    teammate.speed = match button {
        BotButton::Add => Some(Speed::Normal),
        BotButton::ChangeSpeed => teammate.speed.map(Speed::next),
        BotButton::Remove => None,
    };
    if let Status::Failed(trouble) = &*status {
        // nobody else is needed for this
        room.trouble = Some(trouble.clone());
        connection.0 = open_room_alone();
        *status = Status::Connecting;
    }
    if let Some(transport) = &mut connection.0 {
        transport.bring_bot(teammate.speed.is_some());
    }
    match teammate.speed {
        Some(_) => bot.wake(),
        None => bot.stop(),
    }
}

/// A phone's browser doesn't let the page copy anything yet when a finger has only just come down.
fn copy_when_lifted(mut commands: Commands, buttons: Query<Entity, Added<CopyLinkButton>>) {
    for button in &buttons {
        commands.entity(button).remove::<ActivateOnPress>();
    }
}

fn show_lobby(
    status: Res<Status>,
    players: Res<CoopPlayers>,
    room: Res<CurrentRoom>,
    teammate: Res<Teammate>,
    mut text: Single<&mut Text, With<LobbyText>>,
    button: Single<&Children, With<LobbyButton>>,
    mut labels: Query<&mut Text, Without<LobbyText>>,
) {
    let (message, label) = match &*status {
        Status::Offline | Status::Connecting if has_rooms() => {
            ("Looking for the room...".to_string(), "...")
        }
        Status::Offline | Status::Connecting => (phoenix::connecting_message(), "..."),
        Status::Joined => (joined_message(&players, &room, &teammate), "Start"),
        Status::Failed(message) => (message.clone(), "Try again"),
    };

    text.set_if_neq(Text(message));
    let mut labels = labels.iter_many_mut(*button);
    if let Some(Ok(mut text)) = labels.fetch_next() {
        text.set_if_neq(Text(label.to_string()));
    }
}

fn joined_message(players: &CoopPlayers, room: &CurrentRoom, teammate: &Teammate) -> String {
    let (own, team) = (players.own_number, players.teammates());
    let you = format!("You are P{own}. With you: {team}.");
    let Some(name) = room.name else {
        let hint = teammate.trouble.as_ref().or(room.trouble.as_ref());
        return format!("{you}\n\n{}", hint.map_or(SHARED, String::as_str));
    };

    let hint = match &room.trouble {
        _ if teammate.trouble.is_some() => teammate.trouble.as_deref().unwrap_or_default(),
        _ if players.people() > 1 => SHARED,
        Some(trouble) => trouble,
        None if name.is_networks => {
            "Others on this network only have to open Co-op, too.\n\
            Friends elsewhere need the link or the number."
        }
        None => "Your friends need the link or the number to come here.",
    };
    format!("Room {:06}\n\n{you}\n\n{hint}", name.number)
}

const SHARED: &str = "The board, the score and the combos are everyone's.";

fn lobby_action(
    activate: On<Activate>,
    button: Query<(), With<LobbyButton>>,
    mut connection: NonSendMut<Connection>,
    status: ResMut<Status>,
    players: ResMut<CoopPlayers>,
    room: ResMut<CurrentRoom>,
    teammate: Res<Teammate>,
) {
    if !button.contains(activate.entity) {
        return;
    }
    match *status {
        Status::Joined => connection.start(None),
        Status::Failed(_) => connect(connection, status, players, room, teammate),
        Status::Offline | Status::Connecting => {}
    }
}

fn change_room(
    activate: On<Activate>,
    button: Query<(), With<OtherRoomButton>>,
    mut menu_state: ResMut<NextState<MenuState>>,
) {
    if button.contains(activate.entity) {
        menu_state.set(MenuState::Rooms);
    }
}

fn copy_link(
    activate: On<Activate>,
    button: Query<&Children, With<CopyLinkButton>>,
    room: Res<CurrentRoom>,
    mut clipboard: ResMut<Clipboard>,
    mut texts: Query<&mut Text>,
) {
    let (Ok(children), Some(number)) = (button.get(activate.entity), room.number()) else {
        return;
    };
    let copied = clipboard.set_text(link_to(number));
    let mut texts = texts.iter_many_mut(children);
    if let Some(Ok(mut text)) = texts.fetch_next() {
        let result = if copied.is_ok() {
            "Copied!"
        } else {
            "Couldn't copy"
        };
        text.0 = result.to_string();
    }
}

#[cfg(target_arch = "wasm32")]
fn link_to(room: u32) -> String {
    let location = web_sys::window().map(|window| window.location());
    let page = location.and_then(|l| Some(l.origin().ok()? + &l.pathname().ok()?));
    page.unwrap_or_default() + &Route::Coop(Some(room)).path()
}

#[cfg(not(target_arch = "wasm32"))]
fn link_to(room: u32) -> String {
    Route::Coop(Some(room)).path()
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

fn show_team(
    players: Res<CoopPlayers>,
    teammate: Res<Teammate>,
    mut text: Single<&mut Text, With<TeamText>>,
) {
    let (own, team) = (players.own_number, players.teammates());
    let trouble = teammate.trouble.as_deref().unwrap_or_default();
    text.set_if_neq(Text(format!("You are P{own}. With you: {team}. {trouble}")));
}
