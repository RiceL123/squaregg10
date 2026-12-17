use bevy::{input_focus::AutoFocus, prelude::*};

use crate::button::{button_columns, spawn_back_button, spawn_button, BUTTON_SIZE};

use super::{title::title, MenuButtonAction, MenuState};

pub fn settings_plugin(app: &mut App) {
    app.add_systems(OnEnter(MenuState::Settings), setup)
        .insert_resource(GameConfig::default());
}

#[derive(Resource, Debug)]
pub struct GameConfig {
    pub tile_size: f32,
    pub tile_gap: f32,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            tile_size: 40.,
            tile_gap: 5.,
        }
    }
}

fn setup(mut commands: Commands) {
    commands
        .spawn((
            DespawnOnExit(MenuState::Settings),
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
        .with_children(|screen| {
            screen.spawn(title("Settings"));
            screen
                .spawn(button_columns(3, 16., |_| 1))
                .with_children(|list| {
                    let appearance = (MenuButtonAction::Appearance, AutoFocus);
                    spawn_button(list, appearance, BUTTON_SIZE, "Appearance");
                    let controls = MenuButtonAction::Controls;
                    spawn_button(list, controls, BUTTON_SIZE, "Controls");
                    spawn_back_button(list, MenuButtonAction::MainMenu);
                });
        });
}
