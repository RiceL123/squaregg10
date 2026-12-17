//! What the player wants to see of everything that the game shows. Saved between visits.

use bevy::{
    prelude::*,
    settings::{ReflectSettingsGroup, SettingsGroup},
};

#[derive(Resource, SettingsGroup, Reflect, Clone, PartialEq, Debug)]
#[reflect(Resource, SettingsGroup, Default)]
pub struct Appearance {
    /// The words that jump out of a pop.
    pub area_text: bool,
    pub combo_text: bool,
    pub wrong_sums: WrongSums,
    /// When a round starts.
    pub go: bool,
    /// The yellow one, which the next pop has to touch for a combo.
    pub last_area: bool,
    /// Eggs that shake when the player hasn't done anything for a while.
    pub hints: bool,
    /// Beside the board, where there is room for them.
    pub stats: bool,
    pub map_number: bool,
    /// The ones behind the menus.
    pub background: bool,
}

/// What it says about eggs that don't add up to 10.
#[derive(Reflect, Clone, Copy, PartialEq, Debug, Default)]
#[reflect(Default)]
pub enum WrongSums {
    /// Such as "7 < 10".
    #[default]
    Compared,
    /// Only the "7".
    Sum,
    Nothing,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            area_text: true,
            combo_text: true,
            wrong_sums: WrongSums::default(),
            go: true,
            last_area: true,
            hints: true,
            stats: true,
            map_number: true,
            background: true,
        }
    }
}
