//! The menu on top of a round, or of its results. The clock doesn't wait for it: time to think would be
//! an unfair advantage. Only puzzles don't have one.

use bevy::{input_focus::AutoFocus, prelude::*};

use crate::{
    background::PANEL_COLOR,
    button::{button_list, spawn_button, GoesBack, BUTTON_SIZE},
    game::{
        clock_text,
        puzzle::puzzle_name,
        replay::Playback,
        replay_bar::Paused,
        session::{Mode, Session},
        GameState, InternalGameState,
    },
    SystemState,
};

use super::{MenuButtonAction, MenuState};

pub fn in_round_plugin(app: &mut App) {
    app.add_systems(OnEnter(MenuState::InRound), setup)
        .add_systems(OnEnter(GameState::Finished), close)
        .add_systems(
            Update,
            (
                cover_round.run_if(state_changed::<MenuState>),
                show_clock.run_if(in_state(SystemState::Game)),
            )
                .chain(),
        );
}

/// Stays while the player looks at one of the other screens.
#[derive(Component)]
struct RoundCover;

#[derive(Component)]
struct Clock;

const GAP: f32 = 10.;

const COVER_COLOR: Color = Color::srgba(0.07, 0.07, 0.08, 0.72);
/// Only when playing alone, like the next one: in versus it's everyone's round, and a replay has its
/// time bar.
const NEW_ROUND_BUTTONS: [(MenuButtonAction, &str); 2] = [
    (MenuButtonAction::Restart, "Restart"),
    (MenuButtonAction::NewMap, "New map"),
];
const PUZZLE_BUTTONS: [(MenuButtonAction, &str); 2] = [
    (MenuButtonAction::Restart, "Restart"),
    (MenuButtonAction::Puzzles, "All puzzles"),
];
const END_BUTTON: (MenuButtonAction, &str) = (MenuButtonAction::EndRound, "End round");
const BUTTONS: [(MenuButtonAction, &str); 4] = [
    (MenuButtonAction::HowToPlay, "How to play"),
    (MenuButtonAction::Skins, "Skins"),
    (MenuButtonAction::Settings, "Settings"),
    (MenuButtonAction::Home, "Home"),
];

fn setup(
    mut commands: Commands,
    session: Res<Session>,
    playback: Res<Playback>,
    game_state: Res<State<GameState>>,
) {
    // there is nothing to end during the countdown
    let end = (*game_state.get() == GameState::Playing).then_some(END_BUTTON);
    let is_over = *game_state.get() == GameState::Finished;
    let buttons: Vec<_> = match session.mode {
        Mode::Replay(_) => playback
            .way_back(is_over)
            .map(|text| (MenuButtonAction::LeaveReplay, text))
            .into_iter()
            .chain(BUTTONS)
            .collect(),
        // the results have the ones for another round
        _ if is_over => BUTTONS.to_vec(),
        Mode::Solo => NEW_ROUND_BUTTONS
            .into_iter()
            .chain(end)
            .chain(BUTTONS)
            .collect(),
        Mode::Puzzle(_) => PUZZLE_BUTTONS.into_iter().chain(BUTTONS).collect(),
        Mode::Versus => BUTTONS.to_vec(),
    };
    commands
        .spawn((
            DespawnOnExit(MenuState::InRound),
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(16.),
                height: Val::Vh(100.),
                width: Val::Vw(100.),
                ..default()
            },
        ))
        .with_children(|screen| {
            if !is_over {
                screen.spawn((
                    Clock,
                    Text::default(),
                    BackgroundColor(PANEL_COLOR),
                    Node {
                        padding: UiRect::axes(Val::Px(16.), Val::Px(8.)),
                        ..default()
                    },
                ));
            }
            screen
                .spawn(button_list(1 + buttons.len(), GAP))
                .with_children(|list| {
                    let resume = (MenuButtonAction::Resume, AutoFocus, GoesBack);
                    let text = if is_over { "Back to results" } else { "Resume" };
                    spawn_button(list, resume, BUTTON_SIZE, text);
                    for (action, text) in buttons {
                        spawn_button(list, action, BUTTON_SIZE, text);
                    }
                });
        });
}

/// The results take over when the round is over.
fn close(mut menu_state: ResMut<NextState<MenuState>>) {
    menu_state.set_if_different(MenuState::Disabled);
}

fn cover_round(
    mut commands: Commands,
    system_state: Res<State<SystemState>>,
    menu_state: Res<State<MenuState>>,
    covers: Query<Entity, With<RoundCover>>,
) {
    let open = *system_state.get() == SystemState::Game && *menu_state.get() != MenuState::Disabled;
    if !open {
        for cover in &covers {
            commands.entity(cover).despawn();
        }
        return;
    }
    if !covers.is_empty() {
        return;
    }

    commands.spawn((
        RoundCover,
        Node {
            position_type: PositionType::Absolute,
            height: Val::Vh(100.),
            width: Val::Vw(100.),
            ..default()
        },
        BackgroundColor(COVER_COLOR),
        GlobalZIndex(-1),
    ));
}

fn show_clock(
    session: Res<Session>,
    internal_game_state: Res<InternalGameState>,
    paused: Res<Paused>,
    clock: Option<Single<&mut Text, With<Clock>>>,
) {
    if let Some(mut clock) = clock {
        let time = clock_text(&internal_game_state);
        clock.set_if_neq(Text(match session.mode {
            Mode::Puzzle(id) => format!(
                "{}, {}: take your time",
                puzzle_name(id),
                id.puzzle().difficulty.name()
            ),
            Mode::Replay(Some(id)) => format!("How you solved {}", puzzle_name(id)),
            _ if paused.0 => format!("Paused at {time}"),
            _ => format!("The clock keeps running! {time}"),
        }));
    }
}
