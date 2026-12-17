//! Which keys the game keeps from the browser.
//!
//! Bevy keeps all of them, so that F5 and Ctrl+P would do nothing. It has one switch for that, which is
//! also for the mouse wheel and touching. So the keys that the game has no use for are stopped on their
//! way to it instead, and the browser does with them what it does on every page.

use std::collections::BTreeSet;

use bevy::prelude::*;

use crate::controls::{Action, Controls};

/// What the menus use besides the controls, as browsers call them.
const MENU_KEYS: [&str; 12] = [
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "KeyW",
    "KeyA",
    "KeyS",
    "KeyD",
    "Enter",
    "Space",
    "Escape",
    "Backspace",
];

/// A key that goes down, as the browser describes it.
#[derive(Clone, Default)]
struct Press {
    /// Where it is on the keyboard.
    code: String,
    /// What it types.
    key: String,
    ctrl: bool,
    alt: bool,
    meta: bool,
}

impl Press {
    /// Such as Ctrl+P. One of those keys alone is like any other.
    fn is_shortcut(&self) -> bool {
        let with = |held: bool, name: &str| held && !self.code.starts_with(name);
        with(self.ctrl, "Control") || with(self.alt, "Alt") || with(self.meta, "Meta")
    }

    /// The screens with a number are about what is typed, and not about where that key is.
    fn changes_number(&self) -> bool {
        self.key == "Backspace" || matches!(self.key.as_bytes(), [digit] if digit.is_ascii_digit())
    }
}

#[derive(Default)]
struct Keyboard {
    controls: Controls,
    /// The next key is for one of the controls, whatever it is.
    rebinding: bool,
    /// What is held down, as far as the game knows.
    down: BTreeSet<String>,
    /// The game may never hear that those keys were released.
    lost_track: bool,
}

impl Keyboard {
    fn is_for_game(&self, press: &Press) -> bool {
        if press.is_shortcut() {
            return false;
        }
        let is_bound = |action| browser_name(self.controls.get(action).key) == press.code;
        self.rebinding
            || MENU_KEYS.contains(&press.code.as_str())
            || press.changes_number()
            || Action::ALL.into_iter().any(is_bound)
    }

    /// Says whether the game should get it.
    fn press(&mut self, press: &Press) -> bool {
        // while Cmd is held, a Mac doesn't tell when other keys are released
        if press.code.starts_with("Meta") && !self.down.is_empty() {
            self.down.clear();
            self.lost_track = true;
        }
        let is_for_game = self.is_for_game(press);
        if is_for_game {
            self.down.insert(press.code.clone());
        }
        is_for_game
    }

    /// The game gets it if it knows that the key was down, also when it's part of a shortcut by now.
    fn release(&mut self, code: &str) -> bool {
        self.down.remove(code)
    }
}

/// Bevy has the same names, except for this one.
fn browser_name(key: KeyCode) -> String {
    format!("{key:?}").replace("Super", "Meta")
}

#[cfg(target_arch = "wasm32")]
pub use listening::browser_keys_plugin;

#[cfg(target_arch = "wasm32")]
mod listening {
    use std::cell::RefCell;

    use bevy::{input::InputSystems, prelude::*};
    use web_sys::{KeyboardEvent, WheelEvent};

    use crate::{
        controls::{Controls, Rebinding},
        menu::links::listen,
    };

    use super::{Keyboard, Press};

    thread_local! {
        static KEYBOARD: RefCell<Keyboard> = RefCell::default();
    }

    pub fn browser_keys_plugin(app: &mut App) {
        listen("keydown", |event: KeyboardEvent| {
            let press = Press {
                code: event.code(),
                key: event.key(),
                ctrl: event.ctrl_key(),
                alt: event.alt_key(),
                meta: event.meta_key(),
            };
            if !KEYBOARD.with_borrow_mut(|keyboard| keyboard.press(&press)) {
                event.stop_propagation();
            }
        });
        listen("keyup", |event: KeyboardEvent| {
            if !KEYBOARD.with_borrow_mut(|keyboard| keyboard.release(&event.code())) {
                event.stop_propagation();
            }
        });
        // zooms the page
        listen("wheel", |event: WheelEvent| {
            if event.ctrl_key() {
                event.stop_propagation();
            }
        });
        app.add_systems(PreUpdate, release_lost_keys.after(InputSystems))
            .add_systems(Last, note_controls);
    }

    fn note_controls(controls: Res<Controls>, rebinding: Option<Res<Rebinding>>) {
        KEYBOARD.with_borrow_mut(|keyboard| {
            keyboard.rebinding = rebinding.is_some();
            if controls.is_changed() {
                keyboard.controls = controls.clone();
            }
        });
    }

    fn release_lost_keys(mut keys: ResMut<ButtonInput<KeyCode>>) {
        if KEYBOARD.with_borrow_mut(|keyboard| std::mem::take(&mut keyboard.lost_track)) {
            keys.release_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Such as `F5` or `Control+KeyP`.
    fn press(keys: &str) -> Press {
        let code = keys.rsplit('+').next().unwrap();
        let held = |name| keys.contains(&format!("{name}+")) || code.starts_with(name);
        Press {
            code: code.to_string(),
            key: code.trim_start_matches("Digit").to_string(),
            ctrl: held("Control"),
            alt: held("Alt"),
            meta: held("Meta"),
        }
    }

    #[test]
    fn the_browser_keeps_its_shortcuts() {
        let mut keyboard = Keyboard::default();
        for keys in [
            "F1",
            "F5",
            "F11",
            "F12",
            "Tab",
            "Control+KeyP",
            "Control+KeyS",
            "Control+KeyW",
            "Control+F5",
            "Control+Digit1",
            "Control+Shift+KeyI",
            "Alt+ArrowLeft",
            "Meta+KeyA",
            "Meta+Backspace",
            "ControlLeft",
            "AltLeft",
            "MetaLeft",
        ] {
            assert!(!keyboard.press(&press(keys)), "{keys}");
            assert!(!keyboard.release(&press(keys).code), "{keys}");
        }
    }

    #[test]
    fn the_game_gets_what_it_uses() {
        let mut keyboard = Keyboard::default();
        for keys in MENU_KEYS.into_iter().chain(["Digit0", "Shift+Digit9"]) {
            assert!(keyboard.press(&press(keys)), "{keys}");
            assert!(keyboard.release(&press(keys).code), "{keys}");
        }
        // the number pad, and a keyboard that has the digits elsewhere
        let typed = |code: &str, key: &str| Press {
            code: code.to_string(),
            key: key.to_string(),
            ..default()
        };
        assert!(keyboard.press(&typed("Numpad7", "7")));
        assert!(!keyboard.press(&typed("Numpad7", "Home")));
        assert!(!keyboard.press(&typed("Digit1", "&")));
    }

    #[test]
    fn a_control_can_be_any_key() {
        let mut keyboard = Keyboard::default();
        for (code, key) in [
            ("F5", KeyCode::F5),
            ("ControlLeft", KeyCode::ControlLeft),
            ("MetaRight", KeyCode::SuperRight),
        ] {
            assert!(!keyboard.press(&press(code)));
            keyboard.rebinding = true;
            assert!(keyboard.press(&press(code)));
            assert!(!keyboard.press(&press("Alt+F4")));
            keyboard.rebinding = false;

            keyboard.controls.bind_key(Action::Select, key);
            assert!(keyboard.press(&press(code)), "{code}");
            assert!(!keyboard.press(&press("Alt+F5")));
        }
    }

    #[test]
    fn no_key_stays_down() {
        let mut keyboard = Keyboard::default();
        // Ctrl comes later, and is still held when the arrow is released
        assert!(keyboard.press(&press("ArrowUp")));
        assert!(!keyboard.press(&press("Control+ArrowUp")));
        assert!(keyboard.release("ArrowUp"));
        assert!(!keyboard.lost_track);

        assert!(keyboard.press(&press("ArrowUp")));
        assert!(!keyboard.press(&press("MetaLeft")));
        assert!(keyboard.lost_track && keyboard.down.is_empty());
    }
}
