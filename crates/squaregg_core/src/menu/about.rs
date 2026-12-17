use bevy::{input_focus::AutoFocus, prelude::*};

use crate::{
    background::PANEL_COLOR,
    button::{spawn_button, BUTTON_SIZE},
    despawn_screen,
};

use super::{MenuButtonAction, MenuState};

pub fn about_plugin(app: &mut App) {
    app.add_systems(OnEnter(MenuState::About), about_setup)
        .add_systems(
            OnExit(MenuState::About),
            despawn_screen::<OnAboutMenuScreen>,
        );
}

#[derive(Component)]
struct OnAboutMenuScreen;

fn about_setup(mut commands: Commands) {
    commands
        .spawn((OnAboutMenuScreen, background()))
        .with_children(|parent| {
            let back = (MenuButtonAction::MainMenu, AutoFocus);
            spawn_button(parent, back, BUTTON_SIZE, "Back To Menu");
            parent
                .spawn((
                    BackgroundColor(PANEL_COLOR),
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(20.),
                        padding: UiRect::all(Val::Px(20.)),
                        ..default()
                    },
                ))
                .with_children(|credits| {
                    for thing in ["Game", "Art", "Music"] {
                        credits.spawn((
                            Text::new(format!("{thing} by RiceL123!!! WHoooo!! the goat!!")),
                            TextLayout::justify(Justify::Center),
                        ));
                    }
                });
        });
}

fn background() -> (Node, ZIndex, BackgroundColor) {
    (
        Node {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(20.),
            padding: UiRect::horizontal(Val::Px(20.)),
            height: Val::Percent(100.),
            width: Val::Percent(100.),

            ..Default::default()
        },
        ZIndex(i32::MIN),
        BackgroundColor(Color::srgba(0., 0.2, 0.2, 0.0)),
    )
}
