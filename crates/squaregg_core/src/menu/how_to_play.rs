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
    layout::{Arranged, Layout, Touchscreen},
};

use super::{MenuButtonAction, MenuState};

pub fn how_to_play_plugin(app: &mut App) {
    app.add_systems(OnEnter(MenuState::HowToPlay), how_to_play_setup)
        .add_systems(
            OnExit(MenuState::HowToPlay),
            despawn_screen::<OnHowToPlayScreen>,
        );
}

#[derive(Component)]
struct OnHowToPlayScreen;

/// A piece of the board, with positions in cells from its top left.
struct Example {
    size: Vec2,
    /// A number, and where it is.
    eggs: &'static [(i32, Vec2)],
    selected: Rect,
    popped_before: Option<Rect>,
}

const fn cells(left: f32, top: f32, width: f32, height: f32) -> Rect {
    Rect {
        min: Vec2::new(left, top),
        max: Vec2::new(left + width, top + height),
    }
}

const ADD_UP: Example = Example {
    size: Vec2::new(3., 1.),
    eggs: &[
        (3, Vec2::new(0., 0.)),
        (2, Vec2::new(1., 0.)),
        (5, Vec2::new(2., 0.)),
    ],
    selected: cells(0., 0., 3., 1.),
    popped_before: None,
};
const AREA: Example = Example {
    size: Vec2::new(3., 2.),
    eggs: &[(6, Vec2::new(2., 0.)), (4, Vec2::new(0., 1.))],
    selected: cells(0., 0., 3., 2.),
    popped_before: None,
};
/// A cross of the last area and the next one.
const COMBO: Example = Example {
    size: Vec2::new(3., 3.),
    eggs: &[(8, Vec2::new(0., 1.)), (2, Vec2::new(2., 1.))],
    selected: cells(0., 1., 3., 1.),
    popped_before: Some(cells(1., 0., 1., 3.)),
};

const EXAMPLE_SIZE: Vec2 = Vec2::new(200., 108.);
const BIGGEST_CELL: f32 = 50.;
const WIDEST_PANEL: f32 = 944.;

fn how_to_play_setup(
    mut commands: Commands,
    eggs: Res<EggImages>,
    controls: Res<Controls>,
    touchscreen: Res<Touchscreen>,
) {
    let key = |action| controls.get(action).key_name();
    let moving = match controls.moves_with_arrows() {
        true => "the arrow keys".to_string(),
        false => [Action::Up, Action::Left, Action::Down, Action::Right]
            .map(key)
            .join(", "),
    };
    let select = match touchscreen.0 {
        true => "Drag over them, or tap two opposite corners. A second finger cancels the \
            selection."
            .to_string(),
        false => format!(
            "Drag over them, or click two opposite corners. Or move with {moving}: {} starts and \
            finishes a selection, {} cancels it.",
            key(Action::Select),
            key(Action::Cancel),
        ),
    };
    let combo: Vec<_> = (1..=7).map(|n| combo_points(n).to_string()).collect();

    let sections: [(Example, &str, Color, String); 3] = [
        (
            ADD_UP,
            "ADD UP TO 10",
            Color::WHITE,
            format!("Select eggs that add up to 10 and they pop, for 1 point each. {select}"),
        ),
        (
            AREA,
            "AREA",
            AREA_COLOR,
            "1 more point for every square that the eggs span, also the empty ones. These two span \
            3 by 2 squares, which is +6. So eggs that are far apart are worth more."
                .to_string(),
        ),
        (
            COMBO,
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
            Arranged::new(|layout| Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(if layout.is_phone() { 12. } else { 20. }),
                // percentages would let the text stretch the whole screen
                height: Val::Vh(100.),
                width: Val::Vw(100.),
                ..default()
            }),
        ))
        .with_children(|parent| {
            let back = (MenuButtonAction::MainMenu, AutoFocus);
            spawn_button(parent, back, BUTTON_SIZE, "Back To Menu");
            parent
                .spawn((BackgroundColor(PANEL_COLOR), Arranged::new(panel_node)))
                .with_children(|panel| {
                    for (example, title, color, text) in sections {
                        panel
                            .spawn(Arranged::new(section_node))
                            .with_children(|section| {
                                spawn_example(section, &example, &eggs);
                                spawn_explanation(section, title, color, text);
                            });
                    }
                });
        });
}

fn panel_node(layout: &Layout) -> Node {
    if !layout.is_phone() {
        return Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(28.),
            padding: UiRect::all(Val::Px(28.)),
            width: Val::Percent(94.),
            max_width: Val::Px(WIDEST_PANEL),
            ..default()
        };
    }
    Node {
        flex_direction: match layout.portrait {
            true => FlexDirection::Column,
            false => FlexDirection::Row,
        },
        row_gap: Val::Px(14.),
        column_gap: Val::Px(24.),
        padding: UiRect::all(Val::Px(16.)),
        width: Val::Percent(94.),
        ..default()
    }
}

/// An example with its explanation beside it, or below it on a phone.
fn section_node(layout: &Layout) -> Node {
    if !layout.is_phone() {
        return Node {
            align_items: AlignItems::Center,
            column_gap: Val::Px(28.),
            ..default()
        };
    }
    Node {
        flex_direction: FlexDirection::Column,
        align_items: AlignItems::Center,
        row_gap: Val::Px(6.),
        // sideways the three of them share the width
        flex_basis: match layout.portrait {
            true => Val::Auto,
            false => Val::Px(0.),
        },
        flex_grow: 1.,
        ..default()
    }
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
        .spawn(Arranged::new(|layout| Node {
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(6.),
            width: match layout.is_phone() {
                true => Val::Percent(100.),
                false => Val::Px(660.),
            },
            flex_shrink: 1.,
            ..default()
        }))
        .with_children(|explanation| {
            explanation.spawn((Text::new(title), TextColor(color), font(24.)));
            explanation.spawn((Text::new(text), font(18.)));
        });
}

fn spawn_example(section: &mut ChildSpawnerCommands<'_>, example: &Example, eggs: &EggImages) {
    let cell = BIGGEST_CELL.min(EXAMPLE_SIZE.y / example.size.y);
    let place = |area: Rect| Node {
        position_type: PositionType::Absolute,
        left: Val::Px(area.min.x * cell),
        top: Val::Px(area.min.y * cell),
        width: Val::Px(area.width() * cell),
        height: Val::Px(area.height() * cell),
        ..default()
    };

    section
        .spawn(Arranged::new(|layout| Node {
            // the same for all of them where they are in line, so that the explanations are too
            width: Val::Px(EXAMPLE_SIZE.x),
            height: match layout.is_low() {
                true => Val::Px(EXAMPLE_SIZE.y),
                false => Val::Auto,
            },
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            flex_shrink: 0.,
            ..default()
        }))
        .with_children(|middle| {
            middle
                .spawn(Node {
                    width: Val::Px(example.size.x * cell),
                    height: Val::Px(example.size.y * cell),
                    ..default()
                })
                .with_children(|board| {
                    if let Some(area) = example.popped_before {
                        board.spawn((place(area), BackgroundColor(PREV_AREA_COLOR)));
                    }
                    board.spawn((place(example.selected), BackgroundColor(SELECTION_COLOR)));
                    for (number, position) in example.eggs {
                        let area = cells(position.x, position.y, 1., 1.);
                        board.spawn((place(area), eggs.image_node(*number)));
                    }
                });
        });
}
