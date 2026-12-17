use bevy::{input_focus::AutoFocus, prelude::*, ui_widgets::Activate};

use crate::{
    background::PANEL_COLOR,
    button::{button_list, spawn_button, BUTTON_SIZE},
    despawn_screen,
    game::{
        replay::{Playback, SavedReplays},
        session::{map_name, Session},
    },
    SystemState,
};

use super::{MenuButtonAction, MenuState};

pub fn replays_plugin(app: &mut App) {
    app.add_systems(OnEnter(MenuState::Replays), replays_setup)
        .add_systems(
            OnExit(MenuState::Replays),
            despawn_screen::<OnReplaysScreen>,
        )
        .add_observer(watch_replay);
}

#[derive(Component)]
struct OnReplaysScreen;

/// With the position in the list of saved replays.
#[derive(Component)]
struct ReplayButton(usize);

const ROW_SIZE: Vec2 = Vec2::new(440., 62.);
const GAP: f32 = 15.;

fn replays_setup(mut commands: Commands, saved: Res<SavedReplays>) {
    let replays = saved.load();
    commands
        .spawn((
            OnReplaysScreen,
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(GAP),
                padding: UiRect::horizontal(Val::Px(20.)),
                height: Val::Percent(100.),
                width: Val::Percent(100.),
                ..default()
            },
        ))
        .with_children(|parent| {
            let back = (MenuButtonAction::MainMenu, AutoFocus);
            spawn_button(parent, back, BUTTON_SIZE, "Back To Menu");
            parent.spawn((
                Text::new(match replays.is_empty() {
                    true => "Every round you finish is saved here",
                    false => "Your last rounds, newest first",
                }),
                TextLayout::justify(Justify::Center),
                BackgroundColor(PANEL_COLOR),
                Node {
                    padding: UiRect::axes(Val::Px(20.), Val::Px(10.)),
                    ..default()
                },
            ));
            if replays.is_empty() {
                return;
            }
            parent
                .spawn(button_list(replays.len(), GAP))
                .with_children(|list| {
                    for (index, replay) in replays.iter().enumerate() {
                        let map = map_name(replay.start.map);
                        let text = format!("Score: {} on map {map}", replay.score);
                        spawn_button(list, ReplayButton(index), ROW_SIZE, text);
                    }
                });
        });
}

fn watch_replay(
    activate: On<Activate>,
    buttons: Query<&ReplayButton>,
    saved: Res<SavedReplays>,
    mut playback: ResMut<Playback>,
    mut session: ResMut<Session>,
    mut menu_state: ResMut<NextState<MenuState>>,
    mut system_state: ResMut<NextState<SystemState>>,
) {
    let Ok(ReplayButton(index)) = buttons.get(activate.entity) else {
        return;
    };
    if let Some(recording) = saved.load().into_iter().nth(*index) {
        playback.watch(recording, &mut session);
        menu_state.set(MenuState::Disabled);
        system_state.set(SystemState::Game);
    }
}
