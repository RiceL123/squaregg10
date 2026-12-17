//! Every finished round is recorded, and can be watched again from the results and the menu.

use std::{collections::BTreeMap, time::Duration};

use bevy::{
    prelude::*,
    settings::{ReflectSettingsGroup, SaveSettingsSync, SettingsGroup},
};
use serde::{Deserialize, Serialize};

use crate::{
    controls::{Action, ActionInput},
    despawn_screen,
    layout::Touchscreen,
    menu::no_menu,
    sfx::Sfx,
};

use super::{
    game_ui::timer::run_timer,
    playing::{BoardCorrectedEvent, TilesPoppedEvent},
    pointers::{OtherPointers, OwnPointer, Pointer},
    scrubber::{is_scrubbing, ScrubberSystems},
    session::{is_replay, Mode, Round, Session},
    squaregg::{Squaregg, DURATION},
    team_stats::{PlayerStats, TeamStats, ALONE},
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
        .add_observer(record_correction)
        .add_observer(go_to)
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
                // after the clock, or the last pops would be missing
                play.after(run_timer).run_if(is_replay),
                change_speed
                    .after(ScrubberSystems)
                    .run_if(is_replay)
                    .run_if(no_menu)
                    .run_if(not(is_scrubbing)),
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
    Corrected(BoardCorrectedEvent),
}

#[derive(Resource, Clone, Serialize, Deserialize)]
pub struct Recording {
    pub start: Round,
    /// With the milliseconds since the beginning of the round.
    events: Vec<(u32, Event)>,
    pub score: i32,
    /// Earlier than the time was up if the player ended the round. Older recordings don't have it.
    #[serde(default = "full_round")]
    end_ms: u32,
    /// The player's number in co-op, and 1 when playing alone.
    player: i32,
    /// Who got which points. Older recordings don't have it.
    #[serde(default)]
    team: TeamStats,
    /// What was recorded last of everyone who is here.
    #[serde(skip)]
    last: BTreeMap<i32, LastPointer>,
}

fn full_round() -> u32 {
    DURATION.as_millis() as u32
}

impl Recording {
    fn new(start: Round, player: i32) -> Self {
        Self {
            start,
            events: Vec::new(),
            score: 0,
            end_ms: full_round(),
            player,
            team: TeamStats::default(),
            last: BTreeMap::new(),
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
/// A browser keeps about 5 million characters per website, and the other games there need some too.
const MAX_SAVED_LENGTH: usize = 1_500_000;

impl SavedReplays {
    /// Leaves out the ones from a version that saved them differently.
    pub fn load(&self) -> Vec<Recording> {
        self.json
            .iter()
            .filter_map(|json| serde_json::from_str(json).ok())
            .collect()
    }

    /// Makes room by dropping the oldest ones.
    fn add(&mut self, json: String) {
        if json.len() > MAX_SAVED_LENGTH {
            return;
        }
        self.json.insert(0, json);
        self.json.truncate(MAX_SAVED);
        let mut length = 0;
        self.json.retain(|json| {
            length += json.len();
            length <= MAX_SAVED_LENGTH
        });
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

    pub fn team(&self) -> TeamStats {
        let Recording { team, events, .. } = &self.recording;
        if !team.is_empty() {
            return team.clone();
        }
        let alone = count_pops(ALONE, events);
        // it's different if there was a team
        match alone.points == self.recording.score {
            true => TeamStats::new(ALONE, [alone]),
            false => TeamStats::default(),
        }
    }

    /// When there is only one player.
    pub fn so_far(&self, player: i32) -> PlayerStats {
        count_pops(player, &self.recording.events[..self.next])
    }

    /// What the round and everyone's pointers were like after this time. It goes on from there.
    fn go_to(&mut self, elapsed: Duration) -> (Squaregg, BTreeMap<i32, Pointer>) {
        let mut round = Squaregg::from_round(&self.recording.start);
        // the time still has to run out by itself for the round to end
        let last = Duration::from_millis(self.recording.end_ms.saturating_sub(1) as u64);
        let elapsed = elapsed.min(last).max(round.timer.elapsed());
        round.timer.set_elapsed(elapsed);

        let events = &self.recording.events;
        let now = elapsed.as_millis() as u32;
        self.next = events.partition_point(|(at, _)| *at <= now);

        let mut pointers = BTreeMap::new();
        for (_, event) in &events[..self.next] {
            match event {
                Event::Pointer(player, x, y, selection) => {
                    let (x, y, selection) = (*x, *y, *selection);
                    pointers.insert(*player, Pointer { x, y, selection });
                }
                Event::Left(player) => {
                    pointers.remove(player);
                }
                Event::Popped(popped) => round.apply(popped),
                Event::Corrected(corrected) => round.correct(corrected),
            }
        }
        (round, pointers)
    }
}

fn count_pops(player: i32, events: &[(u32, Event)]) -> PlayerStats {
    let mut stats = PlayerStats::new(player);
    for (_, event) in events {
        if let Event::Popped(popped) = event {
            stats.count(popped);
        }
    }
    stats
}

/// Makes the replay go on from another moment, this long after a full round would have begun.
#[derive(bevy::prelude::Event)]
pub struct GoTo(pub Duration);

/// The board isn't the one from before any more, so whatever shows it has to look again.
#[derive(bevy::prelude::Event)]
pub struct BoardReplaced;

fn go_to(
    to: On<GoTo>,
    mut commands: Commands,
    mut playback: ResMut<Playback>,
    mut state: ResMut<InternalGameState>,
    mut pointers: ResMut<OtherPointers>,
) {
    (state.0, pointers.0) = playback.go_to(to.0);
    commands.trigger(BoardReplaced);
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

fn record_correction(
    corrected: On<BoardCorrectedEvent>,
    mut recording: ResMut<Recording>,
    state: Res<InternalGameState>,
    session: Res<Session>,
) {
    if session.mode != Mode::Replay {
        let event = Event::Corrected(corrected.clone());
        recording.events.push((now(&state), event));
    }
}

#[derive(Clone)]
struct LastPointer {
    at: u32,
    pointer: Pointer,
}

fn record_pointers(
    mut recording: ResMut<Recording>,
    state: Res<InternalGameState>,
    own: Res<OwnPointer>,
    others: Res<OtherPointers>,
) {
    let now = now(&state);
    let Recording {
        events,
        last,
        player,
        ..
    } = &mut *recording;

    let own = (*player, own.0);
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
            events.push((now, event));
            last.insert(player, LastPointer { at: now, pointer });
        }
    }

    last.retain(|player, _| {
        let here = *player == own.0 || others.0.contains_key(player);
        if !here {
            events.push((now, Event::Left(*player)));
        }
        here
    });
}

fn save_recording(
    mut commands: Commands,
    mut recording: ResMut<Recording>,
    mut saved: ResMut<SavedReplays>,
    state: Res<InternalGameState>,
    team: Res<TeamStats>,
) {
    recording.score = state.0.score;
    recording.end_ms = now(&state);
    recording.team = team.clone();
    if let Ok(json) = serde_json::to_string(&*recording) {
        saved.add(json);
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
    mut game_state: ResMut<NextState<GameState>>,
    mut sfx: MessageWriter<Sfx>,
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
            Event::Corrected(corrected) => commands.trigger(corrected),
        }
    }

    // the clock ends the other ones
    if now >= recording.end_ms && !state.0.timer.is_finished() {
        sfx.write(Sfx::TimeUp);
        game_state.set(GameState::Finished);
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
            "REPLAY {speed}x   {} or click: speed   {} / {}: time   Escape: menu",
            input.key_name(Action::Select),
            input.key_name(Action::Left).trim_start_matches("Arrow"),
            input.key_name(Action::Right).trim_start_matches("Arrow"),
        ),
    }));
}

fn stop_playback(mut time: ResMut<Time<Virtual>>) {
    time.set_relative_speed(1.);
}

#[cfg(test)]
mod tests {
    use super::{
        super::squaregg::{Area, Position},
        *,
    };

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

    #[test]
    fn a_replay_can_go_to_any_moment() {
        let start = Round::new(7);
        let mut game = Squaregg::from_round(&start);
        let mut recording = Recording::new(start, 1);
        for at in [1000, 2000, 3000] {
            let pair = |col, row, to: IVec2| Area::between(IVec2::new(col, row), to);
            let pop = (0..11)
                .flat_map(|row| (0..18).map(move |col| (col, row)))
                .flat_map(|(col, row)| {
                    let (right, up) = (IVec2::new(col + 1, row), IVec2::new(col, row + 1));
                    [pair(col, row, right), pair(col, row, up)]
                })
                .find_map(|area| game.try_pop(&area))
                .unwrap();
            game.apply(&pop);
            recording
                .events
                .push((at, Event::Pointer(1, at as f32, 0., None)));
            recording.events.push((at, Event::Popped(pop)));
        }
        recording.events.push((4000, Event::Left(1)));

        let mut playback = Playback { recording, next: 0 };
        let mut go_to = |ms| {
            let (round, pointers) = playback.go_to(Duration::from_millis(ms));
            let eggs = round.board.iter().flatten().flatten().count();
            let pointer = pointers.get(&1).map(|pointer| pointer.x);
            (eggs, pointer, playback.next, round)
        };

        for (ms, pops) in [(2500, 2), (0, 0), (3000, 3), (1999, 1)] {
            let (eggs, pointer, next, round) = go_to(ms);
            assert!(eggs <= 11 * 18 - 2 * pops && (pops > 0 || eggs == 11 * 18));
            assert_eq!(pointer, (pops > 0).then_some(pops as f32 * 1000.));
            assert_eq!(next, 2 * pops);
            assert_eq!(round.timer.elapsed().as_millis() as u64, ms);
        }
        let (_, pointer, _, round) = go_to(500_000);
        assert_eq!((pointer, round.score), (None, game.score));
        assert_eq!(round.board, game.board);
        assert!(!round.timer.is_finished());
    }

    #[test]
    fn a_replay_ends_when_the_player_ended_the_round() {
        let mut recording = Recording::new(Round::new(7), 1);
        recording.end_ms = 2500;
        let mut playback = Playback { recording, next: 0 };
        let (round, _) = playback.go_to(Duration::from_secs(100));
        assert_eq!(round.timer.elapsed().as_millis(), 2499);

        // from before there was an end
        let mut old = serde_json::to_value(&playback.recording).unwrap();
        old.as_object_mut().unwrap().remove("end_ms");
        let old: Recording = serde_json::from_value(old).unwrap();
        assert_eq!(old.end_ms, 200_000);
    }

    #[test]
    fn going_to_a_moment_takes_back_what_a_teammate_was_faster_with() {
        let start = Round::new(7);
        let real = Squaregg::from_round(&start);
        let mut shown = Squaregg::from_round(&start);
        shown.board[3][4] = None;
        shown.score = 4;
        let corrected = BoardCorrectedEvent::between(&shown, &real).unwrap();

        let mut recording = Recording::new(start, 1);
        let popped = TilesPoppedEvent {
            tiles: vec![Position { row: 3, col: 4 }],
            area: Area::between(IVec2::new(4, 3), IVec2::new(4, 3)),
            area_points: 0,
            combo: 0,
            combo_points: 0,
            score: 4,
            late: false,
        };
        recording.events = vec![
            (1000, Event::Popped(popped)),
            (2000, Event::Corrected(corrected)),
        ];
        let mut playback = Playback { recording, next: 0 };

        let mut go_to = |ms| playback.go_to(Duration::from_millis(ms)).0;
        assert_eq!((go_to(1500).board, go_to(1500).score), (shown.board, 4));
        assert_eq!((go_to(2500).board, go_to(2500).score), (real.board, 0));
    }

    #[test]
    fn the_oldest_replays_make_room() {
        let mut saved = SavedReplays::default();
        let mut add = |replay: &str, length| {
            saved.add(replay.repeat(length));
            saved.json.iter().map(|json| &json[..1]).collect::<String>()
        };
        for (replay, left) in [
            ("1", "1"),
            ("2", "21"),
            ("3", "321"),
            ("4", "4321"),
            ("5", "54321"),
        ] {
            assert_eq!(add(replay, 10), left);
        }
        assert_eq!(add("6", 10), "65432");
        assert_eq!(add("7", MAX_SAVED_LENGTH - 20), "765");
        assert_eq!(add("8", MAX_SAVED_LENGTH), "8");
        assert_eq!(add("9", MAX_SAVED_LENGTH + 1), "8");
    }
}
