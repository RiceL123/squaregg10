//! What is below the board in a replay: whether it's paused, how fast it goes and what the keys do, or
//! what the bot would have done. `bot/advice.rs` finds that out.

use bevy::{
    picking::{events::PointerPress, hover::HoverMap},
    prelude::*,
};

use crate::{
    button::{COMPACT_BUTTON_SIZE, NORMAL_BUTTON, SELECTED_BUTTON},
    controls::{Action, ActionInput},
    despawn_screen,
    layout::{Layout, Touchscreen},
    menu::no_menu,
    sfx::Sfx,
};

use super::{
    bot::advice::{Advice, AskBot},
    replay::{GoBack, Playback, WatchBot},
    scrubber::{is_scrubbing, ScrubberSystems},
    session::is_replay,
    view::{Pressing, View},
    GameState,
};

pub fn replay_bar_plugin(app: &mut App) {
    app.init_resource::<Paused>()
        .add_systems(OnEnter(GameState::Playing), spawn.run_if(is_replay))
        .add_systems(
            Update,
            (
                (
                    // selecting something else is what starts the bot's play then
                    pause.run_if(not(resource_exists::<Advice>)),
                    press_keys,
                )
                    .chain()
                    .after(ScrubberSystems)
                    .run_if(no_menu)
                    .run_if(not(is_scrubbing)),
                (show, mark_touched_keys),
            )
                .chain()
                .run_if(is_replay)
                .run_if(in_state(GameState::Playing)),
        )
        .add_systems(
            OnExit(GameState::Playing),
            (
                despawn_screen::<ReplayBar>,
                |mut time: ResMut<Time<Virtual>>, mut paused: ResMut<Paused>| {
                    time.set_relative_speed(1.);
                    paused.0 = false;
                },
            ),
        );
}

/// Only the round stands still then, and not the menu that can be opened on top of it.
#[derive(Resource, Default)]
pub struct Paused(pub bool);

pub fn is_paused(paused: Res<Paused>) -> bool {
    paused.0
}

#[derive(Component)]
struct ReplayBar;

#[derive(Component)]
struct BarText;

/// In a node of their own, so that they stay together when there isn't room beside the text.
#[derive(Component)]
struct BarKeys;

/// Something to click or tap. The keyboard and the gamepad have their own keys for these.
#[derive(Component, Clone, Copy, PartialEq)]
enum BarKey {
    Speed,
    AskBot,
    Resume,
    WatchBot,
    /// To the player's own round, after having watched the bot.
    GoBack,
}

impl BarKey {
    fn action(self) -> Action {
        match self {
            BarKey::Speed => Action::Down,
            BarKey::AskBot => Action::Up,
            BarKey::WatchBot => Action::Select,
            BarKey::Resume | BarKey::GoBack => Action::Cancel,
        }
    }

    fn label(self) -> &'static str {
        match self {
            BarKey::Speed => "speed",
            BarKey::AskBot => "best play",
            BarKey::WatchBot => "watch",
            BarKey::Resume => "resume",
            BarKey::GoBack => "go back",
        }
    }
}

const SPEEDS: [f32; 4] = [1., 2., 4., 8.];
const FONT_SIZE: f32 = 20.;
const KEY_HEIGHT: f32 = 44.;
/// From here on there is room for everything that could be said.
const WIDE: f32 = 1200.;

fn spawn(mut commands: Commands) {
    commands.spawn((
        ReplayBar,
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(2.),
            width: Val::Percent(100.),
            padding: UiRect::horizontal(Val::Px(12.)),
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            column_gap: Val::Px(20.),
            row_gap: Val::Px(6.),
            ..default()
        },
        // behind the menu that can be opened on top of the round
        GlobalZIndex(-2),
        children![
            (
                BarText,
                Text::default(),
                TextFont::from_font_size(FONT_SIZE),
                TextLayout::justify(Justify::Center),
            ),
            (
                BarKeys,
                Node {
                    column_gap: Val::Px(12.),
                    ..default()
                },
            )
        ],
    ));
}

fn pause(
    input: ActionInput,
    pressing: Pressing,
    view: Res<View>,
    mut presses: MessageReader<PointerPress>,
    keys: Query<(), With<BarKey>>,
    mut paused: ResMut<Paused>,
    mut sfx: MessageWriter<Sfx>,
) {
    let on_key = presses.read().any(|press| keys.contains(press.entity));
    // the buttons and the time bar are above the board
    let place = pressing.pressed_at().filter(|_| pressing.just_pressed());
    let clicked = place.is_some_and(|place| view.to_screen(place).y < view.board.y / 2.);
    if input.just_pressed(Action::Select) || (clicked && !on_key) {
        paused.0 = !paused.0;
        sfx.write(Sfx::Move);
    }
}

fn press_keys(
    mut commands: Commands,
    input: ActionInput,
    mut presses: MessageReader<PointerPress>,
    keys: Query<&BarKey>,
    mut time: ResMut<Time<Virtual>>,
    mut paused: ResMut<Paused>,
    mut sfx: MessageWriter<Sfx>,
) {
    let pressed = presses.read().find_map(|press| keys.get(press.entity).ok());
    let pressed = pressed.or_else(|| keys.iter().find(|key| input.just_pressed(key.action())));
    let Some(key) = pressed else {
        return;
    };
    // the bot's answer keeps the replay waiting by itself, and after the other ones it goes on
    if *key != BarKey::Speed {
        paused.0 = false;
    }
    match key {
        BarKey::Speed => {
            let current = SPEEDS.iter().position(|s| *s == time.relative_speed());
            let next = current.map_or(0, |index| (index + 1) % SPEEDS.len());
            time.set_relative_speed(SPEEDS[next]);
        }
        BarKey::AskBot => commands.trigger(AskBot),
        BarKey::Resume => commands.remove_resource::<Advice>(),
        BarKey::WatchBot => commands.trigger(WatchBot),
        BarKey::GoBack => commands.trigger(GoBack),
    }
    sfx.write(Sfx::Select);
}

fn show(
    mut commands: Commands,
    input: ActionInput,
    touchscreen: Res<Touchscreen>,
    layout: Res<Layout>,
    time: Res<Time<Virtual>>,
    paused: Res<Paused>,
    playback: Res<Playback>,
    advice: Option<Res<Advice>>,
    bar: Single<Entity, With<BarKeys>>,
    mut text: Single<&mut Text, With<BarText>>,
    mut shown: Local<(Option<Entity>, Vec<String>)>,
) {
    let wanted = match &advice {
        Some(advice) if advice.has_moves() => vec![BarKey::WatchBot, BarKey::Resume],
        Some(_) => vec![BarKey::Resume],
        None if playback.can_go_back() => vec![BarKey::Speed, BarKey::GoBack],
        None if playback.is_bots() => vec![BarKey::Speed],
        None => vec![BarKey::Speed, BarKey::AskBot],
    };
    let labels = wanted.iter().map(|key| match touchscreen.0 {
        true => key.label()[..1].to_uppercase() + &key.label()[1..],
        false => {
            let name = input.key_name(key.action());
            format!("{}: {}", name.trim_start_matches("Arrow"), key.label())
        }
    });
    let wanted_keys = (Some(*bar), labels.collect());
    if *shown != wanted_keys {
        *shown = wanted_keys;
        commands
            .entity(*bar)
            .despawn_children()
            .with_children(|bar| {
                for (key, label) in wanted.into_iter().zip(&shown.1) {
                    spawn_key(bar, key, label, &layout);
                }
            });
    }

    let speed = time.relative_speed();
    let (state, select) = match paused.0 {
        true => ("PAUSED", "play"),
        false => ("REPLAY", "pause"),
    };
    let mut says = match &advice {
        Some(advice) => advice.text(),
        None if touchscreen.0 => format!("{state} {speed}x   Tap: {select}"),
        None => format!(
            "{state} {speed}x   {} or click: {select}   {} / {}: time",
            input.key_name(Action::Select),
            input.key_name(Action::Left).trim_start_matches("Arrow"),
            input.key_name(Action::Right).trim_start_matches("Arrow"),
        ),
    };
    if advice.is_none() && !touchscreen.0 && layout.ui_size.x >= WIDE {
        says += "   Escape: menu";
    }
    text.set_if_neq(Text(says));
}

/// These aren't buttons that can be selected, as the keys for that go through the replay.
fn spawn_key(bar: &mut ChildSpawnerCommands<'_>, key: BarKey, label: &str, layout: &Layout) {
    let height = match key {
        // there is more room below the board while it's paused
        BarKey::WatchBot | BarKey::Resume if layout.is_phone() => COMPACT_BUTTON_SIZE.y,
        _ => KEY_HEIGHT,
    };
    bar.spawn((
        key,
        BackgroundColor(NORMAL_BUTTON),
        BorderColor::all(Color::BLACK),
        Node {
            height: Val::Px(height),
            padding: UiRect::horizontal(Val::Px(16.)),
            border: UiRect::all(Val::Px(4.)),
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(Val::Px(10.)),
            ..default()
        },
    ))
    .with_child((
        Text::new(label),
        TextFont::from_font_size(FONT_SIZE),
        Pickable::IGNORE,
    ));
}

fn mark_touched_keys(
    touches: Res<HoverMap>,
    mut keys: Query<(Entity, &mut BackgroundColor), With<BarKey>>,
) {
    for (key, mut color) in &mut keys {
        let touched = touches.values().any(|touch| touch.contains_key(&key));
        color.set_if_neq(BackgroundColor(match touched {
            true => SELECTED_BUTTON,
            false => NORMAL_BUTTON,
        }));
    }
}
