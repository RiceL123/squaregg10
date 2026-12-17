use bevy::prelude::*;
use session::{random_map, Session};
use squaregg::Squaregg;

use crate::{controls::Rebinding, menu::MenuState, SystemState};

pub use game_ui::timer::clock_text;

pub mod squaregg; // internal game board state

pub mod bot;
pub mod game_ui; // board with tiles - requires InternalGameState

pub mod coop;
mod finished;
pub mod playing;
mod pointers;
pub mod replay;
pub mod replay_bar;
mod scrubber;
pub mod session;
mod starting;
mod team_stats;
pub mod view;

pub fn game_plugin(app: &mut App) {
    let session = Session::solo(random_map());
    app.init_state::<GameState>()
        .insert_resource(InternalGameState(Squaregg::from_round(&session.round)))
        .insert_resource(session)
        .add_plugins((
            bot::bot_plugin,
            game_ui::game_ui_plugin,
            pointers::pointers_plugin,
            replay::replay_plugin,
            replay_bar::replay_bar_plugin,
            scrubber::scrubber_plugin,
            coop::coop_plugin,
            view::view_plugin,
            team_stats::team_stats_plugin,
        ))
        .add_systems(OnEnter(SystemState::Game), game_setup)
        .add_systems(OnExit(SystemState::Game), game_cleanup)
        .add_systems(OnEnter(GameState::Starting), new_round)
        .add_plugins((starting::starting_plugin, finished::finished_plugin))
        .add_systems(
            Update,
            // while a control is being changed, every key and button belongs to that
            open_menu.run_if(not(resource_exists::<Rebinding>)),
        );
}

#[derive(Clone, Copy, Default, Eq, PartialEq, Debug, Hash, States)]
pub enum GameState {
    Starting,
    Playing,
    Finished,
    #[default]
    Disabled,
}

#[derive(Resource)]
pub struct InternalGameState(Squaregg);

fn game_setup(mut game_state: ResMut<NextState<GameState>>) {
    game_state.set(GameState::Starting);
}

pub fn new_round(session: Res<Session>, mut internal_game_state: ResMut<InternalGameState>) {
    internal_game_state.0 = Squaregg::from_round(&session.round);
}

fn game_cleanup(mut game_state: ResMut<NextState<GameState>>) {
    game_state.set(GameState::Disabled);
}

/// With Escape, or with a gamepad's start button.
fn open_menu(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    game_state: Res<State<GameState>>,
    menu_state: Res<State<MenuState>>,
    mut next_menu_state: ResMut<NextState<MenuState>>,
) {
    let escape = keys.just_pressed(KeyCode::Escape);
    let start = gamepads
        .iter()
        .any(|gamepad| gamepad.just_pressed(GamepadButton::Start));
    if !escape && !start {
        return;
    }

    match game_state.get() {
        GameState::Starting | GameState::Playing => next_menu_state.set(match menu_state.get() {
            MenuState::InRound => MenuState::Disabled,
            _ => MenuState::InRound,
        }),
        GameState::Finished | GameState::Disabled if escape => commands.run_system_cached(go_home),
        _ => {}
    }
}

/// To the main menu, from anywhere.
pub fn go_home(mut system_state: ResMut<NextState<SystemState>>, mut coop: ResMut<coop::Status>) {
    // or the menu would say again that the connection failed
    if matches!(*coop, coop::Status::Failed(_)) {
        *coop = coop::Status::Offline;
    }
    system_state.set(SystemState::Menu);
}
