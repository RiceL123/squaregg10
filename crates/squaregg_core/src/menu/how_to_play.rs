use bevy::{input_focus::AutoFocus, prelude::*};

use crate::{
    background::PANEL_COLOR,
    button::{spawn_button, BUTTON_SIZE},
    controls::{Action, Controls},
    despawn_screen,
    eggs::EggImages,
    game::{
        game_ui::{
            action_text::{AREA_COLOR, COMBO_COLOR},
            board::{PREV_AREA_COLOR, SELECTION_COLOR},
        },
        squaregg::combo_points,
    },
};

use super::{settings::GameConfig, MenuButtonAction, MenuState};

pub fn how_to_play_plugin(app: &mut App) {
    app.add_systems(OnEnter(MenuState::HowToPlay), how_to_play_setup)
        .add_systems(
            OnExit(MenuState::HowToPlay),
            despawn_screen::<OnHowToPlayScreen>,
        );
}

#[derive(Component)]
struct OnHowToPlayScreen;

#[derive(Clone, Copy)]
enum Cell {
    Egg(i32),
    Empty,
    /// Part of the area that was popped before.
    LastArea,
}

use Cell::*;

const CELL_SIZE: f32 = 50.;

fn how_to_play_setup(
    mut commands: Commands,
    eggs: Res<EggImages>,
    config: Res<GameConfig>,
    controls: Res<Controls>,
) {
    let key = |action| controls.get(action).key_name();
    let moving = match controls.moves_with_arrows() {
        true => "the arrow keys".to_string(),
        false => [Action::Up, Action::Left, Action::Down, Action::Right]
            .map(key)
            .join(", "),
    };
    let combo: Vec<_> = (1..=7).map(|n| combo_points(n).to_string()).collect();

    let sections: [(&[&[Cell]], &str, Color, String); 3] = [
        (
            &[&[Egg(3), Egg(2), Egg(5)]],
            "ADD UP TO 10",
            Color::WHITE,
            format!(
                "Select eggs that add up to 10 and they pop, for 1 point each. Drag over them, or \
                move with {moving}: {} starts and finishes a selection, {} cancels it.",
                key(Action::Select),
                key(Action::Cancel),
            ),
        ),
        (
            &[&[Empty, Empty, Egg(6)], &[Egg(4), Empty, Empty]],
            "AREA",
            AREA_COLOR,
            "1 more point for every square that the eggs span, also the empty ones. These two span \
            3 by 2 squares, which is +6. So eggs that are far apart are worth more."
                .to_string(),
        ),
        (
            &[&[Egg(8), LastArea, LastArea, Egg(2)]],
            "COMBO",
            COMBO_COLOR,
            format!(
                "The area that popped last stays yellow. Overlap it with the next one for a combo, \
                and keep going: +{}... A pop that doesn't overlap ends it.",
                combo.join(", +"),
            ),
        ),
    ];

    commands
        .spawn((
            OnHowToPlayScreen,
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(20.),
                height: Val::Percent(100.),
                width: Val::Percent(100.),
                ..default()
            },
        ))
        .with_children(|parent| {
            let back = (MenuButtonAction::MainMenu, AutoFocus);
            spawn_button(parent, back, BUTTON_SIZE, "Back To Menu");
            parent
                .spawn((
                    BackgroundColor(PANEL_COLOR),
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(28.),
                        padding: UiRect::all(Val::Px(28.)),
                        max_width: Val::Percent(94.),
                        ..default()
                    },
                ))
                .with_children(|panel| {
                    for (example, title, color, text) in sections {
                        panel
                            .spawn(Node {
                                align_items: AlignItems::Center,
                                column_gap: Val::Px(28.),
                                ..default()
                            })
                            .with_children(|section| {
                                spawn_example(section, example, &eggs, &config);
                                spawn_explanation(section, title, color, text);
                            });
                    }
                });
        });
}

fn spawn_explanation(
    section: &mut ChildSpawnerCommands<'_>,
    title: &str,
    color: Color,
    text: String,
) {
    let font = |size| TextFont {
        font_size: FontSize::Px(size),
        ..default()
    };
    section
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(6.),
            width: Val::Px(660.),
            flex_shrink: 1.,
            ..default()
        })
        .with_children(|explanation| {
            explanation.spawn((Text::new(title), TextColor(color), font(24.)));
            explanation.spawn((Text::new(text), font(18.)));
        });
}

/// A selected piece of the board.
fn spawn_example(
    section: &mut ChildSpawnerCommands<'_>,
    rows: &[&[Cell]],
    eggs: &EggImages,
    config: &GameConfig,
) {
    let square = || Node {
        width: Val::Px(CELL_SIZE),
        height: Val::Px(CELL_SIZE),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };

    section
        // as wide as the widest one, so that the explanations line up
        .spawn(Node {
            width: Val::Px(4. * CELL_SIZE),
            justify_content: JustifyContent::Center,
            flex_shrink: 0.,
            ..default()
        })
        .with_children(|middle| {
            middle
                .spawn((
                    BackgroundColor(SELECTION_COLOR),
                    Node {
                        flex_direction: FlexDirection::Column,
                        ..default()
                    },
                ))
                .with_children(|column| {
                    for row in rows {
                        column.spawn(Node::default()).with_children(|line| {
                            for cell in *row {
                                match *cell {
                                    Egg(number) => {
                                        line.spawn((square(), eggs.image_node(number))).with_child(
                                            (
                                                Text::new(number.to_string()),
                                                TextColor(config.tile_text_color),
                                            ),
                                        );
                                    }
                                    Empty => {
                                        line.spawn(square());
                                    }
                                    LastArea => {
                                        line.spawn((square(), BackgroundColor(PREV_AREA_COLOR)));
                                    }
                                }
                            }
                        });
                    }
                });
        });
}
