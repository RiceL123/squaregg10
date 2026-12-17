//! Moving with a gamepad. Its left stick does the same as the d-pad, whichever buttons the controls
//! have, and in the menus both go on for as long as they are held.

use std::time::Duration;

use bevy::{input::InputSystems, prelude::*};

use crate::{
    game::{
        session::{Mode, Session},
        GameState,
    },
    menu::MenuState,
};

pub fn gamepad_plugin(app: &mut App) {
    app.init_resource::<Stick>()
        .init_resource::<HeldDirection>()
        .add_systems(
            PreUpdate,
            (tilt, hold_direction).chain().after(InputSystems),
        );
}

/// What each direction is on the d-pad.
const DIRECTIONS: [(GamepadButton, Vec2); 4] = [
    (GamepadButton::DPadUp, Vec2::Y),
    (GamepadButton::DPadDown, Vec2::NEG_Y),
    (GamepadButton::DPadLeft, Vec2::NEG_X),
    (GamepadButton::DPadRight, Vec2::X),
];

/// How far the stick has to be tilted.
const TILTED: f32 = 0.5;
/// And how far back it has to go until it isn't any more, so that it doesn't flicker in between.
const LET_GO: f32 = 0.35;

/// The left stick, as if it was a d-pad.
#[derive(Resource, Default)]
pub struct Stick(ButtonInput<GamepadButton>);

impl Stick {
    pub fn pressed(&self, direction: GamepadButton) -> bool {
        self.0.pressed(direction)
    }

    pub fn just_pressed(&self, direction: GamepadButton) -> bool {
        self.0.just_pressed(direction)
    }

    fn tilt(&mut self, tilt: Vec2, diagonally: bool) {
        self.0.clear();
        let mut held: Vec<_> = DIRECTIONS
            .into_iter()
            .map(|(button, direction)| (button, self.pressed(button), tilt.dot(direction)))
            .filter(|(_, was_held, far)| *far > if *was_held { LET_GO } else { TILTED })
            .collect();
        if !diagonally {
            // it stays in one direction until that is let go of
            held.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.total_cmp(&a.2)));
            held.truncate(1);
        }
        for (button, _) in DIRECTIONS {
            match held.iter().any(|(held, ..)| *held == button) {
                true => self.0.press(button),
                false => self.0.release(button),
            }
        }
    }
}

fn tilt(
    gamepads: Query<&Gamepad>,
    menu_state: Res<State<MenuState>>,
    game_state: Option<Res<State<GameState>>>,
    session: Res<Session>,
    mut stick: ResMut<Stick>,
) {
    let sticks = gamepads.iter().map(Gamepad::left_stick);
    let furthest = sticks.max_by(|a, b| a.length_squared().total_cmp(&b.length_squared()));
    // only the board has something to go to diagonally
    let on_board = *menu_state.get() == MenuState::Disabled
        && game_state.is_some_and(|state| *state.get() == GameState::Playing)
        && !matches!(session.mode, Mode::Replay(_));
    stick.tilt(furthest.unwrap_or_default(), on_board);
}

const REPEAT_DELAY: Duration = Duration::from_millis(400);
const REPEAT_INTERVAL: Duration = Duration::from_millis(110);

/// The direction that is held in a menu, with the stick or the d-pad.
#[derive(Resource, Default)]
pub struct HeldDirection {
    direction: Option<GamepadButton>,
    wait: Timer,
    goes_on: bool,
}

impl HeldDirection {
    /// The direction in the frames in which it counts once more.
    pub fn again(&self) -> Option<GamepadButton> {
        self.direction.filter(|_| self.goes_on)
    }

    fn update(&mut self, just_pressed: Option<GamepadButton>, is_held: bool, delta: Duration) {
        self.goes_on = false;
        if just_pressed.is_some() {
            self.direction = just_pressed;
            self.wait = Timer::new(REPEAT_DELAY, TimerMode::Once);
        } else if !is_held {
            self.direction = None;
        } else if self.wait.tick(delta).just_finished() {
            self.wait = Timer::new(REPEAT_INTERVAL, TimerMode::Once);
            self.goes_on = true;
        }
    }
}

fn hold_direction(
    time: Res<Time<Real>>,
    gamepads: Query<&Gamepad>,
    stick: Res<Stick>,
    menu_state: Res<State<MenuState>>,
    game_state: Option<Res<State<GameState>>>,
    mut held: ResMut<HeldDirection>,
) {
    // what is held when another screen comes wasn't meant for that one
    if menu_state.is_changed() || game_state.is_some_and(|state| state.is_changed()) {
        held.direction = None;
    }
    let just_pressed = DIRECTIONS
        .map(|(button, _)| button)
        .into_iter()
        .find(|b| stick.just_pressed(*b) || gamepads.iter().any(|pad| pad.just_pressed(*b)));
    let is_held = held.direction.is_some_and(|direction| {
        stick.pressed(direction) || gamepads.iter().any(|pad| pad.pressed(direction))
    });
    held.update(just_pressed, is_held, time.delta());
}

#[cfg(test)]
mod tests {
    use super::*;
    use GamepadButton::{DPadDown, DPadLeft, DPadRight, DPadUp};

    fn held(stick: &Stick) -> Vec<GamepadButton> {
        let all = DIRECTIONS.map(|(button, _)| button);
        all.into_iter().filter(|b| stick.pressed(*b)).collect()
    }

    #[test]
    fn the_stick_is_a_d_pad_that_does_not_flicker() {
        let mut stick = Stick::default();
        // it's never quite in the middle by itself
        stick.tilt(Vec2::new(0.1, -0.15), true);
        assert!(held(&stick).is_empty());

        stick.tilt(Vec2::new(0.1, 0.6), true);
        assert!(stick.just_pressed(DPadUp));
        for y in [0.45, 1., 0.4] {
            stick.tilt(Vec2::new(0., y), true);
            assert_eq!(held(&stick), [DPadUp]);
            assert!(!stick.just_pressed(DPadUp));
        }
        stick.tilt(Vec2::new(0., 0.3), true);
        assert!(held(&stick).is_empty());
        stick.tilt(Vec2::new(-0.2, -0.9), true);
        assert_eq!(held(&stick), [DPadDown]);
    }

    #[test]
    fn only_the_board_has_diagonals() {
        let corner = Vec2::new(0.75, 0.65);
        let mut stick = Stick::default();
        stick.tilt(corner, true);
        assert_eq!(held(&stick), [DPadUp, DPadRight]);

        let mut stick = Stick::default();
        stick.tilt(corner, false);
        assert_eq!(held(&stick), [DPadRight]);
        // not up, only because it's a bit further now
        stick.tilt(Vec2::new(0.65, 0.75), false);
        assert_eq!(held(&stick), [DPadRight]);
        stick.tilt(Vec2::new(0.2, 0.95), false);
        assert_eq!(held(&stick), [DPadUp]);
        stick.tilt(Vec2::new(-0.9, 0.2), false);
        assert_eq!(held(&stick), [DPadLeft]);
    }

    #[test]
    fn a_held_direction_goes_on_until_it_is_let_go_of() {
        let frame = Duration::from_millis(10);
        let mut held = HeldDirection::default();
        let mut again = |just_pressed, is_held, frames| {
            let mut count = 0;
            for _ in 0..frames {
                held.update(just_pressed, is_held, frame);
                count += held.again().is_some() as usize;
            }
            count
        };
        assert_eq!(again(Some(DPadDown), false, 1), 0);
        assert_eq!(again(None, true, 39), 0);
        assert_eq!(again(None, true, 1), 1);
        assert_eq!(again(None, true, 22), 2);
        assert_eq!(again(None, false, 100), 0);
    }
}
