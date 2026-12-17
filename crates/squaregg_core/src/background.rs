//! The eggs behind every screen: a tilted, repeating pattern with a wave running through it, in
//! which every now and then an egg bounces.

use std::f32::consts::TAU;

use bevy::{prelude::*, window::PrimaryWindow};
use rand::RngExt;

use crate::{
    eggs::{relative_size, EggImages, NUMBERS},
    menu::settings::GameConfig,
    SystemState,
};

pub fn background_plugin(app: &mut App) {
    app.add_systems(
        Update,
        (
            spawn_pattern.run_if(resource_added::<EggImages>),
            (fit_to_window, move_eggs, dim),
        )
            .chain(),
    );
}

/// The root of all the eggs. Tilting this tilts the direction of the wave with them.
#[derive(Component)]
struct Pattern;

#[derive(Component)]
struct PatternEgg {
    /// Where the egg is when nothing moves it.
    rest: Vec2,
    /// Seconds until it bounces, which go below zero while it does.
    bounce_in: f32,
}

/// Goes behind text and tiles that would be hard to read on top of the eggs.
pub const PANEL_COLOR: Color = Color::srgba(0.1, 0.1, 0.11, 0.92);

/// Covers the eggs in the colour of the background, so that they don't distract.
#[derive(Component)]
struct Dim;

/// Eggs per side. The pattern grows with the window, so there are never more than this.
const SIDE: i32 = 18;
const SPACING: f32 = 90.;
const EGG_SIZE: f32 = 64.;
const TILT_DEGREES: f32 = -30.;

const WAVE_HEIGHT: f32 = 26.;
const WAVE_LENGTH: f32 = 7. * SPACING;
const WAVE_SECONDS: f32 = 5.;

const BOUNCE_HEIGHT: f32 = 48.;
const BOUNCE_SECONDS: f32 = 0.9;
const SECONDS_BETWEEN_BOUNCES: std::ops::Range<f32> = 0.5..9.;

const MENU_DIM: f32 = 0.6;
/// The eggs on the board have to stand out from these.
const GAME_DIM: f32 = 0.88;

/// Behind everything on the board.
const Z: f32 = -100.;

fn spawn_pattern(
    mut commands: Commands,
    eggs: Res<EggImages>,
    config: Res<GameConfig>,
    clear_color: Res<ClearColor>,
) {
    let mut rng = rand::rng();
    commands
        .spawn((Pattern, Transform::default(), Visibility::default()))
        .with_children(|pattern| {
            for row in 0..SIDE {
                for col in 0..SIDE {
                    // every row continues the count a few numbers further on
                    let number = (col + row * 4) % NUMBERS + 1;
                    let middle = (SIDE - 1) as f32 / 2.;
                    let shift = if row % 2 == 0 { -0.25 } else { 0.25 };
                    let rest = Vec2::new(col as f32 - middle + shift, row as f32 - middle);

                    pattern
                        .spawn((
                            PatternEgg {
                                rest: rest * SPACING,
                                bounce_in: rng.random_range(SECONDS_BETWEEN_BOUNCES),
                            },
                            eggs.sprite(number, EGG_SIZE * relative_size(number)),
                        ))
                        .with_child((
                            Text2d::new(number.to_string()),
                            TextFont {
                                font_size: FontSize::Px(28.),
                                ..default()
                            },
                            TextColor(config.tile_text_color),
                            Transform::from_xyz(0., -3., 1.),
                        ));
                }
            }
        });

    commands.spawn((
        Dim,
        Sprite::from_color(clear_color.0.with_alpha(MENU_DIM), Vec2::ONE),
        Transform::from_xyz(0., 0., Z + 2.),
    ));
}

fn fit_to_window(
    window: Single<&Window, With<PrimaryWindow>>,
    mut pattern: Single<&mut Transform, (With<Pattern>, Without<Dim>)>,
    mut dim: Single<&mut Transform, (With<Dim>, Without<Pattern>)>,
) {
    // However it is tilted, a square as wide as the window's diagonal covers the window. The outer
    // eggs don't count, as the wave moves them.
    let covered = (SIDE - 2) as f32 * SPACING;
    let scale = window.size().length() / covered;

    **pattern = Transform::from_xyz(0., 0., Z)
        .with_rotation(Quat::from_rotation_z(TILT_DEGREES.to_radians()))
        .with_scale(Vec3::new(scale, scale, 1.));
    dim.scale = window.size().extend(1.);
}

fn move_eggs(time: Res<Time>, mut eggs: Query<(&mut Transform, &mut PatternEgg)>) {
    let mut rng = rand::rng();
    let cycles = time.elapsed_secs_wrapped() / WAVE_SECONDS;

    for (mut transform, mut egg) in &mut eggs {
        egg.bounce_in -= time.delta_secs();
        if egg.bounce_in < -BOUNCE_SECONDS {
            egg.bounce_in = rng.random_range(SECONDS_BETWEEN_BOUNCES);
        }

        let phase = TAU * (egg.rest.x / WAVE_LENGTH - cycles);
        let height = bounce_height((-egg.bounce_in / BOUNCE_SECONDS).max(0.));
        let up = WAVE_HEIGHT * phase.sin() + BOUNCE_HEIGHT * height;
        transform.translation = (egg.rest + Vec2::Y * up).extend(0.);
        // the eggs lean along with the slope they are on, and stretch while they are in the air
        transform.rotation = Quat::from_rotation_z(0.25 * phase.cos());
        transform.scale = Vec3::new(1. - 0.1 * height, 1. + 0.1 * height, 1.);
    }
}

/// A high bounce and then a lower one, as `progress` goes from 0 to 1.
fn bounce_height(progress: f32) -> f32 {
    const SECOND: f32 = 0.65;
    let (progress, top) = if progress < SECOND {
        (progress / SECOND, 1.)
    } else {
        ((progress - SECOND) / (1. - SECOND), 0.3)
    };
    top * 4. * progress * (1. - progress)
}

fn dim(time: Res<Time>, state: Res<State<SystemState>>, mut dim: Single<&mut Sprite, With<Dim>>) {
    let target = match state.get() {
        SystemState::Game => GAME_DIM,
        _ => MENU_DIM,
    };
    let mut alpha = dim.color.alpha();
    alpha.smooth_nudge(&target, 6., time.delta_secs());
    dim.color.set_alpha(alpha);
}
