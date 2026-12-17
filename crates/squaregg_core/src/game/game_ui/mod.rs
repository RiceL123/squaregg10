use bevy::prelude::*;

pub mod action_text;
pub mod board;
mod hud_buttons;
pub mod live_stats;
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
        hud_buttons::hud_buttons_plugin,
        live_stats::live_stats_plugin,
    ));
}
