//! Playing a map by its number, or from a link such as `#/maps/123456`.

use bevy::{input_focus::AutoFocus, prelude::*, ui_widgets::Activate};

use crate::{
    button::{button_list, spawn_button, COMPACT_BUTTON_SIZE},
    despawn_screen,
    game::session::Session,
    layout::Touchscreen,
    SystemState,
};

use super::{
    number::{spawn_number_screen, Number},
    watch_bot::BotMap,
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
enum MapButton {
    Play,
    WatchBot,
}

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
        // with the pad above them, they don't all fit below each other on a phone on its side
        parent.spawn(button_list(3, 16.)).with_children(|list| {
            let play = (MapButton::Play, AutoFocus);
            spawn_button(list, play, COMPACT_BUTTON_SIZE, "Play this map");
            let watch = MapButton::WatchBot;
            spawn_button(list, watch, COMPACT_BUTTON_SIZE, "Watch the bot");
            let back = MenuButtonAction::MainMenu;
            spawn_button(list, back, COMPACT_BUTTON_SIZE, "Back To Menu");
        });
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
    buttons: Query<&MapButton>,
    mut commands: Commands,
    number: Query<&Number>,
    mut session: ResMut<Session>,
    mut menu_state: ResMut<NextState<MenuState>>,
    mut system_state: ResMut<NextState<SystemState>>,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    let Some(map) = number.iter().find_map(Number::get) else {
        return;
    };
    match button {
        MapButton::Play => {
            *session = Session::solo(map);
            menu_state.set(MenuState::Disabled);
            system_state.set(SystemState::Game);
        }
        MapButton::WatchBot => {
            commands.insert_resource(BotMap(map));
            menu_state.set(MenuState::WatchBot);
        }
    }
}
