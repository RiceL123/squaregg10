//! What the camera shows during a round: all of the board, with the score and the clock above it.
//!
//! On a phone held upright the board lies on its side, as the eggs would be tiny otherwise. Only the
//! camera turns for that, and everything that has to stay upright turns along with it. Positions in
//! the world remain the same, so teammates and replays don't notice.

use std::f32::consts::FRAC_PI_2;

use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    window::{PrimaryWindow, WindowEvent},
};

use crate::{layout::Layout, menu::settings::GameConfig, SystemState};

use super::{
    bot::advice::Advice,
    game_ui::board::conversions::board_size,
    session::{Mode, Session},
};

pub fn view_plugin(app: &mut App) {
    app.init_resource::<View>()
        .init_resource::<MouseButtonPlaces>()
        .add_systems(PreUpdate, note_mouse_button)
        .add_systems(
            Update,
            (fit_view, place_hud.run_if(in_state(SystemState::Game))).chain(),
        );
}

#[derive(Resource, Default)]
pub struct View {
    /// Turns from the screen to the world.
    pub upright: Quat,
    /// How wide and high the board looks.
    pub board: Vec2,
    /// How wide and high the part of the world is that fits on the screen.
    pub size: Vec2,
}

impl View {
    /// Turns a direction or a position on the screen into one in the world.
    pub fn to_world(&self, on_screen: Vec2) -> Vec2 {
        (self.upright * on_screen.extend(0.)).xy()
    }

    pub fn to_screen(&self, in_world: Vec2) -> Vec2 {
        (self.upright.inverse() * in_world.extend(0.)).xy()
    }
}

const SIDE_MARGIN: f32 = 8.;
/// For the score and the clock.
const TOP_MARGIN: f32 = 80.;
const BOTTOM_MARGIN: f32 = 12.;
/// For the line of text that replays and co-op have below the board.
const TEXT_MARGIN: f32 = 56.;
/// For what the bot says in a paused replay, with the buttons for it.
const ADVICE_MARGIN: f32 = 150.;

/// The world's units are pixels, unless the window is too small for everything.
fn fit(window: Vec2, board: Vec2, bottom_margin: f32) -> (f32, f32) {
    let width = board.x + 2. * SIDE_MARGIN;
    let height = board.y + TOP_MARGIN + bottom_margin;
    let scale = (width / window.x).max(height / window.y).max(1.);

    // the board is in the middle of the screen if there is enough room above it
    let half = window.y * scale / 2.;
    let (lowest, highest) = (
        board.y / 2. + TOP_MARGIN - half,
        half - board.y / 2. - bottom_margin,
    );
    (scale, 0f32.clamp(lowest, highest.max(lowest)))
}

fn fit_view(
    window: Single<&Window, With<PrimaryWindow>>,
    layout: Res<Layout>,
    config: Res<GameConfig>,
    session: Res<Session>,
    advice: Option<Res<Advice>>,
    state: Res<State<SystemState>>,
    mut view: ResMut<View>,
    camera: Single<(&mut Transform, &mut Projection), With<Camera2d>>,
) {
    let board = board_size(&config);
    (view.upright, view.board) = match layout.portrait {
        true => (Quat::from_rotation_z(FRAC_PI_2), board.yx()),
        false => (Quat::IDENTITY, board),
    };
    let bottom_margin = match session.mode {
        _ if advice.is_some() => ADVICE_MARGIN,
        Mode::Solo => BOTTOM_MARGIN,
        Mode::Coop | Mode::Replay => TEXT_MARGIN,
    };
    let (scale, height) = fit(window.size().max(Vec2::ONE), view.board, bottom_margin);
    view.size = window.size() * scale;

    let (mut transform, mut projection) = camera.into_inner();
    let Projection::Orthographic(projection) = &mut *projection else {
        return;
    };
    if *state.get() == SystemState::Game {
        transform.rotation = view.upright;
        transform.translation = view.to_world(Vec2::Y * height).extend(0.);
        projection.scale = scale;
    } else {
        *transform = Transform::IDENTITY;
        projection.scale = 1.;
    }
}

/// Something above the board.
#[derive(Component)]
#[require(Transform)]
pub struct HudPosition {
    /// From the left end of the board (-1) to the right end (1).
    pub side: f32,
    /// Added to that, and to the upper end of the board.
    pub offset: Vec2,
    /// Stretches something that is 1 wide to the width of the board.
    pub stretch: bool,
}

pub fn place_hud(view: Res<View>, mut hud: Query<(&HudPosition, &mut Transform)>) {
    for (position, mut transform) in &mut hud {
        let end = Vec2::new(position.side, 1.) * view.board / 2.;
        let z = transform.translation.z;
        transform.translation = view.to_world(end + position.offset).extend(z);
        transform.rotation = view.upright;
        if position.stretch {
            transform.scale.x = view.board.x;
        }
    }
}

/// The mouse or a finger, whichever is used.
#[derive(SystemParam)]
pub struct Pressing<'w, 's> {
    mouse: Res<'w, ButtonInput<MouseButton>>,
    touches: Res<'w, Touches>,
    mouse_places: Res<'w, MouseButtonPlaces>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    camera: Single<'w, 's, (&'static Camera, &'static GlobalTransform), With<Camera2d>>,
}

impl Pressing<'_, '_> {
    pub fn just_pressed(&self) -> bool {
        self.mouse.just_pressed(MouseButton::Left) || self.touches.any_just_pressed()
    }

    pub fn pressed(&self) -> bool {
        self.mouse.pressed(MouseButton::Left) || self.touches.iter().next().is_some()
    }

    /// Where a finger is, or where it was lifted just now.
    fn finger(&self) -> Option<Vec2> {
        let mut fingers = self.touches.iter().chain(self.touches.iter_just_released());
        fingers.next().map(|finger| finger.position())
    }

    pub fn is_finger(&self) -> bool {
        self.finger().is_some()
    }

    /// With a second finger, or because the phone needed the touch for something else.
    pub fn cancelled(&self) -> bool {
        self.touches.iter().nth(1).is_some() || self.touches.any_just_canceled()
    }

    /// In the world. There is none while the mouse is outside of the window. In the frame in which the
    /// button was released, it's where that was: the mouse can be somewhere else already.
    pub fn position(&self) -> Option<Vec2> {
        let mouse = match self.mouse.just_released(MouseButton::Left) {
            true => self.mouse_places.released,
            false => None,
        };
        let mouse = mouse.or(self.window.cursor_position());
        self.in_world(self.finger().or(mouse)?)
    }

    /// Where it was when it was pressed. It can be somewhere else before the next frame already.
    pub fn pressed_at(&self) -> Option<Vec2> {
        let fingers = self.touches.iter().chain(self.touches.iter_just_released());
        let finger = fingers.map(|finger| finger.start_position()).next();
        let mouse = self.mouse_places.pressed.or(self.window.cursor_position());
        self.in_world(finger.or(mouse)?)
    }

    fn in_world(&self, in_window: Vec2) -> Option<Vec2> {
        let (camera, transform) = *self.camera;
        camera.viewport_to_world_2d(transform, in_window).ok()
    }
}

/// Where the mouse was in the window when its button was last pressed and released.
#[derive(Resource, Default)]
pub struct MouseButtonPlaces {
    pressed: Option<Vec2>,
    released: Option<Vec2>,
}

fn note_mouse_button(
    mut events: MessageReader<WindowEvent>,
    mut position: Local<Option<Vec2>>,
    mut places: ResMut<MouseButtonPlaces>,
) {
    // in the order in which they happened
    for event in events.read() {
        match event {
            WindowEvent::CursorMoved(moved) => *position = Some(moved.position),
            WindowEvent::MouseButtonInput(input) if input.button == MouseButton::Left => {
                match input.state.is_pressed() {
                    true => places.pressed = *position,
                    false => places.released = *position,
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOARD: Vec2 = Vec2::new(810., 495.);

    #[test]
    fn the_board_is_in_the_middle_of_a_big_window() {
        assert_eq!(fit(Vec2::new(1280., 720.), BOARD, BOTTOM_MARGIN), (1., 0.));
    }

    #[test]
    fn everything_fits_on_small_screens() {
        let sideways = (Vec2::new(667., 375.), BOARD);
        let upright = (Vec2::new(390., 664.), BOARD.yx());
        let laptop = (Vec2::new(1366., 600.), BOARD);
        for (window, board) in [sideways, upright, laptop] {
            let (scale, height) = fit(window, board, BOTTOM_MARGIN);
            let half = window * scale / 2. + 0.01;
            assert!(board.x / 2. + SIDE_MARGIN <= half.x);
            assert!(board.y / 2. + TOP_MARGIN <= height + half.y);
            assert!(-board.y / 2. - BOTTOM_MARGIN >= height - half.y);
        }
    }
}
