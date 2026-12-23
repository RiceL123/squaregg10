use std::time::Duration;

use bevy::prelude::*;

use crate::{background::PANEL_COLOR, sfx::Sfx};

use super::{session::Session, GameState};

pub fn starting_plugin(app: &mut App) {
    app.add_systems(OnEnter(GameState::Starting), game_starting_setup)
        .add_systems(Update, countdown.run_if(in_state(GameState::Starting)));
}

/// Of the countdown's numbers.
pub const NUMBER_SIZE: f32 = 160.;

#[derive(Component)]
struct CountdownText;

// Newtype to use a `Timer` for this screen as a resource
#[derive(Resource, Deref, DerefMut)]
struct StartingTimer(Timer);

fn game_starting_setup(mut commands: Commands, session: Res<Session>) {
    commands
        // behind the menu that can be opened on top of the round
        .spawn((
            DespawnOnExit(GameState::Starting),
            background(),
            GlobalZIndex(-2),
        ))
        .with_children(|parent| {
            // in front of the eggs that fall into their places
            let panel = Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::all(Val::Px(20.)),
                ..default()
            };
            parent
                .spawn((panel, BackgroundColor(PANEL_COLOR)))
                .with_children(|panel| {
                    panel.spawn((
                        CountdownText,
                        Text::default(),
                        TextFont {
                            font_size: FontSize::Px(NUMBER_SIZE),
                            ..default()
                        },
                    ));
                    panel.spawn((
                        Text::new(
                            "Select eggs that add up to 10\nOverlap the last area for a combo",
                        ),
                        TextLayout::justify(Justify::Center),
                    ));
                });
        });

    commands.insert_resource(StartingTimer(Timer::new(
        Duration::from_millis(session.round.starts_in_ms),
        TimerMode::Once,
    )));
}

fn background() -> Node {
    Node {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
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
    // unlike the game's own time, this doesn't slow down with the frame rate
    time: Res<Time<Real>>,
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
