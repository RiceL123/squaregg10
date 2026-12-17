//! The time that's left: a clock, and a bar above the board that runs out.

use bevy::{prelude::*, sprite::Anchor};

use crate::{
    despawn_screen,
    game::{
        bot::advice::Advice,
        replay_bar::is_paused,
        scrubber::is_scrubbing,
        session::{Mode, Session},
        view::{place_hud, HudPosition},
        GameState, InternalGameState,
    },
    sfx::Sfx,
    SystemState,
};

use super::HUD_HEIGHT;

pub fn timer_plugin(app: &mut App) {
    app.add_systems(OnEnter(SystemState::Game), timer_setup)
        .add_systems(OnExit(SystemState::Game), despawn_screen::<OnTimer>)
        .add_systems(
            Update,
            run_timer
                .run_if(in_state(GameState::Playing))
                .run_if(not(is_scrubbing))
                .run_if(not(is_paused))
                .run_if(not(resource_exists::<Advice>))
                // or it could still end a round that the player just left
                .run_if(in_state(SystemState::Game)),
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
struct OnTimer;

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

fn timer_setup(mut commands: Commands) {
    commands.spawn((
        OnTimer,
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
            OnTimer,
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
    let seconds = seconds_left(&game_state.0.timer);
    format!("{}:{:02}", seconds / 60, seconds % 60)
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
        Mode::Replay => time.delta(),
        Mode::Solo | Mode::Coop => real_time.delta(),
    };

    if timer.tick(delta).just_finished() {
        // in co-op the server says when the round is over
        if session.mode != Mode::Coop {
            sfx.write(Sfx::TimeUp);
            game_state.set(GameState::Finished);
        }
    } else if seconds_left(timer) < before && seconds_left(timer) as f32 <= HURRY_SECONDS {
        sfx.write(Sfx::Hurry);
    }
}

fn show_timer(
    internal_game_state: Res<InternalGameState>,
    clock: Single<(&mut Text2d, &mut TextColor), With<Clock>>,
    bar: Single<(&mut Sprite, &mut HudPosition), With<TimeBar>>,
) {
    let timer = &internal_game_state.0.timer;
    let hurry = timer.remaining_secs() <= HURRY_SECONDS;
    let color = if hurry { HURRY_COLOR } else { CALM_COLOR };

    let (mut text, mut text_color) = clock.into_inner();
    let time = clock_text(&internal_game_state);
    if text.0 != time {
        text.0 = time;
    }
    text_color.set_if_neq(TextColor(if hurry { HURRY_COLOR } else { Color::WHITE }));

    let (mut sprite, mut position) = bar.into_inner();
    // a sprite that changes gets a new material, so the bar only becomes shorter by its transform
    if sprite.color != color {
        sprite.color = color;
    }
    position.stretch = Some(timer.fraction_remaining());
}
