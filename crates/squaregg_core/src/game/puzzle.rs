//! Puzzles: a board without a clock, which is solved by getting enough points. Every pop can be taken
//! back, so the bar below the board has keys for that, and for hints and the solution. The boards are in
//! `squaregg_rules`.

use std::time::Duration;

use bevy::{
    picking::events::PointerPress,
    prelude::*,
    settings::{ReflectSettingsGroup, SaveSettingsSync, SettingsGroup},
};

use crate::{
    controls::{Action, ActionInput},
    icons::Icon,
    layout::{Arranged, Layout},
    menu::no_menu,
    sfx::Sfx,
};

use super::{
    bar::{bar, bar_keys, bar_text, spawn_key, BarKey, KEY_HEIGHT},
    game_ui::board::input::SelectionSystems,
    playing::TilesPoppedEvent,
    replay::BoardReplaced,
    session::{is_puzzle, map_name, random_map, Mode, Session},
    squaregg::{areas_to_pop, date, Kind, PuzzleId, Squaregg},
    team_stats::{PlayerStats, TeamStats, ALONE},
    GameState, InternalGameState,
};

use hints::{GiveHint, Hints};
use solution::{is_watching, Solution, StopWatching, WatchSolution};

mod hints;
pub mod solution;
mod way;

pub fn puzzle_plugin(app: &mut App) {
    app.init_resource::<Attempt>()
        .add_plugins((hints::hints_plugin, solution::solution_plugin))
        .add_observer(remember.run_if(is_puzzle).run_if(not(is_watching)))
        .add_observer(undo.run_if(is_puzzle))
        .add_observer(start_over.run_if(is_puzzle))
        .add_observer(show_attempt.run_if(is_puzzle))
        .add_systems(
            OnEnter(GameState::Playing),
            (forget_last_attempt, spawn_bar).run_if(is_puzzle),
        )
        .add_systems(
            Update,
            (
                press_keys.run_if(no_menu),
                count_time.run_if(no_menu).run_if(not(is_watching)),
                check
                    .run_if(resource_changed::<Attempt>)
                    .run_if(not(is_watching)),
                show_status.run_if(
                    resource_changed::<Attempt>
                        .or_else(resource_changed::<Hints>)
                        .or_else(resource_changed::<Solution>),
                ),
                show_keys,
                finish,
            )
                .chain()
                // a key that ends the solution isn't also one for the board
                .after(SelectionSystems)
                .run_if(is_puzzle)
                .run_if(in_state(GameState::Playing)),
        );
}

/// How it is called everywhere, such as "Sparse 3".
pub fn puzzle_name(id: PuzzleId) -> String {
    match id {
        PuzzleId::Picked(_) => short_name(id),
        PuzzleId::Daily(day) => format!("Daily {} {}", short_name(id), date::date_of(day).0),
        PuzzleId::Random(_) => format!("Random {}", short_name(id)),
    }
}

/// For above the board, where there isn't much room beside the score on a phone.
pub fn short_name(id: PuzzleId) -> String {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    match id {
        PuzzleId::Picked(picked) => format!("{} {}", kind_name(picked.kind()), picked.number()),
        PuzzleId::Daily(day) => {
            let (_, month, day) = date::date_of(day);
            format!("{day} {}", MONTHS[month as usize - 1])
        }
        PuzzleId::Random(number) => map_name(number),
    }
}

pub fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Sparse => "Sparse",
        Kind::Dense => "Dense",
    }
}

/// The day where the player is, for the daily puzzle.
#[cfg(target_arch = "wasm32")]
pub fn today() -> u32 {
    let now = js_sys::Date::new_0();
    let day = date::day_of(now.get_full_year(), now.get_month() + 1, now.get_date());
    day.unwrap_or(0)
}

/// Without the browser it's not known where the player is, so it's the day in London in winter.
#[cfg(not(target_arch = "wasm32"))]
pub fn today() -> u32 {
    let now = std::time::SystemTime::UNIX_EPOCH.elapsed();
    (now.unwrap_or_default().as_secs() / (24 * 60 * 60)) as u32
}

/// The others are still a secret. It's already tomorrow somewhere, so a link can lead to that one.
pub fn is_out(id: PuzzleId) -> bool {
    !matches!(id, PuzzleId::Daily(day) if day > today() + 1)
}

pub fn random_puzzle() -> PuzzleId {
    PuzzleId::Random(random_map())
}

pub fn time_text(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// Which puzzles the player has solved, and how fast. Saved between visits.
#[derive(Resource, SettingsGroup, Reflect, Clone, PartialEq, Debug, Default)]
#[reflect(Resource, SettingsGroup, Default)]
pub struct SolvedPuzzles {
    /// With the seconds of the fastest time, such as `sparse/3 161`. Times with help don't count, so
    /// without another one it's `sparse/3 helped`.
    best: Vec<String>,
}

impl SolvedPuzzles {
    /// What is saved for it, after its path.
    fn find(&self, id: PuzzleId) -> Option<&str> {
        let path = id.path();
        let mut all = self.best.iter().filter_map(|solved| solved.split_once(' '));
        let (_, best) = all.find(|(other, _)| *other == path)?;
        Some(best)
    }

    /// In seconds, without help.
    pub fn best_time(&self, id: PuzzleId) -> Option<u32> {
        self.find(id)?.parse().ok()
    }

    pub fn contains(&self, id: PuzzleId) -> bool {
        self.find(id).is_some()
    }

    /// For the list, if it's solved.
    pub fn note(&self, id: PuzzleId) -> Option<String> {
        let best = self.best_time(id).map(time_text);
        self.contains(id)
            .then(|| best.unwrap_or_else(|| "solved".to_string()))
    }

    /// The time is only there if it was solved without help.
    fn add(&mut self, id: PuzzleId, seconds: Option<u32>) {
        // nobody looks for one of those again, and there can be very many
        if matches!(id, PuzzleId::Random(_)) {
            return;
        }
        let path = id.path();
        let best = self.best_time(id).into_iter().chain(seconds).min();
        let best = best.map_or_else(|| "helped".to_string(), |best| best.to_string());
        self.best
            .retain(|solved| solved.split(' ').next() != Some(&path));
        self.best.push(format!("{path} {best}"));
    }

    /// The next one that isn't solved yet. After the last one it looks from the beginning, and once there
    /// are none left it's a random one.
    pub fn next_after(&self, id: PuzzleId) -> PuzzleId {
        if !matches!(id, PuzzleId::Picked(_)) {
            return random_puzzle();
        }
        let before = PuzzleId::all_picked().take_while(|other| *other != id);
        let after = PuzzleId::all_picked().skip_while(|other| *other != id);
        let mut others = after.skip(1).chain(before);
        let next = others.find(|id| !self.contains(*id));
        next.unwrap_or_else(random_puzzle)
    }
}

/// What the player has done so far.
#[derive(Resource, Default)]
pub struct Attempt {
    pops: Vec<TilesPoppedEvent>,
    /// The ones from before each time that the player started over, as that can be taken back too.
    given_up: Vec<Vec<TilesPoppedEvent>>,
    /// How often something was taken back.
    undos: u32,
    /// How many hints there were.
    hints: u32,
    /// The bot has shown how it's solved.
    watched: bool,
    /// Since the board is there. Starting over doesn't set it back, but nothing counts while a menu is
    /// open.
    time: Duration,
    /// Runs while the last pop is still to be seen.
    solved: Option<Timer>,
}

impl Attempt {
    /// Says whether there was anything.
    fn take_back(&mut self) -> bool {
        if self.pops.pop().is_none() {
            match self.given_up.pop() {
                Some(pops) => self.pops = pops,
                None => return false,
            }
        }
        self.undos += 1;
        true
    }

    fn start_over(&mut self) -> bool {
        if self.pops.is_empty() {
            return false;
        }
        self.given_up.push(std::mem::take(&mut self.pops));
        self.undos += 1;
        true
    }

    pub fn seconds(&self) -> u32 {
        self.time.as_secs() as u32
    }

    /// What it wasn't solved without.
    fn help(&self) -> Option<String> {
        match self.hints {
            _ if self.watched => Some("the bot's solution".to_string()),
            0 => None,
            hints => Some(count(hints, "hint")),
        }
    }

    /// Such as "2:41 with 3 hints".
    pub fn time_and_help(&self) -> String {
        let time = time_text(self.seconds());
        match self.help() {
            None => time,
            Some(help) => format!("{time} with {help}"),
        }
    }

    /// For the results.
    pub fn summary(&self, best_time: Option<u32>) -> String {
        let time = self.time_and_help();
        let undos = match (self.undos, self.help()) {
            (0, None) => " without undoing".to_string(),
            (0, Some(_)) => String::new(),
            (undos, None) => format!(" with {}", count(undos, "undo")),
            (undos, Some(_)) => format!(" and {}", count(undos, "undo")),
        };
        match best_time.filter(|best| *best < self.seconds()) {
            Some(best) => format!("in {time}{undos}\nYour best time is {}", time_text(best)),
            None => format!("in {time}{undos}"),
        }
    }

    /// The board and where the points came from, after the pops so far.
    fn replay(&self, session: &Session) -> (Squaregg, PlayerStats) {
        let mut game = Squaregg::from_round(&session.round);
        let mut stats = PlayerStats::new(ALONE);
        for popped in &self.pops {
            game.apply(popped);
            stats.count(popped);
        }
        (game, stats)
    }
}

/// Such as "1 undo" and "2 undos".
fn count(number: u32, what: &str) -> String {
    let s = if number == 1 { "" } else { "s" };
    format!("{number} {what}{s}")
}

/// The results only come once the words about the last pop are gone.
const LAST_LOOK: Duration = Duration::from_millis(1300);

#[derive(Event)]
pub struct PuzzleSolved;

/// Takes back the last pop.
#[derive(Event)]
pub struct Undo;

/// Takes back all of them.
#[derive(Event)]
pub struct StartOver;

/// The board has to be like after the pops of the attempt.
#[derive(Event)]
struct ShowAttempt;

fn forget_last_attempt(mut attempt: ResMut<Attempt>) {
    *attempt = Attempt::default();
}

fn remember(popped: On<TilesPoppedEvent>, mut attempt: ResMut<Attempt>) {
    attempt.pops.push(popped.clone());
}

fn undo(_: On<Undo>, mut commands: Commands, mut attempt: ResMut<Attempt>) {
    if attempt.solved.is_none() && attempt.take_back() {
        commands.trigger(ShowAttempt);
    }
}

fn start_over(_: On<StartOver>, mut commands: Commands, mut attempt: ResMut<Attempt>) {
    if attempt.solved.is_none() && attempt.start_over() {
        commands.trigger(ShowAttempt);
    }
}

fn show_attempt(
    _: On<ShowAttempt>,
    mut commands: Commands,
    attempt: Res<Attempt>,
    session: Res<Session>,
    mut state: ResMut<InternalGameState>,
    mut team: ResMut<TeamStats>,
    mut sfx: MessageWriter<Sfx>,
) {
    let (game, stats) = attempt.replay(&session);
    state.0 = game;
    *team = TeamStats::new(ALONE, [stats]);
    commands.trigger(BoardReplaced);
    sfx.write(Sfx::Move);
}

#[derive(Component)]
struct StatusText;

#[derive(Component, Clone, Copy)]
enum PuzzleKey {
    Undo,
    StartOver,
    Hint,
    Solution,
    // the ones while the bot shows that
    Pause,
    GoBack,
}

impl PuzzleKey {
    const ALL: [Self; 6] = [
        Self::Undo,
        Self::StartOver,
        Self::Hint,
        Self::Solution,
        Self::Pause,
        Self::GoBack,
    ];

    fn is_there(self, solution: &Solution) -> bool {
        match self {
            Self::Pause => solution.paused().is_some(),
            Self::GoBack => matches!(solution, Solution::Shown(_)),
            _ => !matches!(solution, Solution::Shown(_)),
        }
    }

    fn looks(
        self,
        hints: &Hints,
        solution: &Solution,
        layout: &Layout,
        input: &ActionInput,
    ) -> BarKey {
        let with_key = |tip: &str, action| format!("{tip} ({})", input.key_name(action));
        let (icon, label, tip) = match self {
            Self::Undo => {
                let tip = with_key("Take back a pop", Action::Cancel);
                (Icon::Undo, "Undo", tip)
            }
            Self::StartOver => {
                // there isn't enough room for all of the labels on a phone held upright
                let label = if layout.portrait { "" } else { "Restart" };
                (Icon::Restart, label, "All eggs come back".to_string())
            }
            Self::Hint => return hints.key(input),
            Self::Solution => {
                let tip = "Watch the bot solve it".to_string();
                (Icon::Play, "Solution", tip)
            }
            Self::Pause => match solution.paused() {
                Some(true) => (Icon::Play, "", with_key("Play", Action::Select)),
                _ => (Icon::Pause, "", with_key("Pause", Action::Select)),
            },
            Self::GoBack => {
                let tip = with_key("Back to your own board", Action::Cancel);
                (Icon::Undo, "Go back", tip)
            }
        };
        BarKey {
            icon,
            label: label.to_string(),
            tip,
        }
    }
}

/// As wide as "Next: 3 combo, area 12", so that the keys beside it stay where they are when the text
/// changes.
const STATUS_WIDTH: f32 = 22. * 12.;

/// A phone held upright only has room for it above the keys.
fn status_place(layout: &Layout) -> Node {
    let (width, justify_content) = match layout.portrait {
        true => (Val::Percent(100.), JustifyContent::Center),
        false => (Val::Auto, JustifyContent::End),
    };
    Node {
        width,
        min_width: Val::Px(STATUS_WIDTH),
        justify_content,
        ..default()
    }
}

fn spawn_bar(
    mut commands: Commands,
    hints: Res<Hints>,
    solution: Res<Solution>,
    layout: Res<Layout>,
    input: ActionInput,
) {
    commands
        .spawn((DespawnOnExit(GameState::Playing), bar()))
        .with_children(|bar| {
            bar.spawn(Arranged::new(status_place))
                .with_child((StatusText, bar_text()));
            bar.spawn(bar_keys()).with_children(|keys| {
                for key in PuzzleKey::ALL {
                    let looks = key.looks(&hints, &solution, &layout, &input);
                    spawn_key(keys, key, looks, KEY_HEIGHT);
                }
            });
        });
}

fn press_keys(
    mut commands: Commands,
    input: ActionInput,
    mut presses: MessageReader<PointerPress>,
    keys: Query<&PuzzleKey>,
    mut solution: ResMut<Solution>,
    mut sfx: MessageWriter<Sfx>,
) {
    let clicked = presses.read().find_map(|press| keys.get(press.entity).ok());
    let with_key = || {
        // the board has the one for Undo
        let all = [
            (PuzzleKey::Hint, Action::Hint),
            (PuzzleKey::Pause, Action::Select),
            (PuzzleKey::GoBack, Action::Cancel),
        ];
        let mut there = all.into_iter().filter(|(key, _)| key.is_there(&solution));
        let (key, _) = there.find(|(_, action)| input.just_pressed(*action))?;
        Some(key)
    };
    let Some(key) = clicked.copied().or_else(with_key) else {
        return;
    };
    match key {
        PuzzleKey::Undo => commands.trigger(Undo),
        PuzzleKey::StartOver => commands.trigger(StartOver),
        PuzzleKey::Hint => commands.trigger(GiveHint),
        PuzzleKey::Solution => commands.trigger(WatchSolution),
        PuzzleKey::GoBack => commands.trigger(StopWatching),
        PuzzleKey::Pause => {
            solution.pause_or_play();
            sfx.write(Sfx::Select);
        }
    }
}

/// The game's own time stands still while the browser shows another tab.
fn count_time(time: Res<Time>, mut attempt: ResMut<Attempt>) {
    if attempt.solved.is_none() {
        // the time alone isn't a change that has to be checked
        attempt.bypass_change_detection().time += time.delta();
    }
}

/// After every change it looks at whether that was enough.
fn check(
    mut commands: Commands,
    session: Res<Session>,
    state: Res<InternalGameState>,
    mut attempt: ResMut<Attempt>,
    mut solved: ResMut<SolvedPuzzles>,
    mut sfx: MessageWriter<Sfx>,
) {
    let Mode::Puzzle(id) = session.mode else {
        return;
    };
    if state.0.score >= id.puzzle().goal && attempt.solved.is_none() {
        attempt.solved = Some(Timer::new(LAST_LOOK, TimerMode::Once));
        let seconds = attempt.help().is_none().then(|| attempt.seconds());
        solved.add(id, seconds);
        commands.queue(SaveSettingsSync::IfChanged);
        commands.trigger(PuzzleSolved);
        sfx.write(Sfx::Solved);
    }
}

/// What the last hint said, or how it's going.
fn show_status(
    session: Res<Session>,
    state: Res<InternalGameState>,
    attempt: Res<Attempt>,
    hints: Res<Hints>,
    solution: Res<Solution>,
    mut text: Single<&mut Text, With<StatusText>>,
) {
    let Mode::Puzzle(id) = session.mode else {
        return;
    };
    let says = || solution.text().or_else(|| hints.text());
    let now = match attempt.solved {
        Some(_) => "Solved!".to_string(),
        None => says().unwrap_or_else(|| {
            let missing = id.puzzle().goal - state.0.score;
            status(missing, areas_to_pop(&state.0.board).is_empty())
        }),
    };
    text.set_if_neq(Text(now));
}

fn show_keys(
    hints: Res<Hints>,
    solution: Res<Solution>,
    layout: Res<Layout>,
    input: ActionInput,
    mut keys: Query<(&PuzzleKey, &mut BarKey, &mut Node)>,
) {
    for (key, mut looks, mut node) in &mut keys {
        looks.set_if_neq(key.looks(&hints, &solution, &layout, &input));
        let display = match key.is_there(&solution) {
            true => Display::Flex,
            false => Display::None,
        };
        if node.display != display {
            node.display = display;
        }
    }
}

/// Short enough to be beside the keys.
fn status(missing: i32, is_stuck: bool) -> String {
    let points = if missing == 1 { "point" } else { "points" };
    match is_stuck {
        true => format!("Stuck, {missing} short"),
        false => format!("{missing} {points} to go"),
    }
}

fn finish(
    time: Res<Time<Real>>,
    mut attempt: ResMut<Attempt>,
    mut game_state: ResMut<NextState<GameState>>,
) {
    let solved = &mut attempt.bypass_change_detection().solved;
    if let Some(wait) = solved {
        if wait.tick(time.delta()).just_finished() {
            game_state.set(GameState::Finished);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(kind: Kind, number: usize) -> PuzzleId {
        PuzzleId::picked(kind, number).unwrap()
    }

    /// Pops whatever there is, this many times.
    fn pop(attempt: &mut Attempt, session: &Session, times: usize) {
        for _ in 0..times {
            let (game, _) = attempt.replay(session);
            let (area, _) = areas_to_pop(&game.board).swap_remove(0);
            attempt.pops.push(game.try_pop(&area).unwrap());
        }
    }

    #[test]
    fn every_pop_can_be_taken_back() {
        let session = Session::puzzle(id(Kind::Dense, 1));
        let mut attempt = Attempt::default();
        let mut before = Vec::new();
        for _ in 0..3 {
            before.push(attempt.replay(&session));
            pop(&mut attempt, &session, 1);
        }
        while let Some((game, stats)) = before.pop() {
            assert!(attempt.take_back());
            let (now, stats_now) = attempt.replay(&session);
            assert_eq!((now.rules, stats_now), (game.rules, stats));
        }
        assert!(!attempt.take_back());
        assert_eq!(attempt.replay(&session).0.board, session.round.board);
    }

    #[test]
    fn starting_over_can_be_taken_back_too() {
        let session = Session::puzzle(id(Kind::Dense, 1));
        let mut attempt = Attempt::default();
        assert!(!attempt.start_over());
        pop(&mut attempt, &session, 2);
        let score = attempt.replay(&session).0.score;

        assert!(attempt.start_over());
        assert_eq!(attempt.replay(&session).0.score, 0);
        pop(&mut attempt, &session, 1);
        assert!(attempt.take_back() && attempt.take_back());
        assert_eq!(attempt.replay(&session).0.score, score);
    }

    #[test]
    fn the_stats_are_about_the_same_points() {
        let session = Session::puzzle(id(Kind::Sparse, 1));
        let mut attempt = Attempt::default();
        pop(&mut attempt, &session, 1);
        let (game, stats) = attempt.replay(&session);
        assert_eq!((stats.points, stats.pops), (game.score, 1));
    }

    #[test]
    fn the_next_puzzle_is_one_that_is_not_solved() {
        let mut solved = SolvedPuzzles::default();
        let (first, second, third) = (
            id(Kind::Sparse, 1),
            id(Kind::Sparse, 2),
            id(Kind::Sparse, 3),
        );
        solved.add(first, Some(40));
        assert_eq!(solved.next_after(first), second);
        solved.add(second, None);
        assert_eq!(solved.next_after(first), third);

        let last = PuzzleId::all_picked().last().unwrap();
        solved.add(last, Some(40));
        assert_eq!(solved.next_after(last), third);
        for id in PuzzleId::all_picked() {
            solved.add(id, Some(40));
        }
        for id in [third, PuzzleId::Daily(20_804), PuzzleId::Random(7)] {
            assert!(matches!(solved.next_after(id), PuzzleId::Random(_)));
        }
    }

    #[test]
    fn only_the_best_time_is_saved() {
        let mut solved = SolvedPuzzles::default();
        let (first, tenth) = (id(Kind::Sparse, 1), id(Kind::Sparse, 10));
        solved.add(tenth, Some(200));
        for seconds in [161, 170, 150] {
            solved.add(first, Some(seconds));
        }
        solved.add(PuzzleId::Daily(20_804), Some(30));
        solved.add(PuzzleId::Random(7), Some(30));
        assert_eq!(
            solved.best,
            ["sparse/10 200", "sparse/1 150", "daily/2026-12-17 30"]
        );
        assert_eq!(solved.best_time(first), Some(150));
        assert_eq!(solved.best_time(id(Kind::Dense, 1)), None);
    }

    #[test]
    fn times_with_help_do_not_count() {
        let mut solved = SolvedPuzzles::default();
        let first = id(Kind::Sparse, 1);
        assert_eq!(solved.note(first), None);
        solved.add(first, None);
        assert!(solved.contains(first));
        assert_eq!(solved.best_time(first), None);
        assert_eq!(solved.note(first).as_deref(), Some("solved"));

        for seconds in [Some(161), None] {
            solved.add(first, seconds);
            assert_eq!(solved.best, ["sparse/1 161"]);
        }
        assert_eq!(solved.note(first).as_deref(), Some("2:41"));
    }

    #[test]
    fn the_results_say_how_it_went() {
        let mut attempt = Attempt {
            time: Duration::from_millis(161_900),
            ..default()
        };
        assert_eq!(attempt.summary(Some(161)), "in 2:41 without undoing");
        attempt.undos = 4;
        assert_eq!(
            attempt.summary(Some(65)),
            "in 2:41 with 4 undos\nYour best time is 1:05"
        );
        attempt.hints = 1;
        assert_eq!(attempt.summary(None), "in 2:41 with 1 hint and 4 undos");
        assert_eq!(attempt.time_and_help(), "2:41 with 1 hint");
        (attempt.undos, attempt.watched) = (0, true);
        assert_eq!(attempt.summary(None), "in 2:41 with the bot's solution");
    }

    #[test]
    fn every_puzzle_has_a_name() {
        let daily = PuzzleId::Daily(20_804);
        assert_eq!(puzzle_name(id(Kind::Dense, 3)), "Dense 3");
        assert_eq!(puzzle_name(daily), "Daily 17 Dec 2026");
        assert_eq!(short_name(daily), "17 Dec");
        assert_eq!(puzzle_name(PuzzleId::Random(42)), "Random 000042");
    }

    #[test]
    fn later_daily_puzzles_are_a_secret() {
        assert!(is_out(PuzzleId::Daily(today())) && is_out(id(Kind::Dense, 3)));
        assert!(!is_out(PuzzleId::Daily(today() + 2)));
    }

    #[test]
    fn it_says_how_many_points_are_missing() {
        assert_eq!(status(12, false), "12 points to go");
        assert_eq!(status(1, false), "1 point to go");
        assert_eq!(status(12, true), "Stuck, 12 short");
    }
}
