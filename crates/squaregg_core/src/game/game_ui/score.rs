use bevy::{prelude::*, sprite::Anchor};

use crate::{
    despawn_screen,
    game::{
        session::{map_name, Session},
        InternalGameState,
    },
    menu::settings::GameConfig,
    SystemState,
};

use super::{board::conversions::board_size, HUD_HEIGHT};

pub fn score_plugin(app: &mut App) {
    app.add_systems(OnEnter(SystemState::Game), score_setup)
        .add_systems(
            Update,
            (show_score, show_map).run_if(in_state(SystemState::Game)),
        )
        .add_systems(
            OnExit(SystemState::Game),
            (despawn_screen::<ScoreText>, despawn_screen::<MapText>),
        );
}

#[derive(Component)]
struct ScoreText;

#[derive(Component)]
struct MapText;

fn score_setup(mut commands: Commands, config: Res<GameConfig>) {
    let board = board_size(&config);
    commands.spawn((
        ScoreText,
        Text2d::default(),
        TextFont {
            font_size: FontSize::Px(28.),
            ..default()
        },
        Anchor::CENTER_LEFT,
        Transform::from_xyz(-board.x / 2., board.y / 2. + HUD_HEIGHT, 0.),
    ));
    commands.spawn((
        MapText,
        Text2d::default(),
        TextFont {
            font_size: FontSize::Px(20.),
            ..default()
        },
        TextColor(Color::srgb(0.6, 0.6, 0.62)),
        Transform::from_xyz(0., board.y / 2. + HUD_HEIGHT, 0.),
    ));
}

fn show_map(session: Res<Session>, mut text: Single<&mut Text2d, With<MapText>>) {
    if session.is_changed() || text.is_added() {
        text.0 = format!("Map {}", map_name(session.round.map));
    }
}

fn show_score(
    internal_game_state: Res<InternalGameState>,
    mut text: Single<&mut Text2d, With<ScoreText>>,
) {
    let score = format!("Score: {}", internal_game_state.0.score);
    if text.0 != score {
        text.0 = score;
    }
}
