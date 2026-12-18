use bevy::{prelude::*, sprite::Anchor};

use crate::{
    appearance::Appearance,
    game::{
        puzzle::short_name,
        session::{map_name, Mode, Session},
        team_stats::TeamStats,
        view::HudPosition,
        InternalGameState,
    },
    layout::Layout,
    SystemState,
};

use super::{hud_buttons::BesideButtons, HUD_HEIGHT};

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

/// The map is beside the clock, which leaves enough room for the score on a narrow screen.
const CLOCK_WIDTH: f32 = 90.;

fn score_setup(mut commands: Commands) {
    commands.spawn((
        ScoreText,
        BesideButtons,
        Text2d::default(),
        TextFont {
            font_size: FontSize::Px(28.),
            ..default()
        },
        Anchor::CENTER_LEFT,
        HudPosition {
            side: -1.,
            offset: Vec2::new(0., HUD_HEIGHT),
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
        HudPosition {
            side: 1.,
            offset: Vec2::new(-CLOCK_WIDTH, HUD_HEIGHT),
            stretch: None,
        },
    ));
}

fn show_map(
    session: Res<Session>,
    layout: Res<Layout>,
    text: Single<(&mut Text2d, &mut HudPosition), With<MapText>>,
) {
    let (mut text, mut position) = text.into_inner();
    if session.is_changed() || layout.is_changed() || text.is_added() {
        let map = map_name(session.round.map);
        (text.0, position.offset.x) = match session.mode.puzzle() {
            // there is no clock
            Some(id) => (short_name(id), 0.),
            // a replay has one more button, and a phone held upright no more room
            None if layout.portrait && matches!(session.mode, Mode::Replay(_)) => {
                (map, -CLOCK_WIDTH)
            }
            None => (format!("Map {map}"), -CLOCK_WIDTH),
        };
    }
}

fn hide_map(appearance: Res<Appearance>, mut map: Single<&mut Visibility, With<MapText>>) {
    map.set_if_neq(match appearance.map_number {
        true => Visibility::Inherited,
        false => Visibility::Hidden,
    });
}

fn show_score(
    session: Res<Session>,
    internal_game_state: Res<InternalGameState>,
    team: Res<TeamStats>,
    mut text: Single<&mut Text2d, With<ScoreText>>,
) {
    let score = match session.mode {
        // the points of the others are theirs
        Mode::Versus => team.own_points(),
        _ => internal_game_state.0.score,
    };
    let score = match session.mode.puzzle() {
        Some(id) => format!("Score: {score}/{}", id.puzzle().goal),
        None => format!("Score: {score}"),
    };
    if text.0 != score {
        text.0 = score;
    }
}
