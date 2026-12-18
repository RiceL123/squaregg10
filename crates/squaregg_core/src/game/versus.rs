//! Playing against each other on one board: the eggs that someone pops are gone for everyone, and the
//! most points win. Either the players' browsers are connected to each other, or the Phoenix app in
//! `site` is in between. Both say the same things to the game.

use std::time::Duration;

use bevy::{
    clipboard::Clipboard,
    input_focus::{AutoFocus, FocusCause, InputFocus},
    platform::time::Instant,
    prelude::*,
    ui_widgets::{Activate, ActivateOnPress},
};
use serde::Deserialize;

use crate::{
    background::PANEL_COLOR,
    button::{button, button_columns, button_node, button_size, GoesBack, InGrid, COLUMN_GAP},
    layout::{Arranged, Layout, Touchscreen},
    menu::{MenuButtonAction, MenuState},
    route::Route,
    sfx::Sfx,
    SystemState,
};

use super::{
    bot::list::{bot_after, find_bot},
    playing::{BoardCorrectedEvent, EggsShuffledEvent, TilesPoppedEvent},
    pointers::{player_color, player_name, OtherPointers, OwnPointer, Pointer, BOT},
    session::{Mode, Round, Session},
    squaregg::Area,
    team_stats::TeamStats,
    GameState,
};

use bots::{BotSettings, SlotBots};

mod bots;
#[cfg(target_arch = "wasm32")]
mod peers;
mod phoenix;
#[cfg(any(target_arch = "wasm32", test))]
#[cfg_attr(test, allow(dead_code))]
mod room;

/// How many slots a room has at first, and how many there can be with the + button.
pub const FIRST_SLOTS: i32 = 4;
pub const MOST_SLOTS: i32 = 8;

pub fn versus_plugin(app: &mut App) {
    app.init_non_send::<Connection>()
        .init_resource::<VersusPlayers>()
        .init_resource::<Status>()
        .init_resource::<CurrentRoom>()
        .insert_resource(NextRoom(None))
        .add_plugins(bots::bots_plugin)
        .add_systems(
            OnEnter(MenuState::Versus),
            (
                enter_room,
                lobby_setup,
                copy_when_lifted.run_if(|touchscreen: Res<Touchscreen>| touchscreen.0),
            )
                .chain(),
        )
        .add_systems(OnEnter(MenuState::Main), disconnect)
        .add_systems(
            Update,
            (
                receive,
                (show_lobby, build_slots, show_slots)
                    .chain()
                    .run_if(in_state(MenuState::Versus)),
                (send_pointer, show_others)
                    .run_if(in_state(GameState::Playing))
                    .run_if(is_versus),
            ),
        )
        .add_systems(OnEnter(GameState::Playing), others_setup.run_if(is_versus))
        .add_observer(lobby_action)
        .add_observer(slot_action)
        .add_observer(speed_action)
        .add_observer(change_room)
        .add_observer(copy_link);
}

fn is_versus(session: Res<Session>) -> bool {
    session.mode == Mode::Versus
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
    /// A bot has the number of its slot plus [`BOT`].
    number: i32,
    /// For a bot, the id of the one in the list that it is.
    #[serde(default)]
    bot: Option<String>,
    /// The random number of a bot that runs in this game.
    #[serde(skip)]
    runs_here: Option<u32>,
}

#[cfg_attr(not(any(target_arch = "wasm32", test)), allow(dead_code))]
impl Player {
    fn person(id: &str, number: i32) -> Self {
        Self {
            id: id.to_string(),
            number,
            bot: None,
            runs_here: None,
        }
    }

    fn bot(id: String, slot: i32, kind: &str, runs_here: Option<u32>) -> Self {
        Self {
            id,
            number: BOT + slot,
            bot: Some(kind.to_string()),
            runs_here,
        }
    }
}

#[derive(Resource)]
pub struct VersusPlayers {
    pub own_number: i32,
    players: Vec<Player>,
    /// How many the room has.
    slots: i32,
}

impl Default for VersusPlayers {
    fn default() -> Self {
        Self {
            own_number: 0,
            players: Vec::new(),
            slots: FIRST_SLOTS,
        }
    }
}

impl VersusPlayers {
    fn number_of(&self, id: &str) -> Option<i32> {
        let player = self.players.iter().find(|player| player.id == id)?;
        Some(player.number)
    }

    /// The names of everyone else.
    fn others(&self) -> Vec<String> {
        let mut numbers: Vec<_> = self.players.iter().map(|player| player.number).collect();
        numbers.retain(|number| *number != self.own_number);
        numbers.sort();
        // someone who just came back may still be here from before, too
        numbers.dedup();
        numbers.iter().map(|number| player_name(*number)).collect()
    }

    /// Without the bots.
    fn people(&self) -> impl Iterator<Item = &Player> {
        self.players.iter().filter(|player| player.number < BOT)
    }

    /// The one of this player, also before the room said so.
    fn own_slot(&self) -> i32 {
        match self.players.is_empty() {
            true => 1,
            false => self.own_number,
        }
    }

    /// Also the ones of people who came when all of them were taken.
    fn shown_slots(&self) -> i32 {
        let people = self.people().map(|player| player.number);
        people.chain([self.slots]).max().unwrap_or(self.slots)
    }

    /// The slots of the bots that run here.
    fn own_bots(&self) -> Vec<i32> {
        let own = self
            .players
            .iter()
            .filter(|player| player.runs_here.is_some());
        let mut slots: Vec<_> = own.map(|player| player.number - BOT).collect();
        slots.sort();
        slots
    }

    /// The random number of the bot of this player in this slot.
    fn own_bot_in(&self, slot: i32) -> Option<u32> {
        let bot = self
            .players
            .iter()
            .find(|player| player.number == BOT + slot)?;
        bot.runs_here
    }

    fn in_slot(&self, slot: i32) -> Option<&Player> {
        let mut person = self.people().filter(|player| player.number == slot);
        let mut bot = self
            .players
            .iter()
            .filter(|player| player.number == BOT + slot);
        person.next().or_else(|| bot.next())
    }
}

/// What a bot that a player put in a slot is called between the players.
#[cfg_attr(not(any(target_arch = "wasm32", test)), allow(dead_code))]
fn bot_of(player: &str, bot: u32) -> String {
    format!("{player} bot {bot}")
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
        slots: i32,
    },
    Pointer {
        from: String,
        pointer: Pointer,
    },
    Round(Round),
    Popped(TilesPoppedEvent),
    Shuffled(EggsShuffledEvent),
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
    /// For everyone, unless there is something to pop after all.
    fn shuffle(&mut self);
    fn point(&mut self, pointer: Pointer);

    // the server doesn't know bots, and its room has no slots
    /// Puts a bot of this kind in a slot, or the one there away again without a kind.
    fn set_bot(&mut self, _slot: i32, _kind: Option<&str>) {}
    fn add_slot(&mut self) {}
    fn pop_as_bot(&mut self, _bot: u32, _area: &Area) {}
    fn point_as_bot(&mut self, _bot: u32, _pointer: Pointer) {}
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

    pub fn shuffle(&mut self) {
        if let Some(transport) = &mut self.0 {
            transport.shuffle();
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

/// A room for this player and bots, which needs no connection to anything.
#[cfg(target_arch = "wasm32")]
fn open_room_alone() -> Option<Box<dyn Transport>> {
    Some(Box::new(peers::Peers::alone()))
}

#[cfg(not(target_arch = "wasm32"))]
fn open_room_alone() -> Option<Box<dyn Transport>> {
    None
}

/// The bots of the room before leave with it.
fn connect(
    mut connection: NonSendMut<Connection>,
    mut status: ResMut<Status>,
    mut players: ResMut<VersusPlayers>,
    mut room: ResMut<CurrentRoom>,
) {
    *players = VersusPlayers::default();
    room.name = None;
    room.trouble = None;
    *status = match open_transport(room.wanted) {
        Ok(transport) => {
            connection.0 = Some(transport);
            Status::Connecting
        }
        Err(message) => Status::Failed(message),
    };
}

fn enter_room(
    connection: NonSendMut<Connection>,
    status: ResMut<Status>,
    players: ResMut<VersusPlayers>,
    mut room: ResMut<CurrentRoom>,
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
        connect(connection, status, players, room);
    }
}

fn disconnect(
    mut connection: NonSendMut<Connection>,
    mut status: ResMut<Status>,
    mut players: ResMut<VersusPlayers>,
    mut room: ResMut<CurrentRoom>,
    mut bots: NonSendMut<SlotBots>,
    mut bot_settings: ResMut<BotSettings>,
) {
    connection.0 = None;
    bots.clear();
    bot_settings.forget();
    *status = Status::Offline;
    *players = VersusPlayers::default();
    room.name = None;
}

fn receive(
    mut commands: Commands,
    mut connection: NonSendMut<Connection>,
    mut status: ResMut<Status>,
    mut players: ResMut<VersusPlayers>,
    mut room: ResMut<CurrentRoom>,
    mut pointers: ResMut<OtherPointers>,
    mut session: ResMut<Session>,
    mut team_stats: ResMut<TeamStats>,
    mut bots: NonSendMut<SlotBots>,
    game_state: Option<Res<State<GameState>>>,
    mut next_system_state: ResMut<NextState<SystemState>>,
    mut next_menu_state: ResMut<NextState<MenuState>>,
    mut next_game_state: ResMut<NextState<GameState>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Connection(Some(transport)) = &mut *connection else {
        return;
    };
    transport.frame();

    let game_state = game_state.map(|state| *state.get());
    let in_game = game_state.is_some();
    // What happens in a round has to wait until its board is there.
    if game_state == Some(GameState::Starting) {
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
            Message::Players { own, all, slots } => {
                players.own_number = own;
                players.players = all;
                players.slots = slots;
                // in a replay these are the players of back then
                if !matches!(session.mode, Mode::Replay(_)) {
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
            Message::Shuffled(shuffled) => commands.trigger(shuffled),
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
            mode: Mode::Versus,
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
        bots.clear();
        // the results and replays go on without it
        if in_game && (game_state == Some(GameState::Finished) || session.mode != Mode::Versus) {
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
    players: Res<VersusPlayers>,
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
struct LobbyText;

/// Starts the round, or connects again when that failed.
#[derive(Component)]
struct LobbyButton;

#[derive(Component)]
struct CopyLinkButton;

#[derive(Component)]
struct OtherRoomButton;

/// Goes through the speeds of this player's bot in this slot.
#[derive(Component)]
struct SpeedButton(i32);

/// Puts a bot in an open slot, and then the next one, and after the last one it's open again. Other
/// slots don't change.
#[derive(Component)]
struct SlotButton(i32);

/// One more slot.
#[derive(Component)]
struct AddSlotButton;

/// What the slots are in: how many of them it shows, whether it has the + button, and which ones
/// have a bot of this player, with its speed beside it.
#[derive(Component, Clone, PartialEq)]
#[require(Node)]
struct SlotList {
    rows: i32,
    can_add: bool,
    own_bots: Vec<i32>,
}

/// Lower than elsewhere, so that the slots and the buttons fit beside each other in a window with 600
/// pixels.
const LOBBY_BUTTON_SIZE: Vec2 = Vec2::new(300., 56.);
const LIST_GAP: f32 = 8.;
/// Wide enough for the longest speed.
const SPEED_WIDTH: f32 = 96.;
const OPEN_COLOR: Color = Color::srgb(0.6, 0.6, 0.62);

/// The slots on one side and what to do on the other, with room for the eggs between them, or below
/// each other on a phone held upright.
fn lists_node(layout: &Layout) -> Node {
    Node {
        flex_direction: match layout.portrait {
            true => FlexDirection::Column,
            false => FlexDirection::Row,
        },
        align_items: match layout.portrait {
            true => AlignItems::Center,
            false => AlignItems::Start,
        },
        row_gap: Val::Px(20.),
        column_gap: Val::Px(120.),
        ..default()
    }
}

/// How many columns a list of buttons has.
type Columns = fn(&Layout, usize) -> usize;
/// How many buttons a list has, and in how many columns.
type List = (usize, Columns);

/// Below each other, unless there are more than fit.
fn slot_columns(_: &Layout, buttons: usize) -> usize {
    if buttons > 5 {
        2
    } else {
        1
    }
}

/// Upright, they are below the slots, and there is more room beside each other than below each other.
fn action_columns(layout: &Layout, _: usize) -> usize {
    if layout.portrait {
        2
    } else {
        1
    }
}

fn button_grid(buttons: usize, columns: Columns) -> Arranged {
    button_columns(buttons, LIST_GAP, move |layout| columns(layout, buttons))
}

/// Two columns fit beside each other on a phone held upright.
fn lobby_button_size(layout: &Layout, (buttons, columns): List) -> Vec2 {
    let size = button_size(LOBBY_BUTTON_SIZE, layout);
    let beside = (layout.ui_size.x - 20. - COLUMN_GAP) / 2.;
    match columns(layout, buttons) {
        1 => size,
        _ => Vec2::new(size.x.min(beside), size.y),
    }
}

fn spawn_lobby_button(
    parent: &mut ChildSpawnerCommands<'_>,
    action: impl Bundle,
    list: List,
    text: impl Into<String>,
) -> Entity {
    let node = move |layout: &Layout| button_node(lobby_button_size(layout, list));
    spawn_with_text(parent, action, node, Text::new(text))
}

fn spawn_with_text(
    parent: &mut ChildSpawnerCommands<'_>,
    action: impl Bundle,
    node: impl Fn(&Layout) -> Node + Send + Sync + 'static,
    text: impl Bundle,
) -> Entity {
    let text = (text, TextLayout::justify(Justify::Center));
    parent.spawn((action, button(node))).with_child(text).id()
}

/// As wide as the other buttons. A bot of this player has its speed on the right of it. Returns the
/// slot's button and the one for the speed.
fn spawn_slot(
    grid: &mut ChildSpawnerCommands<'_>,
    slot: i32,
    has_speed: bool,
    list: List,
) -> (Entity, Option<Entity>) {
    let row = move |layout: &Layout| Node {
        width: Val::Px(lobby_button_size(layout, list).x),
        column_gap: Val::Px(LIST_GAP),
        ..default()
    };
    let mut buttons = (Entity::PLACEHOLDER, None);
    grid.spawn(Arranged::new(row)).with_children(|row| {
        let node = move |layout: &Layout| Node {
            width: Val::Auto,
            flex_grow: 1.,
            ..button_node(lobby_button_size(layout, list))
        };
        let slot_button = (SlotButton(slot), InGrid);
        buttons.0 = spawn_with_text(row, slot_button, node, Text::default());
        if has_speed {
            let node = move |layout: &Layout| Node {
                width: Val::Px(SPEED_WIDTH),
                flex_shrink: 0.,
                ..button_node(lobby_button_size(layout, list))
            };
            let speed = (SpeedButton(slot), InGrid);
            buttons.1 = Some(spawn_with_text(row, speed, node, Text::default()));
        }
    });
    buttons
}

fn lobby_setup(mut commands: Commands) {
    let screen = Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        row_gap: Val::Px(20.),
        padding: UiRect::horizontal(Val::Px(10.)),
        height: Val::Percent(100.),
        width: Val::Percent(100.),
        ..default()
    };
    commands
        .spawn((DespawnOnExit(MenuState::Versus), screen))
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
            parent
                .spawn(Arranged::new(lists_node))
                .with_children(|lists| {
                    // build_slots fills it
                    let empty = SlotList {
                        rows: 0,
                        can_add: false,
                        own_bots: Vec::new(),
                    };
                    lists.spawn(Node::default()).with_child(empty);

                    let count = if has_rooms() { 4 } else { 2 };
                    let count = (count, action_columns as Columns);
                    lists
                        .spawn(button_grid(count.0, count.1))
                        .with_children(|list| {
                            spawn_lobby_button(list, (LobbyButton, AutoFocus), count, "");
                            if has_rooms() {
                                spawn_lobby_button(list, CopyLinkButton, count, "Copy link");
                                spawn_lobby_button(list, OtherRoomButton, count, "Another room");
                            }
                            let back = (MenuButtonAction::MainMenu, GoesBack);
                            spawn_lobby_button(list, back, count, "Back");
                        });
                });
        });
}

/// Spawns the slots again when there are more of them, or a bot of this player came or left. The one
/// that was selected stays selected.
fn build_slots(
    mut commands: Commands,
    players: Res<VersusPlayers>,
    lists: Query<(Entity, &SlotList, &ChildOf)>,
    slots: Query<&SlotButton>,
    speeds: Query<&SpeedButton>,
    add: Query<(), With<AddSlotButton>>,
    focus: Res<InputFocus>,
) {
    let list = SlotList {
        rows: players.shown_slots(),
        can_add: has_rooms() && players.slots < MOST_SLOTS,
        own_bots: players.own_bots(),
    };
    for (entity, shown, child_of) in &lists {
        if *shown == list {
            continue;
        }
        let selected = focus.get();
        let selected_slot = selected.and_then(|e| slots.get(e).ok()).map(|slot| slot.0);
        let selected_speed = selected
            .and_then(|e| speeds.get(e).ok())
            .map(|speed| speed.0);
        let added = selected.is_some_and(|e| add.contains(e));

        commands.entity(entity).despawn();
        let SlotList { rows, can_add, .. } = list;
        let count = (rows as usize + can_add as usize, slot_columns as Columns);
        let grid = button_grid(count.0, count.1);
        let mut select = None;
        commands.entity(child_of.parent()).with_children(|parent| {
            parent.spawn((list.clone(), grid)).with_children(|grid| {
                for slot in 1..=rows {
                    let has_speed = list.own_bots.contains(&slot);
                    let (button, speed) = spawn_slot(grid, slot, has_speed, count);
                    // after the last + it's the slot that it added
                    if selected_slot == Some(slot) || (added && !can_add && slot == rows) {
                        select = Some(button);
                    }
                    if selected_speed == Some(slot) {
                        select = speed.or(Some(button));
                    }
                }
                if can_add {
                    // as big as the words on the other buttons
                    let plus = (Text::new("+"), TextFont::from_font_size(32.));
                    let node = move |layout: &Layout| button_node(lobby_button_size(layout, count));
                    let button = spawn_with_text(grid, (AddSlotButton, InGrid), node, plus);
                    select = select.or(added.then_some(button));
                }
            });
        });
        if let Some(button) = select {
            // once it's there, so that it shows that it's selected
            commands.queue(move |world: &mut World| {
                world
                    .resource_mut::<InputFocus>()
                    .set(button, FocusCause::Navigated);
            });
        }
    }
}

/// Who is in it, in the colour that they have on the board.
fn slot_label(players: &VersusPlayers, slot: i32) -> (String, Color) {
    match players.in_slot(slot) {
        _ if slot == players.own_slot() => {
            (format!("{} (you)", player_name(slot)), player_color(slot))
        }
        Some(Player {
            bot: Some(kind), ..
        }) => {
            let name = find_bot(kind).map_or("Bot", |bot| &bot.name);
            (name.to_string(), player_color(slot))
        }
        Some(_) => (player_name(slot), player_color(slot)),
        None => ("Open".to_string(), OPEN_COLOR),
    }
}

fn show_slots(
    players: Res<VersusPlayers>,
    settings: Res<BotSettings>,
    buttons: Query<(&SlotButton, &Children)>,
    speeds: Query<(&SpeedButton, &Children)>,
    mut labels: Query<(&mut Text, &mut TextColor)>,
) {
    for (slot, children) in &buttons {
        let (label, color) = slot_label(&players, slot.0);
        if let Some(Ok((mut text, mut text_color))) = labels.iter_many_mut(children).fetch_next() {
            text.set_if_neq(Text(label));
            text_color.set_if_neq(TextColor(color));
        }
    }
    for (speed, children) in &speeds {
        let Some(bot) = players.own_bot_in(speed.0) else {
            continue;
        };
        let label = settings.speed(bot).name().to_string();
        if let Some(Ok((mut text, _))) = labels.iter_many_mut(children).fetch_next() {
            text.set_if_neq(Text(label));
        }
    }
}

/// Changes a slot, or adds one.
fn slot_action(
    activate: On<Activate>,
    slots: Query<&SlotButton>,
    add: Query<(), With<AddSlotButton>>,
    players: Res<VersusPlayers>,
    mut settings: ResMut<BotSettings>,
    mut connection: NonSendMut<Connection>,
    mut status: ResMut<Status>,
    mut room: ResMut<CurrentRoom>,
) {
    let slot = slots.get(activate.entity).map(|slot| slot.0);
    let is_add = add.contains(activate.entity);
    if !has_rooms() || (slot.is_err() && !is_add) {
        return;
    }
    // the next one of this player's bots, or the first one in an open slot
    let kind = match slot.map(|slot| (slot, players.in_slot(slot))) {
        Ok((slot, _)) if slot == players.own_slot() => return,
        Ok((
            _,
            Some(Player {
                bot,
                runs_here: Some(_),
                ..
            }),
        )) => {
            let next = bot_after(bot.as_deref().and_then(find_bot));
            Some(next.map(|bot| bot.id.as_str()))
        }
        Ok((_, Some(_))) => return,
        Ok((_, None)) => Some(bot_after(None).map(|bot| bot.id.as_str())),
        Err(_) => None,
    };

    settings.trouble = None;
    if let Status::Failed(trouble) = &*status {
        // nobody else is needed for this
        room.trouble = Some(trouble.clone());
        connection.0 = open_room_alone();
        *status = Status::Connecting;
    }
    if let Some(transport) = &mut connection.0 {
        match (slot, kind) {
            (Ok(slot), Some(kind)) => transport.set_bot(slot, kind),
            _ => transport.add_slot(),
        }
    }
}

fn speed_action(
    activate: On<Activate>,
    buttons: Query<&SpeedButton>,
    players: Res<VersusPlayers>,
    mut settings: ResMut<BotSettings>,
) {
    let bot = buttons.get(activate.entity).ok();
    if let Some(bot) = bot.and_then(|button| players.own_bot_in(button.0)) {
        settings.change_speed(bot);
    }
}

/// A phone's browser doesn't let the page copy anything yet when a finger has only just come down.
fn copy_when_lifted(mut commands: Commands, buttons: Query<Entity, With<CopyLinkButton>>) {
    for button in &buttons {
        commands.entity(button).remove::<ActivateOnPress>();
    }
}

fn show_lobby(
    status: Res<Status>,
    players: Res<VersusPlayers>,
    room: Res<CurrentRoom>,
    settings: Res<BotSettings>,
    mut text: Single<&mut Text, With<LobbyText>>,
    button: Single<&Children, With<LobbyButton>>,
    mut labels: Query<&mut Text, Without<LobbyText>>,
) {
    let (message, label) = match &*status {
        Status::Offline | Status::Connecting if has_rooms() => {
            ("Looking for the room...".to_string(), "...")
        }
        Status::Offline | Status::Connecting => (phoenix::connecting_message(), "..."),
        Status::Joined => (joined_message(&players, &room, &settings), "Start"),
        Status::Failed(message) => (message.clone(), "Try again"),
    };

    text.set_if_neq(Text(message));
    let mut labels = labels.iter_many_mut(*button);
    if let Some(Ok(mut text)) = labels.fetch_next() {
        text.set_if_neq(Text(label.to_string()));
    }
}

fn joined_message(players: &VersusPlayers, room: &CurrentRoom, settings: &BotSettings) -> String {
    let trouble = settings.trouble.as_ref().or(room.trouble.as_ref());
    let Some(name) = room.name else {
        return trouble.map_or(MOST_POINTS, String::as_str).to_string();
    };

    let hint = match trouble {
        _ if settings.trouble.is_some() => trouble.map_or("", String::as_str),
        _ if players.people().count() > 1 => MOST_POINTS,
        Some(trouble) => trouble,
        None if name.is_networks => {
            "Others on this network only have to open Versus, too.\n\
            Friends elsewhere need the link or the number."
        }
        None => "Your friends need the link or the number to come here.",
    };
    format!("Room {:06}\n\n{hint}", name.number)
}

const MOST_POINTS: &str = "Everyone pops from the same board. The most points win.";

fn lobby_action(
    activate: On<Activate>,
    button: Query<(), With<LobbyButton>>,
    mut connection: NonSendMut<Connection>,
    status: ResMut<Status>,
    players: ResMut<VersusPlayers>,
    room: ResMut<CurrentRoom>,
) {
    if !button.contains(activate.entity) {
        return;
    }
    match *status {
        Status::Joined => connection.start(None),
        Status::Failed(_) => connect(connection, status, players, room),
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
    page.unwrap_or_default() + &Route::Versus(Some(room)).path()
}

#[cfg(not(target_arch = "wasm32"))]
fn link_to(room: u32) -> String {
    Route::Versus(Some(room)).path()
}

/// Who the player is, and against whom.
#[derive(Component)]
#[require(DespawnOnExit::<GameState>(GameState::Playing))]
struct OthersText;

fn others_setup(mut commands: Commands) {
    commands.spawn((
        OthersText,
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

fn show_others(
    players: Res<VersusPlayers>,
    settings: Res<BotSettings>,
    mut text: Single<&mut Text, With<OthersText>>,
) {
    let own = player_name(players.own_number);
    let line = match players.others() {
        others if others.is_empty() => format!("You are {own}."),
        others => format!("You are {own}, against {}.", others.join(", ")),
    };
    let trouble = settings.trouble.as_deref().unwrap_or_default();
    text.set_if_neq(Text(format!("{line} {trouble}")));
}
