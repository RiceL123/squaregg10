use bevy::{input_focus::AutoFocus, prelude::*, ui_widgets::Activate};

use crate::{
    background::PANEL_COLOR,
    button::{spawn_button, spawn_row, BUTTON_SIZE},
    game::{
        puzzle::{puzzle_name, time_text},
        replay::{OpenedFrom, Playback, Recording, SavedReplays},
        session::{map_name, Session},
    },
    layout::{Arranged, Layout},
    SystemState,
};

use super::{
    title::{heading, title},
    MenuButtonAction, MenuState,
};

pub fn replays_plugin(app: &mut App) {
    app.add_systems(OnEnter(MenuState::Replays), replays_setup)
        .add_observer(watch_replay);
}

/// With the position among the saved ones.
#[derive(Component, Clone, Copy)]
enum ReplayButton {
    Round(usize),
    Puzzle(usize),
}

/// As low as it can be, as all of them have to fit on a phone held upright.
const ROW_SIZE: Vec2 = Vec2::new(400., 52.);

fn replays_setup(mut commands: Commands, saved: Res<SavedReplays>) {
    let rounds = saved
        .rounds()
        .into_iter()
        .enumerate()
        .map(|(index, round)| {
            let name = format!("Map {}", map_name(round.start.map));
            let score = format!("{} points", round.score);
            (ReplayButton::Round(index), name, score)
        });
    let puzzles = saved.puzzles().into_iter().enumerate();
    let puzzles = puzzles.filter_map(|(index, solve)| {
        let (id, effort) = solve.puzzle()?;
        let time = time_text(effort.seconds());
        Some((ReplayButton::Puzzle(index), puzzle_name(id), time))
    });
    let lists: [(&str, Vec<_>); 2] = [("Rounds", rounds.collect()), ("Puzzles", puzzles.collect())];
    let is_empty = lists.iter().all(|(_, replays)| replays.is_empty());
    let mut is_first = true;

    commands
        .spawn((
            DespawnOnExit(MenuState::Replays),
            Arranged::new(|layout| Node {
                padding: UiRect::horizontal(Val::Px(10.)),
                height: Val::Percent(100.),
                width: Val::Percent(100.),
                ..column(gap(layout))
            }),
        ))
        .with_children(|parent| {
            parent.spawn(title("Replays"));
            if is_empty {
                parent.spawn((
                    Text::new("Every round you finish and every\npuzzle you solve is saved here"),
                    TextLayout::justify(Justify::Center),
                    BackgroundColor(PANEL_COLOR),
                    Node {
                        padding: UiRect::axes(Val::Px(20.), Val::Px(6.)),
                        ..default()
                    },
                ));
            }
            parent
                .spawn(Arranged::new(beside_each_other))
                .with_children(|parent| {
                    for (kind, replays) in lists {
                        if replays.is_empty() {
                            continue;
                        }
                        let list = Arranged::new(|layout| column(gap(layout)));
                        parent.spawn(list).with_children(|list| {
                            list.spawn(heading(kind));
                            for (button, name, value) in replays {
                                // the newest one
                                if std::mem::take(&mut is_first) {
                                    spawn_row(list, (button, AutoFocus), row_size, name, value);
                                } else {
                                    spawn_row(list, button, row_size, name, value);
                                }
                            }
                        });
                    }
                });
            let back = MenuButtonAction::MainMenu;
            match is_empty {
                true => spawn_button(parent, (back, AutoFocus), BUTTON_SIZE, "Back"),
                false => spawn_button(parent, back, BUTTON_SIZE, "Back"),
            }
        });
}

fn row_size(layout: &Layout) -> Vec2 {
    Vec2::new(ROW_SIZE.x.min(layout.ui_size.x - 40.), ROW_SIZE.y)
}

fn gap(layout: &Layout) -> f32 {
    if layout.is_phone() {
        6.
    } else {
        12.
    }
}

fn column(gap: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        row_gap: Val::Px(gap),
        ..default()
    }
}

fn beside_each_other(layout: &Layout) -> Node {
    Node {
        flex_direction: match layout.portrait {
            true => FlexDirection::Column,
            false => FlexDirection::Row,
        },
        align_items: AlignItems::Start,
        row_gap: Val::Px(10.),
        column_gap: Val::Px(if layout.is_low() { 24. } else { 60. }),
        ..default()
    }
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
    let Ok(button) = buttons.get(activate.entity) else {
        return;
    };
    let nth = |replays: Vec<Recording>, index| replays.into_iter().nth(index);
    let recording = match *button {
        ReplayButton::Round(index) => nth(saved.rounds(), index),
        ReplayButton::Puzzle(index) => nth(saved.puzzles(), index),
    };
    if let Some(recording) = recording {
        playback.watch(recording, OpenedFrom::Replays, &mut session);
        menu_state.set(MenuState::Disabled);
        system_state.set(SystemState::Game);
    }
}
