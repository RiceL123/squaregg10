//! In a replay the time bar has a handle, which can be dragged to any moment of the round. As the bar
//! shows the time that's left, later is to the left.

use std::time::Duration;

use bevy::prelude::*;

use crate::{
    controls::{Action, ActionInput},
    despawn_screen,
    menu::{no_menu, MenuState},
};

use super::{
    game_ui::timer::{run_timer, BAR_ABOVE_BOARD},
    replay::GoTo,
    session::is_replay,
    squaregg::DURATION,
    view::{place_hud, HudPosition, Pressing, View},
    GameState, InternalGameState,
};

pub fn scrubber_plugin(app: &mut App) {
    app.init_resource::<Scrubber>()
        .add_systems(OnEnter(GameState::Playing), spawn_handle.run_if(is_replay))
        .add_systems(
            OnExit(GameState::Playing),
            (despawn_screen::<Handle>, let_go),
        )
        .add_systems(OnEnter(MenuState::InRound), let_go)
        .add_systems(
            Update,
            (
                (drag, skip)
                    .in_set(ScrubberSystems)
                    .before(run_timer)
                    .run_if(no_menu),
                show_handle.after(run_timer).before(place_hud),
            )
                .run_if(is_replay)
                .run_if(in_state(GameState::Playing)),
        );
}

/// Others that react to a click have to wait for these, as it could have been for the bar.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct ScrubberSystems;

#[derive(Resource, Default)]
pub struct Scrubber {
    /// How far from the handle's middle it's held, while it is.
    held: Option<f32>,
    /// Where it was dragged to last.
    x: f32,
}

/// The time stands still for as long as the handle is held.
pub fn is_scrubbing(scrubber: Res<Scrubber>) -> bool {
    scrubber.held.is_some()
}

#[derive(Component)]
struct Handle;

const RADIUS: f32 = 11.;
const OUTLINE: f32 = 3.;
const HELD_SCALE: f32 = 1.25;
const Z: f32 = 3.;
/// What belongs to the bar, from the upper edge of the board. A finger needs a lot more than the bar's
/// height, and there is more room below it than above.
const LOWEST: f32 = -22.;
const HIGHEST: f32 = 34.;

/// For every press of a key.
const SKIP: Duration = Duration::from_secs(5);
const REPEAT_DELAY: Duration = Duration::from_millis(300);
const REPEAT_INTERVAL: Duration = Duration::from_millis(80);

/// From the middle of the bar. At both ends the handle stays inside of it.
fn handle_x(time_left: f32, width: f32) -> f32 {
    (time_left - 0.5) * (width - 2. * RADIUS)
}

fn time_left_at(x: f32, width: f32) -> f32 {
    (x / (width - 2. * RADIUS) + 0.5).clamp(0., 1.)
}

fn spawn_handle(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    commands
        .spawn((
            Handle,
            Mesh2d(meshes.add(Circle::new(RADIUS))),
            MeshMaterial2d(materials.add(Color::WHITE)),
            Transform::from_xyz(0., 0., Z),
            HudPosition {
                side: 0.,
                offset: Vec2::Y * BAR_ABOVE_BOARD,
                stretch: false,
            },
        ))
        .with_child((
            Mesh2d(meshes.add(Circle::new(RADIUS + OUTLINE))),
            MeshMaterial2d(materials.add(Color::srgb(0.1, 0.1, 0.11))),
            Transform::from_xyz(0., 0., -1.),
        ));
}

fn let_go(mut scrubber: ResMut<Scrubber>) {
    scrubber.held = None;
}

/// Pressing anywhere on the bar brings the handle there.
fn drag(
    mut commands: Commands,
    pressing: Pressing,
    view: Res<View>,
    state: Res<InternalGameState>,
    mut scrubber: ResMut<Scrubber>,
) {
    let width = view.board.x;
    let just_pressed = pressing.just_pressed();

    if just_pressed {
        scrubber.held = pressing.pressed_at().and_then(|position| {
            let position = view.to_screen(position);
            let above_board = position.y - view.board.y / 2.;
            let on_bar = (LOWEST..=HIGHEST).contains(&above_board)
                && position.x.abs() <= width / 2. + 2. * RADIUS;
            let from_handle = position.x - handle_x(state.0.timer.fraction_remaining(), width);
            on_bar.then_some(match from_handle.abs() <= RADIUS + OUTLINE {
                true => from_handle,
                false => 0.,
            })
        });
    } else if !pressing.pressed() {
        scrubber.held = None;
    }

    let (Some(held), Some(position)) = (scrubber.held, pressing.position()) else {
        return;
    };
    let x = view.to_screen(position).x - held;
    if just_pressed || x != scrubber.x {
        scrubber.x = x;
        commands.trigger(GoTo(DURATION.mul_f32(1. - time_left_at(x, width))));
    }
}

/// The handle goes where the key points.
fn skip(
    mut commands: Commands,
    input: ActionInput,
    time: Res<Time<Real>>,
    state: Res<InternalGameState>,
    mut repeat: Local<Timer>,
) {
    // a quick press can be over within a frame
    let just_pressed = [Action::Left, Action::Right].map(|action| input.just_pressed(action));
    let later = just_pressed[0] || input.pressed(Action::Left);
    let earlier = just_pressed[1] || input.pressed(Action::Right);
    if later == earlier {
        return;
    }

    if just_pressed != [false; 2] {
        *repeat = Timer::new(REPEAT_DELAY, TimerMode::Once);
    } else if repeat.tick(time.delta()).just_finished() {
        *repeat = Timer::new(REPEAT_INTERVAL, TimerMode::Once);
    } else {
        return;
    }
    let now = state.0.timer.elapsed();
    commands.trigger(GoTo(match later {
        true => now + SKIP,
        false => now.saturating_sub(SKIP),
    }));
}

fn show_handle(
    state: Res<InternalGameState>,
    view: Res<View>,
    scrubber: Res<Scrubber>,
    handle: Single<(&mut HudPosition, &mut Transform), With<Handle>>,
) {
    let (mut position, mut transform) = handle.into_inner();
    position.offset.x = handle_x(state.0.timer.fraction_remaining(), view.board.x);
    let scale = if scrubber.held.is_some() {
        HELD_SCALE
    } else {
        1.
    };
    transform.scale = Vec2::splat(scale).extend(1.);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_handle_is_held_where_it_is_drawn() {
        for width in [495., 810.] {
            for time_left in [0., 0.25, 0.5, 1.] {
                let x = handle_x(time_left, width);
                assert!(x.abs() + RADIUS <= width / 2.);
                assert!((time_left_at(x, width) - time_left).abs() < 0.0001);
            }
            assert_eq!(time_left_at(-width, width), 0.);
            assert_eq!(time_left_at(width, width), 1.);
        }
    }
}
