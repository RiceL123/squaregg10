//! Every finished round is recorded, and can be watched again from the results and the menu. So can what
//! solved a puzzle.

use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use bevy::{
    prelude::*,
    settings::{ReflectSettingsGroup, SaveSettingsSync, SettingsGroup},
};
use serde::{Deserialize, Serialize};

use crate::{
    menu::{settings::GameConfig, MenuState},
    route::{OpenRoute, Route},
    sfx::Sfx,
};

use super::{
    bot::{
        advice::Advice,
        hand,
        list::{strongest, ListedBot},
    },
    game_ui::{board::hint::PATIENCE, timer::run_timer},
    go_home,
    playing::{BoardCorrectedEvent, EggsShuffledEvent, TilesPoppedEvent},
    pointers::{OtherPointers, OwnPointer, Pointer, BOT},
    puzzle::{effort::Effort, solution::PACE, Attempt, PuzzleSolved},
    replay_bar::Paused,
    session::{is_recorded, is_replay, Mode, Round, Session},
    squaregg::{PuzzleId, Squaregg, DURATION},
    team_stats::{PlayerStats, TeamStats, ALONE},
    GameState, InternalGameState,
};

pub fn replay_plugin(app: &mut App) {
    app.insert_resource(Recording::new(Round::new(0), 1))
        .insert_resource(Playback {
            recording: Recording::new(Round::new(0), 1),
            next: 0,
            before_bot: None,
            opened_from: OpenedFrom::Replays,
        })
        .add_observer(record_pop.run_if(is_recorded))
        .add_observer(record_shuffle.run_if(is_recorded))
        .add_observer(record_correction.run_if(is_recorded))
        .add_observer(save_solve)
        .add_observer(go_to)
        .add_observer(watch_bot)
        .add_observer(go_back)
        .add_observer(leave.run_if(is_replay))
        .add_systems(
            OnEnter(GameState::Playing),
            (
                start_recording.run_if(is_recorded),
                start_playback.run_if(is_replay),
            ),
        )
        .add_systems(
            Update,
            (
                (record_pointers, record_stats).run_if(is_recorded),
                // after the clock, or the last pops would be missing
                play.after(run_timer).run_if(is_replay),
            )
                .run_if(in_state(GameState::Playing)),
        )
        .add_systems(
            OnEnter(GameState::Finished),
            save_recording.run_if(is_recorded),
        );
}

#[derive(Clone, Serialize, Deserialize)]
enum Event {
    /// Player, x, y and selection.
    Pointer(i32, f32, f32, Option<[f32; 4]>),
    Left(i32),
    Popped(TilesPoppedEvent),
    Shuffled(EggsShuffledEvent),
    Corrected(BoardCorrectedEvent),
    /// Who in the team did what so far, as a pop doesn't say whose it is.
    Stats(TeamStats),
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
    /// The player's number in versus, and 1 when playing alone.
    player: i32,
    /// Who got which points. Older recordings don't have it.
    #[serde(default)]
    team: TeamStats,
    /// If it isn't a round, but what solved a puzzle.
    #[serde(default)]
    solve: Option<Solve>,
    /// The bot that plays, and from when on. These rounds aren't saved.
    #[serde(skip)]
    bot: Option<(&'static ListedBot, u32)>,
    /// What was recorded last of everyone who is here.
    #[serde(skip)]
    last: BTreeMap<i32, LastPointer>,
    #[serde(skip)]
    last_stats: TeamStats,
}

#[derive(Clone, Serialize, Deserialize)]
struct Solve {
    /// The puzzle, as in links.
    path: String,
    effort: Effort,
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
            solve: None,
            bot: None,
            last: BTreeMap::new(),
            last_stats: TeamStats::default(),
        }
    }

    /// A whole round of a bot.
    pub fn by_bot(
        bot: &'static ListedBot,
        map: u32,
        pops: Vec<TilesPoppedEvent>,
        config: &GameConfig,
    ) -> Self {
        let start = Round {
            starts_in_ms: 0,
            ..Round::new(map)
        };
        let game = Squaregg::from_round(&start);
        let mut recording = Self::new(start, BOT);
        recording.go_on_with_bot(bot, 0, game, pops, config);
        recording
    }

    /// What solved a puzzle. How it got there took much longer, so this has a pace of its own.
    fn of_puzzle(
        id: PuzzleId,
        round: &Round,
        effort: Effort,
        pops: Vec<TilesPoppedEvent>,
        config: &GameConfig,
    ) -> Self {
        let mut recording = Self::new(round.clone(), ALONE);
        recording.solve = Some(Solve {
            path: id.path(),
            effort,
        });
        // puzzles don't shuffle
        let pops = pops.into_iter().map(Event::Popped).collect();
        recording.go_on_with(ALONE, 0, pops, PACE, config);
        recording
    }

    /// The puzzle, if it's about one, and what solving it took.
    pub fn puzzle(&self) -> Option<(PuzzleId, &Effort)> {
        let solve = self.solve.as_ref()?;
        Some((PuzzleId::from_path(&solve.path)?, &solve.effort))
    }

    /// The board and the clock before everything. A round always has the same time, and the rest of a
    /// puzzle's would be empty.
    fn beginning(&self) -> Squaregg {
        let mut round = Squaregg::from_round(&self.start);
        if self.solve.is_some() {
            let length = Duration::from_millis(self.end_ms as u64);
            round.timer.set_duration(length);
        }
        round
    }

    /// The eggs used to shuffle together with the last pop.
    fn split_shuffles(&mut self) {
        for (at, mut event) in std::mem::take(&mut self.events) {
            let moves = match &mut event {
                Event::Popped(popped) => std::mem::take(&mut popped.shuffled),
                _ => Vec::new(),
            };
            self.events.push((at, event));
            if !moves.is_empty() {
                let shuffled = EggsShuffledEvent { moves };
                self.events.push((at, Event::Shuffled(shuffled)));
            }
        }
    }

    /// From this moment on it's the bot that pops, and as far apart as there is time for. `game` is what
    /// the board is like then.
    fn go_on_with_bot(
        &mut self,
        bot: &'static ListedBot,
        from: u32,
        mut game: Squaregg,
        pops: Vec<TilesPoppedEvent>,
        config: &GameConfig,
    ) {
        self.bot = Some((bot, from));
        let mut left = DURATION.saturating_sub(Duration::from_millis(from as u64));
        let count = pops.len() as u32;
        let mut moves = Vec::new();
        for popped in pops {
            if let Some(shuffled) = game.try_shuffle() {
                game.shuffle(&shuffled);
                left = left.saturating_sub(PATIENCE);
                moves.push(Event::Shuffled(shuffled));
            }
            game.apply(&popped);
            moves.push(Event::Popped(popped));
        }
        let pause = (left / (count + 1)).min(LONGEST_PAUSE);
        self.go_on_with(BOT, from, moves, pause, config);
        self.end_ms = full_round().min(self.end_ms);
    }

    fn note_stats(&mut self, now: u32, team: &TeamStats) {
        if self.last_stats != *team {
            self.last_stats = team.clone();
            self.events.push((now, Event::Stats(team.clone())));
        }
    }

    /// Rounds of a team from before this was recorded don't have any.
    fn team_stats(&self) -> impl DoubleEndedIterator<Item = (usize, &TeamStats)> {
        let events = self.events.iter().enumerate();
        events.filter_map(|(index, (_, event))| match event {
            Event::Stats(team) => Some((index, team)),
            _ => None,
        })
    }

    /// The player points at everything that pops, like a bot does it.
    fn go_on_with(
        &mut self,
        player: i32,
        from: u32,
        moves: Vec<Event>,
        pause: Duration,
        config: &GameConfig,
    ) {
        let reach = hand::reach(pause).as_millis() as u32;
        let point = |events: &mut Vec<_>, at, Pointer { x, y, selection }| {
            events.push((at, Event::Pointer(player, x, y, selection)));
        };

        let mut at = from;
        let mut place = Vec2::ZERO;
        for what in moves {
            let Event::Popped(popped) = what else {
                at += PATIENCE.as_millis() as u32;
                self.events.push((at, what));
                continue;
            };
            at += pause.as_millis() as u32;
            let mut pointer = Pointer::new(place, None);
            for since in (0..=reach).step_by(POINTER_INTERVAL_MS as usize) {
                let progress = since as f32 / reach as f32;
                pointer = hand::point(place, &popped.area, progress, config);
                point(&mut self.events, at - reach + since, pointer);
            }
            place = pointer.position();
            self.score = popped.score;
            self.events.push((at, Event::Popped(popped)));
            point(&mut self.events, at, Pointer::new(place, None));
        }
        // it may be done long before the time is up
        self.end_ms = at + LAST_LOOK_MS;
    }
}

/// Between two pops of a bot.
const LONGEST_PAUSE: Duration = Duration::from_millis(3500);
/// The round of a bot ends this long after its last pop, and so does a puzzle.
const LAST_LOOK_MS: u32 = 2500;

/// The most recent one is first. They are saved as JSON, as they would be a lot longer as TOML.
#[derive(Resource, SettingsGroup, Reflect, Default)]
#[reflect(Resource, SettingsGroup, Default)]
pub struct SavedReplays {
    json: Vec<String>,
    /// What solved puzzles. These are short, and don't take the place of a round.
    puzzles: Vec<String>,
}

/// Of each of the two.
const MAX_SAVED: usize = 5;
/// A browser keeps about 5 million characters per website, and the other games there need some too.
const MAX_SAVED_LENGTH: usize = 1_500_000;

impl SavedReplays {
    pub fn rounds(&self) -> Vec<Recording> {
        load(&self.json)
    }

    pub fn puzzles(&self) -> Vec<Recording> {
        load(&self.puzzles)
    }
}

/// Leaves out the ones from a version that saved them differently.
fn load(saved: &[String]) -> Vec<Recording> {
    let saved = saved.iter();
    saved
        .filter_map(|json| serde_json::from_str(json).ok())
        .map(|mut recording: Recording| {
            recording.split_shuffles();
            recording
        })
        .collect()
}

/// Makes room by dropping the oldest ones.
fn add(saved: &mut Vec<String>, json: String) {
    if json.len() > MAX_SAVED_LENGTH {
        return;
    }
    saved.insert(0, json);
    saved.truncate(MAX_SAVED);
    let mut length = 0;
    saved.retain(|json| {
        length += json.len();
        length <= MAX_SAVED_LENGTH
    });
}

/// The recording that is being watched, and the next of its events.
#[derive(Resource)]
pub struct Playback {
    recording: Recording,
    next: usize,
    /// What was watched before the bot took over, and when it did.
    before_bot: Option<(Recording, Duration)>,
    opened_from: OpenedFrom,
}

/// That's where the way back leads, too.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum OpenedFrom {
    Replays,
    Bots,
    /// Of the round that is shown, or of the puzzle.
    Results,
}

impl Playback {
    /// Makes the next round a replay of this one.
    pub fn watch(&mut self, recording: Recording, from: OpenedFrom, session: &mut Session) {
        self.recording = recording;
        self.before_bot = None;
        self.opened_from = from;
        self.watch_again(session);
    }

    pub fn watch_again(&mut self, session: &mut Session) {
        self.next = 0;
        *session = Session {
            mode: Mode::Replay(self.puzzle().map(|(id, _)| id)),
            round: self.recording.start.clone(),
        };
    }

    pub fn is_from_results(&self) -> bool {
        self.opened_from == OpenedFrom::Results
    }

    /// What the button for the way back says. The results have none if that's where it leads.
    pub fn way_back(&self, is_over: bool) -> Option<&'static str> {
        match self.opened_from {
            OpenedFrom::Replays => Some("All replays"),
            OpenedFrom::Bots => Some("All bots"),
            OpenedFrom::Results => (!is_over).then_some("Skip to results"),
        }
    }

    pub fn puzzle(&self) -> Option<(PuzzleId, &Effort)> {
        self.recording.puzzle()
    }

    pub fn beginning(&self) -> Squaregg {
        self.recording.beginning()
    }

    /// At the end of the round. It's empty if the recording doesn't say who got what.
    pub fn team(&self) -> TeamStats {
        let Recording {
            team, events, bot, ..
        } = &self.recording;
        if bot.is_none() && !team.is_empty() {
            return team.clone();
        }
        match self.is_old_team() || !self.adds_up() {
            true => TeamStats::default(),
            false => self.stats_after(events.len()),
        }
    }

    /// The same at this moment. If it isn't known who in a team got what, it's only what they have
    /// together.
    pub fn so_far(&self) -> TeamStats {
        match self.adds_up() {
            true => self.stats_after(self.next),
            false => TeamStats::default(),
        }
    }

    fn is_old_team(&self) -> bool {
        self.recording.team.is_team() && self.recording.team_stats().next().is_none()
    }

    /// Without the stats of the team the pops have to do, and something could be missing there.
    fn adds_up(&self) -> bool {
        let Recording { events, score, .. } = &self.recording;
        self.recording.team_stats().next().is_some()
            || self.stats_after(events.len()).total() == *score
    }

    /// After so many of the events.
    fn stats_after(&self, count: usize) -> TeamStats {
        let Recording { events, bot, .. } = &self.recording;
        let bot_from = bot.map(|(_, from)| from);
        if self.is_old_team() {
            return TeamStats::new(ALONE, [count_pops(ALONE, &events[..count])]);
        }
        // what the bot popped comes after everything else
        let bots = events.partition_point(|(at, _)| bot_from.is_none_or(|from| *at <= from));
        let (before, bots) = events[..count].split_at(bots.min(count));
        let mut team_stats = self.recording.team_stats();
        let so_far = team_stats.rfind(|(index, _)| *index < before.len());
        let players = match (so_far, self.recording.team_stats().next()) {
            (Some((_, team)), _) => team.clone(),
            (None, Some((_, first))) => first.at_the_start(),
            (None, None) => TeamStats::new(ALONE, [count_pops(ALONE, before)]),
        };
        match bot_from {
            None => players,
            Some(0) => TeamStats::new(BOT, [count_pops(BOT, bots)]),
            Some(_) => players.and(count_pops(BOT, bots)),
        }
    }

    /// The one that plays, at least from some moment on.
    pub fn bot(&self) -> Option<&'static ListedBot> {
        self.recording.bot.map(|(bot, _)| bot)
    }

    /// The same, if nobody else popped anything.
    pub fn only_bot(&self) -> Option<&'static ListedBot> {
        let (bot, from) = self.recording.bot?;
        (from == 0).then_some(bot)
    }

    pub fn can_go_back(&self) -> bool {
        self.before_bot.is_some()
    }

    /// At the end of the round.
    pub fn score(&self) -> i32 {
        self.recording.score
    }

    pub fn had_team(&self) -> bool {
        self.recording.team.is_team()
    }

    /// From now on the bot that was asked plays instead of everyone who did.
    fn let_bot_play(&mut self, now: Duration, pops: Vec<TilesPoppedEvent>, config: &GameConfig) {
        let (game, _) = self.go_to(now);
        let mut with_bot = self.recording.clone();
        let at = now.as_millis() as u32;
        with_bot.events.truncate(self.next);
        let players: BTreeSet<_> = with_bot
            .events
            .iter()
            .filter_map(|(_, event)| match event {
                Event::Pointer(player, ..) => Some(*player),
                _ => None,
            })
            .collect();
        let leave = players.into_iter().map(|player| (at, Event::Left(player)));
        with_bot.events.extend(leave);
        with_bot.go_on_with_bot(strongest(), at, game, pops, config);
        let before = std::mem::replace(&mut self.recording, with_bot);
        self.before_bot = Some((before, now));
    }

    /// What the round and everyone's pointers were like after this time. It goes on from there.
    fn go_to(&mut self, elapsed: Duration) -> (Squaregg, BTreeMap<i32, Pointer>) {
        let mut round = self.recording.beginning();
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
                Event::Shuffled(shuffled) => round.shuffle(shuffled),
                Event::Corrected(corrected) => round.correct(corrected),
                Event::Stats(_) => {}
            }
        }
        (round, pointers)
    }
}

/// The bot plays on from here, with the moves that it was asked for.
#[derive(bevy::prelude::Event)]
pub struct WatchBot;

fn watch_bot(
    _: On<WatchBot>,
    mut commands: Commands,
    advice: Res<Advice>,
    state: Res<InternalGameState>,
    config: Res<GameConfig>,
    mut playback: ResMut<Playback>,
    mut team: ResMut<TeamStats>,
) {
    playback.let_bot_play(state.0.timer.elapsed(), advice.moves(), &config);
    *team = playback.so_far();
    commands.remove_resource::<Advice>();
}

/// To where the bot took over.
#[derive(bevy::prelude::Event)]
pub struct GoBack;

fn go_back(_: On<GoBack>, mut commands: Commands, mut playback: ResMut<Playback>) {
    if let Some((recording, moment)) = playback.before_bot.take() {
        playback.recording = recording;
        commands.trigger(GoTo(moment));
    }
}

/// Goes back to where the replay was opened.
#[derive(bevy::prelude::Event)]
pub struct LeaveReplay;

fn leave(
    _: On<LeaveReplay>,
    mut commands: Commands,
    game_state: Res<State<GameState>>,
    mut playback: ResMut<Playback>,
    mut paused: ResMut<Paused>,
    mut open: ResMut<OpenRoute>,
    mut menu_state: ResMut<NextState<MenuState>>,
) {
    let route = match playback.opened_from {
        OpenedFrom::Replays => Route::Replays,
        OpenedFrom::Bots => Route::Bots(playback.recording.start.map),
        OpenedFrom::Results => {
            // they come at the end of what really happened
            if *game_state.get() == GameState::Playing {
                if let Some((recording, _)) = playback.before_bot.take() {
                    playback.recording = recording;
                }
                commands.remove_resource::<Advice>();
                paused.0 = false;
                commands.trigger(GoTo(Duration::MAX));
            }
            menu_state.set_if_different(MenuState::Disabled);
            return;
        }
    };
    open.0 = Some(route);
    commands.run_system_cached(go_home);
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

/// Something happened in the replay that counts for the stats. The board already shows it.
#[derive(bevy::prelude::Event)]
pub struct StatsChanged;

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

const POINTER_INTERVAL_MS: u32 = 60;

fn now(state: &InternalGameState) -> u32 {
    state.0.timer.elapsed().as_millis() as u32
}

fn start_recording(
    mut recording: ResMut<Recording>,
    state: Res<InternalGameState>,
    session: Res<Session>,
    versus: Res<super::versus::VersusPlayers>,
) {
    let start = Round {
        map: session.round.map,
        board: state.0.board.clone(),
        starts_in_ms: 0,
        left_ms: state.0.timer.remaining().as_millis() as u64,
        score: state.0.score,
        is_puzzle: false,
    };
    let player = match session.mode {
        Mode::Versus => versus.own_number,
        _ => 1,
    };
    *recording = Recording::new(start, player);
}

fn record_pop(
    popped: On<TilesPoppedEvent>,
    mut recording: ResMut<Recording>,
    state: Res<InternalGameState>,
) {
    let event = Event::Popped(popped.clone());
    recording.events.push((now(&state), event));
}

fn record_shuffle(
    shuffled: On<EggsShuffledEvent>,
    mut recording: ResMut<Recording>,
    state: Res<InternalGameState>,
) {
    let event = Event::Shuffled(shuffled.clone());
    recording.events.push((now(&state), event));
}

fn record_correction(
    corrected: On<BoardCorrectedEvent>,
    mut recording: ResMut<Recording>,
    state: Res<InternalGameState>,
) {
    let event = Event::Corrected(corrected.clone());
    recording.events.push((now(&state), event));
}

/// Someone who plays alone doesn't need that.
fn record_stats(
    mut recording: ResMut<Recording>,
    state: Res<InternalGameState>,
    session: Res<Session>,
    team: Res<TeamStats>,
) {
    if session.mode == Mode::Versus {
        recording.note_stats(now(&state), &team);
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
        add(&mut saved.json, json);
        commands.queue(SaveSettingsSync::IfChanged);
    }
}

fn save_solve(
    _: On<PuzzleSolved>,
    mut commands: Commands,
    session: Res<Session>,
    attempt: Res<Attempt>,
    config: Res<GameConfig>,
    mut recording: ResMut<Recording>,
    mut saved: ResMut<SavedReplays>,
) {
    let Mode::Puzzle(id) = session.mode else {
        return;
    };
    let Attempt { pops, effort, .. } = &*attempt;
    let (pops, effort) = (pops.clone(), effort.clone());
    *recording = Recording::of_puzzle(id, &session.round, effort, pops, &config);
    if let Ok(json) = serde_json::to_string(&*recording) {
        add(&mut saved.puzzles, json);
        commands.queue(SaveSettingsSync::IfChanged);
    }
}

fn start_playback(mut playback: ResMut<Playback>) {
    playback.next = 0;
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
    let Playback {
        recording, next, ..
    } = &mut *playback;
    let mut counts = false;
    while let Some((_, event)) = recording.events.get(*next).filter(|(at, _)| *at <= now) {
        *next += 1;
        counts |= matches!(event, Event::Popped(_) | Event::Stats(_));
        match event.clone() {
            Event::Pointer(player, x, y, selection) => {
                pointers.0.insert(player, Pointer { x, y, selection });
            }
            Event::Left(player) => {
                pointers.0.remove(&player);
            }
            Event::Popped(popped) => commands.trigger(popped),
            Event::Shuffled(shuffled) => commands.trigger(shuffled),
            Event::Corrected(corrected) => commands.trigger(corrected),
            Event::Stats(_) => {}
        }
    }
    if counts {
        commands.trigger(StatsChanged);
    }

    // the clock ends the other ones
    if now >= recording.end_ms && !state.0.timer.is_finished() {
        sfx.write(Sfx::TimeUp);
        game_state.set(GameState::Finished);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::squaregg::{areas_to_pop, Area, Kind, Position},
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
            ..default()
        };

        let loaded = saved.rounds();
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

        let mut playback = Playback {
            recording,
            next: 0,
            before_bot: None,
            opened_from: OpenedFrom::Replays,
        };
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
        let mut playback = playback(recording);
        let (round, _) = playback.go_to(Duration::from_secs(100));
        assert_eq!(round.timer.elapsed().as_millis(), 2499);

        // from before there was an end
        let mut old = serde_json::to_value(&playback.recording).unwrap();
        old.as_object_mut().unwrap().remove("end_ms");
        let old: Recording = serde_json::from_value(old).unwrap();
        assert_eq!(old.end_ms, 200_000);
    }

    #[test]
    fn going_to_a_moment_takes_back_what_someone_else_was_faster_with() {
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
            shuffled: Vec::new(),
            late: false,
        };
        recording.events = vec![
            (1000, Event::Popped(popped)),
            (2000, Event::Corrected(corrected)),
        ];
        let mut playback = Playback {
            recording,
            next: 0,
            before_bot: None,
            opened_from: OpenedFrom::Replays,
        };

        let mut go_to = |ms| playback.go_to(Duration::from_millis(ms)).0;
        assert_eq!(
            (go_to(1500).rules.board, go_to(1500).score),
            (shown.rules.board, 4)
        );
        assert_eq!(
            (go_to(2500).rules.board, go_to(2500).score),
            (real.rules.board, 0)
        );
    }

    #[test]
    fn the_oldest_replays_make_room() {
        let mut saved = Vec::new();
        let mut add = |replay: &str, length| {
            add(&mut saved, replay.repeat(length));
            saved.iter().map(|json| &json[..1]).collect::<String>()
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

    fn some_pops(game: &mut Squaregg, count: usize) -> Vec<TilesPoppedEvent> {
        let mut next = || {
            let (area, _) = areas_to_pop(&game.board).swap_remove(0);
            let pop = game.try_pop(&area).unwrap();
            game.apply(&pop);
            pop
        };
        (0..count).map(|_| next()).collect()
    }

    /// Everything there is on a map, also after the eggs have shuffled.
    fn until_the_end(map: u32) -> (Squaregg, Vec<TilesPoppedEvent>) {
        let mut game = Squaregg::from_round(&Round::new(map));
        let mut pops = Vec::new();
        loop {
            while !areas_to_pop(&game.board).is_empty() {
                pops.extend(some_pops(&mut game, 1));
            }
            match game.try_shuffle() {
                Some(shuffled) => game.shuffle(&shuffled),
                None => return (game, pops),
            }
        }
    }

    fn playback(recording: Recording) -> Playback {
        Playback {
            recording,
            next: 0,
            before_bot: None,
            opened_from: OpenedFrom::Replays,
        }
    }

    #[test]
    fn the_eggs_shuffle_in_replays_too() {
        let (game, pops) = until_the_end(7);
        let recording = Recording::by_bot(strongest(), 7, pops, &GameConfig::default());
        let json = serde_json::to_string(&recording).unwrap();
        let mut replay = playback(serde_json::from_str(&json).unwrap());
        let (end, _) = replay.go_to(DURATION);
        assert_eq!((&end.board, end.score), (&game.board, game.score));

        // not before anyone would get a hint
        let events = &replay.recording.events;
        let mut last_pop = 0;
        let mut shuffles = 0;
        for (at, event) in events {
            match event {
                Event::Popped(_) => last_pop = *at,
                Event::Shuffled(_) => {
                    shuffles += 1;
                    assert_eq!((*at - last_pop) as u128, PATIENCE.as_millis());
                }
                _ => {}
            }
        }
        assert!(shuffles > 0);
        assert!(events.is_sorted_by_key(|(at, _)| *at));
    }

    #[test]
    fn recordings_from_when_the_eggs_shuffled_at_once_still_work() {
        let (game, pops) = until_the_end(7);
        let mut before = Squaregg::from_round(&Round::new(7));
        let mut recording = Recording::new(Round::new(7), 1);
        for (index, popped) in pops.into_iter().enumerate() {
            before.apply(&popped);
            let mut event = serde_json::to_value(Event::Popped(popped)).unwrap();
            if let Some(shuffled) = before.try_shuffle() {
                before.shuffle(&shuffled);
                event["Popped"]["shuffled"] = serde_json::to_value(&shuffled.moves).unwrap();
            }
            let event: Event = serde_json::from_value(event).unwrap();
            recording.events.push((index as u32 * 100, event));
        }
        // it isn't written any more, so this is what loading one does
        recording.split_shuffles();
        let (end, _) = playback(recording).go_to(DURATION);
        assert_eq!((&end.board, end.score), (&game.board, game.score));
    }

    #[test]
    fn a_round_of_a_bot_fits_into_the_time() {
        let config = GameConfig::default();
        for count in [1, 5, 25] {
            let mut game = Squaregg::from_round(&Round::new(7));
            let pops = some_pops(&mut game, count);
            let mut replay = playback(Recording::by_bot(strongest(), 7, pops, &config));
            let times: Vec<_> = replay.recording.events.iter().map(|(at, _)| *at).collect();
            assert!(times.is_sorted());
            assert!(Duration::from_millis(*times.last().unwrap() as u64) < DURATION);

            let (end, pointers) = replay.go_to(DURATION);
            assert_eq!(end.board, game.board);
            assert_eq!(end.score, replay.score());
            assert_eq!(pointers.keys().collect::<Vec<_>>(), [&BOT]);
            assert_eq!(replay.team().total(), replay.score());
            assert_eq!(replay.only_bot(), Some(strongest()));
            assert!(!replay.can_go_back());
        }
    }

    #[test]
    fn a_solved_puzzle_can_be_watched_again() {
        let id = PuzzleId::picked(Kind::Dense, 8).unwrap();
        let round = Session::puzzle(id).round;
        let mut game = Squaregg::from_round(&round);
        let pops = some_pops(&mut game, 4);
        let effort = Effort {
            hints: 3,
            ..default()
        };
        let solve = Recording::of_puzzle(id, &round, effort, pops, &GameConfig::default());
        let saved = SavedReplays {
            puzzles: vec![serde_json::to_string(&solve).unwrap()],
            ..default()
        };

        assert!(saved.rounds().is_empty());
        let mut replay = playback(saved.puzzles().remove(0));
        let (puzzle, effort) = replay.puzzle().unwrap();
        assert_eq!((puzzle, effort.hints), (id, 3));
        // it's only as long as it has to be
        let length = PACE * 4 + Duration::from_millis(LAST_LOOK_MS as u64);
        assert_eq!(replay.beginning().timer.duration(), length);
        assert_eq!(replay.beginning().board, round.board);

        let (end, pointers) = replay.go_to(length);
        assert_eq!((end.rules, end.timer.is_finished()), (game.rules, false));
        assert_eq!(pointers.keys().collect::<Vec<_>>(), [&ALONE]);
        let stats = replay.team();
        assert_eq!((stats.total(), stats.is_team()), (replay.score(), false));

        let mut session = Session::solo(7);
        replay.watch_again(&mut session);
        assert_eq!(session.mode, Mode::Replay(Some(id)));
    }

    /// Of two players who take turns, with a pop every second.
    fn round_of_a_team(pops: usize) -> Recording {
        let start = Round::new(7);
        let mut game = Squaregg::from_round(&start);
        let mut recording = Recording::new(start, 2);
        let mut players = [1, 2].map(PlayerStats::new);
        recording.note_stats(0, &TeamStats::new(2, players.clone()));
        for (index, pop) in some_pops(&mut game, pops).into_iter().enumerate() {
            let at = 1000 * (index as u32 + 1);
            players[index % 2].count(&pop);
            recording.score = pop.score;
            recording.events.push((at, Event::Popped(pop)));
            let team = TeamStats::new(2, players.clone());
            // every frame looks whether they are different
            recording.note_stats(at, &team);
            recording.note_stats(at + 16, &team);
            recording.team = team;
        }
        recording
    }

    /// Who popped how often after so many milliseconds.
    fn pops_after(replay: &mut Playback, ms: u64) -> Vec<(i32, i32)> {
        let (round, _) = replay.go_to(Duration::from_millis(ms));
        let stats = replay.so_far();
        assert_eq!(stats.total(), round.score, "after {ms} ms");
        let players = stats.players().iter();
        let mut pops: Vec<_> = players.map(|stats| (stats.player, stats.pops)).collect();
        pops.sort();
        pops
    }

    #[test]
    fn the_replay_of_a_team_knows_who_had_what_at_any_moment() {
        let mut replay = playback(round_of_a_team(5));
        assert_eq!(replay.recording.team_stats().count(), 6);
        assert_eq!(replay.so_far().own(), 2);
        for (ms, pops) in [
            (3500, [(1, 2), (2, 1)]),
            (0, [(1, 0), (2, 0)]),
            (9000, [(1, 3), (2, 2)]),
            (1000, [(1, 1), (2, 0)]),
        ] {
            assert_eq!(pops_after(&mut replay, ms), pops);
        }

        let (mut game, _) = replay.go_to(Duration::from_millis(2500));
        let bots = some_pops(&mut game, 3);
        replay.let_bot_play(Duration::from_millis(2500), bots, &GameConfig::default());
        assert_eq!(pops_after(&mut replay, 2500), [(1, 1), (2, 1), (BOT, 0)]);
        let end = pops_after(&mut replay, 200_000);
        assert_eq!(end, [(1, 1), (2, 1), (BOT, 3)]);
        assert_eq!(replay.team(), replay.so_far());
    }

    #[test]
    fn an_old_replay_of_a_team_only_knows_what_they_had_together() {
        let mut recording = round_of_a_team(5);
        let is_old = |(_, event): &(u32, Event)| !matches!(event, Event::Stats(_));
        recording.events.retain(is_old);
        let mut replay = playback(recording);
        assert_eq!(pops_after(&mut replay, 3500), [(ALONE, 3)]);
        assert!(!replay.so_far().is_team());
        assert!(replay.team().is_team());

        // and not even that if something is missing
        replay.recording.score += 1;
        assert!(replay.so_far().is_empty());
        assert!(replay.team().is_team());
    }

    #[test]
    fn a_bot_goes_on_from_any_moment() {
        let start = Round::new(7);
        let mut game = Squaregg::from_round(&start);
        let mut recording = Recording::new(start, 1);
        for (index, pop) in some_pops(&mut game, 4).into_iter().enumerate() {
            let at = 1000 * (index as u32 + 1);
            recording.events.push((at, Event::Pointer(1, 5., 5., None)));
            recording.score = pop.score;
            recording.events.push((at, Event::Popped(pop)));
        }
        let mut replay = playback(recording);

        let moment = Duration::from_millis(2500);
        let (mut game, _) = replay.go_to(moment);
        let before = game.score;
        let pops = some_pops(&mut game, 6);
        replay.let_bot_play(moment, pops, &GameConfig::default());
        assert!(replay.can_go_back() && replay.bot().is_some() && replay.only_bot().is_none());

        assert_eq!(replay.go_to(moment).0.score, before);
        let (end, pointers) = replay.go_to(DURATION);
        assert_eq!(end.board, game.board);
        assert_eq!(end.score, replay.score());
        // the player is gone, and the points are still theirs
        assert_eq!(pointers.keys().collect::<Vec<_>>(), [&BOT]);
        let stats = replay.team();
        let points: Vec<_> = stats.players().iter().map(|s| (s.player, s.pops)).collect();
        assert!(points.contains(&(ALONE, 2)) && points.contains(&(BOT, 6)));
        assert_eq!(stats.total(), replay.score());
    }

    #[test]
    fn the_way_back_leads_to_where_the_replay_was_opened() {
        let mut playback = playback(Recording::new(Round::new(7), 1));
        let mut session = Session::solo(7);
        for (from, meanwhile, at_the_end) in [
            (
                OpenedFrom::Replays,
                Some("All replays"),
                Some("All replays"),
            ),
            (OpenedFrom::Bots, Some("All bots"), Some("All bots")),
            // that's where the player is at the end
            (OpenedFrom::Results, Some("Skip to results"), None),
        ] {
            let recording = Recording::new(Round::new(7), 1);
            playback.watch(recording, from, &mut session);
            assert_eq!(playback.way_back(false), meanwhile);
            // watching it once more doesn't change that
            playback.watch_again(&mut session);
            assert_eq!(playback.way_back(true), at_the_end);
        }
    }
}
