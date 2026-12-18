//! The time that's left: a clock, and a bar above the board that runs out. In a puzzle there is no clock,
//! and the bar fills up until it's solved. In a replay it fills up as well, like the one of a video.

use bevy::{prelude::*, sprite::Anchor};

use crate::{
    game::{
        bot::advice::Advice,
        replay_bar::is_paused,
        scrubber::is_scrubbing,
        session::{is_puzzle, Mode, Session},
        view::{place_hud, HudPosition},
        GameState, InternalGameState,
    },
    sfx::Sfx,
    SystemState,
};

use super::HUD_HEIGHT;

pub fn timer_plugin(app: &mut App) {
    app.add_systems(OnEnter(SystemState::Game), timer_setup)
        .add_systems(
            Update,
            run_timer
                .run_if(in_state(GameState::Playing))
                .run_if(not(is_scrubbing))
                .run_if(not(is_paused))
                .run_if(not(is_puzzle))
                .run_if(not(resource_exists::<Advice>)),
        )
        .add_systems(
            Update,
            show_timer
                .after(run_timer)
                .before(place_hud)
                .run_if(in_state(SystemState::Game)),
        );
}

#[derive(Component)]
struct Clock;

#[derive(Component)]
struct TimeBar;

const BAR_HEIGHT: f32 = 8.;
pub const BAR_ABOVE_BOARD: f32 = 18.;
/// The last seconds turn red and are counted down out loud.
const HURRY_SECONDS: f32 = 10.;

const CALM_COLOR: Color = Color::srgb(1., 0.82, 0.37);
const HURRY_COLOR: Color = Color::srgb(0.94, 0.31, 0.24);
const GOAL_COLOR: Color = Color::srgb(0.45, 0.95, 0.6);

fn timer_setup(mut commands: Commands) {
    commands.spawn((
        DespawnOnExit(SystemState::Game),
        Clock,
        Text2d::default(),
        TextFont {
            font_size: FontSize::Px(28.),
            ..default()
        },
        Anchor::CENTER_RIGHT,
        HudPosition {
            side: 1.,
            offset: Vec2::new(0., HUD_HEIGHT),
            stretch: None,
        },
    ));

    let bar = |color, z| {
        (
            DespawnOnExit(SystemState::Game),
            Sprite::from_color(color, Vec2::new(1., BAR_HEIGHT)),
            Anchor::CENTER_LEFT,
            Transform::from_xyz(0., 0., z),
            HudPosition {
                side: -1.,
                offset: Vec2::Y * BAR_ABOVE_BOARD,
                stretch: Some(1.),
            },
        )
    };
    commands.spawn(bar(Color::srgb(0.1, 0.1, 0.11), 0.));
    commands.spawn((TimeBar, bar(CALM_COLOR, 1.)));
}

pub fn clock_text(game_state: &InternalGameState) -> String {
    format!("{}s", seconds_left(&game_state.0.timer))
}

/// Partly gone seconds still count, so that it only says 0 once the time is up.
fn seconds_left(timer: &Timer) -> u32 {
    timer.remaining_secs().ceil() as u32
}

pub(in crate::game) fn run_timer(
    session: Res<Session>,
    time: Res<Time>,
    real_time: Res<Time<Real>>,
    mut internal_game_state: ResMut<InternalGameState>,
    mut game_state: ResMut<NextState<GameState>>,
    mut sfx: MessageWriter<Sfx>,
) {
    let timer = &mut internal_game_state.0.timer;
    let before = seconds_left(timer);

    // Browsers stop the game while its tab is in the background, and the game's own time then goes on
    // where it was. The round doesn't: it would be a way to get more time to think.
    let delta = match session.mode {
        Mode::Replay(_) => time.delta(),
        Mode::Solo | Mode::Versus | Mode::Puzzle(_) => real_time.delta(),
    };

    // only the replay of one gets here
    let is_puzzle = session.mode.puzzle().is_some();
    if timer.tick(delta).just_finished() {
        // in versus the server says when the round is over
        if session.mode != Mode::Versus {
            sfx.write(if is_puzzle { Sfx::Solved } else { Sfx::TimeUp });
            game_state.set(GameState::Finished);
        }
    } else if !is_puzzle
        && seconds_left(timer) < before
        && seconds_left(timer) as f32 <= HURRY_SECONDS
    {
        sfx.write(Sfx::Hurry);
    }
}

fn show_timer(
    session: Res<Session>,
    internal_game_state: Res<InternalGameState>,
    clock: Single<(&mut Text2d, &mut TextColor), With<Clock>>,
    bar: Single<(&mut Sprite, &mut HudPosition), With<TimeBar>>,
) {
    let timer = &internal_game_state.0.timer;
    // puzzles don't have a clock, so their replays don't have one either
    let has_clock = session.mode.puzzle().is_none();
    let hurry = has_clock && timer.remaining_secs() <= HURRY_SECONDS;
    let (time, color, part) = match session.mode {
        Mode::Puzzle(id) => {
            let part = internal_game_state.0.score as f32 / id.puzzle().goal as f32;
            (String::new(), GOAL_COLOR, part.min(1.))
        }
        _ => {
            let color = if hurry { HURRY_COLOR } else { CALM_COLOR };
            let part = match session.mode {
                Mode::Replay(_) => timer.fraction(),
                _ => timer.fraction_remaining(),
            };
            let time = match has_clock {
                true => clock_text(&internal_game_state),
                false => String::new(),
            };
            (time, color, part)
        }
    };

    let (mut text, mut text_color) = clock.into_inner();
    if text.0 != time {
        text.0 = time;
    }
    text_color.set_if_neq(TextColor(if hurry { HURRY_COLOR } else { Color::WHITE }));

    let (mut sprite, mut position) = bar.into_inner();
    // a sprite that changes gets a new material, so the bar only becomes shorter by its transform
    if sprite.color != color {
        sprite.color = color;
    }
    position.stretch = Some(part);
}
