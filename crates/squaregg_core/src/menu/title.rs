//! What is written above the things on a screen. The eggs behind the menu would show through, so it's on
//! a panel.

use bevy::prelude::*;

use crate::background::PANEL_COLOR;

/// For a screen where nothing else says what it is.
pub fn title(text: &str) -> impl Bundle {
    (
        Text::new(text),
        TextFont::from_font_size(32.),
        BackgroundColor(PANEL_COLOR),
        padding(20., 6.),
    )
}

/// For a part of a screen.
pub fn heading(text: &str) -> impl Bundle {
    (
        Text::new(text),
        BackgroundColor(PANEL_COLOR),
        padding(14., 2.),
    )
}

fn padding(sides: f32, above_and_below: f32) -> Node {
    Node {
        padding: UiRect::axes(Val::Px(sides), Val::Px(above_and_below)),
        ..default()
    }
}
