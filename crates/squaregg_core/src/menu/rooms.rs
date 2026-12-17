//! Going to another co-op room by its number.

use bevy::{input_focus::AutoFocus, prelude::*, ui_widgets::Activate};

use crate::{
    button::{button_list, spawn_button, COMPACT_BUTTON_SIZE},
    despawn_screen,
    game::coop::{CurrentRoom, NextRoom, RoomChoice},
    layout::Touchscreen,
};

use super::{
    number::{spawn_number_screen, Number},
    MenuState,
};

pub fn rooms_plugin(app: &mut App) {
    app.add_systems(OnEnter(MenuState::Rooms), rooms_setup)
        .add_systems(OnExit(MenuState::Rooms), despawn_screen::<OnRoomsScreen>)
        .add_observer(change_room);
}

#[derive(Component)]
struct OnRoomsScreen;

#[derive(Component)]
enum RoomButton {
    Join,
    /// The one that everyone on this network gets by themselves.
    Network,
    Back,
}

fn rooms_setup(mut commands: Commands, room: Res<CurrentRoom>, touchscreen: Res<Touchscreen>) {
    let how = if touchscreen.0 { "Tap" } else { "Type" };
    let explanation = format!(
        "{how} the number that a friend sees in their lobby.\n\
        Everyone with the same number plays together."
    );
    let buttons = |parent: &mut ChildSpawnerCommands<'_>| {
        // with the pad above them, they don't all fit below each other on a phone on its side
        parent.spawn(button_list(3, 16.)).with_children(|list| {
            let join = (RoomButton::Join, AutoFocus);
            spawn_button(list, join, COMPACT_BUTTON_SIZE, "Join this room");
            let network = RoomButton::Network;
            spawn_button(list, network, COMPACT_BUTTON_SIZE, "My network's room");
            spawn_button(list, RoomButton::Back, COMPACT_BUTTON_SIZE, "Back");
        });
    };
    spawn_number_screen(
        &mut commands,
        OnRoomsScreen,
        touchscreen.0,
        ("Room", room.number().unwrap_or(0)),
        explanation,
        buttons,
    );
}

fn change_room(
    activate: On<Activate>,
    buttons: Query<&RoomButton>,
    number: Query<&Number>,
    mut next_room: ResMut<NextRoom>,
    mut menu_state: ResMut<NextState<MenuState>>,
) {
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    match button {
        RoomButton::Join => match number.iter().find_map(Number::get) {
            Some(number) => next_room.0 = Some(RoomChoice::Number(number)),
            None => return,
        },
        RoomButton::Network => next_room.0 = Some(RoomChoice::Network),
        RoomButton::Back => {}
    }
    menu_state.set(MenuState::Coop);
}
