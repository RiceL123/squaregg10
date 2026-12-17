//! Leaves the round, for those without an Escape key.

use bevy::{prelude::*, sprite::Anchor};

use crate::{
    despawn_screen,
    game::{
        view::{HudPosition, Pressing},
        GameState,
    },
    sfx::Sfx,
    SystemState,
};

use super::HUD_HEIGHT;

pub fn menu_button_plugin(app: &mut App) {
    app.add_systems(OnEnter(SystemState::Game), spawn)
        .add_systems(OnExit(SystemState::Game), despawn_screen::<MenuButton>)
        .add_systems(
            Update,
            // the results have their own button for this
            press.run_if(in_state(GameState::Starting).or_else(in_state(GameState::Playing))),
        );
}

#[derive(Component)]
struct MenuButton;

/// How far the score has to move over for the button.
pub const WIDTH: f32 = 46.;

const LINE: Vec2 = Vec2::new(28., 4.);
const LINE_DISTANCE: f32 = 9.;
/// A finger needs more room than the lines take up.
const PRESS_SIZE: f32 = 66.;

fn spawn(mut commands: Commands) {
    commands
        .spawn((
            MenuButton,
            Visibility::default(),
            HudPosition {
                side: -1.,
                offset: Vec2::new(0., HUD_HEIGHT),
                stretch: false,
            },
        ))
        .with_children(|button| {
            for line in [-1., 0., 1.] {
                button.spawn((
                    Sprite::from_color(Color::srgb(0.75, 0.75, 0.77), LINE),
                    Anchor::CENTER_LEFT,
                    Transform::from_xyz(0., line * LINE_DISTANCE, 0.),
                ));
            }
        });
}

fn press(
    pressing: Pressing,
    button: Single<&GlobalTransform, With<MenuButton>>,
    mut system_state: ResMut<NextState<SystemState>>,
    mut sfx: MessageWriter<Sfx>,
) {
    if !pressing.just_pressed() {
        return;
    }
    let Some(position) = pressing.position() else {
        return;
    };
    let on_button = button
        .affine()
        .inverse()
        .transform_point3(position.extend(0.))
        .xy();
    let area = Rect::from_center_size(Vec2::X * LINE.x / 2., Vec2::splat(PRESS_SIZE));
    if area.contains(on_button) {
        system_state.set(SystemState::Menu);
        sfx.write(Sfx::Select);
    }
}
