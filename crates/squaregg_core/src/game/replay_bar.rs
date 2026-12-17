//! What is below the board in a replay: whether it's paused, how fast it goes and what the keys do, or
//! what the bot would have done. `bot/advice.rs` finds that out.

use bevy::{picking::events::PointerPress, prelude::*};

use crate::{
    button::COMPACT_BUTTON_SIZE,
    controls::{Action, ActionInput},
    layout::{Layout, Touchscreen},
    menu::no_menu,
    sfx::Sfx,
};

use super::{
    bar::{bar, bar_keys, bar_text, spawn_key, KEY_HEIGHT},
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
                show,
            )
                .chain()
                .run_if(is_replay)
                .run_if(in_state(GameState::Playing)),
        )
        .add_systems(
            OnExit(GameState::Playing),
            |mut time: ResMut<Time<Virtual>>, mut paused: ResMut<Paused>| {
                time.set_relative_speed(1.);
                paused.0 = false;
            },
        );
}

/// Only the round stands still then, and not the menu that can be opened on top of it.
#[derive(Resource, Default)]
pub struct Paused(pub bool);

pub fn is_paused(paused: Res<Paused>) -> bool {
    paused.0
}

#[derive(Component)]
struct BarText;

#[derive(Component)]
struct BarKeys;

#[derive(Component, Clone, Copy, PartialEq)]
enum ReplayKey {
    Speed,
    AskBot,
    Resume,
    WatchBot,
    /// To the player's own round, after having watched the bot.
    GoBack,
}

impl ReplayKey {
    fn action(self) -> Action {
        match self {
            ReplayKey::Speed => Action::Down,
            ReplayKey::AskBot => Action::Up,
            ReplayKey::WatchBot => Action::Select,
            ReplayKey::Resume | ReplayKey::GoBack => Action::Cancel,
        }
    }

    fn label(self) -> &'static str {
        match self {
            ReplayKey::Speed => "speed",
            ReplayKey::AskBot => "best play",
            ReplayKey::WatchBot => "watch",
            ReplayKey::Resume => "resume",
            ReplayKey::GoBack => "go back",
        }
    }
}

const SPEEDS: [f32; 4] = [1., 2., 4., 8.];
/// From here on there is room for everything that could be said.
const WIDE: f32 = 1200.;

fn spawn(mut commands: Commands) {
    commands.spawn((
        DespawnOnExit(GameState::Playing),
        bar(),
        children![(BarText, bar_text()), (BarKeys, bar_keys())],
    ));
}

fn pause(
    input: ActionInput,
    pressing: Pressing,
    view: Res<View>,
    mut presses: MessageReader<PointerPress>,
    keys: Query<(), With<ReplayKey>>,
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
    keys: Query<&ReplayKey>,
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
    if *key != ReplayKey::Speed {
        paused.0 = false;
    }
    match key {
        ReplayKey::Speed => {
            let current = SPEEDS.iter().position(|s| *s == time.relative_speed());
            let next = current.map_or(0, |index| (index + 1) % SPEEDS.len());
            time.set_relative_speed(SPEEDS[next]);
        }
        ReplayKey::AskBot => commands.trigger(AskBot),
        ReplayKey::Resume => commands.remove_resource::<Advice>(),
        ReplayKey::WatchBot => commands.trigger(WatchBot),
        ReplayKey::GoBack => commands.trigger(GoBack),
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
        Some(advice) if advice.has_moves() => vec![ReplayKey::WatchBot, ReplayKey::Resume],
        Some(_) => vec![ReplayKey::Resume],
        None if playback.can_go_back() => vec![ReplayKey::Speed, ReplayKey::GoBack],
        None if playback.bot().is_some() => vec![ReplayKey::Speed],
        None => vec![ReplayKey::Speed, ReplayKey::AskBot],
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
                    spawn_key(bar, key, label, key_height(key, &layout));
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

/// There is more room below the board while it's paused.
fn key_height(key: ReplayKey, layout: &Layout) -> f32 {
    match key {
        ReplayKey::WatchBot | ReplayKey::Resume if layout.is_phone() => COMPACT_BUTTON_SIZE.y,
        _ => KEY_HEIGHT,
    }
}
