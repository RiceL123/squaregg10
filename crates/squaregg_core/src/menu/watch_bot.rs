//! A bot thinks about a map, and then its round is played like a replay.

use std::time::Duration;

use bevy::{input_focus::AutoFocus, prelude::*, ui_widgets::Activate};

use crate::{
    background::PANEL_COLOR,
    button::{spawn_button, BUTTON_SIZE},
    game::{
        bot::{list::ListedBot, plan::Plan, Bot},
        replay::{OpenedFrom, Playback, Recording},
        session::{map_name, Round, Session},
        squaregg::Squaregg,
    },
    SystemState,
};

use super::{maps::MapToShow, settings::GameConfig, MenuButtonAction, MenuState};

pub fn watch_bot_plugin(app: &mut App) {
    app.add_systems(OnEnter(MenuState::WatchBot), setup)
        .add_systems(OnExit(MenuState::WatchBot), stop)
        .add_systems(
            Update,
            (think, show_progress)
                .chain()
                .run_if(in_state(MenuState::WatchBot)),
        )
        .add_observer(try_again);
}

/// Who should play which map.
#[derive(Resource, Clone, Copy)]
pub struct BotRound {
    pub map: u32,
    pub bot: &'static ListedBot,
}

#[derive(Resource)]
struct Thinking {
    plan: Plan,
    since: Duration,
}

/// A longer look at the board finds more points, but nobody wants to wait for long.
const THINK: Duration = Duration::from_secs(5);

#[derive(Component)]
struct ProgressText;

#[derive(Component)]
struct ProgressBar;

#[derive(Component)]
struct Buttons;

#[derive(Component)]
struct TryAgainButton;

fn setup(
    mut commands: Commands,
    round: Res<BotRound>,
    mut bot: NonSendMut<Bot>,
    time: Res<Time<Real>>,
) {
    let BotRound { map, bot: who } = *round;
    let game = Squaregg::from_round(&Round::new(map));
    commands.insert_resource(Thinking {
        plan: Plan::new(&mut bot, who, &game, THINK),
        since: time.elapsed(),
    });

    commands
        .spawn((
            DespawnOnExit(MenuState::WatchBot),
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                row_gap: Val::Px(20.),
                height: Val::Percent(100.),
                width: Val::Percent(100.),
                ..default()
            },
        ))
        .with_children(|screen| {
            screen
                .spawn((
                    BackgroundColor(PANEL_COLOR),
                    Node {
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        row_gap: Val::Px(16.),
                        padding: UiRect::all(Val::Px(24.)),
                        max_width: Val::Px(440.),
                        ..default()
                    },
                ))
                .with_children(|panel| {
                    panel.spawn(Text::new(format!("Map {}", map_name(map))));
                    panel.spawn((
                        ProgressText,
                        // show_progress fills in the text
                        Text::default(),
                        TextLayout::justify(Justify::Center),
                    ));
                    panel
                        .spawn((
                            BackgroundColor(Color::BLACK),
                            Node {
                                width: Val::Px(300.),
                                height: Val::Px(12.),
                                ..default()
                            },
                        ))
                        .with_child((ProgressBar, BackgroundColor(Color::WHITE), Node::default()));
                });
            screen
                .spawn((
                    Buttons,
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(16.),
                        ..default()
                    },
                ))
                .with_children(|buttons| {
                    let back = (MenuButtonAction::Bots, AutoFocus);
                    spawn_button(buttons, back, BUTTON_SIZE, "Back");
                });
        });
}

fn think(
    mut thinking: ResMut<Thinking>,
    mut bot: NonSendMut<Bot>,
    config: Res<GameConfig>,
    round: Res<BotRound>,
    mut map_to_show: ResMut<MapToShow>,
    mut playback: ResMut<Playback>,
    mut session: ResMut<Session>,
    mut menu_state: ResMut<NextState<MenuState>>,
    mut system_state: ResMut<NextState<SystemState>>,
) {
    if thinking.plan.go_on(&mut bot) {
        let (BotRound { map, bot }, pops) = (*round, thinking.plan.pops.clone());
        let recording = Recording::by_bot(bot, map, pops, &config);
        playback.watch(recording, OpenedFrom::Bots, &mut session);
        map_to_show.0 = None;
        menu_state.set(MenuState::Disabled);
        system_state.set(SystemState::Game);
    }
}

fn show_progress(
    mut commands: Commands,
    thinking: Res<Thinking>,
    round: Res<BotRound>,
    bot: NonSend<Bot>,
    time: Res<Time<Real>>,
    mut text: Single<&mut Text, With<ProgressText>>,
    mut bar: Single<&mut Node, With<ProgressBar>>,
    buttons: Single<Entity, With<Buttons>>,
) {
    if let Some(trouble) = bot.trouble(round.bot) {
        if text.set_if_neq(Text(trouble.to_string())) {
            bar.width = Val::ZERO;
            commands
                .entity(*buttons)
                .despawn_children()
                .with_children(|buttons| {
                    let again = (TryAgainButton, AutoFocus);
                    spawn_button(buttons, again, BUTTON_SIZE, "Try again");
                    let back = MenuButtonAction::Bots;
                    spawn_button(buttons, back, BUTTON_SIZE, "Back");
                });
        }
        return;
    }
    // one that doesn't plan the whole round at once takes a bit longer than the bar
    let name = &round.bot.name;
    text.set_if_neq(Text(match thinking.plan.pops.last() {
        None => format!("{name} is thinking..."),
        Some(last) => format!("{name} has {} points so far...", last.score),
    }));
    let passed = (time.elapsed() - thinking.since).as_secs_f32() / THINK.as_secs_f32();
    bar.width = Val::Percent(100. * passed.min(1.));
}

fn try_again(
    activate: On<Activate>,
    button: Query<(), With<TryAgainButton>>,
    mut menu_state: ResMut<NextState<MenuState>>,
) {
    if button.contains(activate.entity) {
        menu_state.set(MenuState::WatchBot);
    }
}

fn stop(mut commands: Commands, mut bot: NonSendMut<Bot>) {
    commands.remove_resource::<Thinking>();
    bot.stop();
}
