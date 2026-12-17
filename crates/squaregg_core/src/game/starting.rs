use bevy::prelude::*;

use crate::{despawn_screen, sfx::Sfx};

use super::GameState;

pub fn starting_plugin(app: &mut App) {
    app.add_systems(OnEnter(GameState::Starting), game_starting_setup)
        .add_systems(OnExit(GameState::Starting), despawn_screen::<OnStarting>)
        .add_systems(Update, countdown.run_if(in_state(GameState::Starting)));
}

// recurisvely despawn onstarting elements on exit
#[derive(Component)]
struct OnStarting;

#[derive(Component)]
struct CountdownText;

// Newtype to use a `Timer` for this screen as a resource
#[derive(Resource, Deref, DerefMut)]
struct StartingTimer(Timer);

fn game_starting_setup(mut commands: Commands) {
    commands.spawn((OnStarting, background())).with_child((
        CountdownText,
        Text::default(),
        TextFont {
            font_size: FontSize::Px(160.),
            ..default()
        },
    ));

    commands.insert_resource(StartingTimer(Timer::from_seconds(3.0, TimerMode::Once)));
}

fn background() -> Node {
    Node {
        display: Display::Flex,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        height: Val::Percent(100.),
        width: Val::Percent(100.),
        ..default()
    }
}

// 3, 2, 1, and then the round starts with a "GO!"
fn countdown(
    mut game_state: ResMut<NextState<GameState>>,
    time: Res<Time>,
    mut timer: ResMut<StartingTimer>,
    text: Single<(&mut Text, &mut UiTransform), With<CountdownText>>,
    mut sfx: MessageWriter<Sfx>,
) {
    if timer.tick(time.delta()).is_finished() {
        game_state.set(GameState::Playing);
        return;
    }

    let (mut text, mut transform) = text.into_inner();
    let number = timer.remaining_secs().ceil();
    if text.set_if_neq(Text(number.to_string())) {
        sfx.write(Sfx::Countdown);
    }

    // every number lands big and settles
    let since = number - timer.remaining_secs();
    let settled = EaseFunction::CubicOut.sample_clamped((since / 0.3).min(1.));
    transform.scale = Vec2::splat(1.8 - 0.8 * settled);
}
