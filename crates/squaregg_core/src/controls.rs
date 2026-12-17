//! The keyboard and gamepad controls for the board. All of them can be changed on the settings
//! screen, and they are saved between sessions.

use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    settings::{ReflectSettingsGroup, SettingsGroup},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Up,
    Down,
    Left,
    Right,
    Select,
    Cancel,
}

impl Action {
    pub const ALL: [Action; 6] = [
        Action::Up,
        Action::Down,
        Action::Left,
        Action::Right,
        Action::Select,
        Action::Cancel,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Action::Up => "Move up",
            Action::Down => "Move down",
            Action::Left => "Move left",
            Action::Right => "Move right",
            Action::Select => "Start / finish selection",
            Action::Cancel => "Cancel selection",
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

/// Exists while the settings screen waits for the new key or button of an action.
#[derive(Resource)]
pub struct Rebinding(pub Action);

#[derive(SystemParam)]
pub struct ActionInput<'w, 's> {
    controls: Res<'w, Controls>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    gamepads: Query<'w, 's, &'static Gamepad>,
}

impl ActionInput<'_, '_> {
    pub fn pressed(&self, action: Action) -> bool {
        let Binding { key, button } = self.controls.get(action);
        self.keys.pressed(key) || self.gamepads.iter().any(|pad| pad.pressed(button))
    }

    pub fn key_name(&self, action: Action) -> String {
        self.controls.get(action).key_name()
    }

    pub fn just_pressed(&self, action: Action) -> bool {
        let Binding { key, button } = self.controls.get(action);
        self.keys.just_pressed(key) || self.gamepads.iter().any(|pad| pad.just_pressed(button))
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
    fn keys_and_gamepad_buttons_are_bound_separately() {
        let mut controls = Controls::default();
        controls.bind_button(Action::Select, GamepadButton::West);

        assert_eq!(controls.get(Action::Select).button, GamepadButton::West);
        assert_eq!(controls.get(Action::Select).key, KeyCode::Space);
    }
}
