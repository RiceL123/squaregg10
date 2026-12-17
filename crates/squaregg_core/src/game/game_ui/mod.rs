use bevy::prelude::*;

pub mod action_text;
pub mod board;
mod menu_button;
mod score;
pub mod timer;

/// How far the score and the clock are above the board.
const HUD_HEIGHT: f32 = 50.;

pub fn game_ui_plugin(app: &mut App) {
    app.add_plugins((
        board::board_plugin,
        score::score_plugin,
        timer::timer_plugin,
        action_text::action_text_plugin,
        menu_button::menu_button_plugin,
    ));
}
