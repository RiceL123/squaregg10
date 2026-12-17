//! Every finished round is recorded, and can be watched again from the results and the menu.

use std::collections::BTreeMap;

use bevy::{
    prelude::*,
    settings::{ReflectSettingsGroup, SaveSettingsSync, SettingsGroup},
};
use serde::{Deserialize, Serialize};

use crate::{
    controls::{Action, ActionInput},
    despawn_screen,
    layout::Touchscreen,
    sfx::Sfx,
};

use super::{
    playing::TilesPoppedEvent,
    pointers::{OtherPointers, OwnPointer, Pointer},
    session::{is_replay, Mode, Round, Session},
    view::Pressing,
    GameState, InternalGameState,
};

pub fn replay_plugin(app: &mut App) {
    app.insert_resource(Recording::new(Round::new(0), 1))
        .insert_resource(Playback {
            recording: Recording::new(Round::new(0), 1),
            next: 0,
        })
        .add_observer(record_pop)
        .add_systems(
            OnEnter(GameState::Playing),
            (
                start_recording.run_if(not(is_replay)),
                start_playback.run_if(is_replay),
            ),
        )
        .add_systems(
            Update,
            (
                record_pointers.run_if(not(is_replay)),
                (play, change_speed).run_if(is_replay),
            )
                .run_if(in_state(GameState::Playing)),
        )
        .add_systems(
            OnEnter(GameState::Finished),
            save_recording.run_if(not(is_replay)),
        )
        .add_systems(
            OnExit(GameState::Playing),
            (stop_playback, despawn_screen::<SpeedText>),
        );
}

#[derive(Clone, Serialize, Deserialize)]
enum Event {
    /// Player, x, y and selection.
    Pointer(i32, f32, f32, Option<[f32; 4]>),
    Left(i32),
    Popped(TilesPoppedEvent),
}

#[derive(Resource, Clone, Serialize, Deserialize)]
pub struct Recording {
    pub start: Round,
    /// With the milliseconds since the beginning of the round.
    events: Vec<(u32, Event)>,
    pub score: i32,
    /// The player's number in co-op, and 1 when playing alone.
    player: i32,
}

impl Recording {
    fn new(start: Round, player: i32) -> Self {
        Self {
            start,
            events: Vec::new(),
            score: 0,
            player,
        }
    }
}

/// The most recent one is first. They are saved as JSON, as they would be a lot longer as TOML.
#[derive(Resource, SettingsGroup, Reflect, Default)]
#[reflect(Resource, SettingsGroup, Default)]
pub struct SavedReplays {
    json: Vec<String>,
}

const MAX_SAVED: usize = 5;

impl SavedReplays {
    /// Leaves out the ones from a version that saved them differently.
    pub fn load(&self) -> Vec<Recording> {
        self.json
            .iter()
            .filter_map(|json| serde_json::from_str(json).ok())
            .collect()
    }
}

/// The recording that is being watched, and the next of its events.
#[derive(Resource)]
pub struct Playback {
    recording: Recording,
    next: usize,
}

impl Playback {
    /// Makes the next round a replay of this one.
    pub fn watch(&mut self, recording: Recording, session: &mut Session) {
        self.recording = recording;
        self.watch_again(session);
    }

    pub fn watch_again(&mut self, session: &mut Session) {
        *session = Session {
            mode: Mode::Replay,
            round: self.recording.start.clone(),
        };
    }
}

#[derive(Component)]
struct SpeedText;

const SPEEDS: [f32; 4] = [1., 2., 4., 8.];
const POINTER_INTERVAL_MS: u32 = 60;

fn now(state: &InternalGameState) -> u32 {
    state.0.timer.elapsed().as_millis() as u32
}

fn start_recording(
    mut recording: ResMut<Recording>,
    state: Res<InternalGameState>,
    session: Res<Session>,
    coop: Res<super::coop::CoopPlayers>,
) {
    let start = Round {
        map: session.round.map,
        board: state.0.board.clone(),
        starts_in_ms: 0,
        left_ms: state.0.timer.remaining().as_millis() as u64,
        score: state.0.score,
    };
    let player = match session.mode {
        Mode::Coop => coop.own_number,
        _ => 1,
    };
    *recording = Recording::new(start, player);
}

fn record_pop(
    popped: On<TilesPoppedEvent>,
    mut recording: ResMut<Recording>,
    state: Res<InternalGameState>,
    session: Res<Session>,
) {
    if session.mode != Mode::Replay {
        let event = Event::Popped(popped.clone());
        recording.events.push((now(&state), event));
    }
}

#[derive(Default)]
struct LastPointer {
    at: u32,
    pointer: Pointer,
}

fn record_pointers(
    mut recording: ResMut<Recording>,
    state: Res<InternalGameState>,
    own: Res<OwnPointer>,
    others: Res<OtherPointers>,
    mut last: Local<BTreeMap<i32, LastPointer>>,
) {
    let now = now(&state);
    if recording.events.is_empty() {
        last.clear();
    }

    let own = (recording.player, own.0);
    let pointers = others.0.iter().map(|(player, pointer)| (*player, *pointer));
    for (player, pointer) in pointers.chain([own]) {
        let (due, changed_selection) = match last.get(&player) {
            Some(last) => (
                last.pointer != pointer && now >= last.at + POINTER_INTERVAL_MS,
                // a selection that starts or ends between two intervals shouldn't be missed
                last.pointer.selection.is_some() != pointer.selection.is_some(),
            ),
            None => (true, true),
        };
        if due || changed_selection {
            let Pointer { x, y, selection } = pointer;
            let event = Event::Pointer(player, x, y, selection);
            recording.events.push((now, event));
            last.insert(player, LastPointer { at: now, pointer });
        }
    }

    last.retain(|player, _| {
        let here = *player == own.0 || others.0.contains_key(player);
        if !here {
            recording.events.push((now, Event::Left(*player)));
        }
        here
    });
}

fn save_recording(
    mut commands: Commands,
    mut recording: ResMut<Recording>,
    mut saved: ResMut<SavedReplays>,
    state: Res<InternalGameState>,
) {
    recording.score = state.0.score;
    if let Ok(json) = serde_json::to_string(&*recording) {
        saved.json.insert(0, json);
        saved.json.truncate(MAX_SAVED);
        commands.queue(SaveSettingsSync::IfChanged);
    }
}

fn start_playback(mut commands: Commands, mut playback: ResMut<Playback>) {
    playback.next = 0;
    commands.spawn((
        SpeedText,
        Text::default(),
        TextFont {
            font_size: FontSize::Px(22.),
            ..default()
        },
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(14.),
            width: Val::Percent(100.),
            ..default()
        },
        TextLayout::justify(Justify::Center),
    ));
}

fn play(
    mut commands: Commands,
    mut playback: ResMut<Playback>,
    mut pointers: ResMut<OtherPointers>,
    state: Res<InternalGameState>,
) {
    let now = now(&state);
    let Playback { recording, next } = &mut *playback;
    while let Some((_, event)) = recording.events.get(*next).filter(|(at, _)| *at <= now) {
        *next += 1;
        match event.clone() {
            Event::Pointer(player, x, y, selection) => {
                pointers.0.insert(player, Pointer { x, y, selection });
            }
            Event::Left(player) => {
                pointers.0.remove(&player);
            }
            Event::Popped(popped) => commands.trigger(popped),
        }
    }
}

fn change_speed(
    input: ActionInput,
    pressing: Pressing,
    touchscreen: Res<Touchscreen>,
    mut time: ResMut<Time<Virtual>>,
    mut text: Single<&mut Text, With<SpeedText>>,
    mut sfx: MessageWriter<Sfx>,
) {
    if input.just_pressed(Action::Select) || pressing.just_pressed() {
        let current = SPEEDS.iter().position(|s| *s == time.relative_speed());
        let next = current.map_or(0, |index| (index + 1) % SPEEDS.len());
        time.set_relative_speed(SPEEDS[next]);
        sfx.write(Sfx::Move);
    }

    let speed = time.relative_speed();
    text.set_if_neq(Text(match touchscreen.0 {
        true => format!("REPLAY {speed}x   Tap: speed"),
        false => format!(
            "REPLAY {speed}x   {} or click: speed   Escape: menu",
            input.key_name(Action::Select)
        ),
    }));
}

fn stop_playback(mut time: ResMut<Time<Virtual>>) {
    time.set_relative_speed(1.);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replays_are_saved_and_broken_ones_are_left_out() {
        let mut recording = Recording::new(Round::new(7), 1);
        recording.events = vec![(5, Event::Pointer(1, 2., 3., None)), (9, Event::Left(1))];
        recording.score = 42;
        let saved = SavedReplays {
            json: vec![
                "from another version".to_string(),
                serde_json::to_string(&recording).unwrap(),
            ],
        };

        let loaded = saved.load();
        assert_eq!(loaded.len(), 1);
        assert_eq!((loaded[0].score, loaded[0].events.len()), (42, 2));
    }
}
