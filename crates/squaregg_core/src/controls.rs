//! The keyboard and gamepad controls for the board. All of them can be changed in the
//! settings, and they are saved between sessions.

use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    settings::{ReflectSettingsGroup, SettingsGroup},
};

use crate::gamepad::Stick;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    Select,
    Cancel,
    Hint,
}

impl Action {
    pub const ALL: [Action; 7] = [
        Action::Up,
        Action::Down,
        Action::Left,
        Action::Right,
        Action::Select,
        Action::Cancel,
        Action::Hint,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Action::Up => "Move up",
            Action::Down => "Move down",
            Action::Left => "Move left",
            Action::Right => "Move right",
            Action::Select => "Select eggs",
            Action::Cancel => "Cancel selection",
            Action::Hint => "Hint in a puzzle",
        }
    }

    /// Where the stick has to be tilted for it, whatever its button is.
    fn direction(self) -> Option<GamepadButton> {
        match self {
            Action::Up => Some(GamepadButton::DPadUp),
            Action::Down => Some(GamepadButton::DPadDown),
            Action::Left => Some(GamepadButton::DPadLeft),
            Action::Right => Some(GamepadButton::DPadRight),
            _ => None,
        }
    }
}

#[derive(Reflect, Clone, Copy, PartialEq, Debug)]
pub struct Binding {
    pub key: KeyCode,
    pub button: GamepadButton,
}

impl Binding {
    const fn new(key: KeyCode, button: GamepadButton) -> Self {
        Self { key, button }
    }

    pub fn label(self) -> String {
        format!("{} / {:?}", self.key_name(), self.button)
    }

    pub fn key_name(self) -> String {
        let key = format!("{:?}", self.key);
        key.strip_prefix("Key").unwrap_or(&key).to_string()
    }
}

#[derive(Resource, SettingsGroup, Reflect, Clone, PartialEq, Debug)]
#[reflect(Resource, SettingsGroup, Default)]
pub struct Controls {
    up: Binding,
    down: Binding,
    left: Binding,
    right: Binding,
    select: Binding,
    cancel: Binding,
    hint: Binding,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            up: Binding::new(KeyCode::ArrowUp, GamepadButton::DPadUp),
            down: Binding::new(KeyCode::ArrowDown, GamepadButton::DPadDown),
            left: Binding::new(KeyCode::ArrowLeft, GamepadButton::DPadLeft),
            right: Binding::new(KeyCode::ArrowRight, GamepadButton::DPadRight),
            select: Binding::new(KeyCode::Space, GamepadButton::South),
            cancel: Binding::new(KeyCode::Backspace, GamepadButton::East),
            hint: Binding::new(KeyCode::KeyH, GamepadButton::North),
        }
    }
}

impl Controls {
    pub fn get(&self, action: Action) -> Binding {
        match action {
            Action::Up => self.up,
            Action::Down => self.down,
            Action::Left => self.left,
            Action::Right => self.right,
            Action::Select => self.select,
            Action::Cancel => self.cancel,
            Action::Hint => self.hint,
        }
    }

    pub fn moves_with_arrows(&self) -> bool {
        let moves = [Action::Up, Action::Down, Action::Left, Action::Right];
        let default = Controls::default();
        moves.map(|a| self.get(a).key) == moves.map(|a| default.get(a).key)
    }

    fn get_mut(&mut self, action: Action) -> &mut Binding {
        match action {
            Action::Up => &mut self.up,
            Action::Down => &mut self.down,
            Action::Left => &mut self.left,
            Action::Right => &mut self.right,
            Action::Select => &mut self.select,
            Action::Cancel => &mut self.cancel,
            Action::Hint => &mut self.hint,
        }
    }

    /// The hints came later than the others, so in saved controls another action may already have their
    /// key or their gamepad button. Then they get one that is free.
    fn make_room_for_hint(&mut self) {
        // one more than there are other actions
        const KEYS: [KeyCode; 7] = [
            KeyCode::KeyH,
            KeyCode::KeyT,
            KeyCode::KeyG,
            KeyCode::KeyY,
            KeyCode::KeyB,
            KeyCode::KeyN,
            KeyCode::KeyV,
        ];
        const BUTTONS: [GamepadButton; 7] = [
            GamepadButton::North,
            GamepadButton::West,
            GamepadButton::LeftTrigger,
            GamepadButton::RightTrigger,
            GamepadButton::LeftTrigger2,
            GamepadButton::RightTrigger2,
            GamepadButton::Select,
        ];
        let others = Action::ALL.into_iter().filter(|a| *a != Action::Hint);
        let others: Vec<_> = others.map(|action| self.get(action)).collect();
        let Binding { key, button } = self.hint;
        if others.iter().any(|other| other.key == key) {
            let is_free = |key: &KeyCode| others.iter().all(|other| other.key != *key);
            self.hint.key = KEYS.into_iter().find(is_free).unwrap_or(key);
        }
        if others.iter().any(|other| other.button == button) {
            let is_free = |button: &GamepadButton| others.iter().all(|o| o.button != *button);
            self.hint.button = BUTTONS.into_iter().find(is_free).unwrap_or(button);
        }
    }

    /// If another action already uses the key, the two swap.
    pub fn bind_key(&mut self, action: Action, key: KeyCode) {
        let previous = self.get(action).key;
        for other in Action::ALL {
            if self.get(other).key == key {
                self.get_mut(other).key = previous;
            }
        }
        self.get_mut(action).key = key;
    }

    /// If another action already uses the gamepad button, the two swap.
    pub fn bind_button(&mut self, action: Action, button: GamepadButton) {
        let previous = self.get(action).button;
        for other in Action::ALL {
            if self.get(other).button == button {
                self.get_mut(other).button = previous;
            }
        }
        self.get_mut(action).button = button;
    }
}

/// Once the saved controls are there.
pub fn make_room_for_hint(mut controls: ResMut<Controls>) {
    controls.bypass_change_detection().make_room_for_hint();
}

/// Exists while the screen for the controls waits for the new key or button of an action.
#[derive(Resource)]
pub struct Rebinding(pub Action);

#[derive(SystemParam)]
pub struct ActionInput<'w, 's> {
    controls: Res<'w, Controls>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    gamepads: Query<'w, 's, &'static Gamepad>,
    stick: Res<'w, Stick>,
}

impl ActionInput<'_, '_> {
    pub fn pressed(&self, action: Action) -> bool {
        let Binding { key, button } = self.controls.get(action);
        self.keys.pressed(key)
            || self.gamepads.iter().any(|pad| pad.pressed(button))
            || action.direction().is_some_and(|d| self.stick.pressed(d))
    }

    pub fn key_name(&self, action: Action) -> String {
        self.controls.get(action).key_name()
    }

    pub fn just_pressed(&self, action: Action) -> bool {
        let Binding { key, button } = self.controls.get(action);
        self.keys.just_pressed(key)
            || self.gamepads.iter().any(|pad| pad.just_pressed(button))
            || action
                .direction()
                .is_some_and(|d| self.stick.just_pressed(d))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binding_a_taken_key_swaps_the_two_actions() {
        let mut controls = Controls::default();
        controls.bind_key(Action::Select, KeyCode::Backspace);

        assert_eq!(controls.get(Action::Select).key, KeyCode::Backspace);
        assert_eq!(controls.get(Action::Cancel).key, KeyCode::Space);
    }

    #[test]
    fn the_hints_do_not_take_a_key_that_someone_already_uses() {
        let mut controls = Controls::default();
        controls.make_room_for_hint();
        assert_eq!(controls, Controls::default());

        // as it was saved when there were no hints
        controls.left.key = KeyCode::KeyH;
        controls.right.key = KeyCode::KeyT;
        controls.cancel.button = GamepadButton::North;
        controls.make_room_for_hint();
        let hint = controls.get(Action::Hint);
        assert_eq!(hint, Binding::new(KeyCode::KeyG, GamepadButton::West));
        assert_eq!(controls.get(Action::Left).key, KeyCode::KeyH);
    }

    #[test]
    fn keys_and_gamepad_buttons_are_bound_separately() {
        let mut controls = Controls::default();
        controls.bind_button(Action::Select, GamepadButton::West);

        assert_eq!(controls.get(Action::Select).button, GamepadButton::West);
        assert_eq!(controls.get(Action::Select).key, KeyCode::Space);
    }
}
