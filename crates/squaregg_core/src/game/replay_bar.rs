//! What is below the board in a replay: buttons like the ones below a video, or what the bot would have
//! done. `bot/advice.rs` finds that out.

use bevy::{picking::events::PointerPress, prelude::*};

use crate::{
    button::BUTTON_SIZE,
    controls::{Action, ActionInput},
    icons::Icon,
    layout::Layout,
    menu::no_menu,
    sfx::Sfx,
};

use super::{
    bar::{bar, bar_keys, bar_text, spawn_key, BarKey, KEY_HEIGHT},
    bot::advice::{Advice, AskBot},
    replay::{GoBack, LeaveReplay, Playback, WatchBot},
    scrubber::{is_scrubbing, ScrubberSystems, Skip},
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
                press_keys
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

#[derive(Component, Clone, Copy, PartialEq, Debug)]
enum ReplayKey {
    Back,
    Pause,
    Forward,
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
            ReplayKey::Back => Action::Left,
            ReplayKey::Forward => Action::Right,
            ReplayKey::Speed => Action::Down,
            ReplayKey::AskBot => Action::Up,
            ReplayKey::Pause | ReplayKey::WatchBot => Action::Select,
            ReplayKey::Resume | ReplayKey::GoBack => Action::Cancel,
        }
    }

    fn just_pressed(self, input: &ActionInput) -> bool {
        match self {
            // scrubber.rs does that, as it goes on for as long as they are held
            ReplayKey::Back | ReplayKey::Forward => false,
            _ => input.just_pressed(self.action()),
        }
    }

    /// Its icon, its label and what it does.
    fn looks(self, paused: bool, speed: f32) -> (Icon, String, &'static str) {
        let (icon, label, tip) = match self {
            ReplayKey::Back => (Icon::Back, "5s", "5 seconds back"),
            ReplayKey::Pause if paused => (Icon::Play, "", "Play"),
            ReplayKey::Pause => (Icon::Pause, "", "Pause"),
            ReplayKey::Forward => (Icon::Forward, "5s", "5 seconds forward"),
            ReplayKey::Speed => return (Icon::Speed, format!("{speed}x"), "Speed"),
            ReplayKey::AskBot => (Icon::Idea, "Best play", "What the bot would do here"),
            ReplayKey::WatchBot => (Icon::Play, "Watch", "Let the bot go on from here"),
            ReplayKey::Resume => (Icon::Close, "Close", "Back to the replay"),
            ReplayKey::GoBack => (Icon::Undo, "Go back", "Back to what really happened"),
        };
        (icon, label.to_string(), tip)
    }
}

const SPEEDS: [f32; 4] = [1., 2., 4., 8.];

fn spawn(mut commands: Commands) {
    commands.spawn((
        DespawnOnExit(GameState::Playing),
        bar(),
        children![(BarText, bar_text()), (BarKeys, bar_keys())],
    ));
}

fn press_keys(
    mut commands: Commands,
    input: ActionInput,
    pressing: Pressing,
    view: Res<View>,
    mut presses: MessageReader<PointerPress>,
    keys: Query<&ReplayKey>,
    playback: Res<Playback>,
    advice: Option<Res<Advice>>,
    mut time: ResMut<Time<Virtual>>,
    mut paused: ResMut<Paused>,
    mut sfx: MessageWriter<Sfx>,
) {
    let clicked = presses.read().find_map(|press| keys.get(press.entity).ok());
    let with_key = || keys.iter().find(|key| key.just_pressed(&input));
    // the board does the same as the biggest button, like in a video
    let on_board = || {
        let place = pressing.pressed_at().filter(|_| pressing.just_pressed())?;
        let is_on_board = view.to_screen(place).y.abs() < view.board.y / 2.;
        let pause = keys.iter().find(|key| **key == ReplayKey::Pause);
        pause.filter(|_| is_on_board)
    };
    let Some(key) = clicked.or_else(with_key).or_else(on_board) else {
        // out of the bot's part of it first, and then out of the replay
        let with_bot = advice.is_some() || playback.can_go_back();
        if !with_bot && input.just_pressed(Action::Cancel) {
            commands.trigger(LeaveReplay);
            sfx.write(Sfx::Select);
        }
        return;
    };
    match key {
        ReplayKey::Back => commands.trigger(Skip::Back),
        ReplayKey::Forward => commands.trigger(Skip::Forward),
        ReplayKey::Pause => paused.0 = !paused.0,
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
    // the bot's answer keeps the replay waiting by itself, and after the other ones it goes on
    if matches!(
        key,
        ReplayKey::AskBot | ReplayKey::Resume | ReplayKey::WatchBot | ReplayKey::GoBack
    ) {
        paused.0 = false;
    }
    sfx.write(Sfx::Select);
}

fn show(
    mut commands: Commands,
    input: ActionInput,
    layout: Res<Layout>,
    time: Res<Time<Virtual>>,
    paused: Res<Paused>,
    playback: Res<Playback>,
    advice: Option<Res<Advice>>,
    bar: Single<Entity, With<BarKeys>>,
    text: Single<(&mut Text, &mut Node), With<BarText>>,
    mut keys: Query<(&ReplayKey, &mut BarKey)>,
    mut shown: Local<Option<(Entity, Vec<(ReplayKey, f32)>)>>,
) {
    let look = |key: ReplayKey| {
        let (icon, mut label, tip) = key.looks(paused.0, time.relative_speed());
        // on a phone held upright there is no room for more than their icons
        if layout.portrait && matches!(key, ReplayKey::Back | ReplayKey::Forward) {
            label.clear();
        }
        let name = input.key_name(key.action());
        let tip = format!("{tip} ({})", name.trim_start_matches("Arrow"));
        BarKey { icon, label, tip }
    };
    let wanted = wanted_keys(&playback, advice.as_deref());
    let heights = wanted.iter().map(|key| (*key, key_height(*key, &layout)));
    let wanted = Some((*bar, heights.collect()));
    if *shown != wanted {
        *shown = wanted;
        commands
            .entity(*bar)
            .despawn_children()
            .with_children(|bar| {
                for (key, height) in shown.iter().flat_map(|(_, keys)| keys) {
                    spawn_key(bar, *key, look(*key), *height);
                }
            });
    } else {
        for (key, mut now) in &mut keys {
            now.set_if_neq(look(*key));
        }
    }

    let (mut text, mut node) = text.into_inner();
    let says = advice.map_or_else(String::new, |advice| advice.text());
    let display = match says.is_empty() {
        true => Display::None,
        false => Display::Flex,
    };
    if node.display != display {
        node.display = display;
    }
    text.set_if_neq(Text(says));
}

fn wanted_keys(playback: &Playback, advice: Option<&Advice>) -> Vec<ReplayKey> {
    use ReplayKey::*;
    match advice {
        Some(advice) if advice.has_moves() => vec![WatchBot, Resume],
        Some(_) => vec![Resume],
        None => {
            let mut keys = vec![Back, Pause, Forward, Speed];
            if playback.can_go_back() {
                keys.push(GoBack);
            } else if playback.bot().is_none() && playback.puzzle().is_none() {
                keys.push(AskBot);
            }
            keys
        }
    }
}

/// There is more room below the board while it's paused.
fn key_height(key: ReplayKey, layout: &Layout) -> f32 {
    match key {
        ReplayKey::WatchBot | ReplayKey::Resume if layout.is_phone() => BUTTON_SIZE.y,
        _ => KEY_HEIGHT,
    }
}
