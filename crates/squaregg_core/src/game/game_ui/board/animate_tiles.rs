use bevy::{prelude::*, time::Stopwatch};
use rand::random;

use crate::game::{
    squaregg::{COLS, ROWS},
    view::View,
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

#[derive(Component)]
pub struct TileAnimating {
    stopwatch: Stopwatch,
    velocity: Vec2,
    start: Vec2,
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
                velocity: Vec2::new(random::<f32>() - 0.5, random()) * 1200.,
                start: t.translation.xy(),
            });
        });
    }
}

fn animate_tiles(
    mut commands: Commands,
    time: Res<Time>,
    mut sprite_query: Query<(&mut TileAnimating, &mut Transform, Entity, &Tile)>,
    view: Res<View>,
) {
    for (mut tile_animating, mut transform, entity, tile) in &mut sprite_query {
        tile_animating.stopwatch.tick(time.delta());

        let t = tile_animating.stopwatch.elapsed_secs();

        // p = p0 + v * t - g * (t ^ 2) / 2, where down is down on the screen
        let moved = tile_animating.velocity * t - Vec2::Y * GRAVITY * t.powi(2) / 2.;
        let position = view.to_screen(tile_animating.start) + moved;
        transform.translation = view.to_world(position).extend(0.);
        transform.rotation = view.upright;
        transform.scale = Vec2::splat(1. + GROWTH * t).extend(1.);

        // the board isn't always right in the middle of the screen, so wait until it's well outside
        let bounds = view.size / 2. + 100.;
        if position.y < -bounds.y || position.x.abs() > bounds.x {
            commands.entity(entity).despawn();
        }

        // above the board, and far enough apart for every number to stay with its own egg
        transform.translation.z = FLYING_Z + tile.depth() * 2. * NUMBER_Z * (ROWS * COLS) as f32;
    }
}
