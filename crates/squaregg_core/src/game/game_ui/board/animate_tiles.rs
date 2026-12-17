use bevy::{prelude::*, time::Stopwatch};
use rand::random;

use crate::game::{
    squaregg::{COLS, ROWS},
    GameState,
};

use super::{Tile, FLYING_Z, NUMBER_Z};

pub fn animate_plugin(app: &mut App) {
    app.add_systems(Update, animate_tiles.run_if(in_state(GameState::Playing)))
        .add_systems(Update, begin_tile_animation)
        .add_message::<StartTileAnimationEvent>();
}

const GRAVITY: f32 = 2000.;
const GROWTH: f32 = 0.6; // scale gained per second

#[derive(Message)]
pub struct StartTileAnimationEvent(pub Vec<(Entity, Transform)>);

#[derive(Component)] // (stopwatch, x-velocity, y-velocity, x_start, y_start)
pub struct TileAnimating {
    stopwatch: Stopwatch,
    x_velocity: f32,
    y_velocity: f32,
    x_start: f32,
    y_start: f32,
}

pub fn begin_tile_animation(
    mut ev_reader: MessageReader<StartTileAnimationEvent>,
    mut commands: Commands,
) {
    for event in ev_reader.read() {
        event.0.iter().for_each(|(e, t)| {
            // a tile that popped just as the round ended is already gone
            commands.entity(*e).try_insert(TileAnimating {
                stopwatch: Stopwatch::new(),
                x_velocity: (random::<f32>() - 0.5) * 1200.,
                y_velocity: random::<f32>() * 1200.,
                x_start: t.translation.x,
                y_start: t.translation.y,
            });
        });
    }
}

fn animate_tiles(
    mut commands: Commands,
    time: Res<Time>,
    mut sprite_query: Query<(&mut TileAnimating, &mut Transform, Entity, &Tile)>,
    window: Query<&Window>,
) {
    for (mut tile_animating, mut transform, entity, tile) in &mut sprite_query {
        tile_animating.stopwatch.tick(time.delta());

        let t = tile_animating.stopwatch.elapsed_secs();

        // x = x0 + v * t
        transform.translation.x = tile_animating.x_start + tile_animating.x_velocity * t;

        // y = y0 + v * t - g * (t ^ 2) / 2
        transform.translation.y =
            tile_animating.y_start + tile_animating.y_velocity * t - GRAVITY * t.powi(2) / 2.;

        transform.scale = Vec2::splat(1. + GROWTH * t).extend(1.);

        if let Ok(window) = window.single() {
            let x_bounds = window.width() / 2.;
            let y_bounds = window.height() / 2.;

            if transform.translation.y < -y_bounds
                || transform.translation.x > x_bounds
                || transform.translation.x < -x_bounds
            {
                commands.entity(entity).despawn();
            }
        } else {
            commands.entity(entity).despawn();
        };

        // above the board, and far enough apart for every number to stay with its own egg
        transform.translation.z = FLYING_Z + tile.depth() * 2. * NUMBER_Z * (ROWS * COLS) as f32;
    }
}
