use bevy::{prelude::*, sprite::Anchor};

use crate::{
    appearance::Appearance,
    game::{
        session::{map_name, Session},
        view::HudPosition,
        InternalGameState,
    },
    SystemState,
};

use super::{hud_buttons, HUD_HEIGHT};

pub fn score_plugin(app: &mut App) {
    app.add_systems(OnEnter(SystemState::Game), score_setup)
        .add_systems(
            Update,
            (show_score, show_map, hide_map).run_if(in_state(SystemState::Game)),
        );
}

#[derive(Component)]
#[require(DespawnOnExit::<SystemState>(SystemState::Game))]
struct ScoreText;

#[derive(Component)]
#[require(DespawnOnExit::<SystemState>(SystemState::Game))]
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
            offset: Vec2::new(hud_buttons::WIDTH, HUD_HEIGHT),
            stretch: None,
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
            stretch: None,
        },
    ));
}

fn show_map(session: Res<Session>, mut text: Single<&mut Text2d, With<MapText>>) {
    if session.is_changed() || text.is_added() {
        text.0 = format!("Map {}", map_name(session.round.map));
    }
}

fn hide_map(appearance: Res<Appearance>, mut map: Single<&mut Visibility, With<MapText>>) {
    map.set_if_neq(match appearance.map_number {
        true => Visibility::Inherited,
        false => Visibility::Hidden,
    });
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
