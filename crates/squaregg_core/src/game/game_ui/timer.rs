//! The time that's left: a clock, and a bar above the board that runs out.

use bevy::{prelude::*, sprite::Anchor};

use crate::{
    despawn_screen,
    game::{
        session::{Mode, Session},
        GameState, InternalGameState,
    },
    menu::settings::GameConfig,
    sfx::Sfx,
    SystemState,
};

use super::{board::conversions::board_size, HUD_HEIGHT};

pub fn timer_plugin(app: &mut App) {
    app.add_systems(OnEnter(SystemState::Game), timer_setup)
        .add_systems(OnExit(SystemState::Game), despawn_screen::<OnTimer>)
        .add_systems(
            Update,
            run_timer
                .run_if(in_state(GameState::Playing))
                // or it could still end a round that the player just left
                .run_if(in_state(SystemState::Game)),
        )
        .add_systems(
            Update,
            show_timer
                .after(run_timer)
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
/// The last seconds turn red and are counted down out loud.
const HURRY_SECONDS: f32 = 10.;

const CALM_COLOR: Color = Color::srgb(1., 0.82, 0.37);
const HURRY_COLOR: Color = Color::srgb(0.94, 0.31, 0.24);

fn timer_setup(mut commands: Commands, config: Res<GameConfig>) {
    let board = board_size(&config);

    commands.spawn((
        OnTimer,
        Clock,
        Text2d::default(),
        TextFont {
            font_size: FontSize::Px(28.),
            ..default()
        },
        Anchor::CENTER_RIGHT,
        Transform::from_xyz(board.x / 2., board.y / 2. + HUD_HEIGHT, 0.),
    ));

    let bar = Vec2::new(board.x, BAR_HEIGHT);
    let position = Transform::from_xyz(-board.x / 2., board.y / 2. + 18., 0.);
    commands.spawn((
        OnTimer,
        Sprite::from_color(Color::srgb(0.1, 0.1, 0.11), bar),
        Anchor::CENTER_LEFT,
        position,
    ));
    commands.spawn((
        OnTimer,
        TimeBar,
        Sprite::from_color(CALM_COLOR, bar),
        Anchor::CENTER_LEFT,
        position.with_translation(position.translation + Vec3::Z),
    ));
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

    let coop = session.mode == Mode::Coop;
    // The server's clock doesn't wait for a browser tab that is in the background.
    let delta = if coop {
        real_time.delta()
    } else {
        time.delta()
    };

    if timer.tick(delta).just_finished() {
        // in co-op the server says when the round is over
        if !coop {
            sfx.write(Sfx::TimeUp);
            game_state.set(GameState::Finished);
        }
    } else if seconds_left(timer) < before && seconds_left(timer) as f32 <= HURRY_SECONDS {
        sfx.write(Sfx::Hurry);
    }
}

fn show_timer(
    internal_game_state: Res<InternalGameState>,
    config: Res<GameConfig>,
    clock: Single<(&mut Text2d, &mut TextColor), With<Clock>>,
    mut bar: Single<&mut Sprite, With<TimeBar>>,
) {
    let timer = &internal_game_state.0.timer;
    let seconds = seconds_left(timer);
    let hurry = timer.remaining_secs() <= HURRY_SECONDS;
    let color = if hurry { HURRY_COLOR } else { CALM_COLOR };

    let (mut text, mut text_color) = clock.into_inner();
    let time = format!("{}:{:02}", seconds / 60, seconds % 60);
    if text.0 != time {
        text.0 = time;
    }
    text_color.set_if_neq(TextColor(if hurry { HURRY_COLOR } else { Color::WHITE }));

    bar.color = color;
    let width = board_size(&config).x * timer.fraction_remaining();
    bar.custom_size = Some(Vec2::new(width, BAR_HEIGHT));
}
