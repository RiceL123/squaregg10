use bevy::prelude::*;
use replay::Playback;
use session::{random_map, Mode, Session};
use squaregg::Squaregg;

use crate::{controls::Rebinding, menu::MenuState, SystemState};

pub use game_ui::timer::clock_text;

pub mod squaregg; // internal game board state

mod bar;
pub mod bot;
pub mod game_ui; // board with tiles - requires InternalGameState

mod finished;
pub mod playing;
mod pointers;
pub mod puzzle;
pub mod replay;
pub mod replay_bar;
mod scrubber;
pub mod session;
pub mod starting;
mod team_stats;
pub mod versus;
pub mod view;

pub fn game_plugin(app: &mut App) {
    let session = Session::solo(random_map());
    app.add_sub_state::<GameState>()
        .insert_resource(InternalGameState(Squaregg::from_round(&session.round)))
        .insert_resource(session)
        .add_plugins((
            bar::bar_plugin,
            bot::bot_plugin,
            game_ui::game_ui_plugin,
            pointers::pointers_plugin,
            puzzle::puzzle_plugin,
            replay::replay_plugin,
            replay_bar::replay_bar_plugin,
            scrubber::scrubber_plugin,
            versus::versus_plugin,
            view::view_plugin,
            team_stats::team_stats_plugin,
        ))
        .add_systems(OnEnter(GameState::Starting), new_round)
        .add_plugins((starting::starting_plugin, finished::finished_plugin))
        .add_systems(
            Update,
            // while a control is being changed, every key and button belongs to that
            open_menu.run_if(not(resource_exists::<Rebinding>)),
        );
}

/// There is none of these in the menu.
#[derive(Clone, Copy, Default, Eq, PartialEq, Debug, Hash, SubStates)]
#[source(SystemState = SystemState::Game)]
pub enum GameState {
    #[default]
    Starting,
    Playing,
    Finished,
}

#[derive(Resource)]
pub struct InternalGameState(Squaregg);

pub fn new_round(
    session: Res<Session>,
    playback: Res<Playback>,
    mut internal_game_state: ResMut<InternalGameState>,
) {
    internal_game_state.0 = match session.mode {
        Mode::Replay(_) => playback.beginning(),
        _ => Squaregg::from_round(&session.round),
    };
}

/// With Escape, or with a gamepad's start button. From the results Escape goes home.
fn open_menu(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    game_state: Option<Res<State<GameState>>>,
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

    match (game_state.as_deref().map(State::get), menu_state.get()) {
        (Some(GameState::Finished), MenuState::Disabled) | (None, _) if escape => {
            commands.run_system_cached(go_home);
        }
        (Some(_), MenuState::InRound) => next_menu_state.set(MenuState::Disabled),
        (Some(_), _) => next_menu_state.set(MenuState::InRound),
        (None, _) => {}
    }
}

/// To the main menu, from anywhere.
pub fn go_home(
    mut system_state: ResMut<NextState<SystemState>>,
    mut versus: ResMut<versus::Status>,
) {
    // or the menu would say again that the connection failed
    if matches!(*versus, versus::Status::Failed(_)) {
        *versus = versus::Status::Offline;
    }
    system_state.set(SystemState::Menu);
}
