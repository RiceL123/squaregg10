//! Playing a map by its number, or from a link such as `#/maps/123456`.

use bevy::{input_focus::AutoFocus, prelude::*, ui_widgets::Activate};

use crate::{
    button::{spawn_button, BUTTON_SIZE},
    despawn_screen,
    game::session::Session,
    layout::Touchscreen,
    SystemState,
};

use super::{
    number::{spawn_number_screen, Number},
    MenuButtonAction, MenuState,
};

pub fn maps_plugin(app: &mut App) {
    app.init_resource::<MapToShow>()
        .add_systems(OnEnter(MenuState::Maps), maps_setup)
        .add_systems(OnExit(MenuState::Maps), despawn_screen::<OnMapsScreen>)
        .add_observer(play_map);
}

/// The one from a link, until it has been shown.
#[derive(Resource, Default)]
pub struct MapToShow(pub Option<u32>);

#[derive(Component)]
struct OnMapsScreen;

#[derive(Component)]
struct PlayMapButton;

fn maps_setup(
    mut commands: Commands,
    session: Res<Session>,
    touchscreen: Res<Touchscreen>,
    mut linked: ResMut<MapToShow>,
) {
    let map = linked.0.take().unwrap_or(session.round.map);
    let how = if touchscreen.0 { "Tap" } else { "Type" };
    let explanation = format!(
        "{how} a number to change it.\n\
        The same number is the same map for everyone, so take one from a friend\n\
        and beat their score."
    );
    let buttons = |parent: &mut ChildSpawnerCommands<'_>| {
        let play = (PlayMapButton, AutoFocus);
        spawn_button(parent, play, BUTTON_SIZE, "Play this map");
        spawn_button(
            parent,
            MenuButtonAction::MainMenu,
            BUTTON_SIZE,
            "Back To Menu",
        );
    };
    spawn_number_screen(
        &mut commands,
        OnMapsScreen,
        touchscreen.0,
        ("Map", map),
        explanation,
        buttons,
    );
}

fn play_map(
    activate: On<Activate>,
    button: Query<(), With<PlayMapButton>>,
    number: Query<&Number>,
    mut session: ResMut<Session>,
    mut menu_state: ResMut<NextState<MenuState>>,
    mut system_state: ResMut<NextState<SystemState>>,
) {
    if !button.contains(activate.entity) {
        return;
    }
    if let Some(map) = number.iter().find_map(Number::get) {
        *session = Session::solo(map);
        menu_state.set(MenuState::Disabled);
        system_state.set(SystemState::Game);
    }
}
