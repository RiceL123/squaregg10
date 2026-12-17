use bevy::{prelude::*, sprite::Anchor};

use crate::{
    despawn_screen,
    game::{
        session::{map_name, Session},
        view::HudPosition,
        InternalGameState,
    },
    SystemState,
};

use super::{menu_button, HUD_HEIGHT};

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

fn score_setup(mut commands: Commands) {
    commands.spawn((
        ScoreText,
        Text2d::default(),
        TextFont {
            font_size: FontSize::Px(28.),
            ..default()
        },
        Anchor::CENTER_LEFT,
        HudPosition {
            side: -1.,
            offset: Vec2::new(menu_button::WIDTH, HUD_HEIGHT),
            stretch: false,
        },
    ));
    commands.spawn((
        MapText,
        Text2d::default(),
        TextFont {
            font_size: FontSize::Px(20.),
            ..default()
        },
        TextColor(Color::srgb(0.6, 0.6, 0.62)),
        Anchor::CENTER_RIGHT,
        // beside the clock, which leaves enough room for the score on a narrow screen
        HudPosition {
            side: 1.,
            offset: Vec2::new(-90., HUD_HEIGHT),
            stretch: false,
        },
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
